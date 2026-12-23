//! Four Keys（開発の 4 つの数: デプロイの頻度・変更のリードタイム・変更障害率・復元時間）。`GET /api/four-keys` の答えと、
//! その計算。時刻は UNIX のミリ秒。
//!
//! - **窓**（[`window`]）: 今の週（ISO の週。UTC の月曜 0 時から）を含む直近 [`WEEKS`] 週。1 度だけ決めて、どの問いにも同じ物を
//!   渡す（読む間に月曜 0 時をまたいでも、ずれない）。変更の問いだけは、始めを [`changes_from`] に広げる。
//! - **週の数**（[`weeks`]）は、repo の和。変更障害率は、足した障害 ÷ 足したデプロイで出し直す。リードタイムの中央は repo を
//!   またいで足せないので、その週にデプロイした変更の中央を取る（bot の変更と、まだデプロイしていない変更は除く）。復元時間は、
//!   同じ訳で週の数に出さない。
//! - **推し量りのデプロイ**: four-keys の答えは推し量りの障害の数しか持たないので、既定の答えと、記した物だけの答えの差を取る。
//! - **週の額**: castlist の使用量の行の額を、行の終わりの時刻の週に足す。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::clock;
use crate::period::Window;
use crate::section::Section;
use crate::text::Text;
use crate::usage::Cut;

/// 窓の週の数（今の週を含む）。
pub const WEEKS: i64 = 4;

const DAY: i64 = 86_400_000;

/// 1 週（ミリ秒）。
pub const WEEK: i64 = 7 * DAY;

/// 今の時刻から窓を決める（今の週の月曜 0 時の 3 週前から、次の月曜 0 時まで）。
pub fn window(now: i64) -> Window {
    // UNIX の時の初め（1970-01-01）は木曜なので、初めの月曜 0 時は 4 日後。
    const FIRST_MONDAY: i64 = 4 * DAY;
    let monday = now - (now - FIRST_MONDAY).rem_euclid(WEEK);
    Window {
        from: monday - (WEEKS - 1) * WEEK,
        to: monday + WEEK,
    }
}

/// 変更を聞く始め。変更は merge の時で切られるので、窓の前に merge して初めの週にデプロイした物も読むように、4 週広げる。
pub fn changes_from(window: Window) -> i64 {
    window.from - 4 * WEEK
}

/// 週の初めの時刻の、ISO の週の名（`2026-W49`）。
pub fn week_name(monday: i64) -> String {
    let (year, week, _) = clock::at(monday).to_iso_week_date();
    format!("{year}-W{week:02}")
}

/// `GET /api/four-keys` の答え。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FourKeys {
    pub window: Window,
    /// 記した物だけを数えたか（でなければ、推し量りも含む）。
    pub recorded: bool,
    /// 読んだ物。four-keys に聞く先の設定が無ければ無い。
    pub report: Option<Report>,
}

/// 読んだ物。聞けなかった所は、所ごとに訳を持つ。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub metrics: Section<Metrics>,
    /// 推し量りのデプロイの数を出せない訳。
    pub inferred_unread: Option<Text>,
    /// 週のリードタイムを出せない訳。
    pub lead_time_unread: Option<Text>,
    /// 週の額を出せないか、一部しか足していない訳。
    pub cost_gap: Option<CostGap>,
    pub incidents: Section<Vec<Incident>>,
    pub gaps: Section<Vec<Gap>>,
    pub synced: Section<Synced>,
}

/// 週ごとの数と、repo ごとの数。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub weeks: Vec<Week>,
    pub repos: Vec<RepoRow>,
}

/// 週の額の欠け。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CostGap {
    /// 聞けなかった。
    Unread(Text),
    /// 途中で止めた（額は、読んだ `read` 行の分）。
    Cut { cut: Cut, read: usize },
}

/// 開いている障害。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incident {
    pub repo: String,
    pub title: String,
    pub started_at: i64,
}

/// 記し忘れの候補。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub repo: String,
    /// 種類（four-keys の答えの字: `fix-without-incident`・`open-too-long`・`unknown-version`）。
    pub kind: String,
    /// 版か digest。
    pub what: Option<String>,
    pub at: i64,
}

/// four-keys の数（週 1 つか、窓の全体）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Numbers {
    pub deployments: i64,
    /// 障害が結ばれたデプロイ（推し量りの障害も含む）。
    pub failed: i64,
    /// `failed` のうち、推し量りの障害だけが結ばれた物。
    pub inferred_failed: i64,
    /// リードタイムの中央（時間）。
    pub lead_time: Option<f64>,
    /// 閉じた障害の数と、復元時間の中央（時間）。
    pub recoveries: i64,
    pub recovery: Option<f64>,
}

/// 窓の全体の段（DORA 2023。four-keys の答えの字: `elite`・`high`・`medium`・`low`）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Levels {
    pub deployment_frequency: Option<String>,
    pub lead_time: Option<String>,
    pub change_failure_rate: Option<String>,
    pub recovery_time: Option<String>,
}

/// four-keys の、repo 1 つの数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repo {
    /// `owner/name`。
    pub name: String,
    /// 週の初めの日の字（`2026-11-30`）と、その週の数。
    pub weeks: Vec<(String, Numbers)>,
    pub total: Numbers,
    pub levels: Levels,
}

/// merge した変更。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// その変更を含むデプロイの時（まだなら無い）。
    pub deployed_at: Option<i64>,
    /// リードタイム（時間）。
    pub lead_time: Option<f64>,
    pub bot: bool,
}

/// 使用量の行の、終わりの時刻と額（100 万分の 1 ドル）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub to_at: i64,
    pub cost: i64,
}

/// 週 1 つの数（repo の和）。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    /// 週の初め（UTC の月曜 0 時）と、ISO の週の名（`2026-W49`）。
    pub monday: i64,
    pub name: String,
    /// 今の週（途中）。
    pub current: bool,
    pub deployments: i64,
    /// そのうち推し量りのデプロイ。記した物だけを出す時と、差を取れない時は無い。
    pub inferred: Option<i64>,
    pub failed: i64,
    pub inferred_failed: i64,
    /// 障害 ÷ デプロイ（0〜1）。デプロイが無ければ無い。
    pub failure_rate: Option<f64>,
    /// その週にデプロイした変更の、リードタイムの中央（時間）。
    pub lead_time: Option<f64>,
    /// 額（100 万分の 1 ドル）。
    pub cost: Option<i64>,
}

/// repo 1 つの、窓の全体の数。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoRow {
    /// `owner/name`。
    pub name: String,
    pub deployments: i64,
    /// [`Week::inferred`] と同じ。
    pub inferred: Option<i64>,
    pub lead_time: Option<f64>,
    pub failure_rate: Option<f64>,
    pub inferred_failed: i64,
    /// 復元時間の中央（時間）。閉じた障害が無ければ無い。
    pub recovery: Option<f64>,
    pub levels: Levels,
}

/// 週ごとの数。`shown` は出す答え、`recorded` は推し量りの差を取る相手（記した物だけの答え）。答えに無い週は 0 とする。
pub fn weeks(
    window: Window,
    now: i64,
    shown: &[Repo],
    recorded: Option<&[Repo]>,
    changes: Option<&[Change]>,
    costs: Option<&[Cost]>,
) -> Vec<Week> {
    let recorded: Option<HashMap<&str, &Repo>> =
        recorded.map(|repos| repos.iter().map(|r| (r.name.as_str(), r)).collect());
    (0..WEEKS)
        .map(|n| {
            let monday = window.from + n * WEEK;
            let week = monday..monday + WEEK;
            let day = clock::iso(monday)[..10].to_owned();
            let numbers = |repo: &Repo| {
                let found = repo.weeks.iter().find(|(monday, _)| *monday == day);
                found.map(|(_, n)| n.clone()).unwrap_or_default()
            };
            let mut sum = Week {
                monday,
                name: week_name(monday),
                current: week.contains(&now),
                deployments: 0,
                inferred: recorded.as_ref().map(|_| 0),
                failed: 0,
                inferred_failed: 0,
                failure_rate: None,
                lead_time: changes.and_then(|changes| {
                    let deployed = changes
                        .iter()
                        .filter(|c| !c.bot && c.deployed_at.is_some_and(|at| week.contains(&at)));
                    median(deployed.filter_map(|c| c.lead_time).collect())
                }),
                cost: costs.map(|costs| {
                    let ended = costs.iter().filter(|c| week.contains(&c.to_at));
                    ended.map(|c| c.cost).sum()
                }),
            };
            for repo in shown {
                let shown = numbers(repo);
                sum.deployments += shown.deployments;
                sum.failed += shown.failed;
                sum.inferred_failed += shown.inferred_failed;
                if let (Some(sum), Some(recorded)) = (sum.inferred.as_mut(), &recorded) {
                    let kept = recorded.get(repo.name.as_str());
                    let kept = kept.map_or(0, |repo| numbers(repo).deployments);
                    *sum += inferred(shown.deployments, kept);
                }
            }
            sum.failure_rate = rate(sum.failed, sum.deployments);
            sum
        })
        .collect()
}

/// repo ごとの数（デプロイの多い順、同じなら名の順）。引数は [`weeks`] と同じ。
pub fn repos(shown: &[Repo], recorded: Option<&[Repo]>) -> Vec<RepoRow> {
    let recorded: Option<HashMap<&str, i64>> = recorded.map(|repos| {
        let deployments = repos.iter().map(|r| (r.name.as_str(), r.total.deployments));
        deployments.collect()
    });
    let mut rows: Vec<RepoRow> = shown
        .iter()
        .map(|repo| RepoRow {
            name: repo.name.clone(),
            deployments: repo.total.deployments,
            inferred: recorded.as_ref().map(|recorded| {
                let kept = recorded.get(repo.name.as_str()).copied().unwrap_or(0);
                inferred(repo.total.deployments, kept)
            }),
            lead_time: repo.total.lead_time,
            failure_rate: rate(repo.total.failed, repo.total.deployments),
            inferred_failed: repo.total.inferred_failed,
            recovery: repo.total.recovery.filter(|_| repo.total.recoveries > 0),
            levels: repo.levels.clone(),
        })
        .collect();
    rows.sort_by(|a, b| (b.deployments, &a.name).cmp(&(a.deployments, &b.name)));
    rows
}

/// 推し量りのデプロイ（既定 − 記した物だけ）。2 つの答えは別の問いなので、間に記録が増えると負になる。その時は 0。
pub fn inferred(default: i64, recorded: i64) -> i64 {
    (default - recorded).max(0)
}

/// 障害 ÷ デプロイ。デプロイが無ければ無い。
pub fn rate(failed: i64, deployments: i64) -> Option<f64> {
    (deployments > 0).then(|| failed as f64 / deployments as f64)
}

/// 中央（数が偶数なら、真ん中の 2 つの平均）。無ければ無い。
pub fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(values[n / 2]),
        _ => Some(f64::midpoint(values[n / 2 - 1], values[n / 2])),
    }
}

/// 取り込みの今。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    /// 変更の取り込みの終わりのうち、いちばん古い物と、その repo。
    pub oldest: Option<(i64, String)>,
    /// 変更の取り込みの記録の無い repo。
    pub never: Vec<String>,
}

/// repo ごとの取り込みの回（種類と、終わりの時刻）から、[`Synced`] を引く。見るのは、変更（`changes`）の回だけ。
pub fn synced(states: &[(String, Vec<(String, i64)>)]) -> Synced {
    let mut synced = Synced::default();
    for (repo, runs) in states {
        let changes = runs.iter().filter(|(kind, _)| kind == "changes");
        match changes.map(|(_, at)| *at).max() {
            None => synced.never.push(repo.clone()),
            Some(at) => {
                if synced
                    .oldest
                    .as_ref()
                    .is_none_or(|(oldest, _)| at < *oldest)
                {
                    synced.oldest = Some((at, repo.clone()));
                }
            }
        }
    }
    synced
}
