//! 画面を配る道: 画面の path には同じ HTML を、`/static/` の下には HTML が読む物を返す。
//!
//! 画面（wasm と、それを読む JavaScript）は、build した物（`ci/build-web.sh`）が在ればそれ、無ければ代わりの物が
//! 埋め込まれる。ここの試験は、どちらでも通る。環境変数 `LIGHTBOARD_EXPECT_WEB` を付けて流すと、埋め込まれた物が
//! その種類（`built`）であることも見る（CI の job `web`）。
mod common;

use std::io::Read as _;

use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode, header};
use common::{HOST, get, settings, with_host};
use http_body_util::BodyExt;
use tower::ServiceExt;

const ASSETS: [(&str, &str); 7] = [
    ("/static/app.css", "text/css; charset=utf-8"),
    ("/static/boot.js", "text/javascript; charset=utf-8"),
    ("/static/icon.svg", "image/svg+xml"),
    ("/static/lightboard.js", "text/javascript; charset=utf-8"),
    // ブラウザは、この型の答えだけを、読みながら組む（`WebAssembly.instantiateStreaming`）。
    ("/static/lightboard_bg.wasm", "application/wasm"),
    ("/static/surround.bin", "application/octet-stream"),
    ("/static/licenses.txt", "text/plain; charset=utf-8"),
];

fn app() -> Router {
    lightboard::app(&settings())
}

/// 本文を byte のまま返す。
async fn fetch(path: &str, extra: &[(header::HeaderName, &str)]) -> (StatusCode, HeaderMap, Bytes) {
    let mut request = get(path);
    for (name, value) in extra {
        request
            .headers_mut()
            .insert(name.clone(), value.parse().unwrap());
    }
    let (parts, body) = app().oneshot(request).await.unwrap().into_parts();
    (
        parts.status,
        parts.headers,
        body.collect().await.unwrap().to_bytes(),
    )
}

#[tokio::test]
async fn 画面の_path_には_どれも同じ_html_を返し_csp_を付ける() {
    let (_, _, home) = fetch("/", &[]).await;
    for path in [
        "/",
        "/board",
        "/timeline?session=1",
        "/messages",
        "/messages/tasks",
        "/messages/tasks/EA-1",
        "/pages/",
        "/settings/sound",
        "/settings/language",
        "/settings/look",
    ] {
        let (status, headers, body) = fetch(path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
        // 画面は 1 枚の HTML の中で移るので、どの path で開いても、ページの本文の枠まで許す。
        assert_eq!(
            headers[header::CONTENT_SECURITY_POLICY],
            lightboard::csp("http://127.0.0.1:8801").as_str()
        );
        assert_eq!(body, home, "{path}");
        // 控えさせない: 304 で済ませると、ブラウザは控えた答えの header（前の CSP）を使い続ける。
        assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{path}");
        assert_eq!(headers.get(header::ETAG), None, "{path}");
        let (status, _, body) = fetch(path, &[(header::IF_NONE_MATCH, "*")]).await;
        assert_eq!((status, body), (StatusCode::OK, home.clone()), "{path}");
    }
    // 設定は、分類を書かなければ音の分類へ送る。
    let (status, headers, _) = fetch("/settings", &[]).await;
    assert_eq!(status, StatusCode::PERMANENT_REDIRECT);
    assert_eq!(headers[header::LOCATION], "/settings/sound");
    // 知らない path と、設定の知らない分類は 404。
    for path in ["/pages/no-such", "/settings/no-such"] {
        let (status, headers, _) = fetch(path, &[]).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    }
}

#[tokio::test]
async fn html_は_絶対の_path_だけを読む() {
    // 深い path（`/messages/tasks/EA-1`）で開いても、同じ物を読めるように。`<base>` は CSP が断る。
    let (_, _, html) = fetch("/", &[]).await;
    let html = String::from_utf8(html.to_vec()).unwrap();
    let mut found = 0;
    for part in html.split(['"', '\'']) {
        if part.ends_with(".js") || part.ends_with(".css") || part.ends_with(".svg") {
            assert!(ASSETS.iter().any(|(path, _)| *path == part), "{part}");
            found += 1;
        }
    }
    assert_eq!(found, 3, "{html}");
    // CSP が断る物（中に書いた script と style）が無い。
    assert!(!html.contains("<style"), "{html}");
    assert!(!html.contains(" style="), "{html}");
    assert!(!html.contains("<script>"), "{html}");
}

#[tokio::test]
async fn 画面を取れない時も_訳を出せる() {
    // 頭で import すると、取れない時に boot.js が 1 行も動かず、訳も出ない。
    let (_, _, boot) = fetch("/static/boot.js", &[]).await;
    let boot = String::from_utf8(boot.to_vec()).unwrap();
    assert!(
        !boot.lines().any(|line| line.starts_with("import ")),
        "{boot}"
    );
    assert!(
        boot.contains("await import('/static/lightboard.js')"),
        "{boot}"
    );
    // JavaScript を切ったブラウザにも、訳を出す。
    let (_, _, html) = fetch("/", &[]).await;
    assert!(
        String::from_utf8(html.to_vec())
            .unwrap()
            .contains("<noscript>")
    );
}

#[tokio::test]
async fn 配る物は_型と_etag_を付け_変わっていなければ_304() {
    let mut etags = Vec::new();
    for (path, content_type) in ASSETS {
        let (status, headers, body) = fetch(path, &[]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert!(!body.is_empty(), "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], content_type, "{path}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-cache", "{path}");
        assert_eq!(headers.get(header::CONTENT_SECURITY_POLICY), None);
        let etag = headers[header::ETAG].to_str().unwrap().to_owned();

        for same in [
            etag.clone(),
            format!("W/{etag}"),
            format!("\"0\", {etag}"),
            "*".to_owned(),
        ] {
            let (status, headers, body) = fetch(path, &[(header::IF_NONE_MATCH, &same)]).await;
            assert_eq!(status, StatusCode::NOT_MODIFIED, "{path} {same}");
            assert_eq!(headers[header::ETAG], etag.as_str());
            assert!(body.is_empty(), "{path}");
        }
        let (status, _, _) = fetch(path, &[(header::IF_NONE_MATCH, "\"0\"")]).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        etags.push(etag);
    }
    etags.sort();
    etags.dedup();
    assert_eq!(etags.len(), ASSETS.len(), "中身が違えば ETag も違う");
}

#[tokio::test]
async fn gzip_の問いには_縮めて返す() {
    let path = "/static/lightboard.js";
    let (_, _, plain) = fetch(path, &[]).await;
    let (status, headers, body) = fetch(path, &[(header::ACCEPT_ENCODING, "gzip, br")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_ENCODING], "gzip");
    let mut opened = Vec::new();
    flate2::read::GzDecoder::new(body.as_ref())
        .read_to_end(&mut opened)
        .unwrap();
    assert_eq!(opened, plain);
}

#[tokio::test]
async fn head_は_get_と同じ大きさを言う() {
    let (_, headers, body) = fetch("/static/app.css", &[]).await;
    let (status, head, empty) =
        common::send(&app(), with_host("HEAD", "/static/app.css", HOST)).await;
    assert_eq!((status, empty.as_str()), (StatusCode::OK, ""));
    assert_eq!(
        head[header::CONTENT_LENGTH],
        headers[header::CONTENT_LENGTH]
    );
    assert_eq!(
        head[header::CONTENT_LENGTH],
        body.len().to_string().as_str()
    );
}

#[tokio::test]
async fn healthz_に_埋め込んだ画面の種類を出す() {
    let health: serde_json::Value = common::read(&app(), "/healthz").await;
    let web = health["web"].as_str().unwrap();
    assert!(["built", "placeholder"].contains(&web), "{web}");
    if let Ok(expected) = std::env::var("LIGHTBOARD_EXPECT_WEB") {
        assert_eq!(web, expected);
    }
}

#[tokio::test]
async fn 無い_path_は_ブラウザには画面を_ほかには_json_を_404_で返す() {
    let browser = [(header::ACCEPT, "text/html,application/xhtml+xml,*/*;q=0.8")];
    let (_, _, home) = fetch("/", &[]).await;
    for path in ["/no/such", "/messages/tasks/a%20b", "/pages/x"] {
        let (status, headers, body) = fetch(path, &browser).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(body, home, "{path}");
        assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{path}");
        assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
    }
    // 画面が読む物の誤りと、ブラウザでない物への答えは、JSON のまま。
    for (path, extra) in [
        ("/api/nope", &browser[..]),
        ("/static/nope.js", &browser[..]),
        ("/no/such", &[]),
        ("/no/such", &[(header::ACCEPT, "*/*")]),
    ] {
        let (status, headers, _) = fetch(path, extra).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(headers[header::CONTENT_TYPE], "application/json", "{path}");
    }
}
