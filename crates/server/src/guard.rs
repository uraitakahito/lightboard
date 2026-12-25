//! 守りの層。どの道の前にも、外から順に掛ける（[`crate::protect`]）:
//!
//! 1. [`stamp`]: どの答えにも、型の推し量りを止める header などを付ける（断った答えにも付く）。
//! 2. [`guard`]: `Host` と `Origin` で断る。`HEAD` は `GET` と同じに答え、本文を捨てる。
//! 3. [`timeout`]: 答えの頭までに時間がかかりすぎれば 503。
//! 4. [`limit`]: 本文を上限まで読む。超えれば 413。
//!
//! 上流（castlist・message-records・artifact-shelf）と callboard の守りと同じ決まり。`Host`・`Origin` で断った要求は、記録に
//! 1 行残す（問い合わせごとの行は出さない）。
use std::time::Duration;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use http_body_util::{BodyExt, LengthLimitError, Limited};
use lightboard_core::text::Text;

use crate::errors::reply;
use crate::files::is_upload;
use crate::{BODY_LIMIT, UPLOAD_LIMIT};

/// host（lightboard を動かす環境）の中からの要求だけを受ける。
/// - `Host` が 127.0.0.1・localhost でなければ断る（外の site が名前を付け替えて届ける要求を防ぐ）。
/// - `GET`・`HEAD` のほかの要求に `Origin` が付いていれば断る（ブラウザの中のページからは書かせない）。例外は、file を
///   上げる道（[`is_upload`]）だけ: この画面からの要求（[`from_screen`]）を通し、ほかは `Origin` が無くても断る。
///
/// `HEAD` は `GET` にして通し、答えの本文を捨てる（状態と header は `GET` と同じ）。
pub async fn guard(mut request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.rsplit_once(':').map_or(v, |(name, _port)| name));
    if !matches!(host, Some("127.0.0.1" | "localhost")) {
        return refuse("host", &request, Text::new("errors-host"));
    }
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if *request.method() == Method::POST && is_upload(request.uri().path()) {
        if !from_screen(&request) {
            return refuse("screen", &request, Text::new("errors-screen-only"));
        }
    } else if !reads && request.headers().contains_key(header::ORIGIN) {
        return refuse("origin", &request, Text::new("errors-origin"));
    }
    if request.method() != Method::HEAD {
        return next.run(request).await;
    }
    *request.method_mut() = Method::GET;
    let (mut parts, body) = next.run(request).await.into_parts();
    // 本文を捨てる前に、大きさが決まっていれば Content-Length を付ける（付けずに捨てると、外の層が空の本文の 0 を付ける）。
    if !parts.headers.contains_key(header::CONTENT_LENGTH)
        && let Some(len) = http_body::Body::size_hint(&body).exact()
    {
        parts
            .headers
            .insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    }
    Response::from_parts(parts, Body::empty())
}

/// この lightboard の画面からの要求か: `Origin` が `http://<Host（port も）>` で、`Sec-Fetch-Site` が無いか `same-origin`。
/// ほかの site・本文の枠の中のページ（`Origin` が置き場の物か `null`）・ブラウザでない要求は、当たらない。
fn from_screen(request: &Request) -> bool {
    let text = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok());
    let same = match (text("origin"), text("host")) {
        (Some(origin), Some(host)) => origin.strip_prefix("http://") == Some(host),
        _ => false,
    };
    same && matches!(text("sec-fetch-site"), None | Some("same-origin"))
}

/// 要求を断り、記録に 1 行残す。「画面が 403 になる」時に訳を引けるのは、この行だけ。
fn refuse(reason: &str, request: &Request, why: Text) -> Response {
    let header = |name| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    tracing::info!(
        reason,
        method = %request.method(),
        path = %request.uri().path(),
        host = header(header::HOST),
        origin = header(header::ORIGIN),
        "refused"
    );
    reply(StatusCode::FORBIDDEN, "Forbidden", why)
}

/// `limit` の内に答えの頭を返せなければ、503 で返す（待っている物は捨てる）。
pub async fn timeout(State(limit): State<Duration>, request: Request, next: Next) -> Response {
    match tokio::time::timeout(limit, next.run(request)).await {
        Ok(response) => response,
        Err(_) => reply(
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
            too_slow(limit),
        ),
    }
}

/// 時間切れの訳。長さは、秒で割り切れれば秒、ほかはミリ秒（単位の字は言語で替わるので、鍵を分ける）。
fn too_slow(limit: Duration) -> Text {
    if limit.subsec_nanos() == 0 {
        Text::new("errors-too-slow").with("seconds", limit.as_secs())
    } else {
        let milliseconds = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
        Text::new("errors-too-slow-milliseconds").with("milliseconds", milliseconds)
    }
}

/// 本文を [`BODY_LIMIT`]（file を上げる道は [`UPLOAD_LIMIT`]）まで読んでから通す。超えれば 413 で断る（`Content-Length` の有る無しを問わない）。
pub async fn limit(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let most = match parts.method == Method::POST && is_upload(parts.uri.path()) {
        true => UPLOAD_LIMIT,
        false => BODY_LIMIT,
    };
    match Limited::new(body, most).collect().await {
        Ok(body) => {
            let body = Body::from(body.to_bytes());
            next.run(Request::from_parts(parts, body)).await
        }
        Err(e) if e.is::<LengthLimitError>() => reply(
            StatusCode::PAYLOAD_TOO_LARGE,
            "PayloadTooLarge",
            Text::new("errors-too-large").with("mebibytes", most / (1024 * 1024)),
        ),
        // 送り手が途中で切った、など。上流が読めない本文に返すのと同じ型にする。
        Err(e) => {
            tracing::info!(error = %e, "本文を読めない");
            reply(
                StatusCode::BAD_REQUEST,
                "SerializationException",
                Text::new("errors-unreadable-body"),
            )
        }
    }
}

/// どの答えにも、型の推し量りを止める header と、referrer を送らせない header を付け、HTML の答えには CSP（`csp`）を、
/// `/api/` の答えには（断った答えにも）控えさせない印を付ける。
pub async fn stamp(State(csp): State<HeaderValue>, request: Request, next: Next) -> Response {
    let api = request.uri().path().starts_with("/api/");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    let html = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    if html {
        headers.insert(header::CONTENT_SECURITY_POLICY, csp);
    }
    if api {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}
