//! 答えの中の、節ごとの成否。
//!
//! 1 つの画面が、いくつもの上流から読む。どれかが読めなくても、読めた節は出せるように、節ごとに中身か訳を持つ。
use serde::{Deserialize, Serialize};

use crate::text::Text;

/// 答えの節 1 つ。JSON の形は `{"state": "ready", "data": …}` か `{"state": "failed", "data": <訳>}`。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "data", rename_all = "camelCase")]
pub enum Section<T> {
    /// 読めた中身。
    Ready(T),
    /// 読めなかった訳。
    Failed(Text),
}

impl<T> Section<T> {
    /// 読めた中身だけを替える。
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Section<U> {
        match self {
            Self::Ready(data) => Section::Ready(f(data)),
            Self::Failed(why) => Section::Failed(why),
        }
    }

    /// 中身を借りる（`Option::as_ref` と同じ。訳は写す）。
    pub fn by_ref(&self) -> Section<&T> {
        match self {
            Self::Ready(data) => Section::Ready(data),
            Self::Failed(why) => Section::Failed(why.clone()),
        }
    }

    /// 読めた中身。
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(data) => Some(data),
            Self::Failed(_) => None,
        }
    }

    /// 読めなかった訳。
    pub fn failed(&self) -> Option<&Text> {
        match self {
            Self::Ready(_) => None,
            Self::Failed(why) => Some(why),
        }
    }
}

impl<T> From<Result<T, Text>> for Section<T> {
    fn from(result: Result<T, Text>) -> Self {
        match result {
            Ok(data) => Self::Ready(data),
            Err(why) => Self::Failed(why),
        }
    }
}
