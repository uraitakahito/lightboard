//! `GET /api/events`: 新着の知らせの中継。callboard の試験を写し、2 つの流れを混ぜる所を足した物。
mod common;

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get as route;
use common::{Fake, NOWHERE, get, json, problem, send, settings_with};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use lightboard::Config;
use lightboard_core::text::Text;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tower::ServiceExt;

const PATH: &str = "/api/events";

/// 送った字を、そのまま流す上流。送り手を落とすと、流れが終わる。
async fn feed() -> (Fake, UnboundedSender<&'static str>) {
    let (sender, receiver) = unbounded_channel::<&'static str>();
    let receiver = Arc::new(Mutex::new(Some(receiver)));
    let routes = Router::new().route(
        PATH,
        route(move || {
            let receiver = receiver.lock().unwrap().take().expect("1 度だけつなぐ");
            async move {
                let stream = futures_util::stream::unfold(receiver, |mut receiver| async move {
                    let chunk = receiver.recv().await?;
                    Some((Ok::<_, Infallible>(Bytes::from(chunk)), receiver))
                });
                let kind = [(header::CONTENT_TYPE, "text/event-stream")];
                (kind, Body::from_stream(stream))
            }
        }),
    );
    (Fake::start(routes).await, sender)
}

fn app(message_records: &str, shelf: &str, change: impl FnOnce(&mut Config)) -> Router {
    let settings = settings_with(&[
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", message_records),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", shelf),
    ]);
    let mut config = Config::new(&settings);
    change(&mut config);
    lightboard::app_with(&settings, &config)
}

/// 中継の道を開く（答えの頭と、流れ）。
async fn listen(app: &Router) -> (StatusCode, HeaderMap, Body) {
    let mut request = get(PATH);
    // ブラウザが付ける header。上流には渡さない。
    for (name, value) in [
        ("cookie", "a=b"),
        ("last-event-id", "7"),
        ("accept-encoding", "gzip"),
    ] {
        request.headers_mut().insert(name, value.parse().unwrap());
    }
    let (parts, body) = app.clone().oneshot(request).await.unwrap().into_parts();
    (parts.status, parts.headers, body)
}

/// 流れの次の塊（1 秒まで待つ）。流れが終われば `None`。
async fn chunk(body: &mut Body) -> Option<String> {
    let frame = tokio::time::timeout(Duration::from_secs(1), body.frame());
    let frame = frame.await.expect("1 秒の内に、次の塊か終わりが来る")?;
    let data = frame.expect("流れの誤り").into_data().expect("data の塊");
    Some(String::from_utf8(data.to_vec()).unwrap())
}

#[tokio::test]
async fn 両方の知らせを_1_本に混ぜて_そのまま流す() {
    let (message_records, messages) = feed().await;
    let (shelf, pages) = feed().await;
    let app = app(&message_records.url(), &shelf.url(), |config| {
        config.timeout = Duration::from_millis(100);
    });
    let (status, headers, mut body) = listen(&app).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "text/event-stream");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    // 縮めると、知らせが溜まって届かない。
    assert_eq!(headers.get(header::CONTENT_ENCODING), None);
    for (sender, sent) in [
        (
            &messages,
            "event: message-record\ndata: {\"id\":\"m-1\"}\n\n",
        ),
        (&pages, "data: {\"path\":\"/p/A-1/plan-1.html\"}\n\n"),
        (&messages, ": keep-alive\n\n"),
    ] {
        sender.send(sent).unwrap();
        assert_eq!(chunk(&mut body).await.as_deref(), Some(sent));
    }
    // 知らせの途中に、もう片方の知らせは割り込まない。
    messages.send("event: message-record\n").unwrap();
    pages.send("data: 1\n\n").unwrap();
    assert_eq!(chunk(&mut body).await.as_deref(), Some("data: 1\n\n"));
    messages.send("data: 2\n\n").unwrap();
    assert_eq!(
        chunk(&mut body).await.as_deref(),
        Some("event: message-record\ndata: 2\n\n")
    );
    // 要求の時間切れの長さを過ぎても、流れは続く。
    tokio::time::sleep(Duration::from_millis(200)).await;
    pages.send(": still\n\n").unwrap();
    assert_eq!(chunk(&mut body).await.as_deref(), Some(": still\n\n"));

    for fake in [&message_records, &shelf] {
        let seen = fake.seen();
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(
            (seen[0].method.as_str(), seen[0].uri.as_str()),
            ("GET", PATH)
        );
        assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
        assert_eq!(seen[0].header("accept"), Some("text/event-stream"));
        for name in ["cookie", "last-event-id", "origin", "accept-encoding"] {
            assert_eq!(seen[0].header(name), None, "{name}");
        }
    }

    // 片方が閉じれば（起こし直しなど）、流れも終わる（ブラウザが、両方につなぎ直す）。
    drop(pages);
    assert_eq!(chunk(&mut body).await, None);
}

#[tokio::test]
async fn 止める合図で_流れを閉じる() {
    let (message_records, messages) = feed().await;
    let (shelf, _pages) = feed().await;
    let closing = lightboard::Closing::new();
    let app = app(&message_records.url(), &shelf.url(), |config| {
        config.closing = closing.clone();
    });
    let (_, _, mut body) = listen(&app).await;
    messages.send(": hello\n\n").unwrap();
    assert_eq!(chunk(&mut body).await.as_deref(), Some(": hello\n\n"));
    closing.cancel();
    assert_eq!(chunk(&mut body).await, None);
}

#[tokio::test]
async fn 上流が途中で壊れたら_読めた所まで流して_誤りで終わる() {
    let broken = Router::new().route(
        PATH,
        route(|| async {
            let chunks = [
                Ok(": hello\n\ndata: 途"),
                Err(std::io::Error::other("boom")),
            ];
            // 頭の答えと初めの塊が出てから、壊れるように、1 つずつ渡す。
            let stream = futures_util::stream::iter(chunks).then(|chunk| async {
                tokio::time::sleep(Duration::from_millis(20)).await;
                chunk
            });
            let kind = [(header::CONTENT_TYPE, "text/event-stream")];
            (kind, Body::from_stream(stream))
        }),
    );
    let message_records = Fake::start(broken).await;
    let (shelf, _pages) = feed().await;
    let app = app(&message_records.url(), &shelf.url(), |_| {});
    let (status, _, mut body) = listen(&app).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(chunk(&mut body).await.as_deref(), Some(": hello\n\n"));
    // 途中までの知らせは流さず、誤りで終わる（ブラウザは、つなぎ直す）。
    let frame = tokio::time::timeout(Duration::from_secs(1), body.frame());
    assert!(frame.await.unwrap().unwrap().is_err());
}

#[tokio::test]
async fn 片方にでもつなげなければ_503_で_どこにつなげないかを返す() {
    let refused = async |routes: Option<Router>, why: Text| {
        let (message_records, _messages) = feed().await;
        let shelf = match routes {
            Some(routes) => Some(Fake::start(routes).await),
            None => None,
        };
        let url = shelf.as_ref().map_or_else(|| NOWHERE.to_owned(), Fake::url);
        let app = app(&message_records.url(), &url, |config| {
            config.events_wait = Duration::from_millis(200);
        });
        let started = Instant::now();
        let (status, headers, body) = send(&app, get(PATH)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        let want = Text::new("upstream-failed")
            .with("service", "artifact-shelf")
            .with("why", why);
        assert_eq!(problem(&headers, &body, "Unavailable").why, want);
        assert!(started.elapsed() < Duration::from_secs(2));
    };
    let returned = |status: u16| Text::new("upstream-returned").with("status", status);
    refused(None, Text::new("upstream-unreachable")).await;
    refused(Some(Router::new()), returned(404)).await;
    let broken = route(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "boom") });
    refused(Some(Router::new().route(PATH, broken)), returned(500)).await;
    // 200 でも、知らせの流れの型でない。
    let other = route(|| async { json(StatusCode::OK, "{}") });
    let unreadable = Text::new("upstream-unreadable");
    refused(Some(Router::new().route(PATH, other)), unreadable).await;
    // 答えの頭が来ない。
    let silent = route(|| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        StatusCode::OK
    });
    let slow = Text::new("upstream-slow");
    refused(Some(Router::new().route(PATH, silent)), slow).await;
}
