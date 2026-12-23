//! `GET /api/usage?label=…&from=…&to=…`: 使用量。castlist の行を期間の内でみな引き、core の計算（[`summary`]）でまとめて返す。
//!
//! - 期間は、時の境に揃えてから聞く（決め方と訳は [`period::align`]）。揃えた期間は、答えに載せる。
//! - 絞り込みの候補と、セッションの最新の effort は、同じ期間に稼働したセッションから引く。ラベルの絞りは付けない（絞っても
//!   候補が減らないように）。使用量の行と並べて聞き、引けなくても使用量は返す。
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use lightboard_core::period::{self, MAX_DAYS, Misfit, Window};
use lightboard_core::text::Text;
use lightboard_core::usage::labels::{self, Choices};
use lightboard_core::usage::{CANDIDATE_LIMIT, Efforts, Tables, Usage, summary};
use lightboard_core::{clock, usage};
use time::OffsetDateTime;

use crate::errors::Refusal;
use crate::params::{Params, invalid};
use crate::upstream::Upstreams;
use crate::upstream::castlist::UsageRows;

/// 絞り込みの候補を待つ長さ。使用量の数は候補が無くても決まるので、短く切る。
const CANDIDATE_TIMEOUT: Duration = Duration::from_secs(1);

pub async fn usage(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Usage>, Refusal> {
    let params = Params::read(&uri, &["label"], &["from", "to"])?;
    let labels = params.labels()?;
    let (from, to) = (params.time("from")?, params.time("to")?);
    let now = clock::millis(OffsetDateTime::now_utc());
    let window = period::align(from, to, now).map_err(misfit)?;
    let castlist = &upstreams.castlist;
    let (rows, (choices, efforts, by_session)) = tokio::join!(
        castlist.usage(window, &labels),
        candidates(&upstreams, window)
    );
    let rows = rows.map_err(|e| e.refusal(castlist.name))?;
    // 行は 5 万まで在りうるので、ほかの要求を待たせない糸でまとめる。
    let answer = tokio::task::spawn_blocking(move || Usage {
        window,
        defaulted: from.is_none() && to.is_none(),
        as_of: rows.as_of.to_millis().unwrap_or_default(),
        read: rows.rows.len(),
        cut: rows.cut,
        tables: tables(rows, &by_session),
        efforts,
        choices,
    })
    .await
    .map_err(|e| {
        // release の build は panic で process ごと止まるので、ここに来るのは手元と試験だけ。
        tracing::error!(error = %e, "使用量をまとめられない");
        Refusal::internal()
    })?;
    Ok(Json(answer))
}

/// 期間にできない訳（400）。
fn misfit(misfit: Misfit) -> Refusal {
    invalid(match misfit {
        Misfit::NotAfter => Text::new("period-not-after"),
        Misfit::TooLong => Text::new("period-too-long").with("days", MAX_DAYS),
        Misfit::StartsLater => Text::new("period-starts-later"),
    })
}

/// 絞り込みの候補と、セッションの id ごとの最新の effort。引けなければ、どちらも空。
async fn candidates(
    upstreams: &Upstreams,
    window: Window,
) -> (Choices, Efforts, HashMap<String, String>) {
    let asked = upstreams.castlist.active_sessions(window, CANDIDATE_LIMIT);
    let sessions = match tokio::time::timeout(CANDIDATE_TIMEOUT, asked).await {
        Ok(Ok(sessions)) => sessions,
        // 訳は、上流を呼ぶ所が記録に書いてある。
        Ok(Err(_)) => return (Choices::default(), Efforts::Unread, HashMap::new()),
        Err(_) => {
            tracing::warn!("使用量の絞り込みの候補を、時間内に引けない");
            return (Choices::default(), Efforts::Unread, HashMap::new());
        }
    };
    let choices = labels::choices(sessions.sessions.iter().map(|s| &s.labels));
    let efforts = if sessions.next_token.is_some() {
        Efforts::Partial
    } else {
        Efforts::All
    };
    let by_session = sessions
        .sessions
        .into_iter()
        .filter_map(|s| Some((s.id, s.effort?)))
        .collect();
    (choices, efforts, by_session)
}

/// 行をまとめる。行が 1 つも無ければ無い。
fn tables(read: UsageRows, efforts: &HashMap<String, String>) -> Option<Tables> {
    if read.rows.is_empty() {
        return None;
    }
    let rows: Vec<summary::Row> = read
        .rows
        .into_iter()
        .map(|(session_id, row)| summary::Row {
            session_id,
            from_at: row.from_at.to_millis().unwrap_or_default(),
            to_at: row.to_at.to_millis().unwrap_or_default(),
            model: row.model,
            agent: row.agent,
            api_request_count: row.api_request_count,
            cost: row.cost_micro_usd,
            peak_total_input_tokens: row.peak_total_input_tokens,
            buckets: row
                .buckets
                .into_iter()
                .map(|b| summary::Bucket {
                    bucket: b.bucket,
                    api_request_count: b.api_request_count,
                    cost: b.cost_micro_usd,
                })
                .collect(),
        })
        .collect();
    let sessions: Vec<summary::Session> = read
        .sessions
        .into_iter()
        .map(|s| summary::Session {
            id: s.id,
            labels: s.labels,
        })
        .collect();
    Some(usage::Tables {
        summary: summary::summarize(&rows, &sessions),
        matrix: summary::by_model(&rows, &sessions, efforts),
        hours: summary::by_hour(&rows),
    })
}
