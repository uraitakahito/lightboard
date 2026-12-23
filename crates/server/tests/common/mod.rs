//! 試験の道具: lightboard の Router を直に呼ぶ。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use http_body_util::BodyExt;
use lightboard::config::Settings;
use lightboard_core::problem::Problem;
use tower::ServiceExt;

/// 試験の要求の `Host`。
pub const HOST: &str = "127.0.0.1:8080";

/// だれも待っていない所（番号 1 は、OS が空いた port として渡す帯の外なので、並ぶ試験の物が取ることは無い）。
pub const NOWHERE: &str = "http://127.0.0.1:1";
/// もう 1 つの、だれも待っていない所。
pub const NOWHERE_TOO: &str = "http://127.0.0.1:2";

/// 上流がみな止まっている時の設定。
pub fn settings() -> Settings {
    Settings::read(|name| match name {
        "LIGHTBOARD_CASTLIST_URL" | "LIGHTBOARD_PAGETRAY_URL" => Some(NOWHERE.to_owned()),
        "LIGHTBOARD_ARTIFACT_SHELF_URL" => Some(NOWHERE_TOO.to_owned()),
        _ => None,
    })
    .expect("試験の設定")
}

pub async fn send(router: &Router, request: Request) -> (StatusCode, HeaderMap, String) {
    let response = router.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

/// host のブラウザからの `GET`。
pub fn get(path: &str) -> Request {
    with_host("GET", path, HOST)
}

pub fn with_host(method: &str, path: &str, host: &str) -> Request {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::HOST, host)
        .body(Body::empty())
        .unwrap()
}

/// 誤りの答えの形（型の header と、JSON の本文）を見て、訳を返す。
pub fn problem(headers: &HeaderMap, body: &str, kind: &str) -> Problem {
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    assert_eq!(header("x-amzn-errortype"), Some(kind), "{body}");
    assert_eq!(header("content-type"), Some("application/json"), "{body}");
    serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {body}"))
}
