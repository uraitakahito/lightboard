//! `GET /api/four-keys?recorded=true`: Four Keys（開発の 4 つの数）。four-keys の答えと、castlist の使用量の額を、core の計算
//! （[`lightboard_core::four_keys`]）でまとめて返す。
//!
//! 窓を 1 度だけ決め、並べて聞く。聞けない所が在っても 200 で返し、その所にだけ訳を入れる。four-keys に聞く先の設定が
//! 無ければ、どこにも聞かない。
use std::sync::Arc;

use aws_smithy_types::DateTime;
use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use four_keys_client::operation::get_metrics::GetMetricsOutput;
use lightboard_core::clock;
use lightboard_core::four_keys::{
    self, Change, Cost, CostGap, FourKeys, Gap, Incident, Levels, Metrics, Numbers, Repo, Report,
};
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use time::OffsetDateTime;

use crate::errors::Refusal;
use crate::params::Params;
use crate::upstream::castlist::UsageRows;
use crate::upstream::{Failure, Upstream, Upstreams};

pub async fn four_keys(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<FourKeys>, Refusal> {
    let recorded = Params::read(&uri, &[], &["recorded"])?.flag("recorded")?;
    let now = clock::millis(OffsetDateTime::now_utc());
    let window = four_keys::window(now);
    let report = match &upstreams.four_keys {
        Some(upstream) => Some(read(&upstreams, upstream, window, now, recorded).await),
        None => None,
    };
    Ok(Json(FourKeys {
        window,
        recorded,
        report,
    }))
}

async fn read(
    upstreams: &Upstreams,
    four_keys: &Upstream<four_keys_client::Client>,
    window: Window,
    now: i64,
    recorded: bool,
) -> Report {
    // 推し量りも含めて出す時だけ、差を取る相手（記した物だけの答え）を聞く。
    let other = async {
        match recorded {
            true => None,
            false => Some(four_keys.metrics(window, true).await),
        }
    };
    let wider = Window {
        from: four_keys::changes_from(window),
        ..window
    };
    let (shown, other, changes, incidents, gaps, states, usage) = tokio::join!(
        four_keys.metrics(window, recorded),
        other,
        four_keys.changes(wider),
        four_keys.open_incidents(),
        four_keys.gaps(),
        four_keys.sync_states(),
        upstreams.castlist.usage(window, &[]),
    );
    let why = |e: Failure| e.refusal(four_keys.name).why;
    let (other, inferred_unread) = split(other.transpose().map_err(why));
    let (changes, lead_time_unread) = split(changes.map(Some).map_err(why));
    let (usage, usage_unread) = split(
        usage
            .map(Some)
            .map_err(|e| e.refusal(upstreams.castlist.name).why),
    );
    let cost_gap = usage_unread.map(CostGap::Unread).or_else(|| {
        let usage = usage.as_ref()?;
        Some(CostGap::Cut {
            cut: usage.cut?,
            read: usage.rows.len(),
        })
    });
    let other = other.map(repos);
    let changes: Option<Vec<Change>> = changes.map(|out| {
        let change = |c: four_keys_client::types::ChangeLead| Change {
            deployed_at: c.deployed_at.map(millis),
            lead_time: c.lead_time_hours,
            bot: c.is_bot,
        };
        out.changes.into_iter().map(change).collect()
    });
    let costs = usage.map(costs);
    Report {
        metrics: Section::from(shown.map_err(why)).map(|shown| {
            let shown = repos(shown);
            Metrics {
                weeks: four_keys::weeks(
                    window,
                    now,
                    &shown,
                    other.as_deref(),
                    changes.as_deref(),
                    costs.as_deref(),
                ),
                repos: four_keys::repos(&shown, other.as_deref()),
            }
        }),
        inferred_unread,
        lead_time_unread,
        cost_gap,
        incidents: Section::from(incidents.map_err(why)).map(|out| {
            let incident = |i: four_keys_client::types::Incident| Incident {
                repo: i.repo,
                title: i.title,
                started_at: millis(i.started_at),
            };
            out.incidents.into_iter().map(incident).collect()
        }),
        gaps: Section::from(gaps.map_err(why)).map(|out| {
            let gap = |g: four_keys_client::types::Gap| Gap {
                repo: g.repo,
                kind: g.kind,
                what: g.what,
                at: millis(g.at),
            };
            out.gaps.into_iter().map(gap).collect()
        }),
        synced: Section::from(states.map_err(why)).map(|states| four_keys::synced(&states)),
    }
}

/// 読めた物と、読めなかった訳に分ける。
fn split<T>(answer: Result<Option<T>, Text>) -> (Option<T>, Option<Text>) {
    match answer {
        Ok(answer) => (answer, None),
        Err(why) => (None, Some(why)),
    }
}

fn millis(at: DateTime) -> i64 {
    at.to_millis().unwrap_or_default()
}

fn costs(usage: UsageRows) -> Vec<Cost> {
    let cost = |(_, row): (String, castlist_client::types::Usage)| Cost {
        to_at: millis(row.to_at),
        cost: row.cost_micro_usd,
    };
    usage.rows.into_iter().map(cost).collect()
}

fn repos(output: GetMetricsOutput) -> Vec<Repo> {
    let repo = |r: four_keys_client::types::RepoNumbers| Repo {
        name: r.repo,
        weeks: r
            .weeks
            .into_iter()
            .map(|week| (week.monday, numbers(&week.numbers)))
            .collect(),
        total: numbers(&r.total),
        levels: Levels {
            deployment_frequency: r.levels.deployment_frequency,
            lead_time: r.levels.lead_time,
            change_failure_rate: r.levels.change_failure_rate,
            recovery_time: r.levels.recovery_time,
        },
    };
    output.repos.into_iter().map(repo).collect()
}

fn numbers(n: &four_keys_client::types::Numbers) -> Numbers {
    Numbers {
        deployments: n.deployments.into(),
        failed: n.failed_deployments.into(),
        inferred_failed: n.inferred_failed_deployments.into(),
        lead_time: n.lead_time_median_hours,
        recoveries: n.recoveries.into(),
        recovery: n.recovery_median_hours,
    }
}
