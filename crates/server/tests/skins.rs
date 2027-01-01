//! `GET /api/skins`・`GET /api/skins/{name}/sign`: 起きる時に 1 度読んだスキンの folder（作った file だけで調べる。本物の
//! スキンとモデルは使わない）。
// 試験の道具は同期で書く（clippy.toml の断りを、この file だけ外す）。
#![allow(clippy::disallowed_methods)]
mod common;

use std::path::{Path, PathBuf};

use axum::body::Bytes;
use axum::http::{StatusCode, header};
use common::{HOST, settings_with};
use http_body_util::BodyExt;
use lightboard::model::MODEL_LIMIT;
use lightboard::skins::{JSON_LIMIT, TOTAL_LIMIT, load};
use lightboard_core::skins::{Listing, MOST, Sign, Unread};
use tower::ServiceExt;

/// 頭だけが `.glb` の形の byte に、`rest` を続けた物（server は頭しか見ない）。
fn glb(rest: &[u8]) -> Vec<u8> {
    let mut bytes = b"glTF".to_vec();
    bytes.extend_from_slice(&2_u32.to_le_bytes());
    bytes.extend_from_slice(&(12 + rest.len() as u32).to_le_bytes());
    bytes.extend_from_slice(rest);
    bytes
}

/// 試験ごとの folder（試験の名で分ける）。
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lightboard-skins-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// スキン `id` の folder に、`skin.json` を `json` で置く。
fn skin(dir: &Path, id: &str, json: &str) -> PathBuf {
    let path = dir.join(id);
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("skin.json"), json).unwrap();
    path
}

/// 設定に folder を書き、起きる時と同じ順（読んでから Router を作る）で組む。
async fn app(dir: Option<&Path>) -> axum::Router {
    let dir = dir.map(|dir| dir.to_str().unwrap());
    let env: Vec<(&str, &str)> = dir
        .map(|dir| ("LIGHTBOARD_SKINS_DIR", dir))
        .into_iter()
        .collect();
    let settings = settings_with(&env);
    let mut config = lightboard::Config::new(&settings);
    config.skins = lightboard::skins::start(settings.skins_dir.as_deref()).await;
    lightboard::app_with(&settings, &config)
}

async fn fetch(app: &axum::Router, path: &str) -> (StatusCode, axum::http::HeaderMap, Bytes) {
    let request = axum::http::Request::builder()
        .uri(path)
        .header(header::HOST, HOST)
        .body(axum::body::Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        body.collect().await.unwrap().to_bytes(),
    )
}

async fn listing(app: &axum::Router) -> Listing {
    let (status, headers, body) = fetch(app, "/api/skins").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    serde_json::from_slice(&body).unwrap()
}

/// スキンの名と、読めなかった訳。
fn read(listing: &Listing) -> Vec<(&str, Option<Unread>)> {
    let skins = listing.skins.iter();
    skins.map(|skin| (skin.id.as_str(), skin.unread)).collect()
}

#[tokio::test]
async fn 設定が無い時と_folder_を開けない時は_空の一覧で_モデルは_204() {
    for dir in [None, Some(Path::new("/nonexistent/lightboard-skins"))] {
        let app = app(dir).await;
        assert_eq!(listing(&app).await, Listing::default());
        let (status, _, body) = fetch(&app, "/api/skins/stuck/sign").await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(body.is_empty());
    }
}

#[tokio::test]
async fn スキンを名の順に並べ_欄と看板のモデルを返す() {
    let dir = folder("list");
    skin(
        &dir,
        "stuck",
        r#"{"name":{"ja":"止まりを見る","en":"Stuck"},"rules":{"height":"still","color":"model"},"later":[1]}"#,
    );
    skin(
        &dir,
        "calm",
        r##"{"colors":{"tpm":"#c9c2a0"},"forms":{"staff-engineer":"cube"},"sign":null}"##,
    );
    let bytes = glb(&[0x00, 0xff, 0xfe, 0x80]);
    let cat = skin(&dir, "cat", r#"{"name":{"ja":"ねこ"},"sign":"cat.glb"}"#);
    std::fs::write(cat.join("cat.glb"), &bytes).unwrap();
    let app = app(Some(&dir)).await;
    let listing = listing(&app).await;
    assert_eq!(
        read(&listing),
        [("calm", None), ("cat", None), ("stuck", None)]
    );
    let [calm, cat, stuck] = &listing.skins[..] else {
        panic!("{listing:?}");
    };
    assert_eq!(
        [calm.sign, cat.sign, stuck.sign],
        [Sign::None, Sign::Own, Sign::Default]
    );
    let calm = calm.body.as_ref().unwrap();
    assert_eq!(calm.colors["tpm"], "#c9c2a0");
    assert_eq!(calm.forms["staff-engineer"], "cube");
    let stuck = stuck.body.as_ref().unwrap();
    assert_eq!(stuck.name["en"], "Stuck");
    assert_eq!(stuck.rules["height"], "still");
    // 看板のモデルは、読んだ byte のまま。持たないスキンと、無いスキンは 204。
    let (status, headers, body) = fetch(&app, "/api/skins/cat/sign").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_ref(), bytes.as_slice());
    assert_eq!(headers[header::CONTENT_TYPE], "model/gltf-binary");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    for path in [
        "/api/skins/calm/sign",
        "/api/skins/stuck/sign",
        "/api/skins/none/sign",
        "/api/skins/..%2Fcat/sign",
    ] {
        let (status, _, body) = fetch(&app, path).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{path}");
        assert!(body.is_empty(), "{path}");
    }
}

#[tokio::test]
async fn 読めないスキンは_訳を添えて並べ_ほかのスキンは使える() {
    let dir = folder("unread");
    skin(&dir, "ok", "{}");
    skin(&dir, "standard", "{}");
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    skin(&dir, "broken", "{壊れた");
    skin(&dir, "list", "[]");
    skin(&dir, "typed", r##"{"colors":["#ffffff"]}"##);
    skin(&dir, "signed", r#"{"sign":7}"#);
    skin(&dir, "large", &" ".repeat(JSON_LIMIT as usize + 1));
    skin(&dir, "up", r#"{"sign":"../ok/skin.glb"}"#);
    skin(&dir, "deep", r#"{"sign":"in/side.glb"}"#);
    skin(&dir, "text", r#"{"sign":"model.gltf"}"#);
    skin(&dir, "gone", r#"{"sign":"gone.glb"}"#);
    let fake = skin(&dir, "fake", r#"{"sign":"fake.glb"}"#);
    std::fs::write(fake.join("fake.glb"), b"not a model").unwrap();
    let listing = load(&dir).await.unwrap();
    assert_eq!(
        read(listing.listing()),
        [
            ("broken", Some(Unread::Shape)),
            ("deep", Some(Unread::SignName)),
            ("empty", Some(Unread::NoFile)),
            ("fake", Some(Unread::SignFile)),
            ("gone", Some(Unread::SignFile)),
            ("large", Some(Unread::TooLarge)),
            ("list", Some(Unread::Shape)),
            ("ok", None),
            ("signed", Some(Unread::Shape)),
            ("standard", Some(Unread::Reserved)),
            ("text", Some(Unread::SignName)),
            ("typed", Some(Unread::Shape)),
            ("up", Some(Unread::SignName)),
        ]
    );
}

#[tokio::test]
async fn 名の形に合わない物と_folder_でない物は_一覧に出さない() {
    let dir = folder("names");
    skin(&dir, "ok", "{}");
    for name in [".git", "Upper", "under_score", "has space", &"a".repeat(33)] {
        skin(&dir, name, "{}");
    }
    std::fs::write(dir.join(".gitkeep"), "").unwrap();
    std::fs::write(dir.join("file"), "{}").unwrap();
    let listing = load(&dir).await.unwrap();
    assert_eq!(read(listing.listing()), [("ok", None)]);
}

/// 記録の字を集める書き手（試験の間だけ、既定の記録の先にする）。
#[derive(Clone, Default)]
struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn 普通の_file_は_記録に出さずに飛ばし_名の形に合わない_folder_は_記録に_1_行() {
    let dir = folder("quiet");
    skin(&dir, "ok", "{}");
    skin(&dir, "Upper", "{}");
    std::fs::write(dir.join("README.md"), "# skins").unwrap();
    let log = Log::default();
    let writer = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let listing = {
        let _guard = tracing::subscriber::set_default(subscriber);
        load(&dir).await.unwrap()
    };
    assert_eq!(read(listing.listing()), [("ok", None)]);
    let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(!text.contains("README.md"), "{text}");
    assert_eq!(text.matches("Upper").count(), 1, "{text}");
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_は_folder_も_file_も読まない() {
    use std::os::unix::fs::symlink;
    let dir = folder("symlink");
    let outside = folder("symlink-outside");
    let real = skin(&outside, "real", r#"{"sign":"real.glb"}"#);
    std::fs::write(real.join("real.glb"), glb(&[1, 2, 3])).unwrap();
    // folder の symlink は、一覧に出さない。
    symlink(&real, dir.join("linked")).unwrap();
    // skin.json の symlink は、file が無いのと同じ。
    std::fs::create_dir_all(dir.join("json")).unwrap();
    symlink(real.join("skin.json"), dir.join("json").join("skin.json")).unwrap();
    // モデルの symlink は、モデルを読めないスキン。
    let model = skin(&dir, "model", r#"{"sign":"real.glb"}"#);
    symlink(real.join("real.glb"), model.join("real.glb")).unwrap();
    let listing = load(&dir).await.unwrap();
    assert_eq!(
        read(listing.listing()),
        [
            ("json", Some(Unread::NoFile)),
            ("model", Some(Unread::SignFile)),
        ]
    );
}

#[tokio::test]
async fn スキンの数と_モデルの合わせた大きさに_上限が在る() {
    let dir = folder("many");
    for n in 0..MOST + 3 {
        skin(&dir, &format!("s{n:02}"), "{}");
    }
    let listing = load(&dir).await.unwrap();
    assert_eq!(listing.listing().skins.len(), MOST);
    assert_eq!(
        listing.listing().skins[MOST - 1].id,
        format!("s{:02}", MOST - 1)
    );
    // モデルは 1 つ 8 MiB まで・合わせて 32 MiB まで: 8 MiB を 4 つまで読み、5 つ目は断る。1 つで越える物も断る。
    let dir = folder("total");
    let full = glb(&vec![0; MODEL_LIMIT as usize - 12]);
    assert_eq!(full.len() as u64 * 4, TOTAL_LIMIT);
    for n in 0..5 {
        let path = skin(&dir, &format!("m{n}"), r#"{"sign":"m.glb"}"#);
        std::fs::write(path.join("m.glb"), &full).unwrap();
    }
    let over = skin(&dir, "a-over", r#"{"sign":"m.glb"}"#);
    std::fs::write(over.join("m.glb"), glb(&vec![0; MODEL_LIMIT as usize])).unwrap();
    // 断ったモデルは数えない: 7 MiB を 1 つ読んだ後の 8 MiB 4 つのうち、4 つ目は断り、その後の小さいモデルは読める。
    let later = folder("total-after");
    let seven = glb(&vec![0; MODEL_LIMIT as usize - 12 - 1024 * 1024]);
    let tiny = glb(&[1, 2, 3]);
    let models = [
        ("a", &seven),
        ("b", &full),
        ("c", &full),
        ("d", &full),
        ("e", &full),
        ("f", &tiny),
    ];
    for (name, bytes) in models {
        let path = skin(&later, name, r#"{"sign":"m.glb"}"#);
        std::fs::write(path.join("m.glb"), bytes).unwrap();
    }
    let after = load(&later).await.unwrap();
    assert_eq!(
        read(after.listing()),
        [
            ("a", None),
            ("b", None),
            ("c", None),
            ("d", None),
            ("e", Some(Unread::Total)),
            ("f", None),
        ]
    );
    let listing = load(&dir).await.unwrap();
    assert_eq!(
        read(listing.listing()),
        [
            ("a-over", Some(Unread::SignFile)),
            ("m0", None),
            ("m1", None),
            ("m2", None),
            ("m3", None),
            ("m4", Some(Unread::Total)),
        ]
    );
}
