//! `GET /api/sign-model`: 起きる時に 1 度読んだ看板のモデル（作った byte だけで調べる。本物のモデルは使わない）。
// 試験の道具は同期で書く（clippy.toml の断りを、この file だけ外す）。
#![allow(clippy::disallowed_methods)]
mod common;

use std::path::PathBuf;

use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode, header};
use common::{HOST, get, send, settings_with};
use http_body_util::BodyExt;
use lightboard::model::{MODEL_LIMIT, Why, load};
use tower::ServiceExt;

/// 頭だけが `.glb` の形の byte（印・版・長さ）に、`rest` を続けた物。server は頭しか見ない。
fn glb(version: u32, rest: &[u8]) -> Vec<u8> {
    let mut bytes = b"glTF".to_vec();
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&(12 + rest.len() as u32).to_le_bytes());
    bytes.extend_from_slice(rest);
    bytes
}

/// 試験ごとの folder（試験の名で分ける）。
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lightboard-model-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(name: &str, body: &[u8]) -> PathBuf {
    let path = folder(name).join("model.glb");
    std::fs::write(&path, body).unwrap();
    path
}

/// 設定に path を書き、起きる時と同じ順（読んでから Router を作る）で組む。
async fn app(path: Option<&str>) -> axum::Router {
    let env: Vec<(&str, &str)> = path
        .map(|p| ("LIGHTBOARD_SIGN_MODEL_FILE", p))
        .into_iter()
        .collect();
    let settings = settings_with(&env);
    let mut config = lightboard::Config::new(&settings);
    config.sign_model = lightboard::model::start(settings.sign_model_file.as_deref()).await;
    lightboard::app_with(&settings, &config)
}

/// 答えを byte のまま受ける（`common::send` は字にするので、byte の比べに使えない）。
async fn fetch(
    app: &axum::Router,
    extra: &[(header::HeaderName, &str)],
) -> (StatusCode, HeaderMap, Bytes) {
    let mut request = axum::http::Request::builder()
        .uri("/api/sign-model")
        .header(header::HOST, HOST);
    for (name, value) in extra {
        request = request.header(name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(axum::body::Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        body.collect().await.unwrap().to_bytes(),
    )
}

#[tokio::test]
async fn 設定が無ければ_本文の無い_204() {
    let app = app(None).await;
    let (status, headers, body) = fetch(&app, &[]).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(body.is_empty());
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
}

#[tokio::test]
async fn file_が在れば_読んだ_byte_のまま返す() {
    // 字でない byte を混ぜる（字に直して返していないことを見る）。
    let bytes = glb(2, &[0x00, 0xff, 0xfe, 0x80, b'J', b'S', b'O', b'N']);
    let path = put("ok", &bytes);
    let app = app(path.to_str()).await;
    let (status, headers, body) = fetch(&app, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_ref(), bytes.as_slice());
    assert_eq!(headers[header::CONTENT_TYPE], "model/gltf-binary");
    // ほかの `/api/` の答えと同じく、控えさせない（守りの層）。
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::CONTENT_LENGTH], bytes.len().to_string());
    // 型の推し量りを止める header（守りの層）が、この道にも付く。
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
}

#[tokio::test]
async fn gzip_を受ける相手には_縮めて返す() {
    let bytes = glb(2, &vec![b' '; 4096]);
    let path = put("gzip", &bytes);
    let app = app(path.to_str()).await;
    let (status, headers, body) = fetch(&app, &[(header::ACCEPT_ENCODING, "gzip")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_ENCODING], "gzip");
    assert!(body.len() < bytes.len());
    let mut opened = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(body.as_ref()),
        &mut opened,
    )
    .unwrap();
    assert_eq!(opened, bytes);
}

#[tokio::test]
async fn 起きた後に_file_を替えても_読み直さない() {
    let bytes = glb(2, b"first");
    let path = put("once", &bytes);
    let app = app(path.to_str()).await;
    std::fs::write(&path, glb(2, b"second")).unwrap();
    let (status, _, body) = fetch(&app, &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_ref(), bytes.as_slice());
}

#[tokio::test]
async fn 読めない_file_では_204_で_server_は動く() {
    let large = put("large", &glb(2, &vec![0; MODEL_LIMIT as usize]));
    let text = put("text", br#"{"asset":{"version":"2.0"}}"#);
    let old = put("old", &glb(1, b""));
    let short = put("short", b"glTF");
    let folder = folder("dir");
    let missing = folder.join("none.glb");
    for path in [&large, &text, &old, &short, &folder, &missing] {
        let app = app(path.to_str()).await;
        let (status, _, body) = fetch(&app, &[]).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{}", path.display());
        assert!(body.is_empty(), "{}", path.display());
        let (status, _, _) = send(&app, get("/healthz")).await;
        assert_eq!(status, StatusCode::OK);
    }
}

#[tokio::test]
async fn 読めない訳を分ける() {
    let large = put("why-large", &glb(2, &vec![0; MODEL_LIMIT as usize]));
    assert!(matches!(load(&large).await, Err(Why::TooLarge)));
    // 上限ちょうどは読む。
    let edge = put("why-edge", &glb(2, &vec![0; MODEL_LIMIT as usize - 12]));
    assert_eq!(load(&edge).await.unwrap().len() as u64, MODEL_LIMIT);
    let dir = folder("why-dir");
    assert!(matches!(load(&dir).await, Err(Why::NotFile)));
    assert!(matches!(load(&dir.join("none")).await, Err(Why::Open(_))));
    let text = put("why-text", br#"{"asset":{"version":"2.0"}}"#);
    assert!(matches!(load(&text).await, Err(Why::NotGlb)));
    let short = put("why-short", b"glTF\x02\x00\x00");
    assert!(matches!(load(&short).await, Err(Why::NotGlb)));
    let old = put("why-old", &glb(1, b""));
    assert!(matches!(load(&old).await, Err(Why::Version(1))));
    // 訳の字は、起きた時の記録に出す。
    assert!(Why::TooLarge.to_string().contains("8388608"));
    assert!(Why::Version(1).to_string().contains('2'));
}

#[test]
fn 設定の名は_任意の一覧に在る() {
    assert!(lightboard::config::OPTIONAL.contains(&"LIGHTBOARD_SIGN_MODEL_FILE"));
}

#[tokio::test]
async fn 前の名の設定と口は_読まない() {
    // 前の版の床の置物（LIGHTBOARD_MODEL_FILE・/api/model）と紋の看板（LIGHTBOARD_GITHUB_MARK_FILE・/api/github-mark）は外した。
    // 版上げで前の container の設定が写っても、看板のモデルにはならない（知らない設定は読まない）。
    let path = put("old-name", &glb(2, b""));
    let path = path.to_str().unwrap();
    let settings = settings_with(&[
        ("LIGHTBOARD_MODEL_FILE", path),
        ("LIGHTBOARD_GITHUB_MARK_FILE", path),
    ]);
    assert_eq!(settings.sign_model_file, None);
    let app = app(None).await;
    for old in ["/api/model", "/api/github-mark"] {
        let (status, _, _) = send(&app, get(old)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{old}");
    }
}
