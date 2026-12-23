//! 置き場の file: 画面から上げる道と、図の中継。
mod common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::{get as route, post};
use common::artifact_shelf::file;
use common::{Fake, HOST, NOWHERE_TOO, get, json as answer, problem, send, settings_with};
use lightboard_core::pages::File;
use lightboard_core::text::Text;
use serde_json::{Value, json};

const UPLOAD: &str = "/api/artifact-shelf/projects/p/keys/A-1/files";
const IMAGE: &str = "/api/artifact-shelf/files/p/A-1/screen-1.png";
/// 上げられる大きさの上限（置き場と同じ）。
const MOST: usize = 16 * 1024 * 1024;

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_ARTIFACT_SHELF_URL", url)]))
}

/// 上げる物を受け、決めた答えを返す偽の置き場。
async fn shelf(status: StatusCode, body: Value) -> (Fake, Arc<Mutex<Vec<Bytes>>>) {
    let bodies: Arc<Mutex<Vec<Bytes>>> = Arc::default();
    let keep = bodies.clone();
    let take = post(move |request: Request| async move {
        let placed = axum::body::to_bytes(request.into_body(), usize::MAX).await;
        keep.lock().unwrap().push(placed.unwrap());
        let mut response = answer(status, &body.to_string());
        if let Some(kind) = body["kind"].as_str() {
            let headers = response.headers_mut();
            headers.insert("x-amzn-errortype", kind.parse().unwrap());
        }
        response
    });
    let routes = Router::new().route("/api/projects/p/keys/A-1/files", take);
    (Fake::start(routes).await, bodies)
}

fn placed() -> Value {
    let mut placed = file(
        "screen",
        "png",
        "image/png",
        json!({"role": "product-manager"}),
    );
    placed["url"] = json!("http://127.0.0.1/p/A-1/files/screen-1.png");
    placed
}

/// この画面からの、上げる要求。
fn upload(path: &str, media: &str, body: impl Into<Body>) -> Request {
    Request::post(path)
        .header(header::HOST, HOST)
        .header(header::ORIGIN, format!("http://{HOST}"))
        .header("sec-fetch-site", "same-origin")
        .header(header::CONTENT_TYPE, media)
        .body(body.into())
        .unwrap()
}

#[tokio::test]
async fn 上げた物を_product_manager_の物として置く() {
    let (upstream, bodies) = shelf(StatusCode::CREATED, placed()).await;
    let request = upload(&format!("{UPLOAD}?name=screen.png"), "image/png", "PNG");
    let (status, _, body) = send(&app(&upstream.url()), request).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let file: File = serde_json::from_str(&body).unwrap();
    assert_eq!(file.path, "/p/A-1/files/screen-1.png");
    assert_eq!(file.reference(), "files/screen-1.png");
    let seen = &upstream.seen()[0];
    let uri = "/api/projects/p/keys/A-1/files?name=screen.png&role=product-manager";
    assert_eq!(seen.uri, uri);
    assert_eq!(seen.header("content-type"), Some("image/png"));
    assert_eq!(seen.header("host"), Some("127.0.0.1"));
    assert_eq!(seen.header("origin"), None);
    assert_eq!(*bodies.lock().unwrap(), [Bytes::from_static(b"PNG")]);
}

#[tokio::test]
async fn 置き場が断った訳は_状態と型もそのまま返す() {
    for (status, kind) in [
        (StatusCode::BAD_REQUEST, "ValidationException"),
        (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UnsupportedMediaType"),
        (StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLarge"),
    ] {
        let (upstream, _) = shelf(status, json!({"message": "訳", "kind": kind})).await;
        let request = upload(&format!("{UPLOAD}?name=a.exe"), "image/png", "x");
        let (got, headers, body) = send(&app(&upstream.url()), request).await;
        assert_eq!(got, status, "{body}");
        let why = Text::new("upstream-rejected")
            .with("service", "artifact-shelf")
            .with("detail", "訳");
        assert_eq!(problem(&headers, &body, kind).why, why);
    }
    // 置き場が止まっている。
    let request = upload(&format!("{UPLOAD}?name=a.png"), "image/png", "x");
    let (status, _, _) = send(&app(NOWHERE_TOO), request).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn 上げられるのは_この画面からだけ() {
    let (upstream, _) = shelf(StatusCode::CREATED, placed()).await;
    let app = app(&upstream.url());
    let ask = |path: &str, host: &str, origin: Option<&str>, site: Option<&str>| {
        let mut request = Request::post(path)
            .header(header::HOST, host)
            .header(header::CONTENT_TYPE, "image/png");
        for (name, value) in [("origin", origin), ("sec-fetch-site", site)] {
            if let Some(value) = value {
                request = request.header(name, value);
            }
        }
        request.body(Body::from("x")).unwrap()
    };
    let path = format!("{UPLOAD}?name=a.png");
    let here = Some("http://127.0.0.1:8080");
    for (host, origin, site) in [
        (HOST, Some("https://evil.example"), Some("cross-site")),
        (HOST, Some("https://evil.example"), None),
        // 本文の枠の中のページ（置き場の origin か、sandbox の null）。
        (HOST, Some("http://127.0.0.1:8081"), Some("same-site")),
        (HOST, Some("null"), None),
        // 同じ origin の字でも、ブラウザが「ほかの site から」と言う。
        (HOST, here, Some("cross-site")),
        // port の違う画面。
        ("127.0.0.1:9999", here, Some("same-origin")),
        // ブラウザでない。
        (HOST, None, None),
    ] {
        let (status, headers, body) = send(&app, ask(&path, host, origin, site)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{host} {origin:?} {site:?}");
        let why = problem(&headers, &body, "Forbidden").why;
        assert_eq!(why, Text::new("errors-screen-only"));
    }
    // 上げる道のほかは、この画面からでも書けない。
    for path in ["/api/pages", "/pages/", &format!("{UPLOAD}/x")] {
        let (status, _, _) = send(&app, ask(path, HOST, here, Some("same-origin"))).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
    }
    assert!(upstream.seen().is_empty());
    // Sec-Fetch-Site を付けないブラウザと、localhost で開いた画面。
    for (host, origin) in [
        (HOST, here),
        ("localhost:8080", Some("http://localhost:8080")),
    ] {
        let (status, _, body) = send(&app, ask(&path, host, origin, None)).await;
        assert_eq!(status, StatusCode::CREATED, "{host}: {body}");
    }
}

#[tokio::test]
async fn 名の無い物と_file_を置けない所は_置き場に渡さず断る() {
    let (upstream, _) = shelf(StatusCode::CREATED, placed()).await;
    let app = app(&upstream.url());
    for (path, why) in [
        (UPLOAD, "files-name"),
        (&*format!("{UPLOAD}?name="), "files-name"),
        (
            "/api/artifact-shelf/projects/api/keys/A-1/files?name=a.png",
            "files-folder",
        ),
        (
            "/api/artifact-shelf/projects/p/keys/a%20b/files?name=a.png",
            "files-folder",
        ),
        (
            "/api/artifact-shelf/projects/../keys/A-1/files?name=a.png",
            "files-folder",
        ),
    ] {
        let (status, headers, body) = send(&app, upload(path, "image/png", "x")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let problem = problem(&headers, &body, "ValidationException");
        assert_eq!(problem.why, Text::new(why), "{path}");
    }
    assert!(upstream.seen().is_empty());
}

#[tokio::test]
async fn 上げられる大きさは_16_mib_まで() {
    let (upstream, bodies) = shelf(StatusCode::CREATED, placed()).await;
    let app = app(&upstream.url());
    let path = format!("{UPLOAD}?name=a.txt");
    let (status, _, body) = send(&app, upload(&path, "text/plain", vec![b'a'; MOST])).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let over = upload(&path, "text/plain", vec![b'a'; MOST + 1]);
    let (status, headers, body) = send(&app, over).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let why = Text::new("errors-too-large").with("mebibytes", 16);
    assert_eq!(problem(&headers, &body, "PayloadTooLarge").why, why);
    let sizes: Vec<_> = bodies.lock().unwrap().iter().map(Bytes::len).collect();
    assert_eq!(sizes, [MOST]);
}

/// 図の中身を、決めた状態と型で返す偽の置き場。
async fn picture(status: StatusCode, media: &'static str, size: usize) -> Fake {
    let read = move || async move {
        let kind = [(header::CONTENT_TYPE, media)];
        (status, kind, vec![b'a'; size]).into_response()
    };
    let routes = Router::new().route("/p/A-1/files/screen-1.png", route(read));
    Fake::start(routes).await
}

#[tokio::test]
async fn 図の中身を返す() {
    let upstream = picture(StatusCode::OK, "image/png", 3).await;
    let (status, headers, body) = send(&app(&upstream.url()), get(IMAGE)).await;
    assert_eq!((status, &*body), (StatusCode::OK, "aaa"));
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(upstream.seen()[0].header("host"), Some("127.0.0.1"));
}

#[tokio::test]
async fn 図でない物_消えた物_大きすぎる物は返さない() {
    let ok = StatusCode::OK;
    for (from, media, size, status, kind) in [
        (
            ok,
            "text/html",
            3,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UnsupportedMediaType",
        ),
        (
            ok,
            "image/svg+xml",
            3,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UnsupportedMediaType",
        ),
        (
            ok,
            "image/png",
            MOST + 1,
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
        ),
        (
            StatusCode::GONE,
            "image/png",
            3,
            StatusCode::NOT_FOUND,
            "NotFound",
        ),
        (
            StatusCode::BAD_GATEWAY,
            "image/png",
            3,
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
        ),
    ] {
        let upstream = picture(from, media, size).await;
        let (got, headers, body) = send(&app(&upstream.url()), get(IMAGE)).await;
        assert_eq!(got, status, "{from} {media} {size}");
        problem(&headers, &body, kind);
    }
    // 形の違う名は、聞かずに断る。
    let upstream = picture(ok, "image/png", 3).await;
    for path in [
        "/api/artifact-shelf/files/p/A-1/..%2Fplan-1.html",
        "/api/artifact-shelf/files/api/pages/a-1.png",
        "/api/artifact-shelf/files/p/A-1/a%3Fb",
    ] {
        let (status, _, _) = send(&app(&upstream.url()), get(path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    assert!(upstream.seen().is_empty());
}
