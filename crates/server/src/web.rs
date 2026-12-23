//! 画面を配る道: 画面の path（[`Screen`]）には HTML を、`/static/` の下には HTML が読む物を返す。
//!
//! どれも binary に埋め込む。HTML・CSS・起こす script・tab の印は `web-src/` の物。`lightboard.js` と `lightboard_bg.wasm` は、
//! 画面の crate を build した物（`ci/build-web.sh` が `web/` に置く）で、無ければ `build.rs` が代わりの物を用意する（[`KIND`]）。
//! `Cache-Control: no-cache` と、中身の写し（SHA-256 の頭）の `ETag` を付け、`If-None-Match` が合えば 304 で返す
//! （ブラウザは毎回確かめ、変わっていなければ本文を取り直さない）。
use std::sync::LazyLock;

use axum::body::{Body, Bytes};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use lightboard_core::screen::Screen;
use sha2::{Digest, Sha256};

/// 埋め込んだ画面が、build した物（`built`）か、代わりの物（`placeholder`）か。`/healthz` の `web` の欄に出す。
pub const KIND: &str = env!("LIGHTBOARD_WEB");

/// 配る物 1 つ。
struct Asset {
    path: &'static str,
    content_type: &'static str,
    body: &'static [u8],
    etag: LazyLock<HeaderValue>,
}

macro_rules! asset {
    ($path:literal, $content_type:literal, $file:expr) => {
        Asset {
            path: $path,
            content_type: $content_type,
            body: include_bytes!($file),
            etag: LazyLock::new(|| etag(include_bytes!($file))),
        }
    };
}

static HTML: Asset = asset!("/", "text/html; charset=utf-8", "../web-src/index.html");

static ASSETS: [Asset; 5] = [
    asset!(
        "/static/app.css",
        "text/css; charset=utf-8",
        "../web-src/app.css"
    ),
    asset!(
        "/static/boot.js",
        "text/javascript; charset=utf-8",
        "../web-src/boot.js"
    ),
    asset!("/static/icon.svg", "image/svg+xml", "../web-src/icon.svg"),
    asset!(
        "/static/lightboard.js",
        "text/javascript; charset=utf-8",
        concat!(env!("OUT_DIR"), "/lightboard.js")
    ),
    asset!(
        "/static/lightboard_bg.wasm",
        "application/wasm",
        concat!(env!("OUT_DIR"), "/lightboard_bg.wasm")
    ),
];

/// `path` に配る物が在れば返す（画面の path なら HTML）。
pub fn serve(path: &str, headers: &HeaderMap) -> Option<Response> {
    let asset = ASSETS
        .iter()
        .find(|asset| asset.path == path)
        .or_else(|| Screen::parse(path).map(|_| &HTML))?;
    Some(asset.reply(headers))
}

impl Asset {
    fn reply(&self, headers: &HeaderMap) -> Response {
        let marks = [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
            (header::ETAG, self.etag.clone()),
        ];
        let unchanged = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|sent| sent.to_str().ok())
            .is_some_and(|sent| matches(sent, &self.etag));
        if unchanged {
            return (StatusCode::NOT_MODIFIED, marks).into_response();
        }
        (
            marks,
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(self.content_type),
                ),
                // 縮めて返す時は、縮める層がこの欄を外す。
                (header::CONTENT_LENGTH, HeaderValue::from(self.body.len())),
            ],
            Body::from(Bytes::from_static(self.body)),
        )
            .into_response()
    }
}

/// 中身の写しの `ETag`（SHA-256 の頭の 8 byte を 16 進にし、`"` で囲んだ字）。
fn etag(body: &[u8]) -> HeaderValue {
    let hex: String = Sha256::digest(body)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    HeaderValue::from_str(&format!("\"{hex}\"")).expect("16 進の字は header に書ける")
}

/// `If-None-Match` の値（`,` で並べた `ETag`。`*` はどれにも合う）が、`etag` に合うか。弱い印（`W/`）は外して比べる。
fn matches(if_none_match: &str, etag: &HeaderValue) -> bool {
    if_none_match
        .split(',')
        .map(str::trim)
        .any(|sent| sent == "*" || sent.strip_prefix("W/").unwrap_or(sent) == etag)
}
