//! 長い入力の割増: model ごとの境（total input tokens）を越えたリクエスト。記録の段（[`BUCKET_WIDTH`] 刻み）から数える。
//!
//! 境と倍の表（[`THRESHOLDS`]）と、それを使う計算は、この module に閉じる。castlist が行ごとに割増の数と余分を送るように
//! なったら（その欄の無い前の行のためだけに）、この表を縮められるように。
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
/// - `claude-haiku-5-5`: 入力が 100,000 tokens を越えると、どの欄も 5 倍（Anthropic の値段の頁
///   <https://platform.claude.com/docs/en/about-claude/pricing> の Long context pricing。2026-12-25 に見た）。段の端が境に
///   合うので、段 4 から上を越えたと数える。記録の段の額は roster が割増の値段で数えた物なので、余分は額 × 4/5（額 − 額/5）
///   （材料の調べで、castlist の記録を数え直して合った）。割増でない値段で数えた行には当たらない。
/// - `gpt-6.3-astra`: 入力が 272,000 tokens を越えると、入力と cache が 2 倍・出力が 1.5 倍（OpenAI の値段の頁
///   <https://developers.openai.com/api/docs/pricing>。2026-12-25 に材料の調べで見た）。倍が欄ごとに違い、記録は欄を分けない
///   ので、余分は出せない。段 10（250k〜275k）は境をまたぐ。
/// - そのほかの Claude（Opus 5.5・Opus 5.6・Sonnet 5.5・Sonnet 5.6・Fable 5.2）: 1M まで割増が無い（同じ Anthropic の頁）。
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
    /// 余分（100 万分の 1 ドル）。出せない model は無い。
    pub extra: Option<i64>,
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
    let mut models: BTreeMap<usize, Model> = BTreeMap::new();
    let mut payers: BTreeMap<(Option<&str>, Option<&str>), Payer> = BTreeMap::new();
    let mut subjects: BTreeMap<Option<&str>, Payer> = BTreeMap::new();
    let mut plain: BTreeMap<(Option<&str>, Option<&str>), Payer> = BTreeMap::new();
    let mut unknown = BTreeSet::new();
    for row in rows {
        let Some(rule) = threshold(&row.model) else {
            if row.api_request_count > 0 {
                unknown.insert(row.model.clone());
            }
            continue;
        };
        let Some(tokens) = rule.tokens else {
            continue;
        };
        let n = THRESHOLDS
            .iter()
            .position(|t| t.model == rule.model)
            .unwrap_or_default();
        let model = models.entry(n).or_insert_with(|| Model {
            model: rule.model.to_owned(),
            threshold: tokens,
            terms: rule.terms.to_owned(),
            extra: rule.extra.map(|_| 0),
            ..Model::default()
        });
        let over: Vec<_> = row
            .buckets
            .iter()
            .filter(|b| b.bucket >= rule.over_from)
            .collect();
        let over_requests: i64 = over.iter().map(|b| b.api_request_count).sum();
        let over_cost: i64 = over.iter().map(|b| b.cost).sum();
        let straddle: i64 = row
            .buckets
            .iter()
            .filter(|b| Some(b.bucket) == rule.straddle)
            .map(|b| b.api_request_count)
            .sum();
        model.requests = model.requests.saturating_add(row.api_request_count);
        model.over = model.over.saturating_add(over_requests);
        model.straddle = model.straddle.saturating_add(straddle);
        model.peak = model.peak.max(row.peak_total_input_tokens);
        let role = label(row, ROLE);
        match rule.extra {
            Some((num, den)) => {
                let extra = over_cost.saturating_mul(num) / den;
                model.extra = model.extra.map(|sum| sum.saturating_add(extra));
                let payer = payers.entry((row.agent.as_deref(), role)).or_default();
                add(payer, extra, over_requests);
                let subject = SUBJECT_LABELS.iter().find_map(|key| label(row, key));
                add(subjects.entry(subject).or_default(), extra, over_requests);
            }
            None => {
                let cli = of
                    .get(row.session_id.as_str())
                    .and_then(|s| s.cli.as_deref());
                let payer = plain.entry((role, cli)).or_default();
                add(payer, 0, over_requests);
            }
        }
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
    Long {
        models: models.into_values().collect(),
        payers,
        rest,
        subjects,
        plain,
        unknown: unknown.into_iter().collect(),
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
