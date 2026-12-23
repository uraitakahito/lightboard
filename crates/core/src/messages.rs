//! `GET /api/messages` の答え: メッセージの記録の一覧（pagetray が持つ物。新しい順）。時刻は UNIX のミリ秒。
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::find::hits;
use crate::screen::is_task_key;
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

    /// 1 つに決まる名（project と id）。
    pub fn name(&self) -> (&str, &str) {
        (&self.project, &self.id)
    }

    /// 渡し直した数。
    pub fn again(&self) -> i32 {
        (self.deliveries.unwrap_or_default() - 1).max(0)
    }
}

/// 記録が置かれた・書き足された知らせの中身（pagetray の記録そのもの）の、後から替わる欄。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    project: String,
    id: String,
    state: String,
    delivered_at: Option<String>,
    via: Option<String>,
    deliveries: Option<i32>,
    updated_at: String,
}

impl Change {
    /// 読んである行に写す（その行が無いか、行の方が新しければ、何もしない）。
    pub fn apply(&self, rows: &mut [Message]) {
        let Some(updated_at) = clock::parse(&self.updated_at) else {
            return;
        };
        let row = rows
            .iter_mut()
            .find(|row| row.id == self.id && row.project == self.project);
        if let Some(row) = row.filter(|row| row.updated_at < updated_at) {
            row.state.clone_from(&self.state);
            row.delivered_at = self.delivered_at.as_deref().and_then(clock::parse);
            row.via.clone_from(&self.via);
            row.deliveries = self.deliveries;
            row.updated_at = updated_at;
        }
    }
}

/// 記録の Key（`t-9.staff`）の、課題の Key（点の前の `t-9`）。課題の Key の形でなければ無い。
pub fn task_of(key: &str) -> Option<&str> {
    let task = key.split('.').next()?;
    is_task_key(task).then_some(task)
}

/// 読み直した頭 `fresh` と、前に読んだ `old` の間に、読んでいない記録が在るかもしれないか。同じ記録が 1 つでも在れば、
/// つながっている。
pub fn gap(old: &[Message], fresh: &Messages) -> bool {
    let read: HashSet<_> = old.iter().map(Message::name).collect();
    let mut again = fresh.messages.iter();
    fresh.next.is_some() && !old.is_empty() && !again.any(|row| read.contains(&row.name()))
}

/// 読み直した頭 `fresh` を、前に読んだ `old` の続きにつなぐ。つなげた続きが在れば `true`。
///
/// `fresh` の終わりの物が `old` に無ければ、間を読んでいないかもしれないので、`old` は捨てる。
pub fn refresh(mut old: Vec<Message>, mut fresh: Vec<Message>) -> (Vec<Message>, bool) {
    let last = fresh.last().map(Message::name);
    let Some(at) = old.iter().position(|row| Some(row.name()) == last) else {
        return (fresh, false);
    };
    let read = fresh.len();
    append(&mut fresh, old.split_off(at + 1));
    let kept = fresh.len() > read;
    (fresh, kept)
}

/// 続き `more` を足す（もう在る物は飛ばす。読む間に新しい記録が入ると、続きの頭が重なる）。
pub fn append(rows: &mut Vec<Message>, more: Vec<Message>) {
    let read: HashSet<(String, String)> = rows
        .iter()
        .map(|row| (row.project.clone(), row.id.clone()))
        .collect();
    let new = |row: &Message| !read.contains(&(row.project.clone(), row.id.clone()));
    rows.extend(more.into_iter().filter(new));
}

/// 本文をそのまま出す長さ（字の数と行の数）と、長い本文の頭として見せる字の数。
const TEXT_CHARS: usize = 200;
const TEXT_LINES: usize = 5;
const HEAD_CHARS: usize = 120;

/// 探す字の前に見せる字の数（探す字が、頭より後ろに在る時）。
const BEFORE: usize = 40;

/// 長い本文の頭（改行は空白にする）。探す字が頭に無くて後ろに在れば、その周り。そのまま出せる長さなら無い。
pub fn head_of(text: &str, needle: &str) -> Option<String> {
    if text.chars().count() <= TEXT_CHARS && text.lines().count() <= TEXT_LINES {
        return None;
    }
    let line = text.lines().collect::<Vec<_>>().join(" ");
    // 探す字の始まりと終わりが、何字目か。
    let hit = hits(&line, needle).next().map(|hit| {
        let from = line[..hit.start].chars().count();
        (from, from + line[hit].chars().count())
    });
    let skip = match hit {
        Some((from, to)) if to > HEAD_CHARS => from.saturating_sub(BEFORE),
        _ => 0,
    };
    let mut rest = line.chars().skip(skip);
    let mut head: String = rest.by_ref().take(HEAD_CHARS).collect();
    if skip > 0 {
        head.insert(0, '…');
    }
    if rest.next().is_some() {
        head.push('…');
    }
    Some(head)
}
