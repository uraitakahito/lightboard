//! 使用量の画面（`GET /usage/`）の絞り込みの、ラベルの候補（t-nd3w）。外に触らない純な計算。
//!
//! - 候補は、表示と同じ期間に稼働したセッション（castlist の `ListSessions`）のラベルから作る。ラベルで絞っても候補は減らない。
//! - `tpm.role`（役割）と `tpm.subject`（課題）は選ぶ一覧（`<select>`）、`tpm.launch`（起こした回の id）は候補にせず、
//!   ほかの鍵は「ほかのラベル」の欄の候補（`<datalist>`）にする。並びはセッションの多い順、同じなら値の字の順。
//! - URL の `label` は、初めの `tpm.role:…` を役割の一覧、初めの `tpm.subject:…` を課題の一覧に入れ、残りを「ほかのラベル」の欄に出す。
//!   一覧に入れた値が候補に無ければ（期間の外のセッションなど）、セッションの数を付けずに候補に足す（送り直しても条件が消えないように）。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// 役割の鍵。
pub const ROLE: &str = "tpm.role";
/// 課題の鍵。
pub const SUBJECT: &str = "tpm.subject";
/// 候補にしない鍵（起こした回の id。ほぼ 1 セッションに 1 つで、覚える物でも選ぶ物でもない）。
const SKIPPED: &[&str] = &["tpm.launch"];

/// 候補 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    /// 送る値（`鍵:値`）。
    pub value: String,
    /// 値の部分（一覧に出す名）。
    pub name: String,
    /// そのラベルを持つセッションの数。候補に無かった今の値は無い。
    pub sessions: Option<usize>,
}

/// 鍵ごとに分けた候補。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choices {
    pub roles: Vec<Choice>,
    pub subjects: Vec<Choice>,
    pub others: Vec<Choice>,
}

/// URL の `label` を、一覧と欄に振り分けた物（どれも `鍵:値`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub role: Option<String>,
    pub subject: Option<String>,
    /// 「ほかのラベル」の欄に出す値（URL の順）。
    pub others: Vec<String>,
}

/// セッションごとのラベル（鍵 → 値。セッションごとに 1 つずつ）から、候補を作る。
pub fn choices<'a>(sessions: impl IntoIterator<Item = &'a HashMap<String, String>>) -> Choices {
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for labels in sessions {
        for (key, value) in labels {
            if !SKIPPED.contains(&key.as_str()) {
                *counts.entry((key.as_str(), value.as_str())).or_default() += 1;
            }
        }
    }
    let mut out = Choices::default();
    for ((key, value), n) in counts {
        let choice = Choice {
            value: format!("{key}:{value}"),
            name: value.to_owned(),
            sessions: Some(n),
        };
        match key {
            ROLE => out.roles.push(choice),
            SUBJECT => out.subjects.push(choice),
            _ => out.others.push(choice),
        }
    }
    for list in [&mut out.roles, &mut out.subjects, &mut out.others] {
        list.sort_by(|a, b| {
            b.sessions
                .cmp(&a.sessions)
                .then_with(|| a.value.cmp(&b.value))
        });
    }
    out
}

/// URL の `label`（確かめた `鍵:値`）を、一覧と欄に振り分ける。
pub fn pick(labels: &[String]) -> Picked {
    let mut picked = Picked::default();
    for label in labels {
        let slot = match label.split_once(':') {
            Some((ROLE, _)) => &mut picked.role,
            Some((SUBJECT, _)) => &mut picked.subject,
            _ => {
                picked.others.push(label.clone());
                continue;
            }
        };
        if slot.is_none() {
            *slot = Some(label.clone());
        } else {
            picked.others.push(label.clone());
        }
    }
    picked
}

impl Choices {
    /// 一覧に入れた今の値が候補に無ければ、セッションの数を付けずに足す。
    pub fn keep(&mut self, picked: &Picked) {
        for (list, value) in [
            (&mut self.roles, &picked.role),
            (&mut self.subjects, &picked.subject),
        ] {
            let Some(value) = value else { continue };
            if list.iter().any(|c| &c.value == value) {
                continue;
            }
            let name = value.split_once(':').map_or(value.as_str(), |(_, v)| v);
            list.push(Choice {
                value: value.clone(),
                name: name.to_owned(),
                sessions: None,
            });
        }
    }
}
