//! 相関図で選んだ物のパネル: セッション（`GET /api/network/sessions/{id}`）と、課題（`GET /api/network/tasks/{key}`）の答え。
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::lanes::Edge;
use crate::period::Window;
use crate::section::Section;
use crate::usage::Cut;
use crate::usage::summary::{Peak, Total};

/// セッションのパネル。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPanel {
    /// castlist が読んだ時刻。
    pub as_of: i64,
    pub id: String,
    pub name: String,
    /// `ai` か `human`。
    pub kind: String,
    pub issuer: String,
    /// セッションを動かす CLI の名（`claude`・`codex`）。分からなければ無い。
    pub cli: Option<String>,
    /// 登録を受けた時刻。
    pub registered: i64,
    /// 乗る筋の課題の Key（軸のセッションと、課題の分からないセッションには無い）。
    pub task: Option<String>,
    /// 軸に置くセッションか。
    pub on_axis: bool,
    /// メッセージの送り手・受け手の Key（ラベル `tpm.key`）。
    pub key: Option<String>,
    pub labels: BTreeMap<String, String>,
    pub present: bool,
    /// 止まったと推しただけ。
    pub inferred: bool,
    /// 居る・居ないを替えた、最新の出来事の種類。
    pub presence: Option<String>,
    /// 最初の登場と、最後の退場。
    pub entered: Option<i64>,
    pub exited: Option<i64>,
    /// 送り手の時計のずれた記録（登録・出来事・model と effort）が在る。
    pub skewed: bool,
    /// 今の model と effort。
    pub setting: Option<Setting>,
    /// model と effort の履歴（受けた順）。
    pub settings: Vec<Setting>,
    pub bindings: Vec<Binding>,
    pub events: Vec<Event>,
    /// 起こした・継いだセッション。
    pub family: Section<Family>,
    pub usage: Section<Usage>,
}

/// castlist のラベル: roster が渡した、Claude Code の自動の圧縮の窓（`CLAUDE_CODE_AUTO_COMPACT_WINDOW`。トークンの数）。
pub const COMPACT_WINDOW_LABEL: &str = "tpm.compact-window";

/// 窓を渡していない Claude Code のセッションの窓（トークンの数）。Claude Code の公式の文書
/// （<https://code.claude.com/docs/en/model-config>）の値で、"On current models with a native 1M context window, `auto` is 400K"
/// （"compaction runs at about 367K tokens"）。Claude Code の版で替わりうる（2.1.334 より前は 1M）ので、替わったらここを直す。
pub const DEFAULT_COMPACT_WINDOW: i64 = 400_000;

/// 自動の圧縮の窓。会話は、この少し手前で自動で要約される。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactWindow {
    pub tokens: i64,
    /// ラベルに在った値か（無ければ、[`DEFAULT_COMPACT_WINDOW`] の推し）。
    pub set: bool,
}

impl SessionPanel {
    /// 自動の圧縮の窓（[`compact_window`]）。
    pub fn compact_window(&self) -> Option<CompactWindow> {
        compact_window(self.cli.as_deref(), &self.labels)
    }
}

/// セッションを動かす CLI の名と、ラベルから、自動の圧縮の窓。Claude Code のセッションだけに在る（Codex と、CLI の分からない
/// セッションには無い）。ラベルの値が数として読めない・0 以下の時は、渡していないのと同じ（既定）。
pub fn compact_window(
    cli: Option<&str>,
    labels: &BTreeMap<String, String>,
) -> Option<CompactWindow> {
    if cli != Some("claude") {
        return None;
    }
    let set = labels.get(COMPACT_WINDOW_LABEL);
    let set = set.and_then(|value| value.trim().parse::<i64>().ok());
    Some(match set.filter(|tokens| *tokens > 0) {
        Some(tokens) => CompactWindow { tokens, set: true },
        None => CompactWindow {
            tokens: DEFAULT_COMPACT_WINDOW,
            set: false,
        },
    })
}

/// model と effort の 1 行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setting {
    pub at: i64,
    pub model: String,
    pub effort: String,
    /// `requested`（指定した）か `observed`（実際に動いた）。
    pub source: String,
    /// 実際の値が、その前に最後に指定した値と違う。
    pub mismatch: bool,
    pub skewed: bool,
}

/// 付随する id。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub at: i64,
    pub kind: String,
    pub value: String,
    /// 登録の初めの物。
    pub is_key: bool,
    /// 今の値。
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// 受けた時刻と、送った時刻。
    pub at: i64,
    pub sent_at: i64,
    /// `entered`・`compacted` など。
    pub kind: String,
    pub reason: Option<String>,
    pub source: Option<String>,
    /// ほかの詳しい記録（JSON の字）。
    pub detail: Option<String>,
    /// 要約（`compacted`）の、前と後のトークンの数。
    pub tokens: Option<(i64, i64)>,
    pub skewed: bool,
}

/// 起こした・継いだセッション。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Family {
    /// 根の人から、このセッションの 1 つ前まで。
    pub ancestors: Vec<Relative>,
    /// このセッションが起こした物。
    pub children: Vec<Relative>,
    /// このセッションが継いだ物と、このセッションを継いだ物。
    pub before: Vec<Relative>,
    pub after: Vec<Relative>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Relative {
    pub id: String,
    /// 名と種類（記録が見つからなければ無い）。
    pub name: Option<String>,
    pub kind: Option<String>,
    /// 線の種類（`launched` か `continued`）。
    pub link: String,
}

/// 直近の、このセッションの使用量。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub window: Window,
    /// 数（記録が無ければ、`sessions` が 0）。
    pub total: Total,
    /// main の API リクエストの、最大の total input tokens（時ごと）。
    pub peaks: Vec<Peak>,
    /// 長い入力の割増の、境の線・割増の在った時・subagent の図。
    #[serde(default)]
    pub long: crate::usage::long::Panel,
    /// 途中で止めた訳（数は、読めた分だけ）。
    pub cut: Option<Cut>,
}

/// 実際の値（`observed`）が、その前に最後に指定した値（`requested`）と違う行に、印を付ける。
pub fn mark_mismatches(settings: &mut [Setting]) {
    let mut requested: Option<(String, String)> = None;
    for setting in settings {
        let pair = (setting.model.clone(), setting.effort.clone());
        if setting.source == "requested" {
            requested = Some(pair);
        } else {
            setting.mismatch = requested.as_ref().is_some_and(|r| *r != pair);
        }
    }
}

/// セッション `id` の線から、起こした・継いだセッションを並べる。`names` は、セッションの id ごとの、名と種類。
pub fn family(id: &str, edges: &[Edge], names: &HashMap<String, (String, String)>) -> Family {
    let relative = |id: &str, link: &str| {
        let (name, kind) = names.get(id).cloned().unzip();
        Relative {
            id: id.to_owned(),
            name,
            kind,
            link: link.to_owned(),
        }
    };
    let out = |kind: &str| {
        let edges = edges.iter().filter(|e| e.from == id && e.kind == kind);
        edges.map(|e| relative(&e.to, kind)).collect()
    };
    let before = edges.iter().filter(|e| e.to == id && e.kind == "continued");
    // 起こした線と継いだ線の両方が在れば、起こした方を上る。人か、輪になった所で止める。
    let mut ancestors = Vec::new();
    let mut seen = HashSet::from([id]);
    let mut at = id;
    loop {
        let up = |kind: &str| edges.iter().find(|e| e.to == at && e.kind == kind);
        let Some(edge) = up("launched").or_else(|| up("continued")) else {
            break;
        };
        at = &edge.from;
        if !seen.insert(at) {
            break;
        }
        let parent = relative(at, &edge.kind);
        let root = parent.kind.as_deref() == Some("human");
        ancestors.push(parent);
        if root {
            break;
        }
    }
    ancestors.reverse();
    Family {
        ancestors,
        children: out("launched"),
        before: before.map(|e| relative(&e.from, &e.kind)).collect(),
        after: out("continued"),
    }
}

/// 課題のパネル。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPanel {
    /// castlist が読み始めた時刻。
    pub as_of: i64,
    pub window: Window,
    /// 見せる Key（筋が在れば、筋の Key）。
    pub key: String,
    /// 期間の中の筋（セッションが無ければ無い）。
    pub lane: Option<TaskLane>,
    /// 期間のセッションを読み切れなかった（筋が欠けているかもしれない）。
    pub truncated: bool,
    /// メッセージの数（記録が無ければ `None`）。
    pub messages: Section<Option<Messages>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskLane {
    pub start: i64,
    pub end: i64,
    pub live: bool,
    /// 最初の登場の順。
    pub sessions: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub present: bool,
    pub inferred: bool,
}

/// メッセージの数（課題 1 つのやりとりの画面と同じ数え方）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Messages {
    /// 数えた project（同じ Key がいくつもの project に在れば、最新の記録の在る物）。
    pub project: String,
    pub count: usize,
    pub exchanges: usize,
    pub waiting: usize,
    /// 最新の記録の時刻。
    pub last: i64,
    /// 記録を読み切れていないか、漏れているかもしれない。
    pub partial: bool,
}
