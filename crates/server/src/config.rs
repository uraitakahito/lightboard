//! 設定（環境変数）。起きる時に 1 度読み、形が違えば起きない。
//!
//! | 名 | 中身 | 既定 |
//! |---|---|---|
//! | `LIGHTBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
//! | `LIGHTBOARD_CASTLIST_URL` | castlist に聞く先（セッションと使用量） | 無い（要る） |
//! | `LIGHTBOARD_MESSAGE_RECORDS_URL` | message-records に聞く先（メッセージの記録） | 無い（要る） |
//! | `LIGHTBOARD_ARTIFACT_SHELF_URL` | artifact-shelf に聞く先（ページと file） | 無い（要る） |
//! | `LIGHTBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch に聞く先（CI の待ちと実行の時間） | 無い（任意） |
//! | `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | ブラウザがページの本文と file を開く URL の頭 | `http://127.0.0.1:8801` |
//! | `LIGHTBOARD_HEPTASCOPE_LINK_URL` | 上の帯から heptascope を開く URL の頭 | `http://127.0.0.1:8804` |
//! | `LIGHTBOARD_AUTHZDESK_LINK_URL` | 上の帯から authzdesk を開く URL の頭 | `http://127.0.0.1:8805` |
//! | `LIGHTBOARD_STOPWATCH_VIEW_LINK_URL` | 上の帯から stopwatch-view を開く URL の頭（無ければ link を出さない） | 無い（任意） |
//! | `LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL` | 上の帯から four-keys-view を開く URL の頭。前の Four Keys の画面（`/four-keys/`）も、ここへ送る（無ければ link を出さず、送らない） | 無い（任意） |
//! | `LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL` | 上の帯と、時系列のセッションのパネルから token-usage-view を開く URL の頭。前の使用量の画面（`/usage/`）も、ここへ送る（無ければ link を出さず、送らない） | 無い（任意） |
//! | `LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL` | 上の帯から local-issues-view（課題の結びを見る画面）を開く URL の頭（無ければ link を出さない） | 無い（任意） |
//! | `LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL` | 上の帯から machine-metrics-view（計算機の負荷の数の画面）を開く URL の頭（無ければ link を出さない） | 無い（任意） |
//! | `LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL` | 上の帯から resource-scheduler-view（CPU の割り当ての画面）を開く URL の頭（無ければ link を出さない） | 無い（任意） |
//! | `LIGHTBOARD_GLOSSARY_VIEW_LINK_URL` | 上の帯から glossary-view（用語集の画面）を開く URL の頭（無ければ link を出さない） | 無い（任意） |
//! | `LIGHTBOARD_EXCHANGES_SINCE` | メッセージを送る側が、返事の先を付け始めた時刻（RFC 3339） | 無い |
//! | `LIGHTBOARD_SIGN_MODEL_FILE` | 現況の図の「看板のモデル」（GitHub の台座の真上に描く印。glTF の `.glb`）の path。lightboard はモデルを配らないので、使う人が置く（無ければ描かない。中身は画面が読む） | 無い（任意） |
//! | `LIGHTBOARD_SKINS_DIR` | スキンの folder（直下の folder 1 つがスキン 1 つ。中の `skin.json` に、役割の色と形・図の割り当て・看板のモデルを書く）の path。lightboard はスキンを配らないので、使う人が置く（無ければ、設定の画面のスキンは「標準」だけ） | 無い（任意） |
//! | `LIGHTBOARD_DIRECTOR_PROJECT` | 組織の段で上に立つ project（その TPM の席が Director。folder の最後の段か path の全部。無ければ組織の段を描かない） | 無い（任意） |
//!
//! 聞く先と link の頭は別に持つ。lightboard は container の中から聞き（`http://castlist.box:8080` など）、link は人が host の
//! ブラウザで開くので、届く所が違う。どちらも `http://<host>:<port>` の形だけを受ける。
//!
//! 名と中身は callboard の `CALLBOARD_…` と揃えてある（入れ替える時に、値をそのまま写せるように）。
use std::path::PathBuf;

use lightboard_core::links::Links;
use lightboard_core::org::Org;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// 要る環境変数と、任意の環境変数の名（使い方に出す）。
pub const NEEDED: [&str; 3] = [
    "LIGHTBOARD_CASTLIST_URL",
    "LIGHTBOARD_MESSAGE_RECORDS_URL",
    "LIGHTBOARD_ARTIFACT_SHELF_URL",
];
pub const OPTIONAL: [&str; 16] = [
    "LIGHTBOARD_LISTEN",
    "LIGHTBOARD_ACTIONS_STOPWATCH_URL",
    "LIGHTBOARD_ARTIFACT_SHELF_LINK_URL",
    "LIGHTBOARD_HEPTASCOPE_LINK_URL",
    "LIGHTBOARD_AUTHZDESK_LINK_URL",
    "LIGHTBOARD_STOPWATCH_VIEW_LINK_URL",
    "LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL",
    "LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL",
    "LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL",
    "LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL",
    "LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL",
    "LIGHTBOARD_GLOSSARY_VIEW_LINK_URL",
    "LIGHTBOARD_DIRECTOR_PROJECT",
    "LIGHTBOARD_EXCHANGES_SINCE",
    "LIGHTBOARD_SIGN_MODEL_FILE",
    "LIGHTBOARD_SKINS_DIR",
];

/// 待ち受ける所の既定（container の中）。
const DEFAULT_LISTEN: &str = "0.0.0.0:8080";
/// 外の画面を、host のブラウザから開く所の既定。
const DEFAULT_ARTIFACT_SHELF_LINK: &str = "http://127.0.0.1:8801";
const DEFAULT_HEPTASCOPE_LINK: &str = "http://127.0.0.1:8804";
const DEFAULT_AUTHZDESK_LINK: &str = "http://127.0.0.1:8805";

/// 読んだ設定。URL は、どれも `http://<host>:<port>`（後ろの `/` は無い）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub listen: String,
    pub castlist: String,
    /// message-records（前の名は pagetray）。
    pub message_records: String,
    pub artifact_shelf: String,
    /// 任意の聞く先。
    pub actions_stopwatch: Option<String>,
    /// ブラウザが開く URL の頭。
    pub links: Links,
    /// 送る側が返事の先を付け始めた時刻（UNIX のミリ秒）。
    pub exchanges_since: Option<i64>,
    /// 組織の段（上に立つ project）。
    pub org: Org,
    /// 現況の図の看板のモデルの file（起きる時に 1 度読む。`crate::model`）。
    pub sign_model_file: Option<PathBuf>,
    /// スキンの folder（起きる時に 1 度読む。`crate::skins`）。
    pub skins_dir: Option<PathBuf>,
}

impl Settings {
    /// 環境変数から読む。形が違えば、その訳。
    pub fn from_env() -> Result<Self, String> {
        Self::read(|name| std::env::var(name).ok())
    }

    /// 名から値を引く関数で読む（試験は環境変数を使わずに呼ぶ）。空の値は、無いのと同じ。
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        let optional = |name: &str| -> Result<Option<String>, String> {
            get(name)
                .map(|url| base(&url).ok_or_else(|| wrong(name, "http://<host>:<port>", &url)))
                .transpose()
        };
        let needed = |name: &str| -> Result<String, String> {
            optional(name)?
                .ok_or_else(|| format!("{name} が無い（聞く先を http://<host>:<port> の形で書く）"))
        };
        let link = |name: &str, default: &str| -> Result<String, String> {
            Ok(optional(name)?.unwrap_or_else(|| default.to_owned()))
        };
        let message_records = needed("LIGHTBOARD_MESSAGE_RECORDS_URL")?;
        let artifact_shelf = needed("LIGHTBOARD_ARTIFACT_SHELF_URL")?;
        // 2 つは別の server。scheme と host は字の大小を見ない。
        if artifact_shelf.eq_ignore_ascii_case(&message_records) {
            return Err(format!(
                "LIGHTBOARD_ARTIFACT_SHELF_URL は LIGHTBOARD_MESSAGE_RECORDS_URL と別の server を書く（どちらも {message_records}）"
            ));
        }
        Ok(Self {
            listen: get("LIGHTBOARD_LISTEN").unwrap_or_else(|| DEFAULT_LISTEN.to_owned()),
            castlist: needed("LIGHTBOARD_CASTLIST_URL")?,
            message_records,
            artifact_shelf,
            actions_stopwatch: optional("LIGHTBOARD_ACTIONS_STOPWATCH_URL")?,
            links: Links {
                artifact_shelf: link(
                    "LIGHTBOARD_ARTIFACT_SHELF_LINK_URL",
                    DEFAULT_ARTIFACT_SHELF_LINK,
                )?,
                heptascope: link("LIGHTBOARD_HEPTASCOPE_LINK_URL", DEFAULT_HEPTASCOPE_LINK)?,
                authzdesk: link("LIGHTBOARD_AUTHZDESK_LINK_URL", DEFAULT_AUTHZDESK_LINK)?,
                stopwatch_view: optional("LIGHTBOARD_STOPWATCH_VIEW_LINK_URL")?,
                four_keys_view: optional("LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL")?,
                token_usage_view: optional("LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL")?,
                local_issues_view: optional("LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL")?,
                machine_metrics_view: optional("LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL")?,
                resource_scheduler_view: optional("LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL")?,
                glossary_view: optional("LIGHTBOARD_GLOSSARY_VIEW_LINK_URL")?,
            },
            exchanges_since: get("LIGHTBOARD_EXCHANGES_SINCE")
                .map(|at| {
                    millis(&at)
                        .ok_or_else(|| wrong("LIGHTBOARD_EXCHANGES_SINCE", "RFC 3339 の時刻", &at))
                })
                .transpose()?,
            org: Org {
                director: get("LIGHTBOARD_DIRECTOR_PROJECT")
                    .map(|name| {
                        project_name(&name).ok_or_else(|| {
                            wrong(
                                "LIGHTBOARD_DIRECTOR_PROJECT",
                                "folder の名（英数字と . _ - /）",
                                &name,
                            )
                        })
                    })
                    .transpose()?,
            },
            sign_model_file: get("LIGHTBOARD_SIGN_MODEL_FILE").map(PathBuf::from),
            skins_dir: get("LIGHTBOARD_SKINS_DIR").map(PathBuf::from),
        })
    }
}

/// project の名（folder の名か、その最後の段）。英数字と `.`・`_`・`-`・`/` だけを受け、前後の空白は落とす。
fn project_name(name: &str) -> Option<String> {
    let name = name.trim();
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    (name.chars().any(|c| c.is_ascii_alphanumeric()) && name.chars().all(allowed))
        .then(|| name.to_owned())
}

fn wrong(name: &str, rule: &str, value: &str) -> String {
    format!("{name} は {rule} の形で書く（{value}）")
}

/// RFC 3339 の時刻を、UNIX のミリ秒に。
fn millis(at: &str) -> Option<i64> {
    let at = OffsetDateTime::parse(at, &Rfc3339).ok()?;
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).ok()
}

/// `http://<host>:<port>`（後ろの `/` は無くてよい）を、後ろの `/` の無い形にそろえる。path・利用者の名・`https://` は受けない。
fn base(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let address = rest.strip_suffix('/').unwrap_or(rest);
    let (host, port) = address.rsplit_once(':')?;
    let host_ok = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
    let port_ok =
        port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    (host_ok && port_ok).then(|| format!("http://{address}"))
}
