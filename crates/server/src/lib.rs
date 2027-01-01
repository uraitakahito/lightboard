//! lightboard の server。画面を配り、上流から読んだ物を画面に渡す（data は持たない）。
//!
//! どの道の前にも、守りの層（`guard`）を掛ける。
mod board;
pub mod config;
mod errors;
mod events;
mod files;
mod guard;
mod lang;
mod member;
mod messages;
pub mod model;
mod moved;
mod network;
mod pages;
mod panels;
mod params;
mod routes;
pub mod skins;
mod tasks;
pub mod upstream;
mod web;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use lightboard_core::home::{Home, Service};
use lightboard_core::links::Links;
use lightboard_core::text::Text;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
pub use tokio_util::sync::CancellationToken as Closing;
use tower_http::compression::CompressionLayer;

use crate::config::Settings;
use crate::events::Feeds;
use crate::upstream::Upstreams;

/// この server の版（`Cargo.toml` の workspace の版）。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 画面（HTML）の答えに付ける Content-Security-Policy。どの画面も同じ値にする: 画面は 1 枚の HTML の中で移るので、初めに
/// 開いた時の値が、読み直すまで効き続ける。
///
/// callboard の値に、3 つを足した物:
/// - `'wasm-unsafe-eval'`: 画面は WebAssembly で配るので、wasm を組んで動かすことだけを許す。
/// - `style-src-attr 'unsafe-inline'`: 要素の `style` 属性だけを許す（`<style>` は断る）。egui の Web 版（eframe）は、画面の
///   中に置く枠（iframe）の入れ物と、枠の上で pointer を受ける見えない要素の位置を、`style` 属性に書く。断ると、枠の上に
///   重ねた窓が枠の下に隠れる。
/// - `frame-src`: ページの本文を出す枠が開く、artifact-shelf の URL の頭（`shelf`）。
pub fn csp(shelf: &str) -> String {
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-src {shelf}; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
    )
}

/// 1 つの問い合わせにかけてよい長さ。過ぎれば 503 で返す。
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// 本文の上限。超えれば 413 で返す。
pub const BODY_LIMIT: usize = 2 * 1024 * 1024;

/// 上げる file と、中継する図の上限（artifact-shelf の受ける大きさと同じ）。
pub const UPLOAD_LIMIT: usize = 16 * 1024 * 1024;

/// 守りの層の設定と、起きる時に 1 度読む物。
#[derive(Clone, Debug)]
pub struct Config {
    /// 1 つの問い合わせにかけてよい長さ（既定は [`REQUEST_TIMEOUT`]。試験は短くする）。
    pub timeout: Duration,
    /// 画面の答えに付ける CSP（[`csp`]）。
    pub csp: HeaderValue,
    /// 新着の知らせで、上流の答えの頭を待つ長さ（既定は [`upstream::TIMEOUT`]。試験は短くする）。
    pub events_wait: Duration,
    /// 止める合図。流し続ける答え（新着の知らせ）は、これで閉じる（閉じないと、ブラウザが切るまで server が終われない）。
    pub closing: Closing,
    /// 現況の図の看板のモデル（[`model::start`] で起きる時に読む。無ければ `GET /api/sign-model` は本文の無い 204）。
    pub sign_model: Option<Arc<model::Model>>,
    /// スキンの folder（[`skins::start`] で起きる時に読む。設定が無ければ空の一覧）。
    pub skins: Arc<skins::Skins>,
}

impl Config {
    pub fn new(settings: &Settings) -> Self {
        let csp = csp(&settings.links.artifact_shelf);
        Self {
            timeout: REQUEST_TIMEOUT,
            csp: HeaderValue::from_str(&csp).expect("設定の URL は header に書ける字だけ"),
            events_wait: upstream::TIMEOUT,
            closing: Closing::new(),
            sign_model: None,
            skins: Arc::default(),
        }
    }
}

/// 動かす Router。
pub fn app(settings: &Settings) -> Router {
    app_with(settings, &Config::new(settings))
}

/// 動かす Router（守りの層の設定を渡す）。
pub fn app_with(settings: &Settings, config: &Config) -> Router {
    let feeds = Feeds::new(settings, config.events_wait, config.closing.clone());
    let routes = Router::new()
        .route("/healthz", get(healthz))
        .route("/api/board", get(board::board))
        .route("/api/board/members/{id}", get(member::member))
        .route("/api/board/routes/{id}", get(routes::route))
        .route("/api/home", get(home))
        .route("/api/messages", get(messages::messages))
        .route("/api/network/lanes", get(network::lanes))
        .route("/api/network/sessions/{id}", get(panels::session))
        .route("/api/network/tasks/{key}", get(panels::task))
        .route("/api/pages", get(pages::pages))
        // 守りの層（[`guard::limit`]）が、道ごとの上限まで読んでいる。
        .route(
            files::UPLOAD,
            post(files::upload).layer(DefaultBodyLimit::disable()),
        )
        .route(files::IMAGE, get(files::image))
        .route("/api/tasks", get(tasks::tasks))
        .route("/api/tasks/{key}", get(tasks::thread))
        .fallback({
            let links = settings.links.clone();
            move |method: Method, uri: Uri, headers: HeaderMap| page(links, method, uri, headers)
        })
        .with_state(Arc::new(Upstreams::new(settings)))
        .route("/api/events", get(events::events).with_state(feeds))
        .route("/api/links", get(links).with_state(settings.links.clone()))
        .route(
            "/api/sign-model",
            get(model::model).with_state(config.sign_model.clone()),
        )
        .route(
            "/api/skins",
            get(skins::list).with_state(config.skins.clone()),
        )
        .route(
            "/api/skins/{name}/sign",
            get(skins::sign).with_state(config.skins.clone()),
        )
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
        .layer(middleware::from_fn_with_state(
            config.csp.clone(),
            guard::stamp,
        ))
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
        version: env!("CARGO_PKG_VERSION").to_owned(),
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

/// API でない道: 画面と、画面が読む物。前の URL なら、今の URL（外へ移した画面は `links` の先）へ送る。どれでもなければ 404
/// （ブラウザが開いた時は、画面で知らせる）。
async fn page(links: Links, method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method == Method::GET {
        let search = uri.query().unwrap_or_default();
        if let Some(to) = moved::moved(uri.path(), search, &links) {
            let stay = [(header::CACHE_CONTROL, "no-store")];
            return (stay, Redirect::permanent(&to)).into_response();
        }
        if let Some(response) = web::serve(uri.path(), &headers) {
            return response;
        }
        if let Some(response) = web::lost(uri.path(), &headers) {
            return response;
        }
    }
    errors::reply(
        StatusCode::NOT_FOUND,
        "NotFound",
        Text::new("errors-not-found").with("path", uri.path()),
    )
}
