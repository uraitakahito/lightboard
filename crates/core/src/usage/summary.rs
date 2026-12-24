//! 使用量（トークンの数と額）の行を、全体・役割ごと・課題ごとにまとめる計算。外に触らない純な計算（DB も HTTP も触らない）。
//!
//! - 行は、castlist の `ListUsage` の行（セッション 1 人の、同じ種類の API リクエストのまとめ。区間は UTC の時の内で、長さは送り手が決める:
//!   roster は UTC の 10 分の枠ごと。前の行は 1 時間の枠ごと）。同じセッション・同じ枠・同じ種類の行は 2 つ以上在りうるので、数は足し、最大の total input tokens は大きい方を取り、段は番号ごとに足す。
//! - main の API リクエスト（`agent` が無い）と、subagent のリクエスト（`agent` が agent type）を分ける。total input tokens の数（中央・上から 1 割・最大の total input tokens・
//!   200k 以上のリクエスト）は、main の API リクエストだけで出す（subagent は自分の短い文脈で動くので、混ぜると中央が下がる）。
//! - 中央と上から 1 割は、段（25k 刻み）から出す近い値: リクエストを total input tokens の小さい順に並べた時の、その順位のリクエストが入る段の下の端。
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::clock::OFFSET;
use crate::period::Window;
use crate::usage::labels::Choice;
use crate::usage::long::{self, Long};

/// 役割と課題を読むラベルの鍵。課題は `tpm.subject` を先に見て、無ければ `tpm.key`。
pub const ROLE: &str = "tpm.role";
const SUBJECT: &str = "tpm.subject";
const KEY: &str = "tpm.key";
/// 課題の名のラベル（前の物が無ければ、次の物）。
pub const SUBJECT_LABELS: [&str; 2] = [SUBJECT, KEY];

/// 1 時間（ミリ秒）。
const HOUR: i64 = 3_600_000;

/// 段の幅（トークン）。段 n は、total input tokens が n×25,000 以上 (n+1)×25,000 未満（40 は 1,000,000 以上）。
pub const BUCKET_WIDTH: i64 = 25_000;

/// 最後の段（1,000,000 以上）。
pub const LAST_BUCKET: i32 = 40;

/// 200k 以上のリクエストの、初めの段（8×25,000 = 200,000）。
pub const OVER_BUCKET: i32 = 8;

/// total input tokens の段 1 つの、リクエストの数と額（100 万分の 1 ドル）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub bucket: i32,
    pub api_request_count: i64,
    pub cost: i64,
}

/// 数の 1 行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub session_id: String,
    /// 区間の始めの時刻（castlist の `fromAt`。行にまとめたリクエストの、初めのリクエストの時刻。UNIX のミリ秒）。
    pub from_at: i64,
    /// 区間の終わりの時刻（castlist の `toAt`。行にまとめたリクエストの、終わりのリクエストの時刻。UNIX のミリ秒）。
    pub to_at: i64,
    /// model の名（castlist の行の `model`）。
    pub model: String,
    /// agent type の名（castlist の行の `agent`）。main の API リクエストなら無い。subagent かは [`Row::helper`] で見る。
    pub agent: Option<String>,
    /// その区間の effort。送り手が送らなかった行（castlist 6.1.0 より前の行も）には無い。
    pub effort: Option<String>,
    pub api_request_count: i64,
    /// 額（100 万分の 1 ドル）。
    pub cost: i64,
    /// total input tokens（入力と、cache の読みと書き）の和と、出力のトークンの和。
    pub total_input_tokens: i64,
    pub output_tokens: i64,
    /// 最大の total input tokens（トークン）。
    pub peak_total_input_tokens: i64,
    pub buckets: Vec<Bucket>,
    /// 長い入力の割増の、送り手が値段の表で数えた数と余分（castlist 6.4.0 から。2 つとも在る行だけ。前の行と、送り手の値段の表に
    /// 無い model の行には無い）。
    pub long: Option<LongCount>,
    /// その行の model の割増の境（castlist 6.4.0 から。境の無い model の行と、前の行には無い）。
    pub long_threshold: Option<i64>,
}

/// 長い入力の割増の、行の数（[`Row::long`]）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LongCount {
    /// 割増の値段で数えた API リクエストの数。
    pub requests: i64,
    /// 割増で余分になった額（100 万分の 1 ドル）。
    pub extra: i64,
}

impl Row {
    /// subagent のリクエストか（castlist の行に `agent` が在る）。
    pub fn helper(&self) -> bool {
        self.agent.is_some()
    }
}

/// 行に出てきたセッション（役割と課題は、ラベルから読む）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub labels: HashMap<String, String>,
    /// セッションを動かす CLI の名（`claude`・`codex` など）。castlist が引けなければ無い。
    pub cli: Option<String>,
}

/// 行に出てきた CLI。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clis {
    /// 名と、行のあるセッションの数（名の順）。
    pub known: Vec<Choice>,
    /// CLI の分からない行の数。
    pub unknown: usize,
}

/// 行に出てきた CLI を数えてから、`cli` のセッションの行だけを残す（無ければ、みな残す）。CLI の分からない行は、名を選んだ時には
/// 入れない。
pub fn pick_cli(rows: &mut Vec<Row>, sessions: &[Session], cli: Option<&str>) -> Clis {
    let of: HashMap<&str, &str> = sessions
        .iter()
        .filter_map(|session| Some((&*session.id, session.cli.as_deref()?)))
        .collect();
    let mut known: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut unknown = 0;
    for row in rows.iter() {
        match of.get(&*row.session_id) {
            Some(cli) => {
                known.entry(cli).or_default().insert(&row.session_id);
            }
            None => unknown += 1,
        }
    }
    let known = known.into_iter().map(|(cli, sessions)| Choice {
        value: cli.to_owned(),
        name: cli.to_owned(),
        sessions: Some(sessions.len()),
    });
    let known = known.collect();
    if let Some(cli) = cli {
        rows.retain(|row| of.get(&*row.session_id) == Some(&cli));
    }
    Clis { known, unknown }
}

/// effort ごと（main と subagent の計）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Effort {
    /// 行に記録された effort。記録が無ければ無い。
    pub name: Option<String>,
    /// その effort の行のあるセッションの数。途中で替えたセッションは、どちらにも数える。
    pub sessions: usize,
    pub api_request_count: i64,
    pub cost: i64,
    pub total_input_tokens: i64,
    pub output_tokens: i64,
}

/// effort ごとの数（額の大きい順）。行に記録された値だけで分け、セッションの最新の値では補わない。
pub fn by_effort(rows: &[Row]) -> Vec<Effort> {
    let mut sums: BTreeMap<Option<&str>, (BTreeSet<&str>, Effort)> = BTreeMap::new();
    for row in rows {
        let (sessions, sum) = sums.entry(row.effort.as_deref()).or_default();
        sessions.insert(&row.session_id);
        for (sum, more) in [
            (&mut sum.api_request_count, row.api_request_count),
            (&mut sum.cost, row.cost),
            (&mut sum.total_input_tokens, row.total_input_tokens),
            (&mut sum.output_tokens, row.output_tokens),
        ] {
            *sum = sum.saturating_add(more);
        }
    }
    let efforts = sums.into_iter().map(|(name, (sessions, sum))| Effort {
        name: name.map(str::to_owned),
        sessions: sessions.len(),
        ..sum
    });
    let mut efforts: Vec<Effort> = efforts.collect();
    by_cost(&mut efforts, |effort| effort.cost, |effort| &effort.name);
    efforts
}

/// まとめた物。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: Total,
    /// 役割ごと（main の額の大きい順）。
    pub roles: Vec<Role>,
    /// 課題ごと（額の大きい順）。
    pub subjects: Vec<Subject>,
    /// 長い入力の割増。
    pub long: Long,
}

/// 全体。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Total {
    /// 行のあるセッションの数。
    pub sessions: usize,
    /// リクエストの数と額（main と subagent の計）。
    pub api_request_count: i64,
    pub cost: i64,
    pub helper_requests: i64,
    pub helper_cost: i64,
}

/// 役割（ラベル `tpm.role`）ごと。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    /// 役割の名。ラベルが無ければ無い。
    pub name: Option<String>,
    pub sessions: usize,
    /// main の API リクエストの数と額。
    pub api_request_count: i64,
    pub cost: i64,
    /// total input tokens の中央と、上から 1 割（そのリクエストが入る段の下の端。トークン）。main の API リクエストが無ければ無い。
    pub median: Option<i64>,
    pub p90: Option<i64>,
    /// main の API リクエストの、最大の total input tokens。
    pub peak_total_input_tokens: i64,
    /// main の API リクエストの、段のリクエストの数と額の計と、そのうち 200k 以上の段（[`OVER_BUCKET`] から）の分。
    pub bucket_requests: i64,
    pub bucket_cost: i64,
    pub over_requests: i64,
    pub over_cost: i64,
    /// subagent のリクエストの額。
    pub helper_cost: i64,
}

/// 課題（ラベル `tpm.subject`、無ければ `tpm.key`）ごと。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subject {
    /// 課題の名。どちらのラベルも無ければ無い。
    pub name: Option<String>,
    pub sessions: usize,
    /// リクエストの数と額（main と subagent の計）。
    pub api_request_count: i64,
    pub cost: i64,
    /// main の API リクエストの、最大の total input tokens。
    pub peak_total_input_tokens: i64,
}

/// 段ごとのリクエストの数と額（段の番号の順）。
type Buckets = BTreeMap<i32, (i64, i64)>;

/// 役割ごとに足していく物。
#[derive(Default)]
struct RoleSum<'a> {
    sessions: BTreeSet<&'a str>,
    api_request_count: i64,
    cost: i64,
    peak_total_input_tokens: i64,
    helper_cost: i64,
    /// main の API リクエストの段。
    buckets: Buckets,
}

/// 課題ごとに足していく物。
#[derive(Default)]
struct SubjectSum<'a> {
    sessions: BTreeSet<&'a str>,
    api_request_count: i64,
    cost: i64,
    peak_total_input_tokens: i64,
}

/// リクエストを total input tokens の小さい順に並べた時の、下から `num / den` の所のリクエスト（順位は切り上げ）が入る段の、下の端（トークン）。リクエストが 0 なら無い。
fn quantile(buckets: &Buckets, num: i64, den: i64) -> Option<i64> {
    let total = buckets.values().fold(0i64, |sum, (api_request_count, _)| {
        sum.saturating_add(*api_request_count)
    });
    if total <= 0 {
        return None;
    }
    let rank = (total.saturating_mul(num).saturating_add(den - 1) / den).max(1);
    let mut seen = 0i64;
    for (bucket, (api_request_count, _)) in buckets {
        seen = seen.saturating_add(*api_request_count);
        if seen >= rank {
            return Some(i64::from(*bucket) * BUCKET_WIDTH);
        }
    }
    None
}

/// 額の大きい順。同じ額なら名の順で、名の無い物（「無し」）を後ろに。
fn by_cost<T>(items: &mut [T], cost: impl Fn(&T) -> i64, name: impl Fn(&T) -> &Option<String>) {
    items.sort_by(|a, b| {
        cost(b)
            .cmp(&cost(a))
            .then_with(|| (name(a).is_none(), name(a)).cmp(&(name(b).is_none(), name(b))))
    });
}

/// 行とセッションから、全体・役割ごと・課題ごとの数を出す。`sessions` に無いセッションの行は、役割も課題も「無し」に入れる。
pub fn summarize(rows: &[Row], sessions: &[Session]) -> Summary {
    let labels_of = sessions;
    let labels: HashMap<&str, &HashMap<String, String>> = sessions
        .iter()
        .map(|a| (a.id.as_str(), &a.labels))
        .collect();
    let mut sessions = BTreeSet::new();
    let mut total = Total::default();
    let mut roles: BTreeMap<Option<&str>, RoleSum> = BTreeMap::new();
    let mut subjects: BTreeMap<Option<&str>, SubjectSum> = BTreeMap::new();
    for row in rows {
        let id = row.session_id.as_str();
        let label = |key: &str| labels.get(id).and_then(|l| l.get(key)).map(String::as_str);
        sessions.insert(id);
        total.api_request_count = total
            .api_request_count
            .saturating_add(row.api_request_count);
        total.cost = total.cost.saturating_add(row.cost);

        let role = roles.entry(label(ROLE)).or_default();
        role.sessions.insert(id);
        let subject = subjects
            .entry(label(SUBJECT).or_else(|| label(KEY)))
            .or_default();
        subject.sessions.insert(id);
        subject.api_request_count = subject
            .api_request_count
            .saturating_add(row.api_request_count);
        subject.cost = subject.cost.saturating_add(row.cost);

        if row.helper() {
            total.helper_requests = total.helper_requests.saturating_add(row.api_request_count);
            total.helper_cost = total.helper_cost.saturating_add(row.cost);
            role.helper_cost = role.helper_cost.saturating_add(row.cost);
            continue;
        }
        // total input tokens の数は、main の API リクエストだけ。
        role.api_request_count = role.api_request_count.saturating_add(row.api_request_count);
        role.cost = role.cost.saturating_add(row.cost);
        role.peak_total_input_tokens = role
            .peak_total_input_tokens
            .max(row.peak_total_input_tokens);
        subject.peak_total_input_tokens = subject
            .peak_total_input_tokens
            .max(row.peak_total_input_tokens);
        for b in row
            .buckets
            .iter()
            .filter(|b| (0..=LAST_BUCKET).contains(&b.bucket))
        {
            let sum = role.buckets.entry(b.bucket).or_default();
            sum.0 = sum.0.saturating_add(b.api_request_count);
            sum.1 = sum.1.saturating_add(b.cost);
        }
    }
    total.sessions = sessions.len();

    let mut roles: Vec<Role> = roles
        .into_iter()
        .map(|(name, sum)| {
            let add = |from: i32| {
                sum.buckets
                    .range(from..)
                    .fold((0i64, 0i64), |(api_request_count, cost), (_, b)| {
                        (
                            api_request_count.saturating_add(b.0),
                            cost.saturating_add(b.1),
                        )
                    })
            };
            let (bucket_requests, bucket_cost) = add(0);
            let (over_requests, over_cost) = add(OVER_BUCKET);
            Role {
                name: name.map(str::to_owned),
                sessions: sum.sessions.len(),
                api_request_count: sum.api_request_count,
                cost: sum.cost,
                median: quantile(&sum.buckets, 1, 2),
                p90: quantile(&sum.buckets, 9, 10),
                peak_total_input_tokens: sum.peak_total_input_tokens,
                bucket_requests,
                bucket_cost,
                over_requests,
                over_cost,
                helper_cost: sum.helper_cost,
            }
        })
        .collect();
    by_cost(&mut roles, |r| r.cost, |r| &r.name);
    let mut subjects: Vec<Subject> = subjects
        .into_iter()
        .map(|(name, sum)| Subject {
            name: name.map(str::to_owned),
            sessions: sum.sessions.len(),
            api_request_count: sum.api_request_count,
            cost: sum.cost,
            peak_total_input_tokens: sum.peak_total_input_tokens,
        })
        .collect();
    by_cost(&mut subjects, |s| s.cost, |s| &s.name);
    Summary {
        total,
        roles,
        subjects,
        long: long::summarize(rows, labels_of),
    }
}

/// 行の、時（`to_at` を時の初めに切り下げた時刻）。
/// 行の時（`to_at` を時の初めに切り下げた時刻）。
pub(crate) fn hour(row: &Row) -> i64 {
    row.to_at - row.to_at.rem_euclid(HOUR)
}

/// 時 1 つの、リクエストの数と額（main と subagent の計）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hour {
    /// 時の初め。
    pub at: i64,
    pub total: Cell,
}

/// 時ごとの、リクエストの数と額（時の順）。行の無い時は入れない。
pub fn by_hour(rows: &[Row]) -> Vec<Hour> {
    let mut hours: BTreeMap<i64, Cell> = BTreeMap::new();
    for row in rows {
        hours.entry(hour(row)).or_default().add(row);
    }
    hours
        .into_iter()
        .map(|(at, total)| Hour { at, total })
        .collect()
}

/// 時 1 つの、main の API リクエストの、最大の total input tokens。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peak {
    /// 時の初め。
    pub at: i64,
    pub tokens: i64,
}

/// 時ごとの、最大の total input tokens（時の順）。main の API リクエストの無い時は入れない。
pub fn peaks(rows: &[Row]) -> Vec<Peak> {
    let mut hours: BTreeMap<i64, i64> = BTreeMap::new();
    for row in rows.iter().filter(|row| !row.helper()) {
        let tokens = hours.entry(hour(row)).or_default();
        *tokens = row.peak_total_input_tokens.max(*tokens);
    }
    hours
        .into_iter()
        .map(|(at, tokens)| Peak { at, tokens })
        .collect()
}

/// 図の区切り 1 つ（`from <= 時刻 < to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: i64,
    pub to: i64,
    pub total: Cell,
}

/// 期間を図の区切りに分け、時ごとの数を足す。区切りは、3 日までは 1 時間、14 日までは 6 時間、それより長ければ 1 日で、
/// 日本の日の境に揃える。行の無い区切りも、0 で入れる。
pub fn spans(window: Window, hours: &[Hour]) -> Vec<Span> {
    let step = span_hours(window) * HOUR;
    let shift = i64::from(OFFSET.whole_seconds()) * 1000;
    let mut hours = hours.iter().peekable();
    let mut spans = Vec::new();
    let mut from = window.from;
    while from < window.to {
        let next = from + step - (from + shift).rem_euclid(step);
        let mut span = Span {
            from,
            to: next.min(window.to),
            total: Cell::default(),
        };
        while let Some(hour) = hours.next_if(|hour| hour.at < span.to) {
            span.total.join(hour.total);
        }
        from = span.to;
        spans.push(span);
    }
    spans
}

/// 図の区切りの長さ（時間）。
pub fn span_hours(window: Window) -> i64 {
    match window.to - window.from {
        length if length <= 3 * 24 * HOUR => 1,
        length if length <= 14 * 24 * HOUR => 6,
        _ => 24,
    }
}

/// 時（`to_at` を時の初めに切り下げた時刻）ごとの、main の API リクエストの最大の total input tokens（時の順）。main の API リクエストの無い時は入れない。
pub fn context_by_hour(rows: &[Row]) -> Vec<(i64, i64)> {
    let mut hours: BTreeMap<i64, i64> = BTreeMap::new();
    for row in rows.iter().filter(|r| !r.helper()) {
        let hour = hour(row);
        let max = hours.entry(hour).or_default();
        *max = (*max).max(row.peak_total_input_tokens);
    }
    hours.into_iter().collect()
}

/// セッションごとの、時（`to_at` を時の初めに切り下げた時刻）ごとの額（main と subagent の計。時の順）。行の `from_at`〜`to_at` は
/// その行の最初と最後の API リクエストの時刻で、時の境ではないので、刻みには使わない。
pub fn cost_by_hour(rows: &[Row]) -> BTreeMap<String, Vec<(i64, i64)>> {
    let mut sessions: BTreeMap<String, BTreeMap<i64, i64>> = BTreeMap::new();
    for row in rows {
        let hour = hour(row);
        let cost = sessions
            .entry(row.session_id.clone())
            .or_default()
            .entry(hour)
            .or_default();
        *cost = cost.saturating_add(row.cost);
    }
    sessions
        .into_iter()
        .map(|(id, hours)| (id, hours.into_iter().collect()))
        .collect()
}

/// 行列の地の色の段の境（升の額の、全体の額に対する比の %。下の端）。`[0]` 以上は段 3、`[1]` 以上は段 2、0 より大きければ段 1。
pub const HEAT: [i64; 2] = [10, 1];

/// 行列の升 1 つ（リクエストの数と額。額は 100 万分の 1 ドル）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    pub api_request_count: i64,
    pub cost: i64,
}

/// 行列の行。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixRow {
    /// 上の組は役割の名（ラベル `tpm.role`。無ければ無い）、下の組は agent type の名。
    pub name: Option<String>,
    /// 列（[`Matrix::models`]）の順の升。その行に、その model の行が無ければ無い。
    pub cells: Vec<Option<Cell>>,
    /// 行の計。
    pub total: Cell,
    /// 上の組だけ: その行の main の API リクエストを持つセッションの、effort ごとの数（セッションの多い順、同じなら名の順）。途中で effort を替えたセッションは、どちらにも数え、effort の分からないセッションは数えない。
    pub efforts: Vec<(String, usize)>,
    /// 上の組だけ: その行の main の API リクエストを持つセッションの数（effort の分からないセッションも入れる）。下の組は 0。
    pub sessions: usize,
}

/// 「役割（main）と agent type」×「model」の行列。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Matrix {
    /// 列: model の名と、その列の計（main と subagent）。列の額の大きい順、同じなら名の順。
    pub models: Vec<(String, Cell)>,
    /// 上の組: main の API リクエストを、役割ごとに（役割ごとの表と同じ並び: main の額の大きい順・同じなら名の順・「無し」は後ろ）。
    pub roles: Vec<MatrixRow>,
    /// 下の組: subagent のリクエストを、agent type ごとに（役割では分けない。額の大きい順・同じなら名の順）。
    pub helpers: Vec<MatrixRow>,
    /// 全体の計。
    pub total: Cell,
}

/// 升の地の色の段（1〜3）。全体の額が 0 か、升の額が 0 なら無い。
pub fn heat(cost: i64, whole: i64) -> Option<u8> {
    if whole <= 0 || cost <= 0 {
        return None;
    }
    // 比（%）と境を、割らずに比べる（cost × 100 ≥ whole × 境）。i128 なので溢れない。
    let part = i128::from(cost) * 100;
    let at = |percent: i64| i128::from(whole) * i128::from(percent);
    Some(if part >= at(HEAT[0]) {
        3
    } else if part >= at(HEAT[1]) {
        2
    } else {
        1
    })
}

/// 行とセッションと、セッションの id ごとの最新の effort から、行列を作る。`sessions` に無いセッションの行は、役割「無し」に入れる。
/// effort は、行に記録された値を先に使い、無い行だけ、セッションの最新の値で補う。
pub fn by_model(rows: &[Row], sessions: &[Session], efforts: &HashMap<String, String>) -> Matrix {
    let labels: HashMap<&str, &HashMap<String, String>> = sessions
        .iter()
        .map(|a| (a.id.as_str(), &a.labels))
        .collect();
    let mut total = Cell::default();
    let mut columns: BTreeMap<&str, Cell> = BTreeMap::new();
    let mut roles: BTreeMap<Option<&str>, LineSum> = BTreeMap::new();
    let mut helpers: BTreeMap<&str, LineSum> = BTreeMap::new();
    for row in rows {
        total.add(row);
        columns.entry(row.model.as_str()).or_default().add(row);
        let line = match &row.agent {
            Some(agent) => helpers.entry(agent.as_str()).or_default(),
            None => {
                let role = labels
                    .get(row.session_id.as_str())
                    .and_then(|l| l.get(ROLE))
                    .map(String::as_str);
                let line = roles.entry(role).or_default();
                line.sessions.insert(row.session_id.as_str());
                let effort = row.effort.as_ref().or_else(|| efforts.get(&row.session_id));
                if let Some(effort) = effort {
                    let sessions = line.efforts.entry(effort).or_default();
                    sessions.insert(row.session_id.as_str());
                }
                line
            }
        };
        line.total.add(row);
        line.cells.entry(row.model.as_str()).or_default().add(row);
    }

    let mut models: Vec<(String, Cell)> = columns
        .into_iter()
        .map(|(model, cell)| (model.to_owned(), cell))
        .collect();
    // 額の大きい順、同じなら名の順（BTreeMap の順を、並べ替えで崩さない）。
    models.sort_by_key(|a| std::cmp::Reverse(a.1.cost));
    let order: Vec<&str> = models.iter().map(|(m, _)| m.as_str()).collect();
    let line = |name: Option<&str>, sum: LineSum, efforts: Vec<(String, usize)>| MatrixRow {
        name: name.map(str::to_owned),
        cells: order.iter().map(|m| sum.cells.get(m).copied()).collect(),
        total: sum.total,
        sessions: sum.sessions.len(),
        efforts,
    };

    let mut role_rows: Vec<MatrixRow> = roles
        .into_iter()
        .map(|(name, sum)| {
            let efforts = count_efforts(&sum.efforts);
            line(name, sum, efforts)
        })
        .collect();
    by_cost(&mut role_rows, |r| r.total.cost, |r| &r.name);
    let mut helper_rows: Vec<MatrixRow> = helpers
        .into_iter()
        .map(|(name, sum)| line(Some(name), sum, Vec::new()))
        .collect();
    by_cost(&mut helper_rows, |r| r.total.cost, |r| &r.name);
    Matrix {
        models,
        roles: role_rows,
        helpers: helper_rows,
        total,
    }
}

impl Cell {
    fn add(&mut self, row: &Row) {
        self.join(Self {
            api_request_count: row.api_request_count,
            cost: row.cost,
        });
    }

    fn join(&mut self, other: Self) {
        self.api_request_count = self
            .api_request_count
            .saturating_add(other.api_request_count);
        self.cost = self.cost.saturating_add(other.cost);
    }
}

/// 行列の行 1 つに足していく物。
#[derive(Default)]
struct LineSum<'a> {
    /// model ごとの升。
    cells: BTreeMap<&'a str, Cell>,
    total: Cell,
    /// 行のリクエストを持つセッションと、その effort ごとの分け（上の組だけ使う）。
    sessions: BTreeSet<&'a str>,
    efforts: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

/// effort ごとのセッションの数（セッションの多い順、同じなら名の順）。
fn count_efforts(efforts: &BTreeMap<&str, BTreeSet<&str>>) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = efforts
        .iter()
        .map(|(effort, sessions)| ((*effort).to_owned(), sessions.len()))
        .collect();
    // 安定な並べ替えなので、同じ数の間は名の順のまま。
    out.sort_by_key(|a| std::cmp::Reverse(a.1));
    out
}
