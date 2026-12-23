//! lightboard の server。画面を配り、上流から読んだ物を画面に渡す（data は持たない）。
//!
//! どの道の前にも、守りの層（`guard`）を掛ける。
pub mod config;
mod errors;
mod guard;
mod lang;
pub mod upstream;
mod web;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use lightboard_core::home::{Home, Service};
use lightboard_core::links::Links;
use lightboard_core::text::Text;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tower_http::compression::CompressionLayer;

use crate::config::Settings;
use crate::upstream::Upstreams;

/// この server の版（`Cargo.toml` の workspace の版）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 画面（HTML）の答えに付ける Content-Security-Policy。callboard の値に、2 つを足した物:
/// - `'wasm-unsafe-eval'`: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// - `style-src-attr 'unsafe-inline'`: 要素の `style` 属性だけを許す（`<style>` は断る）。egui の Web 版（eframe）は、字を受ける
///   隠した入力の欄と、画面の中に置く枠（iframe）の位置を、`style` 属性に書く。断ると、枠の上に重ねた窓が枠の下に隠れる。
pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'";

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 で返す。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限。超えれば 413 で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// 守りの層の設定（試験が、短くして渡す）。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ。
    pub timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: REQUEST_TIMEOUT,
        }
    }
}

/// 動かす Router。
pub fn app(settings: &Settings) -> Router {
    app_with(settings, &Config::default())
}

/// 動かす Router（守りの層の設定を渡す）。
pub fn app_with(settings: &Settings, config: &Config) -> Router {
    let routes = Router::new()
        .route("/healthz", get(healthz))
        .route("/api/home", get(home))
        .fallback(page)
        .with_state(Arc::new(Upstreams::new(settings)))
        .route("/api/links", get(links).with_state(settings.links.clone()))
        // 画面の言語を決めて、上流への頼みに付けられるようにする（道のすぐ外）。
        .layer(middleware::from_fn(lang::scope));
    protect(routes, config)
}

/// `routes` に、守りの層を掛ける。
pub fn protect(routes: Router, config: &Config) -> Router {
    routes
        // `Accept-Encoding: gzip` の問いに gzip で返す。守りの層より内に置く（守りの層が断る答えは縮めない）。
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(guard::limit))
        .layer(middleware::from_fn_with_state(
            config.timeout,
            guard::timeout,
        ))
        .layer(middleware::from_fn(guard::guard))
        // 一番外に置く。guard が断った答えにも付く。
        .layer(middleware::from_fn(guard::stamp))
}

/// `GET /healthz`: lightboard 自身が生きているか。上流には聞かない（上流が止まっていても、生きていると答える）。
async fn healthz() -> Response {
    let body = serde_json::json!({
        "status": "ok",
        "version": VERSION,
        "web": web::KIND,
        "now": OffsetDateTime::now_utc().format(&Rfc3339).unwrap_or_default(),
    });
    (
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

/// `GET /api/home`: 上流ごとの、つながっているか。上流が止まっていても 200 で、その訳を返す。
async fn home(State(upstreams): State<Arc<Upstreams>>) -> Json<Home> {
    let services = upstreams.health().await;
    Json(Home {
        services: services
            .into_iter()
            .map(|(id, status)| Service {
                id: id.to_owned(),
                status,
            })
            .collect(),
    })
}

/// `GET /api/links`: ブラウザが開く、外の URL の頭（設定の値）。
async fn links(State(links): State<Links>) -> Json<Links> {
    Json(links)
}

/// API でない道: 画面と、画面が読む物。どちらでもなければ 404。
async fn page(method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method == Method::GET
        && let Some(response) = web::serve(uri.path(), &headers)
    {
        return response;
    }
    errors::reply(
        StatusCode::NOT_FOUND,
        "NotFound",
        Text::new("errors-not-found").with("path", uri.path()),
    )
}
