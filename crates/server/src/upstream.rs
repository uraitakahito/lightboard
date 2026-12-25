//! 上流（castlist・message-records・artifact-shelf・four-keys・actions-stopwatch）。どれも、その定義（Smithy）から作った client で
//! 呼ぶ（`crates/*-client`）。
//!
//! - HTTP の client は、TLS の無い HTTP/1.1。上流は同じ host の中の `http://` だけなので、TLS を話す crate は build しない
//!   （証明書の置き場を探す小さい crate だけは、client が引く）。
//!   接続は使い回さない（1 度ごとにつなぐ。古い接続で落ちて送り直す、が起きない）。
//! - 待つのは 1 度に [`TIMEOUT`]（つなぐ・送る・答えを読み終えるまでの全部）。送り直さない。
//! - 上流は、`Host` が 127.0.0.1・localhost でない要求と、`Origin` の付いた書く要求を断る。だから、つなぐ先がどこでも
//!   `Host: 127.0.0.1` で送り、`Origin` は付けない。ブラウザの header は渡さない。
//! - 聞けなかった時は、どの上流か・聞く先・誤りの訳を記録（stdout）に 1 行残す。答えの本文の字（メッセージの全文が
//!   入りうる）は、記録に出さない。画面には、決まった訳だけを返す（聞く先の URL と、中の誤りの字は出さない）。
pub mod actions_stopwatch;
pub mod artifact_shelf;
pub mod castlist;
pub mod four_keys;
pub mod message_records;

use std::time::Duration;

use aws_smithy_http_client::Builder;
use aws_smithy_runtime_api::client::http::SharedHttpClient;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::DateTime;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use lightboard_core::home::Status;
use lightboard_core::text::Text;
use tokio::time::{Instant, timeout_at};

use crate::REQUEST_TIMEOUT;
use crate::config::Settings;
use crate::errors::Refusal;

/// 1 度に待つ長さ。server 自身の時間切れ（[`REQUEST_TIMEOUT`]）より短くする（上流が答えない時に、守りの層の
/// 時間切れより先に、どこが答えないかを返すため）。
pub const TIMEOUT: Duration = Duration::from_secs(4);

/// 絞り込みの候補を待つ長さ。一覧と数は候補が無くても決まるので、短く切る。
pub const CANDIDATE_TIMEOUT: Duration = Duration::from_secs(1);

/// 生きているかを聞く時に待つ長さ（入口。上流が止まっていても、画面を待たせない）。
pub const HEALTH_TIMEOUT: Duration = Duration::from_secs(1);

/// 上流に聞けなかった訳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// 引数を断られた（中は、上流の訳の字）。
    Rejected(String),
    /// 聞けなかった。
    Unavailable(Text),
}

impl Failure {
    /// 誤りの答えにする。`service` は、上流の名。
    pub fn refusal(self, service: &str) -> Refusal {
        match self {
            Self::Rejected(detail) => Refusal {
                status: StatusCode::BAD_REQUEST,
                kind: "ValidationException",
                why: Text::new("upstream-rejected")
                    .with("service", service)
                    .with("detail", detail),
            },
            Self::Unavailable(why) => Refusal {
                status: StatusCode::SERVICE_UNAVAILABLE,
                kind: "Unavailable",
                why: Text::new("upstream-failed")
                    .with("service", service)
                    .with("why", why),
            },
        }
    }
}

/// 上流 1 つの、名・聞く先・client。
#[derive(Clone, Debug)]
pub struct Upstream<C> {
    /// 名（記録と、画面の訳に書く）。
    pub name: &'static str,
    /// 聞く先（`http://<host>:<port>`）。
    pub api: String,
    pub client: C,
}

/// 上流の全部。four-keys と actions-stopwatch は、設定に在る時だけ。
#[derive(Clone, Debug)]
pub struct Upstreams {
    pub castlist: Upstream<castlist_client::Client>,
    pub message_records: Upstream<message_records_client::Client>,
    pub artifact_shelf: Upstream<artifact_shelf_client::Client>,
    pub four_keys: Option<Upstream<four_keys_client::Client>>,
    pub actions_stopwatch: Option<Upstream<actions_stopwatch_client::Client>>,
    /// メッセージを送る側が、返事の先を付け始めた時刻（設定）。
    pub exchanges_since: Option<i64>,
    /// 組織の段（設定）。
    pub org: lightboard_core::org::Org,
    raw: RawClient,
}

/// 生成した client に無い道（新着の知らせ・file の中身）を呼ぶ、生の HTTP の client。
pub(crate) type RawClient = Client<HttpConnector, Body>;

pub(crate) fn raw_client() -> RawClient {
    Client::builder(TokioExecutor::new())
        .pool_max_idle_per_host(0)
        .build_http()
}

/// 生の HTTP で読んだ答え。
pub struct Fetched {
    pub status: StatusCode,
    /// `Content-Type`。
    pub media: String,
    pub body: Body,
}

/// 生成した crate の client を作る。設定の型は crate ごとに別なので、関数でなく macro にする。
macro_rules! connect {
    ($krate:ident, $name:literal, $api:expr) => {{
        let api: &str = $api;
        let config = $krate::Config::builder()
            .behavior_version($krate::config::BehaviorVersion::latest())
            .endpoint_url(api)
            .http_client(http_client())
            .retry_config($krate::config::retry::RetryConfig::disabled())
            .timeout_config(
                $krate::config::timeout::TimeoutConfig::builder()
                    .operation_timeout(TIMEOUT)
                    .build(),
            )
            .build();
        Upstream {
            name: $name,
            api: api.to_owned(),
            client: $krate::Client::from_conf(config),
        }
    }};
}

impl Upstreams {
    pub fn new(settings: &Settings) -> Self {
        Self {
            castlist: connect!(castlist_client, "castlist", &settings.castlist),
            message_records: connect!(
                message_records_client,
                "message-records",
                &settings.message_records
            ),
            artifact_shelf: connect!(
                artifact_shelf_client,
                "artifact-shelf",
                &settings.artifact_shelf
            ),
            four_keys: settings
                .four_keys
                .as_deref()
                .map(|api| connect!(four_keys_client, "four-keys", api)),
            actions_stopwatch: settings
                .actions_stopwatch
                .as_deref()
                .map(|api| connect!(actions_stopwatch_client, "actions-stopwatch", api)),
            exchanges_since: settings.exchanges_since,
            org: settings.org.clone(),
            raw: raw_client(),
        }
    }

    /// `upstream` の `path` を読む（答えの頭まで。本文は、呼ぶ側が読む）。待つ長さは、呼ぶ側が決める。
    pub async fn fetch<C>(&self, upstream: &Upstream<C>, path: &str) -> Result<Fetched, Text> {
        let unreachable = |error: &dyn std::fmt::Display| {
            upstream.log("fetch", error);
            Text::new("upstream-unreachable")
        };
        let request = Request::get(format!("{}{path}", upstream.api))
            .header(header::HOST, "127.0.0.1")
            .body(Body::empty())
            .map_err(|e| unreachable(&e))?;
        let answer = self.raw.request(request).await;
        let (parts, body) = answer.map_err(|e| unreachable(&chain(&e)))?.into_parts();
        let media = parts.headers.get(header::CONTENT_TYPE);
        Ok(Fetched {
            status: parts.status,
            media: media
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned(),
            body: Body::new(body),
        })
    }
}

/// 上流に渡す HTTP の client。
fn http_client() -> SharedHttpClient {
    Builder::new().pool_max_idle_per_host(0).build_http()
}

/// 頼みに付ける header（`.customize().mutate_request(ask())`）: `Host: 127.0.0.1`（上の決まり）と、今の要求の言語
/// （`Accept-Language: ja` か `en`。上流が断った訳の字の言語になる）。言語は、頼みを組む時（要求を捌いている task の内）に
/// 読んで持たせる。
pub(crate) fn ask() -> impl Fn(&mut HttpRequest) + Send + Sync + 'static {
    let language = crate::lang::asked().code();
    move |request| {
        let headers = request.headers_mut();
        headers.insert("host", "127.0.0.1");
        headers.insert("accept-language", language);
    }
}

/// 生きているかを聞く（GetHealth）。型は crate ごとに別なので、macro にする。
macro_rules! health {
    ($upstream:expr) => {{
        let upstream = $upstream;
        within(upstream, async {
            let output = upstream
                .client
                .get_health()
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| upstream.reason(&e))?;
            // 生成した client は、答えに無い欄を空の字で埋める。status が ok でない答えは、読めない物とする。
            if output.status() != "ok" || output.version().is_empty() {
                return Err(upstream.unreadable("GetHealth"));
            }
            Ok(output.version().to_owned())
        })
    }};
}

impl Upstreams {
    /// 上流の様子を、並べて聞く（1 つが遅くても、ほかを待たせない）。
    pub async fn health(&self) -> [(&'static str, Status); 5] {
        let four_keys = async {
            match &self.four_keys {
                Some(upstream) => status(health!(upstream).await),
                None => Status::Unset,
            }
        };
        let actions_stopwatch = async {
            match &self.actions_stopwatch {
                Some(upstream) => status(health!(upstream).await),
                None => Status::Unset,
            }
        };
        let (castlist, artifact_shelf, message_records, four_keys, actions_stopwatch) = tokio::join!(
            health!(&self.castlist),
            health!(&self.artifact_shelf),
            health!(&self.message_records),
            four_keys,
            actions_stopwatch,
        );
        [
            (self.castlist.name, status(castlist)),
            (self.artifact_shelf.name, status(artifact_shelf)),
            (self.message_records.name, status(message_records)),
            ("four-keys", four_keys),
            ("actions-stopwatch", actions_stopwatch),
        ]
    }
}

impl Upstreams {
    /// message-records が道の id で絞れるか（版が 4.2.0 以上か）。版を読めない時は、絞れない物とする（4.1.0 以下は道の id を読み捨てて
    /// 全部を返すので、読めない時に聞くと、みなを道と取り違えうる）。
    pub async fn routes_readable(&self) -> bool {
        let version = health!(&self.message_records).await;
        version.is_ok_and(|version| at_least(&version, [4, 2, 0]))
    }
}

/// 版の字 `version`（`4.2.0`・`v4.2.0`・`4.2.0-rc.1` など）が `least` 以上か。読めない字は、以上でない。
fn at_least(version: &str, least: [u64; 3]) -> bool {
    let core = version.trim_start_matches('v');
    let core = core.split(['-', '+']).next().unwrap_or_default();
    let parts: Option<Vec<u64>> = core.split('.').map(|part| part.parse().ok()).collect();
    match parts.as_deref() {
        Some([major, minor, patch]) => [*major, *minor, *patch] >= least,
        _ => false,
    }
}

fn status(version: Result<String, Text>) -> Status {
    match version {
        Ok(version) => Status::Up { version },
        Err(why) => Status::Down { why },
    }
}

/// 守りの層の時間切れ（[`REQUEST_TIMEOUT`]）より、これだけ先に、上流を待つのをやめる。
const ANSWER_MARGIN: Duration = Duration::from_millis(500);

/// 上流に続けて聞く道の、合わせた期限。1 つずつが [`TIMEOUT`] の内でも、足すと守りの層の時間切れを越え、どこが遅いかを
/// 返せなくなるため。
pub fn deadline() -> Instant {
    Instant::now() + REQUEST_TIMEOUT - ANSWER_MARGIN
}

/// `deadline` までに聞く。過ぎれば、遅い訳。
pub async fn by<T>(
    deadline: Instant,
    call: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    let answer = timeout_at(deadline, call).await;
    answer.unwrap_or_else(|_| Err(Failure::Unavailable(slow())))
}

/// [`HEALTH_TIMEOUT`] の内に聞く。過ぎれば、遅い訳。
async fn within<C, T>(
    upstream: &Upstream<C>,
    call: impl Future<Output = Result<T, Text>>,
) -> Result<T, Text> {
    match tokio::time::timeout(HEALTH_TIMEOUT, call).await {
        Ok(answer) => answer,
        Err(_) => {
            upstream.log("GetHealth", "timeout");
            Err(slow())
        }
    }
}

impl<C> Upstream<C> {
    /// 聞けなかった訳。引数を断られたのなら（400 の `ValidationException`）、上流の訳の字を持たせる。
    pub(crate) fn failure<E>(&self, e: &SdkError<E, HttpResponse>) -> Failure
    where
        E: std::error::Error + ProvideErrorMetadata + 'static,
    {
        let why = self.reason(e);
        match e.as_service_error() {
            Some(e) if e.code() == Some("ValidationException") => {
                Failure::Rejected(e.message().unwrap_or_default().to_owned())
            }
            _ => Failure::Unavailable(why),
        }
    }

    /// 聞けなかった訳（画面に出す、決まった訳）。詳しい字は、ここで記録に書く。
    pub(crate) fn reason<E>(&self, e: &SdkError<E, HttpResponse>) -> Text
    where
        E: std::error::Error + ProvideErrorMetadata + 'static,
    {
        self.log(operation::<E>(), cause(e));
        let returned = e.raw_response().map(|r| r.status().as_u16());
        match e {
            SdkError::TimeoutError(_) => slow(),
            SdkError::DispatchFailure(e) if e.is_timeout() => slow(),
            SdkError::DispatchFailure(_) => Text::new("upstream-unreachable"),
            _ => match returned {
                Some(status) if !(200..300).contains(&status) => {
                    Text::new("upstream-returned").with("status", status)
                }
                _ => Text::new("upstream-unreadable"),
            },
        }
    }

    /// 読めない答え（JSON の形は合うが、要る欄が無い・値が違う）の訳。
    pub(crate) fn unreadable(&self, operation: &str) -> Text {
        self.log(operation, "unreadable answer");
        Text::new("upstream-unreadable")
    }

    fn log(&self, operation: &str, error: impl std::fmt::Display) {
        tracing::warn!(upstream = self.name, api = self.api, operation, %error, "上流に聞けない");
    }
}

/// 操作の名（`ListUsage`）。生成した client の、操作ごとの誤りの型の名（`…::ListUsageError`）から引く。
fn operation<E>() -> &'static str {
    let name = std::any::type_name::<E>();
    let name = name.rsplit("::").next().unwrap_or(name);
    name.strip_suffix("Error").unwrap_or(name)
}

/// 記録に書く字。
///
/// - 誤りの答え（2xx でない）は、HTTP の状態と、誤りの型の名まで。上流の誤りの `message` は本文の字なので、書かない。
/// - 読めない答え（2xx）は、状態と、訳の鎖（合わない所の位置と種類。合わない値の字が 1 つ入ることは在るが、メッセージの本文が
///   来る欄ではない）。
/// - 答えが無ければ（つながらない・時間切れ）、訳の鎖。
///
/// `DisplayErrorContext` は、答えの本文まで書くので使わない。
fn cause<E>(e: &SdkError<E, HttpResponse>) -> String
where
    E: std::error::Error + ProvideErrorMetadata + 'static,
{
    let mut out = String::new();
    if let Some(response) = e.raw_response() {
        let status = response.status();
        out = format!("{} ", status.as_u16());
        if !status.is_success() {
            let code = e.as_service_error().and_then(|e| e.code());
            return out + code.unwrap_or("（型の名が無い）");
        }
    }
    out + &chain(e)
}

/// 誤りと、その訳の鎖（`client error (Connect): tcp connect error: …`）。
pub(crate) fn chain(e: &dyn std::error::Error) -> String {
    let mut out = e.to_string();
    let mut source = e.source();
    while let Some(e) = source {
        out.push_str(": ");
        out.push_str(&e.to_string());
        source = e.source();
    }
    out
}

/// 上流の時刻を、UNIX のミリ秒にする。
pub fn millis(at: DateTime) -> i64 {
    at.to_millis().unwrap_or_default()
}

pub(crate) fn slow() -> Text {
    Text::new("upstream-slow")
}
