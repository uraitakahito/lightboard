//! 期間に稼働したセッションを、課題ごとの筋と、真ん中の軸に置く。
//!
//! - **置き場**（[`Place`]）: 人と、課題をまたぐ役割は、軸。ほかは、課題の Key（ラベル `tpm.subject`、無ければ `tpm.key`）の
//!   筋。ラベルの無い古いセッションだけ、名の決まり（`<Key>-<役>.<番号>`）で読む。
//! - **筋**は、Key の大小をそろえて 1 つにまとめる。見せる Key は、ラベルから取った字を先に使う。
//! - **帯**（[`Session::spans`]）は、居る・居ないの出来事から作る。出来事の無いセッションは、最初の登場から最後の退場までの 1 本。
//! - 時刻は、窓の終わりで切る（帯は、始めでも切る）。
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::Cost;
use super::presence::{Presence, stays};
use crate::clock::OFFSET;
use crate::period::Window;
use crate::section::Section;

const KEY: &str = "tpm.key";
/// 役割の鍵。
const ROLE: &str = "tpm.role";
/// 課題の鍵。
const SUBJECT: &str = "tpm.subject";

/// 軸に置く役割（課題をまたぐセッション）。
const AXIS_ROLES: [&str; 5] = [
    "tpm",
    "director",
    "auditor",
    "managing-editor",
    "devops-engineer",
];

/// 名の決まりの役の略と、役割の名（ラベル `tpm.role` の値）。
const SHORT_ROLES: [(&str, &str); 8] = [
    ("swe", "software-engineer"),
    ("staff", "staff-engineer"),
    ("lead", "tech-lead"),
    ("sustaining", "sustaining-engineer"),
    ("devops", "devops-engineer"),
    ("audit", "auditor"),
    ("editor", "managing-editor"),
    ("tpm", "tpm"),
];

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// 線と出来事を、期間の始めより前から引く長さの上限。castlist は線と出来事をページに分けずに返すので、古いセッションが 1 つ
/// 動いているだけで答えが膨らまないようにする。
const LOOKBACK: i64 = 7 * DAY;

/// 課題の筋 1 本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lane {
    /// 課題の Key（見せる字）。
    pub key: String,
    /// 最初の登場と、最後の退場（今も稼働中のセッションが在れば、今）。
    pub start: i64,
    pub end: i64,
    /// 今、動いているセッションが在る。
    pub live: bool,
    /// セッションの額の和。
    pub cost: i64,
    /// セッションの id（最初の登場の順）。
    pub sessions: Vec<String>,
}

/// 筋か軸に置いたセッション。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
    /// `ai` か `human`。
    pub kind: String,
    /// 役割の名（`software-engineer` など）。
    pub role: Option<String>,
    /// 組織の段で上に立つ project の TPM の席（Director）か（設定が在る時だけ。[`crate::org`]）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub director: bool,
    /// 乗る筋の Key（[`Lane::key`]）。軸のセッションには無い。
    pub lane: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// 今の様子（期間に依らない）: 稼働中か。止まったと推しただけか。
    pub present: bool,
    pub inferred: bool,
    /// 期間が今まで届いていて、今、稼働中。
    pub live: bool,
    pub start: i64,
    pub end: i64,
    /// 居た間（軸のセッションには無い）。
    pub spans: Vec<Span>,
    /// 額の計と、時ごとの額（時の順。額の無い時は無い）。
    pub cost: i64,
    pub spend: Vec<Spend>,
}

impl Session {
    /// 軸に置いたか。
    pub fn on_axis(&self) -> bool {
        self.lane.is_none()
    }
}

/// 居た間 1 つ（期間で切った物）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub start: i64,
    pub end: i64,
    /// 今も居る（`end` は、今か期間の終わり）。
    pub open: bool,
    /// 終わりは、推しの幕引き。
    pub inferred: bool,
}

/// 1 時間の額。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spend {
    /// 時の初め。
    pub at: i64,
    pub cost: i64,
}

/// セッションとセッションの間の線。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub id: String,
    /// `launched`（起こした）か `continued`（後を継いだ）。
    pub kind: String,
    pub from: String,
    pub to: String,
}

/// 読んだセッション 1 つ。
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub labels: HashMap<String, String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub present: bool,
    pub inferred: bool,
    /// 登録・最初の登場・最後の退場を受けた時刻。
    pub received: i64,
    pub entered: Option<i64>,
    pub exited: Option<i64>,
    /// 居る・居ないを替えた出来事（受けた順）。
    pub presence: Vec<(i64, Presence)>,
    /// 外へ書く課題の名（castlist 7.3.0 からの `externalKey`。Jira の `ABC-12` か GitHub の `owner/repo#12`）。git の branch の
    /// 頭に書く名で、名簿の Key（ラベル `tpm.key`）とは別。CI の run を、このセッションの筋に結ぶのに使う（[`super::ci::build`]）。
    /// 送られなかったセッションには無い。
    pub external_key: Option<String>,
}

/// セッションの置き場。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Axis,
    /// 課題の筋（Key）。
    Lane(String),
    /// 課題も役割も分からない。
    Unplaced,
}

impl Row {
    fn label(&self, name: &str) -> Option<&str> {
        let value = self.labels.get(name)?;
        (!value.is_empty()).then_some(value)
    }

    /// 役割の名。
    pub fn role(&self) -> Option<&str> {
        self.label(ROLE).or_else(|| from_name(&self.name).1)
    }

    /// 課題の Key と、それをラベルから取ったか。
    fn key(&self) -> Option<(&str, bool)> {
        let labelled = self
            .label(SUBJECT)
            .or_else(|| self.label(KEY).map(parent_key));
        let named = || Some((from_name(&self.name).0?, false));
        labelled.map(|key| (key, true)).or_else(named)
    }

    pub fn place(&self) -> Place {
        let across = |role| AXIS_ROLES.contains(&role);
        if self.kind == "human" || self.role().is_some_and(across) {
            return Place::Axis;
        }
        match self.key() {
            Some((key, _)) => Place::Lane(key.to_owned()),
            None => Place::Unplaced,
        }
    }

    /// 稼働した間（期間で切る前）。
    fn lived(&self, now: i64) -> (i64, i64) {
        let start = self.entered.unwrap_or(self.received);
        let end = if self.present {
            now
        } else {
            self.exited.unwrap_or(start).max(start)
        };
        (start, end)
    }

    fn spans(&self, window: Window, now: i64) -> Vec<Span> {
        let (start, end) = self.lived(now);
        let whole = Span {
            start,
            end,
            open: self.present,
            inferred: self.inferred && !self.present,
        };
        let stays = stays(&self.presence).into_iter().map(|stay| Span {
            start: stay.start,
            // 居るままの物は今まで（今は止まっているのなら、最後の退場まで）。
            end: stay.end.unwrap_or(end.max(stay.start)),
            open: stay.end.is_none() && self.present,
            inferred: stay.lost,
        });
        let all = if self.presence.is_empty() {
            vec![whole]
        } else {
            stays.collect()
        };
        all.into_iter()
            .filter(|span| span.end >= window.from && span.start <= window.to)
            .map(|span| Span {
                start: span.start.max(window.from),
                end: span.end.min(window.to),
                ..span
            })
            .collect()
    }
}

/// メンバーの Key（`t-abcd.staff`）を、課題の Key にする。
fn parent_key(key: &str) -> &str {
    let mark = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    match key.rsplit_once('.') {
        Some((task, member))
            if !task.is_empty() && !member.is_empty() && member.chars().all(mark) =>
        {
            task
        }
        _ => key,
    }
}

/// 名の決まり `<Key>-<役>.<番号>` から、課題の Key と役割の名。`<役>.<番号>` なら、役割だけ。
pub fn from_name(name: &str) -> (Option<&str>, Option<&'static str>) {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let Some((head, _)) = name.rsplit_once('.').filter(|(_, n)| digits(n)) else {
        return (None, None);
    };
    let (key, short) = match head.rsplit_once('-') {
        Some((key, short)) if !key.is_empty() => (Some(key), short),
        _ => (None, head),
    };
    match SHORT_ROLES.iter().find(|(s, _)| *s == short) {
        Some((_, role)) => (key, Some(role)),
        None => (None, None),
    }
}

/// 比べる時の Key の形（大小をそろえる）。
pub fn fold(key: &str) -> String {
    key.to_lowercase()
}

/// 目盛りの間: 2 時間まで 15 分・2 日まで 3 時間・14 日まで 1 日・それより長ければ 7 日。
pub fn tick_step(window: Window) -> i64 {
    match window.to - window.from {
        span if span <= 2 * HOUR => 15 * MINUTE,
        span if span <= 2 * DAY => 3 * HOUR,
        span if span <= 14 * DAY => DAY,
        _ => 7 * DAY,
    }
}

/// 期間の中の目盛り（日本の時刻の切りのよい所。両端を含む）。
pub fn ticks(window: Window) -> Vec<i64> {
    let step = tick_step(window);
    let offset = i64::from(OFFSET.whole_seconds()) * 1000;
    let first = window.from + (-(window.from + offset)).rem_euclid(step);
    std::iter::successors(Some(first), |at| Some(at + step))
        .take_while(|at| *at <= window.to)
        .collect()
}

/// 線と出来事を引く始め: 筋のセッションの、いちばん古い登録（期間の始めより後にも、[`LOOKBACK`] より前にもしない）。
/// 軸のセッションは数えない（長く動いているので。筋のセッションとの線は、筋のセッションの側で拾える）。
pub fn events_from(rows: &[Row], from: i64) -> i64 {
    let in_lane = rows.iter().filter(|r| matches!(r.place(), Place::Lane(_)));
    let oldest = in_lane.map(|r| r.received).min().unwrap_or(from);
    oldest.clamp(from - LOOKBACK, from)
}

/// 額の行（castlist の使用量の行）を読むのを、途中で止めた訳。止めた時は、欠けた額を見せない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// 行が多すぎた。
    Rows,
    /// 時間内に読み切れなかった。
    Time,
}

/// 読んだ額。
#[derive(Clone, Debug)]
pub struct Costs {
    /// 額を読んだ期間（時の境に揃えた物）。
    pub window: Window,
    /// セッションの id ごとの、時ごとの額。
    pub hours: HashMap<String, Vec<Spend>>,
}

impl Costs {
    /// 使用量の行（セッションの id・区間の終わりの時刻・額）を、終わりの時刻の時ごとに足す。
    pub fn new(window: Window, rows: impl IntoIterator<Item = (String, i64, i64)>) -> Self {
        let mut hours: HashMap<String, Vec<Spend>> = HashMap::new();
        for (id, to_at, cost) in rows {
            let at = to_at - to_at.rem_euclid(HOUR);
            let hours = hours.entry(id).or_default();
            match hours.binary_search_by_key(&at, |spend| spend.at) {
                Ok(i) => hours[i].cost = hours[i].cost.saturating_add(cost),
                Err(i) => hours.insert(i, Spend { at, cost }),
            }
        }
        Self { window, hours }
    }
}

/// 置いた物（欄の意味は [`super::Graph`]）。
#[derive(Clone, Debug)]
pub struct Placed {
    pub lanes: Vec<Lane>,
    pub sessions: Vec<Session>,
    pub edges: Vec<Edge>,
    pub unplaced: usize,
    pub cost: Section<Cost>,
}

/// セッションを、筋と軸に置く。
pub fn build(
    rows: &[Row],
    edges: &[Edge],
    window: Window,
    now: i64,
    costs: Section<Costs>,
) -> Placed {
    let kept = kept(rows, edges, window, now);
    let reaches_now = window.to >= now;
    // まとめている筋と、その見せる Key をラベルから取ったか。
    let mut lanes: Vec<(Lane, bool)> = Vec::new();
    let mut lane_of: HashMap<String, usize> = HashMap::new();
    let mut placed: Vec<(Session, Option<usize>)> = Vec::new();
    let mut unplaced = 0;
    let mut total: i64 = 0;
    for row in rows.iter().filter(|row| kept.contains(row.id.as_str())) {
        let place = row.place();
        if place == Place::Unplaced {
            unplaced += 1;
            continue;
        }
        let (start, end) = row.lived(now);
        let hours = costs.ready().and_then(|costs| costs.hours.get(&row.id));
        let spend = hours.cloned().unwrap_or_default();
        let cost = spend
            .iter()
            .fold(0, |sum: i64, s| sum.saturating_add(s.cost));
        total = total.saturating_add(cost);
        let session = Session {
            id: row.id.clone(),
            name: row.name.clone(),
            kind: row.kind.clone(),
            role: row.role().map(str::to_owned),
            director: false,
            lane: None,
            model: row.model.clone(),
            effort: row.effort.clone(),
            present: row.present,
            inferred: row.inferred,
            live: reaches_now && row.present,
            start,
            end: end.min(window.to).max(start.min(window.to)),
            spans: match place {
                Place::Lane(_) => row.spans(window, now),
                _ => Vec::new(),
            },
            cost,
            spend,
        };
        let on = row.key().filter(|_| place != Place::Axis);
        let lane = on.map(|(key, labelled)| {
            let at = *lane_of.entry(fold(key)).or_insert_with(|| {
                let lane = Lane {
                    key: key.to_owned(),
                    start: session.start,
                    end: session.end,
                    live: false,
                    cost: 0,
                    sessions: Vec::new(),
                };
                lanes.push((lane, labelled));
                lanes.len() - 1
            });
            let (lane, from_label) = &mut lanes[at];
            if labelled && !*from_label {
                key.clone_into(&mut lane.key);
                *from_label = true;
            }
            lane.start = lane.start.min(session.start);
            lane.end = lane.end.max(session.end);
            lane.live |= session.live;
            lane.cost = lane.cost.saturating_add(cost);
            lane.sessions.push(session.id.clone());
            at
        });
        placed.push((session, lane));
    }
    // 筋の見せる Key は、みなを見終えて決まる。
    let sessions: Vec<Session> = placed
        .into_iter()
        .map(|(session, lane)| Session {
            lane: lane.map(|at| lanes[at].0.key.clone()),
            ..session
        })
        .collect();
    let mut lanes: Vec<Lane> = lanes.into_iter().map(|(lane, _)| lane).collect();
    lanes.sort_by(|a, b| (a.start, &a.key).cmp(&(b.start, &b.key)));
    let ids: HashSet<&str> = sessions.iter().map(|s| s.id.as_str()).collect();
    let both = |edge: &&Edge| ids.contains(edge.from.as_str()) && ids.contains(edge.to.as_str());
    Placed {
        edges: edges.iter().filter(both).cloned().collect(),
        lanes,
        sessions,
        unplaced,
        cost: costs.map(|costs| Cost {
            window: costs.window,
            total,
        }),
    }
}

/// 出すセッションの id: 稼働した間が期間に掛かる物（castlist は、稼働中のセッションを先の期間にも入れるので、ここで落とす）と、
/// その物と線で結ばれた人（人は登場の出来事を持たないことがあり、稼働した間では決められない）。
fn kept<'a>(rows: &'a [Row], edges: &'a [Edge], window: Window, now: i64) -> HashSet<&'a str> {
    let ids = |human: bool| {
        let rows = rows
            .iter()
            .filter(move |row| (row.kind == "human") == human);
        rows.map(move |row| (row.id.as_str(), row.lived(now)))
    };
    let mut kept: HashSet<&str> = ids(false)
        .filter(|(_, (start, end))| *end >= window.from && *start <= window.to)
        .map(|(id, _)| id)
        .collect();
    let ends = edges.iter().flat_map(|edge| {
        let (from, to) = (edge.from.as_str(), edge.to.as_str());
        [(from, to), (to, from)]
    });
    let linked: HashSet<&str> = ends
        .filter(|(_, other)| kept.contains(other))
        .map(|(id, _)| id)
        .collect();
    kept.extend(ids(true).map(|(id, _)| id).filter(|id| linked.contains(id)));
    kept
}
