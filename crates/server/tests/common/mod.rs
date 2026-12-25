//! 試験の道具: 決めた答えを返す偽の上流を process の中に立て、lightboard の Router を直に呼ぶ。
// 試験ごとに使う物が違う。
#![allow(dead_code)]

pub mod artifact_shelf;
pub mod castlist;
pub mod four_keys;
pub mod message_records;
pub mod network;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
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

/// 試験の「今」。1 度だけ取る（同じ「N 分前」を 2 度作っても、同じ時刻になる。別々に取ると、ミリ秒の差で並びが替わる）。
pub fn now() -> time::OffsetDateTime {
    static NOW: std::sync::OnceLock<time::OffsetDateTime> = std::sync::OnceLock::new();
    *NOW.get_or_init(time::OffsetDateTime::now_utc)
}

/// 上流がみな止まっている時の設定。
pub fn settings() -> Settings {
    settings_with(&[])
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

/// 上流がみな止まっている時の設定に、`extra` を足した（同じ名なら替えた）物。
pub fn settings_with(extra: &[(&str, &str)]) -> Settings {
    let stopped = [
        ("LIGHTBOARD_CASTLIST_URL", NOWHERE),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", NOWHERE),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", NOWHERE_TOO),
    ];
    Settings::read(|name| {
        extra
            .iter()
            .chain(&stopped)
            .find(|(n, _)| *n == name)
            .map(|(_, value)| (*value).to_owned())
    })
    .expect("試験の設定")
}

/// `GET` の答え（200 のはず）を、型 `T` で読む。
pub async fn read<T: serde::de::DeserializeOwned>(router: &Router, path: &str) -> T {
    let (status, _, body) = send(router, get(path)).await;
    assert_eq!(status, StatusCode::OK, "{path}: {body}");
    serde_json::from_str(&body).unwrap_or_else(|e| panic!("{path}: {e}: {body}"))
}

/// 偽の上流が受けた要求 1 つ。
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    /// path と引数。
    pub uri: String,
    pub headers: HeaderMap,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
}

/// 偽の上流。127.0.0.1 の空いた port で待ち、受けた要求を残す。落とすと止まる。
pub struct Fake {
    addr: SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Fake {
    /// この道で起こす。
    pub async fn start(routes: Router) -> Self {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let record = seen.clone();
        let routes = routes.layer(middleware::from_fn(move |request: Request, next: Next| {
            record.lock().unwrap().push(Seen {
                method: request.method().to_string(),
                uri: request.uri().to_string(),
                headers: request.headers().clone(),
            });
            next.run(request)
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, routes).await.unwrap();
        });
        Self { addr, seen, task }
    }

    /// 聞く先（`http://127.0.0.1:<port>`）。
    pub fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// 受けた要求（受けた順）。
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }
}

pub fn json(status: StatusCode, body: &str) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_owned(),
    )
        .into_response()
}

/// 生きている上流の `/healthz`（どの上流も、`status` と `version` を持つ）。
pub fn healthy(version: &'static str) -> Router {
    Router::new().route(
        "/healthz",
        axum::routing::get(move || async move {
            let body = serde_json::json!({
                "status": "ok",
                "version": version,
                "now": "2026-12-01T00:00:00Z",
                "legacySenderQueries": 0,
            });
            json(StatusCode::OK, &body.to_string())
        }),
    )
}
