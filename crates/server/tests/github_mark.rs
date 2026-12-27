//! `GET /api/github-mark`: 起きる時に 1 度読んだ mark の輪郭（作った形だけで調べる。GitHub の mark は使わない）。
// 試験の道具は同期で書く（clippy.toml の断りを、この file だけ外す）。
#![allow(clippy::disallowed_methods)]
mod common;

use std::path::PathBuf;

use axum::http::StatusCode;
use common::{get, send, settings_with};
use lightboard::mark::{MARK_LIMIT, Why, load};
use lightboard_core::mark::{Mark, Unread};

const SQUARE: &str = r#"<svg><path fill-rule="evenodd" d="M0 0H4V4H0Z"/></svg>"#;

/// 試験ごとの folder（試験の名で分ける）。
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lightboard-mark-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(name: &str, body: &[u8]) -> PathBuf {
    let path = folder(name).join("mark.svg");
    std::fs::write(&path, body).unwrap();
    path
}

/// 設定に path を書き、起きる時と同じ順（読んでから Router を作る）で組む。
async fn app(path: Option<&str>) -> axum::Router {
    let env: Vec<(&str, &str)> = path
        .map(|p| ("LIGHTBOARD_GITHUB_MARK_FILE", p))
        .into_iter()
        .collect();
    let settings = settings_with(&env);
    let mut config = lightboard::Config::new(&settings);
    config.github_mark = lightboard::mark::start(settings.github_mark_file.as_deref()).await;
    lightboard::app_with(&settings, &config)
}

#[tokio::test]
async fn 設定が無ければ_null() {
    let app = app(None).await;
    let (status, _, body) = send(&app, get("/api/github-mark")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, "null");
}

#[tokio::test]
async fn file_が在れば_輪郭を返す() {
    let path = put("ok", SQUARE.as_bytes());
    let app = app(path.to_str()).await;
    let (status, _, body) = send(&app, get("/api/github-mark")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mark: Mark = serde_json::from_str(&body).unwrap();
    assert_eq!(mark.outlines.len(), 1);
    assert_eq!(mark.points(), 4);
}

#[tokio::test]
async fn 起きた後に_file_を替えても_読み直さない() {
    let path = put("once", SQUARE.as_bytes());
    let app = app(path.to_str()).await;
    std::fs::write(&path, b"<svg></svg>").unwrap();
    let (status, _, body) = send(&app, get("/api/github-mark")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn 読めない_file_では_null_で_server_は動く() {
    let large = put("large", &vec![b' '; MARK_LIMIT as usize + 1]);
    let styled = put(
        "styled",
        br#"<svg><path style="fill-rule:evenodd" d="M0 0H4V4H0Z"/></svg>"#,
    );
    let quad = put(
        "quad",
        br#"<svg><path fill-rule="evenodd" d="M0 0Q1 1 2 0Z"/></svg>"#,
    );
    let folder = folder("dir");
    let missing = folder.join("none.svg");
    for path in [&large, &styled, &quad, &folder, &missing] {
        let app = app(path.to_str()).await;
        let (status, _, body) = send(&app, get("/api/github-mark")).await;
        assert_eq!(status, StatusCode::OK, "{}: {body}", path.display());
        assert_eq!(body, "null", "{}", path.display());
        let (status, _, _) = send(&app, get("/healthz")).await;
        assert_eq!(status, StatusCode::OK);
    }
}

#[tokio::test]
async fn 読めない訳を分ける() {
    let large = put("why-large", &vec![b' '; MARK_LIMIT as usize + 1]);
    assert!(matches!(load(&large).await, Err(Why::TooLarge)));
    // 上限ちょうどは、大きさでは断らない（中身で断る）。
    let edge = put("why-edge", &vec![b' '; MARK_LIMIT as usize]);
    assert!(matches!(
        load(&edge).await,
        Err(Why::Unread(Unread::NoPath))
    ));
    let dir = folder("why-dir");
    assert!(matches!(load(&dir).await, Err(Why::NotFile)));
    assert!(matches!(load(&dir.join("none")).await, Err(Why::Open(_))));
    let binary = put("why-binary", &[0xff, 0xfe, 0x00]);
    assert!(matches!(load(&binary).await, Err(Why::NotText)));
    let other = put(
        "why-other",
        br#"<svg><path fill-rule="inherit" d="M0 0H4V4H0Z"/></svg>"#,
    );
    assert!(matches!(load(&other).await, Err(Why::Unread(Unread::Fill))));
    // 訳の字は、起きた時の記録に出す。
    assert!(Why::TooLarge.to_string().contains("65536"));
    assert!(Why::Unread(Unread::Fill).to_string().contains("evenodd"));
}

#[test]
fn 設定の名は_任意の一覧に在る() {
    assert!(lightboard::config::OPTIONAL.contains(&"LIGHTBOARD_GITHUB_MARK_FILE"));
}
