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
}
