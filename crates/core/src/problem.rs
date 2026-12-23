//! 誤りの答え（4xx・5xx）の本文。
use serde::{Deserialize, Serialize};

use crate::text::Text;

/// 誤りの答えの本文。型の名は、header `X-Amzn-Errortype` に付く（上流の API と同じ）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// `curl` や log で読むための字（鍵と値を並べた物）。画面は使わない。
    pub message: String,
    /// 画面が、選んだ言語で組む訳。
    pub why: Text,
}

impl Problem {
    pub fn new(why: Text) -> Self {
        Self {
            message: why.to_string(),
            why,
        }
    }
}
