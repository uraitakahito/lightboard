//! `GET /api/events`: 新着の知らせ（SSE）。pagetray（メッセージの記録）と artifact-shelf（ページと file）の `GET /api/events` に
//! 同時につなぎ、1 本に混ぜて、そのままブラウザに流す（callboard の中継を写した物）。
//!
//! - 知らせ 1 つ（空の行まで）ずつに切って、届いた順に混ぜる（途中で、ほかの知らせが割り込まない）。
//! - どちらかにつなげなければ、もう片方につながっても 503（つなげない方の知らせを、取りこぼし続けないように。画面が、少し
//!   待ってつなぎ直す）。
//! - 流れには時間切れを付けない。どちらかの上流が閉じれば、この流れも終わる（ブラウザが、両方につなぎ直す）。ブラウザが
//!   切れば、上流へのつなぎも切れる。止める合図（[`Closing`]）を受けたら閉じる。
//! - 知らせには番号が無く、切れていた間の分は流し直されない。画面は、つながるたびに読み直す。
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::response::Response;
use futures_util::StreamExt;
use futures_util::stream::{self, BoxStream};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use lightboard_core::text::Text;

use crate::Closing;
use crate::config::Settings;
use crate::errors::Refusal;
use crate::upstream::{Failure, chain, slow};

/// 知らせ 1 つの大きさの上限。空の行が来ないままこれを超えたら、その流れを誤りで終える（溜める所が、上限なく育たないように）。
/// 上流の知らせ 1 つは、記録 1 件の JSON の 1 行（数 KiB）。
const EVENT_LIMIT: usize = 1024 * 1024;

/// 新着の知らせの答えの型。
const EVENT_STREAM: &str = "text/event-stream";

/// 上流から来る流れの中身。
type Events = BoxStream<'static, Result<Bytes, axum::Error>>;

/// 知らせを聞く所。
#[derive(Clone)]
pub struct Feeds {
    /// 上流の名と、聞く先（`http://<host>:<port>`）。
    sources: [(&'static str, String); 2],
    client: Client<HttpConnector, Body>,
    /// 上流の答えの頭を待つ長さ。
    wait: Duration,
    closing: Closing,
}

impl Feeds {
    pub fn new(settings: &Settings, wait: Duration, closing: Closing) -> Self {
        Self {
            sources: [
                ("pagetray", settings.pagetray.clone()),
                ("artifact-shelf", settings.artifact_shelf.clone()),
            ],
            client: Client::builder(TokioExecutor::new())
                .pool_max_idle_per_host(0)
                .build_http(),
            wait,
            closing,
        }
    }

    /// 上流 1 つにつなぎ、流れの中身を返す。知らせの流れでない答え（200 でない・型が違う）は、聞けなかった訳にする。
    /// 渡すのは path だけで、ブラウザの header は渡さない。
    async fn subscribe(&self, name: &str, api: &str) -> Result<Events, Text> {
        let failed = |error: &dyn std::fmt::Display, why: Text| {
            tracing::warn!(upstream = name, api, operation = "events", %error, "上流に聞けない");
            why
        };
        let unreachable = || Text::new("upstream-unreachable");
        let request = Request::get(format!("{api}/api/events"))
            .header(header::HOST, "127.0.0.1")
            .header(header::ACCEPT, EVENT_STREAM)
            .body(Body::empty())
            .map_err(|e| failed(&e, unreachable()))?;
        let response = tokio::time::timeout(self.wait, self.client.request(request))
            .await
            .map_err(|_| failed(&"timeout", slow()))?
            .map_err(|e| failed(&chain(&e), unreachable()))?;
        let status = response.status();
        if status != StatusCode::OK {
            let why = Text::new("upstream-returned").with("status", status.as_u16());
            return Err(failed(&status, why));
        }
        let kind = response.headers().get(header::CONTENT_TYPE);
        let kind = kind.and_then(|v| v.to_str().ok()).unwrap_or_default();
        if !kind.starts_with(EVENT_STREAM) {
            let why = Text::new("upstream-unreadable");
            return Err(failed(&"知らせの流れでない", why));
        }
        Ok(Body::new(response.into_body()).into_data_stream().boxed())
    }
}

pub async fn events(State(feeds): State<Feeds>) -> Result<Response, Refusal> {
    let [first, second] = &feeds.sources;
    let connect = async |(name, api): &(&'static str, String)| {
        let events = feeds.subscribe(name, api).await;
        let events = events.map_err(|why| Failure::Unavailable(why).refusal(name))?;
        // 終わりの印（None）を後ろに足す。混ぜた流れは、初めの印で止める。
        let events = split(events, name, EVENT_LIMIT).map(Some);
        Ok::<_, Refusal>(events.chain(stream::iter([None])))
    };
    let (first, second) = tokio::join!(connect(first), connect(second));
    let merged = stream::select(first?, second?)
        .take_while(|event| std::future::ready(event.is_some()))
        .filter_map(std::future::ready)
        .take_until(feeds.closing.cancelled_owned());
    let mut response = Response::new(Body::from_stream(merged));
    let kind = HeaderValue::from_static(EVENT_STREAM);
    response.headers_mut().insert(header::CONTENT_TYPE, kind);
    Ok(response)
}

/// 知らせの流れを、知らせ 1 つ（空の行で終わる所まで。空の行で終わる注釈の知らせ（`: ping` と空の行）も 1 つ）ずつの塊に
/// する。終わりの空の行の無い残りは捨てる（ブラウザも、流れが終われば、終わっていない知らせを捨てる）。読む誤りは渡して終える。
/// 空の行が来ないまま `limit` を超えて溜まれば、誤りを渡して終える（`name` は記録に書く上流の名）。
fn split(events: Events, name: &'static str, limit: usize) -> Events {
    stream::unfold(
        (events, Vec::new(), false),
        move |(mut events, mut buf, done)| async move {
            loop {
                if let Some(end) = event_end(&buf) {
                    let rest = buf.split_off(end);
                    let event = std::mem::replace(&mut buf, rest);
                    return Some((Ok(Bytes::from(event)), (events, buf, done)));
                }
                if done {
                    return None;
                }
                if buf.len() > limit {
                    tracing::warn!(upstream = name, limit, "上流の知らせが大きすぎる");
                    let error = axum::Error::new(std::io::Error::other(format!(
                        "{name} の知らせが {limit} bytes を超えた"
                    )));
                    return Some((Err(error), (events, Vec::new(), true)));
                }
                match events.next().await {
                    Some(Ok(bytes)) => buf.extend_from_slice(&bytes),
                    Some(Err(e)) => {
                        let error = chain(&e);
                        tracing::warn!(upstream = name, operation = "events", %error, "上流の知らせの流れが壊れた");
                        return Some((Err(e), (events, Vec::new(), true)));
                    }
                    None => return None,
                }
            }
        },
    )
    .boxed()
}

/// `buf` の頭の知らせ 1 つの終わり（空の行の後ろ）。行の終わりは `\r\n`・`\n`・`\r`（SSE の決まり）。まだ空の行が来て
/// いなければ None（末尾の `\r` は、次の塊の `\n` と組むかもしれないので、まだ行の終わりと見ない）。
fn event_end(buf: &[u8]) -> Option<usize> {
    let mut empty_line = true;
    let mut i = 0;
    while i < buf.len() {
        let len = match buf[i] {
            b'\n' => 1,
            b'\r' => match buf.get(i + 1) {
                Some(b'\n') => 2,
                Some(_) => 1,
                None => return None,
            },
            _ => {
                empty_line = false;
                i += 1;
                continue;
            }
        };
        if empty_line {
            return Some(i + len);
        }
        empty_line = true;
        i += len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{event_end, split};
    use axum::body::Bytes;
    use futures_util::StreamExt;
    use futures_util::stream;

    #[test]
    fn 知らせの終わりは_空の行の後ろ() {
        assert_eq!(event_end(b"data: a\n\ndata: b\n\n"), Some(9));
        assert_eq!(event_end(b"data: a\r\n\r\nx"), Some(11));
        assert_eq!(event_end(b"data: a\r\rx"), Some(9));
        assert_eq!(event_end(b": ping\n\n"), Some(8));
        // 頭の空の行は、それだけで 1 つ（中身の無い知らせ。ブラウザは何もしない）。
        assert_eq!(event_end(b"\ndata: a\n\n"), Some(1));
        // まだ終わっていない。末尾の \r は、次の塊の \n と組むかもしれない。
        assert_eq!(event_end(b"data: a\n"), None);
        assert_eq!(event_end(b"data: a\r\n\r"), None);
        assert_eq!(event_end(b""), None);
    }

    #[tokio::test]
    async fn 空の行の来ないまま上限を超えたら_誤りで終える() {
        // 上限 16 bytes。初めの知らせは通り、空の行の来ない 2 つ目が 16 bytes を超えたら誤りになり、流れが終わる。
        let chunks: Vec<Result<Bytes, axum::Error>> = vec![
            Ok(Bytes::from_static(b"data: a\n\n")),
            Ok(Bytes::from_static(b": keep-alive-without-end ")),
            Ok(Bytes::from_static(b"more bytes")),
            Ok(Bytes::from_static(b"\n\n")),
        ];
        let out: Vec<_> = split(stream::iter(chunks).boxed(), "artifact-shelf", 16)
            .collect()
            .await;
        assert_eq!(out.len(), 2, "{out:?}");
        assert_eq!(
            out[0].as_ref().unwrap(),
            &Bytes::from_static(b"data: a\n\n")
        );
        assert!(
            out[1]
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("artifact-shelf")
        );
    }

    #[tokio::test]
    async fn 上限の内なら_塊をまたいだ知らせも1つで流す() {
        let chunks: Vec<Result<Bytes, axum::Error>> = vec![
            Ok(Bytes::from_static(b"data: ")),
            Ok(Bytes::from_static(b"a\n")),
            Ok(Bytes::from_static(b"\n")),
        ];
        let out: Vec<_> = split(stream::iter(chunks).boxed(), "pagetray", 16)
            .collect()
            .await;
        assert_eq!(out.len(), 1);
        assert_eq!(
            out[0].as_ref().unwrap(),
            &Bytes::from_static(b"data: a\n\n")
        );
    }
}
