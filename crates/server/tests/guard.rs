//! 守りの層の振る舞い（上流の castlist・message-records・callboard と同じ決まり）。どの道の前でも効く。
mod common;

use std::collections::VecDeque;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Request, StatusCode, header};
use axum::routing::get as route;
use common::{HOST, get, problem, send, settings, with_host};
use lightboard_core::text::{Arg, Text};

fn app() -> Router {
    lightboard::app(&settings())
}

#[tokio::test]
async fn 外の_host_は_どの道でも断る() {
    for path in ["/healthz", "/", "/no/such"] {
        let (status, headers, body) = send(&app(), with_host("GET", path, "evil.example")).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}: {body}");
        assert_eq!(
            problem(&headers, &body, "Forbidden").why,
            Text::new("errors-host")
        );
        // 断った答えにも、型の推し量りを止める header が付く（一番外）。
        assert_eq!(
            headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
            "nosniff"
        );
    }
    let no_host = Request::get("/healthz").body(Body::empty()).unwrap();
    assert_eq!(send(&app(), no_host).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn localhost_と_127_0_0_1_は_port_を問わず受ける() {
    for host in ["localhost:9999", "127.0.0.1", "127.0.0.1:8080", "localhost"] {
        let (status, _, body) = send(&app(), with_host("GET", "/healthz", host)).await;
        assert_eq!(status, StatusCode::OK, "{host}: {body}");
    }
}

#[tokio::test]
async fn origin_の付いた書く要求は断り_読む要求は通す() {
    let with_origin = |method: &str| {
        Request::builder()
            .method(method)
            .uri("/healthz")
            .header(header::HOST, HOST)
            .header(header::ORIGIN, format!("http://{HOST}"))
            .body(Body::empty())
            .unwrap()
    };
    for method in ["POST", "PUT", "DELETE", "PATCH"] {
        let (status, headers, body) = send(&app(), with_origin(method)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method}: {body}");
        assert_eq!(
            problem(&headers, &body, "Forbidden").why,
            Text::new("errors-origin")
        );
    }
    assert_eq!(send(&app(), with_origin("GET")).await.0, StatusCode::OK);
}

#[tokio::test]
async fn head_は_get_と同じ状態で_本文なし() {
    let (status, headers, body) = send(&app(), with_host("HEAD", "/healthz", HOST)).await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, ""));
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    // 捨てる前の本文の大きさ（0 ではない）。
    let length: usize = headers[header::CONTENT_LENGTH]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!(length > 0);
}

#[tokio::test]
async fn 無い道は_404_で返す() {
    for method in ["GET", "HEAD"] {
        let (status, headers, body) = send(&app(), with_host(method, "/no/such", HOST)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
        if method == "GET" {
            assert_eq!(
                problem(&headers, &body, "NotFound").why,
                Text::new("errors-not-found").with("path", "/no/such")
            );
        }
    }
}

#[test]
fn 時間切れは_5_秒_本文の上限は_2_mib() {
    assert_eq!(lightboard::REQUEST_TIMEOUT, Duration::from_secs(5));
    assert_eq!(lightboard::BODY_LIMIT, 2 * 1024 * 1024);
    assert_eq!(
        lightboard::Config::new(&settings()).timeout,
        lightboard::REQUEST_TIMEOUT
    );
}

fn post(body: Body) -> Request<Body> {
    Request::post("/healthz")
        .header(header::HOST, HOST)
        .body(body)
        .unwrap()
}

#[tokio::test]
async fn 上限までの本文は読み_超えた本文は断る() {
    // /healthz は GET だけの道なので、上限の内の本文は、守りを越えて 405 まで届く。
    let (status, _, body) =
        send(&app(), post(Body::from(vec![b' '; lightboard::BODY_LIMIT]))).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{body}");

    let (status, headers, body) = send(
        &app(),
        post(Body::from(vec![b' '; lightboard::BODY_LIMIT + 1])),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    assert_eq!(
        problem(&headers, &body, "PayloadTooLarge")
            .why
            .value("mebibytes"),
        Some(&Arg::Num(2))
    );
}

/// 長さを前に言わない本文（chunked で送られた物と同じ）。
struct Chunks(VecDeque<Bytes>);

impl http_body::Body for Chunks {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        Poll::Ready(self.0.pop_front().map(|b| Ok(http_body::Frame::data(b))))
    }
}

#[tokio::test]
async fn 長さを言わない本文も_上限を超えれば断る() {
    let chunk = Bytes::from(vec![b' '; 64 * 1024]);
    let count = lightboard::BODY_LIMIT / chunk.len() + 1;
    let chunks = Chunks(std::iter::repeat_n(chunk, count).collect());
    let (status, headers, body) = send(&app(), post(Body::new(chunks))).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    problem(&headers, &body, "PayloadTooLarge");
}

#[tokio::test]
async fn 時間切れを過ぎた問い合わせは_503_で返す() {
    let slow = Router::new().route(
        "/slow",
        route(|| async {
            tokio::time::sleep(Duration::from_secs(30)).await;
        }),
    );
    let config = lightboard::Config {
        timeout: Duration::from_millis(50),
        ..lightboard::Config::new(&settings())
    };
    let (status, headers, body) = send(&lightboard::protect(slow, &config), get("/slow")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(
        problem(&headers, &body, "Unavailable").why,
        Text::new("errors-too-slow-milliseconds").with("milliseconds", 50)
    );
}

#[tokio::test]
async fn どの答えにも_nosniff_と_no_referrer_を付ける() {
    for path in ["/healthz", "/no/such"] {
        let (_, headers, _) = send(&app(), get(path)).await;
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff", "{path}");
        assert_eq!(headers[header::REFERRER_POLICY], "no-referrer", "{path}");
    }
}

#[tokio::test]
async fn html_の答えにだけ_csp_を付ける() {
    let pages = Router::new()
        .route(
            "/page",
            route(|| async { ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], "<p>") }),
        )
        .route(
            "/data",
            route(|| async { ([(header::CONTENT_TYPE, "application/json")], "{}") }),
        );
    let app = lightboard::protect(pages, &lightboard::Config::new(&settings()));
    let (_, headers, _) = send(&app, get("/page")).await;
    assert_eq!(
        headers[header::CONTENT_SECURITY_POLICY],
        // callboard の値に、3 つを足した物（訳は lightboard::csp の注）。
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-src http://127.0.0.1:8801; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    );
    let (_, headers, _) = send(&app, get("/data")).await;
    assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);
}
