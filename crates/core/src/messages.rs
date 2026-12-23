//! `GET /api/messages` の答え: メッセージの記録の一覧（pagetray が持つ物。新しい順）。時刻は UNIX のミリ秒。
use serde::{Deserialize, Serialize};

use crate::section::Section;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Messages {
    pub messages: Vec<Message>,
    /// 続きの印（次の問いの `at`）。無ければ、これで終わり。
    pub next: Option<String>,
    /// 絞り込みの候補。続きを聞いた答えには無い（初めの答えの物を使う）。
    pub counts: Option<Section<Counts>>,
}

/// 絞り込みの候補と、その記録の数。数は、絞りに関わらず置き場の全部。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub states: Vec<Count>,
    pub projects: Vec<Count>,
}

impl Counts {
    /// まだ届いていない物の数。
    pub fn waiting(&self) -> i64 {
        let waiting = self.states.iter().find(|c| c.value == WAITING);
        waiting.map_or(0, |c| c.count)
    }
}

/// まだ届いていない事を表す、状態の字。
pub const WAITING: &str = "waiting";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub value: String,
    pub count: i64,
}

/// メッセージ 1 件。`project` と `id` の組で 1 つに決まる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub project: String,
    pub id: String,
    /// Key を書かずに置いた記録には無い。
    pub key: Option<String>,
    pub heading: String,
    pub from: String,
    pub to: String,
    pub text: String,
    /// 送り手が書いた、送った時刻。
    pub sent_at: i64,
    /// `waiting`・`delivered`・`undeliverable`・`expired`・`carried`（pagetray の決まり）。
    pub state: String,
    pub delivered_at: Option<i64>,
    /// どの時に渡したか（送り手の道具が書いた名）。
    pub via: Option<String>,
    /// 受け手に渡した回数。
    pub deliveries: Option<i32>,
    /// 返事なら、その相手の id。
    pub reply_to: Option<String>,
    pub updated_at: i64,
}

impl Message {
    /// 課題の Key。
    pub fn task(&self) -> Option<&str> {
        task_of(self.key.as_deref()?)
    }

    /// 渡し直した数。
    pub fn again(&self) -> i32 {
        (self.deliveries.unwrap_or_default() - 1).max(0)
    }
}

/// 記録の Key（`t-9.staff`）の、課題の Key（点の前の `t-9`）。課題の Key の形（英数字と `-`・`_` で 128 字まで）でなければ無い。
pub fn task_of(key: &str) -> Option<&str> {
    let task = key.split('.').next()?;
    let fits = (1..=128).contains(&task.len())
        && task
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    fits.then_some(task)
}
