//! ブラウザが開く、lightboard の外の URL の頭（`GET /api/links`）。
use serde::{Deserialize, Serialize};

/// どれも `http://<host>:<port>`（後ろの `/` は無い）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Links {
    /// ページの本文と file。
    pub artifact_shelf: String,
    pub heptascope: String,
    pub authzdesk: String,
    /// stopwatch-view（CI の待ちと長さの画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopwatch_view: Option<String>,
    /// four-keys-view（開発の 4 つの数の画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub four_keys_view: Option<String>,
    /// token-usage-view（使用量の画面）。設定に無ければ無く、上の帯と時系列のパネルに link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_usage_view: Option<String>,
    /// local-issues-view（課題の結びを見る画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_issues_view: Option<String>,
    /// machine-metrics-view（計算機の負荷の数の画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_metrics_view: Option<String>,
    /// resource-scheduler-view（CPU の割り当ての画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_scheduler_view: Option<String>,
    /// glossary-view（用語集の画面）。設定に無ければ無く、上の帯に link を出さない（前の版の server にも無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glossary_view: Option<String>,
}
