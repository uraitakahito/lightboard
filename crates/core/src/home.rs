//! 入口（`GET /api/home`）: server の版と、上流ごとの、つながっているか。
use serde::{Deserialize, Serialize};

use crate::text::Text;

/// 答えの全部。上流の並びは、画面に出す順。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Home {
    /// server の版（前の版の server には無い）。
    #[serde(default)]
    pub version: String,
    pub services: Vec<Service>,
}

/// 上流 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Service {
    /// 上流の名（`castlist` など）。
    pub id: String,
    pub status: Status,
}

/// 上流の様子。JSON の形は `{"state": "up", "version": "6.0.0"}`・`{"state": "down", "why": <訳>}`・`{"state": "unset"}`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// つながった。
    Up { version: String },
    /// 届かない。
    Down { why: Text },
    /// 聞く先が設定に無い（任意の上流だけ）。
    Unset,
}
