//! 長い入力の割増: model ごとの境（total input tokens）を越えたリクエスト。
//!
//! - 送り手が数えた欄（[`Row::long`]。castlist 6.4.0 から）の在る行は、その数と余分を足す。
//! - 欄の無い行（前の行）は、記録の段（[`BUCKET_WIDTH`] 刻み）から、境と倍の表（[`THRESHOLDS`]）で数える。1 つの行を両方では
//!   数えない。表と、それを使う計算は、この module に閉じる（欄の無い前の行が要らなくなったら、表を縮められるように）。
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use super::summary::{BUCKET_WIDTH, ROLE, Row, SUBJECT_LABELS, Session};

/// model の割増の決まり。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threshold {
    /// model の名（日付の付いた名 `<名>-<数字>` も、同じ model と見る）。
    pub model: &'static str,
    /// 割増の境（total input tokens がこれを越えると割増）。割増の無い model は無い。
    pub tokens: Option<i64>,
    /// 越えたと数える段の始め（段 n は n × 25,000 以上）。
    pub over_from: i32,
    /// 境をまたぐ段（越えたかどうか分からない）。
    pub straddle: Option<i32>,
    /// 余分 = 越えた段の額 × 分子 / 分母。倍が欄ごとに違って出せない model は無い。
    pub extra: Option<(i64, i64)>,
    /// 画面の「境と倍」の字の鍵。
    pub terms: &'static str,
}

/// 境と倍の表。
///
/// - `claude-haiku-5-5`: 入力が 100,000 tokens を越えると、どの欄も 5 倍（Anthropic の値段のページ
///   <https://platform.claude.com/docs/en/about-claude/pricing> の Long context pricing。2026-12-25 に見た）。段の端が境に
///   合うので、段 4 から上を越えたと数える。記録の段の額は roster が割増の値段で数えた物なので、余分は額 × 4/5（額 − 額/5）
///   （材料の調べで、castlist の記録を数え直して合った）。割増でない値段で数えた行には当たらない。
/// - `gpt-6.3-astra`: 入力が 272,000 tokens を越えると、入力と cache が 2 倍・出力が 1.5 倍（OpenAI の値段のページ
///   <https://developers.openai.com/api/docs/pricing>。2026-12-25 に材料の調べで見た）。倍が欄ごとに違い、記録は欄を分けない
///   ので、余分は出せない。段 10（250k〜275k）は境をまたぐ。
/// - そのほかの Claude（Opus 5.5・Opus 5.6・Sonnet 5.5・Sonnet 5.6・Fable 5.2）: 1M まで割増が無い（同じ Anthropic のページ）。
pub const THRESHOLDS: [Threshold; 7] = [
    Threshold {
        model: "claude-haiku-5-5",
        tokens: Some(100_000),
        over_from: 4,
        straddle: None,
        extra: Some((4, 5)),
        terms: "usage-long-terms-haiku",
    },
    Threshold {
        model: "gpt-6.3-astra",
        tokens: Some(272_000),
        over_from: 11,
        straddle: Some(10),
        extra: None,
        terms: "usage-long-terms-astra",
    },
    none("claude-opus-5-5"),
    none("claude-opus-5-6"),
    none("claude-sonnet-5-5"),
    none("claude-sonnet-5-6"),
    none("claude-fable-5-2"),
];

/// 割増の無い model の行。
const fn none(model: &'static str) -> Threshold {
    Threshold {
        model,
        tokens: None,
        over_from: i32::MAX,
        straddle: None,
        extra: None,
        terms: "",
    }
}

/// `model` の決まり。名が同じか、名のすぐ後が `-` と数字だけ（日付の付いた名）の時だけ当てる（`-mini` などの別の model には
/// 当てない）。表に無ければ無い（割増は分からない）。
pub fn threshold(model: &str) -> Option<&'static Threshold> {
    THRESHOLDS.iter().find(|threshold| {
        let rest = model.strip_prefix(threshold.model);
        rest.is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix('-').is_some_and(|date| {
                    !date.is_empty() && date.bytes().all(|b| b.is_ascii_digit())
                })
        })
    })
}

/// 節の全部。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Long {
    /// 境の在る model ごと（表の順）。
    pub models: Vec<Model>,
    /// 余分を出せる model の、agent type × 役割の束ね（余分の大きい順に 4 つまで）。
    pub payers: Vec<Payer>,
    /// 4 つより後の束ねの計（無ければ無い）。
    pub rest: Option<Payer>,
    /// 余分の大きい課題（3 つまで）。
    pub subjects: Vec<Payer>,
    /// 余分を出せない model の、役割 × CLI の束ね（越えた回だけ）。
    pub plain: Vec<Payer>,
    /// 期間にリクエストの在った、表に無い model（割増が分からない）。
    pub unknown: Vec<String>,
    /// 段から数えた行が在る（数が近い値。またぐ段と近い値の注を出す）。
    pub banded: bool,
}

/// 境の在る model 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub model: String,
    pub threshold: i64,
    /// 「境と倍」の字の鍵。
    pub terms: String,
    pub requests: i64,
    /// 越えた回。
    pub over: i64,
    /// 境をまたぐ段に入った回（越えたかどうか分からない）。
    pub straddle: i64,
    /// 余分（100 万分の 1 ドル）。どの行からも出せない model は無い。
    pub extra: Option<i64>,
    /// 余分を出せない行（倍が欄ごとに違う model の、段から数えた行）で、越えた回が在る（余分は、出せた行の分だけ）。
    pub extra_partial: bool,
    /// 最大の total input tokens。
    pub peak: i64,
}

impl Model {
    /// 最大が境の手前 1 段の内なら、境までの残り（tokens）。
    pub fn near(&self) -> Option<i64> {
        let left = self.threshold - self.peak;
        (0 < left && left <= BUCKET_WIDTH).then_some(left)
    }
}

/// 束ね 1 つ（名は、agent type・役割・課題・CLI の組み合わせを画面が書く）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payer {
    /// agent type（main の API リクエストなら無い）。
    pub agent: Option<String>,
    /// 役割（ラベル `tpm.role`）か、課題の名。無ければ無い。
    pub name: Option<String>,
    /// CLI の名（余分を出せない model の束ねだけ）。
    pub cli: Option<String>,
    pub extra: i64,
    pub over: i64,
}

/// 束ねの数。
const PAYERS: usize = 4;
const SUBJECTS: usize = 3;

/// 行から、節を数える。
pub fn summarize(rows: &[Row], sessions: &[Session]) -> Long {
    let of: HashMap<&str, &Session> = sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    let label = |row: &Row, key: &str| {
        let session = of.get(row.session_id.as_str())?;
        session.labels.get(key).map(String::as_str)
    };
    let mut models: BTreeMap<String, Model> = BTreeMap::new();
    let mut payers: BTreeMap<(Option<&str>, Option<&str>), Payer> = BTreeMap::new();
    let mut subjects: BTreeMap<Option<&str>, Payer> = BTreeMap::new();
    let mut plain: BTreeMap<(Option<&str>, Option<&str>), Payer> = BTreeMap::new();
    let mut unknown = BTreeSet::new();
    let mut banded = false;
    for row in rows {
        // 送り手が数えて、境を付けなかった行は、割増の無い model（「分からない」でもない）。
        if row.long.is_some() && row.long_threshold.is_none() {
            continue;
        }
        let rule = threshold(&row.model);
        let Some(rule) = rule else {
            // 表に無い model でも、送り手が境を付けて数えた行は数える。
            if row.long.is_none() {
                if row.api_request_count > 0 {
                    unknown.insert(row.model.clone());
                }
                continue;
            }
            count_row(
                row,
                None,
                &mut Counts {
                    models: &mut models,
                    payers: &mut payers,
                    subjects: &mut subjects,
                    plain: &mut plain,
                },
                &label,
                &of,
                &mut banded,
            );
            continue;
        };
        if rule.tokens.is_none() && row.long_threshold.is_none() {
            continue;
        }
        count_row(
            row,
            Some(rule),
            &mut Counts {
                models: &mut models,
                payers: &mut payers,
                subjects: &mut subjects,
                plain: &mut plain,
            },
            &label,
            &of,
            &mut banded,
        );
    }
    let mut payers: Vec<Payer> = payers
        .into_iter()
        .map(|((agent, name), payer)| Payer {
            agent: agent.map(str::to_owned),
            name: name.map(str::to_owned),
            ..payer
        })
        .filter(|payer| payer.extra > 0)
        .collect();
    largest_first(&mut payers);
    let rest = (payers.len() > PAYERS).then(|| {
        let rest = payers.split_off(PAYERS);
        let mut sum = Payer::default();
        rest.iter()
            .for_each(|payer| add(&mut sum, payer.extra, payer.over));
        sum
    });
    let mut subjects: Vec<Payer> = subjects
        .into_iter()
        .map(|(name, payer)| Payer {
            name: name.map(str::to_owned),
            ..payer
        })
        .filter(|payer| payer.extra > 0)
        .collect();
    largest_first(&mut subjects);
    subjects.truncate(SUBJECTS);
    let mut plain: Vec<Payer> = plain
        .into_iter()
        .map(|((name, cli), payer)| Payer {
            name: name.map(str::to_owned),
            cli: cli.map(str::to_owned),
            ..payer
        })
        .collect();
    plain.sort_by(|a, b| {
        b.over
            .cmp(&a.over)
            .then_with(|| (&a.name, &a.cli).cmp(&(&b.name, &b.cli)))
    });
    // 表の順（表に無い物は後ろに、名の順）。
    let mut models: Vec<Model> = models.into_values().collect();
    for model in &mut models {
        model.extra_partial &= model.extra.is_some();
    }
    let place = |m: &Model| {
        THRESHOLDS
            .iter()
            .position(|t| t.model == m.model)
            .unwrap_or(usize::MAX)
    };
    models.sort_by(|a, b| place(a).cmp(&place(b)).then_with(|| a.model.cmp(&b.model)));
    Long {
        models,
        payers,
        rest,
        subjects,
        plain,
        unknown: unknown.into_iter().collect(),
        banded,
    }
}

/// 数えて足す先。
struct Counts<'m, 'a> {
    models: &'m mut BTreeMap<String, Model>,
    payers: &'m mut BTreeMap<(Option<&'a str>, Option<&'a str>), Payer>,
    subjects: &'m mut BTreeMap<Option<&'a str>, Payer>,
    plain: &'m mut BTreeMap<(Option<&'a str>, Option<&'a str>), Payer>,
}

/// 行 1 つを数える。送り手の欄が在れば欄を、無ければ段から表（`rule`）で数える。
fn count_row<'a>(
    row: &'a Row,
    rule: Option<&'static Threshold>,
    to: &mut Counts<'_, 'a>,
    label: &impl Fn(&'a Row, &str) -> Option<&'a str>,
    of: &HashMap<&str, &'a Session>,
    banded: &mut bool,
) {
    // 境は、送り手の欄を先に使う。
    let Some(tokens) = row.long_threshold.or(rule.and_then(|rule| rule.tokens)) else {
        return;
    };
    let name = rule.map_or(row.model.as_str(), |rule| rule.model);
    let model = to.models.entry(name.to_owned()).or_insert_with(|| Model {
        model: name.to_owned(),
        threshold: tokens,
        terms: rule.map(|rule| rule.terms).unwrap_or_default().to_owned(),
        ..Model::default()
    });
    // 欄の境は、表の値より先（行の順に依らない）。
    if row.long_threshold.is_some() {
        model.threshold = tokens;
    }
    let (over, extra, straddle) = match (row.long, rule) {
        (Some(long), _) => (long.requests, Some(long.extra), 0),
        (None, Some(rule)) => {
            *banded = true;
            let over_buckets = row.buckets.iter().filter(|b| b.bucket >= rule.over_from);
            let (over, cost) = over_buckets.fold((0i64, 0i64), |(n, c), b| {
                (
                    n.saturating_add(b.api_request_count),
                    c.saturating_add(b.cost),
                )
            });
            let straddle = row
                .buckets
                .iter()
                .filter(|b| Some(b.bucket) == rule.straddle);
            let straddle = straddle.map(|b| b.api_request_count).sum();
            let extra = rule.extra.map(|(num, den)| cost.saturating_mul(num) / den);
            (over, extra, straddle)
        }
        (None, None) => return,
    };
    model.requests = model.requests.saturating_add(row.api_request_count);
    model.over = model.over.saturating_add(over);
    model.straddle = model.straddle.saturating_add(straddle);
    model.peak = model.peak.max(row.peak_total_input_tokens);
    let role = label(row, ROLE);
    match extra {
        Some(extra) => {
            model.extra = Some(model.extra.unwrap_or_default().saturating_add(extra));
            add(
                to.payers.entry((row.agent.as_deref(), role)).or_default(),
                extra,
                over,
            );
            let subject = SUBJECT_LABELS.iter().find_map(|key| label(row, key));
            add(to.subjects.entry(subject).or_default(), extra, over);
        }
        None => {
            // 余分を出せる行が 1 つも無ければ、後で外す（その時は「出せない」）。
            model.extra_partial |= over > 0;
            let cli = of
                .get(row.session_id.as_str())
                .and_then(|s| s.cli.as_deref());
            add(to.plain.entry((role, cli)).or_default(), 0, over);
        }
    }
}

fn add(payer: &mut Payer, extra: i64, over: i64) {
    payer.extra = payer.extra.saturating_add(extra);
    payer.over = payer.over.saturating_add(over);
}

/// 余分の大きい順（同じなら名の順）。
fn largest_first(payers: &mut [Payer]) {
    payers.sort_by(|a, b| {
        let names = |p: &Payer| (p.agent.clone(), p.name.clone());
        b.extra.cmp(&a.extra).then_with(|| names(a).cmp(&names(b)))
    });
}

/// 相関図のパネルに引く、割増の境の線 1 本。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub model: String,
    pub tokens: i64,
    /// 「境と倍」の字の鍵（表に無い model は空）。
    pub terms: String,
}

/// 相関図のパネルの、割増の分（セッション 1 つ）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    /// main の図に引く境（main に境の在る model の行が在る時。いくつも在れば表の順の初め）。
    pub main_line: Option<Line>,
    /// main で、割増のリクエストの在った時（時の初め）。
    pub main_hours: Vec<i64>,
    /// subagent の、境の在る model の行の時ごとの最大（subagent の図。無ければ図を出さない）。
    pub helper: Vec<super::summary::Peak>,
    pub helper_line: Option<Line>,
    pub helper_hours: Vec<i64>,
}

/// 行が割増のリクエストを持つか。欄の在る行は欄で、無い行は表の越えたと数える段にリクエストが在るかで決める（またぐ段は
/// 数えない）。
fn has_long(row: &Row, rule: Option<&Threshold>) -> bool {
    match (row.long, rule) {
        (Some(long), _) => long.requests > 0,
        (None, Some(rule)) => {
            let over = row.buckets.iter().filter(|b| b.bucket >= rule.over_from);
            over.map(|b| b.api_request_count).sum::<i64>() > 0
        }
        (None, None) => false,
    }
}

/// 行の境の線（欄の境を先に、無ければ表。割増の無い model と、分からない model には無い）。
fn line_of(row: &Row) -> Option<(usize, Line)> {
    if row.long.is_some() && row.long_threshold.is_none() {
        return None;
    }
    let rule = threshold(&row.model);
    let tokens = row.long_threshold.or(rule.and_then(|rule| rule.tokens))?;
    let place = rule.map_or(usize::MAX, |rule| {
        THRESHOLDS
            .iter()
            .position(|t| t.model == rule.model)
            .unwrap_or(usize::MAX)
    });
    let line = Line {
        model: rule.map_or_else(|| row.model.clone(), |rule| rule.model.to_owned()),
        tokens,
        terms: rule.map(|rule| rule.terms).unwrap_or_default().to_owned(),
    };
    Some((place, line))
}

/// セッション 1 つの行から、パネルの割増の分を作る。
pub fn panel(rows: &[Row]) -> Panel {
    let mut out = Panel::default();
    let mut lines: [Option<(usize, Line)>; 2] = [None, None];
    let mut hours: [BTreeSet<i64>; 2] = [BTreeSet::new(), BTreeSet::new()];
    let mut helper: BTreeMap<i64, i64> = BTreeMap::new();
    for row in rows {
        let Some((place, line)) = line_of(row) else {
            continue;
        };
        let side = usize::from(row.helper());
        // 表の順の初めの model。同じ model なら、欄の境を表の値より先にする（行の順に依らない）。
        let better =
            |(p, _): &(usize, Line)| place < *p || (place == *p && row.long_threshold.is_some());
        if lines[side].as_ref().is_none_or(better) {
            lines[side] = Some((place, line));
        }
        if has_long(row, threshold(&row.model)) {
            hours[side].insert(super::summary::hour(row));
        }
        if row.helper() {
            let peak = helper.entry(super::summary::hour(row)).or_default();
            *peak = row.peak_total_input_tokens.max(*peak);
        }
    }
    let [main_line, helper_line] = lines.map(|line| line.map(|(_, line)| line));
    let [main_hours, helper_hours] = hours.map(|hours| hours.into_iter().collect());
    out.main_line = main_line;
    out.main_hours = main_hours;
    out.helper_line = helper_line;
    out.helper_hours = helper_hours;
    out.helper = helper
        .into_iter()
        .map(|(at, tokens)| super::summary::Peak { at, tokens })
        .collect();
    out
}
