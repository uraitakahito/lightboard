//! `GET /api/network/lanes?label=…&from=…&to=…`: 時系列の材料。castlist のセッション・線・使用量と、actions-stopwatch の記録を、
//! core の計算（[`lightboard_core::graph`]）でまとめて返す。
//!
//! - 引数は、画面の URL と同じ名。`session`・`task`（選んだ物）は、図には効かない。ただし期間が無く `session` が在れば、期間を
//!   そのセッションの稼働した間から決める。
//! - セッションと線を読めなければ誤り。額と CI は、読めなければ、その節に訳を入れて返す。
use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use castlist_client::operation::get_session::GetSessionOutput;
use castlist_client::types::{GraphNode, SessionRow};
use lightboard_core::clock;
use lightboard_core::graph::lanes::{Costs, Cut, Edge, Row, events_from};
use lightboard_core::graph::presence::Presence;
use lightboard_core::graph::{self, Graph, Source, ci};
use lightboard_core::period::{self, MAX_DAYS, Misfit, Window};
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::errors::Refusal;
use crate::params::{Params, invalid};
use crate::upstream::{Failure, Upstream, Upstreams, by, deadline, millis, slow};

/// 時系列の画面の引数。
pub(crate) const PARAMS: [&str; 5] = ["label", "from", "to", "session", "task"];

type Castlist = Upstream<castlist_client::Client>;

pub async fn lanes(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Graph>, Refusal> {
    let deadline = deadline();
    let params = Params::read(&uri, &[], &PARAMS)?;
    let label = params.labels()?.pop();
    let label = label.as_deref();
    let castlist = &upstreams.castlist;
    let now = clock::millis(OffsetDateTime::now_utc());
    let window = window(castlist, &params, now, deadline).await?;
    let (read, costs, ci) = tokio::join!(
        by(deadline, read(castlist, window, label)),
        costs(castlist, window, label, now, deadline),
        ci(&upstreams, window),
    );
    let read = read.map_err(|e| e.refusal(castlist.name))?;
    Ok(Json(graph::build(Source {
        window,
        now,
        as_of: read.as_of,
        rows: read.rows,
        edges: read.edges,
        truncated: read.truncated,
        costs: costs.into(),
        ci,
        org: upstreams.org.clone(),
    })))
}

async fn window(
    castlist: &Castlist,
    params: &Params,
    now: i64,
    deadline: Instant,
) -> Result<Window, Refusal> {
    let (from, to) = (params.time("from")?, params.time("to")?);
    if let (None, None, Some(id)) = (from, to, params.text("session")) {
        let session = by(deadline, castlist.session(&id)).await;
        if let Some(session) = session.map_err(|e| e.refusal(castlist.name))? {
            let start = entered(&session).unwrap_or(millis(session.received_at));
            let state = session.state;
            let end = state.exited_at.filter(|_| !state.present).map(millis);
            return Ok(graph::window_of(start, end, now));
        }
    }
    period_of(params, now)
}

/// 最初の登場。castlist の `enteredAt` は、分身で始まったセッションには無いので、出来事から取る。
pub(crate) fn entered(session: &GetSessionOutput) -> Option<i64> {
    let first = session
        .events
        .iter()
        .find(|event| Presence::of(&event.r#type, false) == Some(Presence::In));
    first.map(|event| millis(event.received_at))
}

/// 期間にできない訳。
pub(crate) fn misfit(misfit: Misfit) -> Text {
    match misfit {
        Misfit::NotAfter => Text::new("period-not-after"),
        Misfit::TooLong => Text::new("period-too-long").with("days", MAX_DAYS),
        Misfit::StartsLater => Text::new("period-starts-later"),
    }
}

/// 引数の期間（無ければ、いつもの長さ）。
pub(crate) fn period_of(params: &Params, now: i64) -> Result<Window, Refusal> {
    let window = graph::window(params.time("from")?, params.time("to")?, now);
    window.ok_or_else(|| invalid(misfit(Misfit::NotAfter)))
}

/// castlist から読んだ、セッションと線。
struct Read {
    as_of: i64,
    rows: Vec<Row>,
    edges: Vec<Edge>,
    truncated: bool,
}

async fn read(castlist: &Castlist, window: Window, label: Option<&str>) -> Result<Read, Failure> {
    let active = castlist.active(window, label).await?;
    let mut rows: Vec<Row> = active.rows.into_iter().map(row).collect();
    let wider = Window {
        from: events_from(&rows, window.from),
        ..window
    };
    let timeline = castlist.timeline(wider, label).await?;
    let mut presence: HashMap<String, Vec<(i64, Presence)>> = HashMap::new();
    for (id, event) in timeline.events {
        if let Some(turn) = Presence::of(&event.r#type, event.inferred) {
            let at = millis(event.received_at);
            presence.entry(id).or_default().push((at, turn));
        }
    }
    for row in &mut rows {
        row.presence = presence.remove(&row.id).unwrap_or_default();
    }
    // 人は、登場の出来事が無いと、稼働したセッションに入らない。線の端の点から足す。
    let human = |node: &GraphNode| node.kind == "human" && rows.iter().all(|r| r.id != node.id);
    let humans: Vec<Row> = timeline
        .nodes
        .into_iter()
        .filter(human)
        .map(person)
        .collect();
    rows.extend(humans);
    let edge = |link: castlist_client::types::Link| Edge {
        id: link.id,
        kind: link.r#type,
        from: link.from,
        to: link.to,
    };
    Ok(Read {
        as_of: millis(active.as_of),
        rows,
        edges: timeline.edges.into_iter().map(edge).collect(),
        truncated: active.truncated,
    })
}

pub(crate) fn row(row: SessionRow) -> Row {
    Row {
        id: row.id,
        name: row.name,
        kind: row.kind,
        labels: row.labels,
        model: row.model,
        effort: row.effort,
        present: row.present,
        inferred: row.inferred,
        received: millis(row.received_at),
        entered: row.first_entered_at.map(millis),
        exited: row.last_exited_at.map(millis),
        presence: Vec::new(),
        external_key: row.external_key,
    }
}

fn person(node: GraphNode) -> Row {
    let (model, effort) = node.current_settings.map(|s| (s.model, s.effort)).unzip();
    Row {
        id: node.id,
        name: node.name,
        kind: node.kind,
        model,
        effort,
        present: node.state.present,
        inferred: node.state.inferred,
        received: millis(node.received_at),
        entered: node.state.entered_at.map(millis),
        exited: node.state.exited_at.map(millis),
        ..Row::default()
    }
}

/// 額。読み切れなければ、欠けた額を見せずに、訳を返す。
async fn costs(
    castlist: &Castlist,
    window: Window,
    label: Option<&str>,
    now: i64,
    deadline: Instant,
) -> Result<Costs, Text> {
    let window = period::align(Some(window.from), Some(window.to), now).map_err(misfit)?;
    let labels: Vec<String> = label.map(str::to_owned).into_iter().collect();
    let read = by(deadline, castlist.usage(window, &labels)).await;
    let read = read.map_err(|e| e.refusal(castlist.name).why)?;
    match read.cut {
        Some(Cut::Rows) => return Err(Text::new("network-cost-rows")),
        Some(Cut::Time) => return Err(slow()),
        None => {}
    }
    let rows = read.rows.into_iter();
    let rows = rows.map(|(id, row)| (id, millis(row.to_at), row.cost_micro_usd));
    Ok(Costs::new(window, rows))
}

/// CI の記録。ラベルでは絞らない（run はラベルを持たない）。聞く先の設定が無ければ無い。
pub(crate) async fn ci(upstreams: &Upstreams, window: Window) -> Option<Section<ci::Source>> {
    let stopwatch = upstreams.actions_stopwatch.as_ref()?;
    let reading = stopwatch.read(window).await;
    let reading = match reading.map_err(|e| e.refusal(stopwatch.name).why) {
        Ok(reading) => reading,
        Err(why) => return Some(Section::Failed(why)),
    };
    let state = reading.state;
    let repo = |repo: actions_stopwatch_client::types::Repo| {
        // 記録の始まりが無いのは、測っていない repo。
        let since = Some(millis(repo.recorded_since?));
        let listing = state.repos.iter().find(|listing| listing.name == repo.name);
        Some(ci::Repo {
            until: listing.and_then(|l| l.listed_at).map(millis),
            since,
            failures: listing.map_or(0, |l| l.failures),
            name: repo.name,
        })
    };
    Some(Section::Ready(ci::Source {
        state: match state.state.as_str() {
            "running" => ci::State::Running,
            "waiting" => ci::State::Waiting,
            // 知らない語も。動いているとは言い切れない。
            _ => ci::State::Stopped,
        },
        state_since: state.since.map(millis),
        resumes: state.resumes_at.map(millis),
        repos: reading.repos.into_iter().filter_map(repo).collect(),
        runs: reading.attempts.timelines.into_iter().map(run).collect(),
        truncated: reading.attempts.truncated,
    }))
}

fn run(run: actions_stopwatch_client::types::RunTimeline) -> ci::Run {
    let spans = |spans: Vec<actions_stopwatch_client::types::Span>| {
        let open = spans
            .into_iter()
            .map(|s| (millis(s.start), s.end.map(millis)));
        open.collect()
    };
    ci::Run {
        repo: run.repo,
        run: run.run_id,
        attempt: run.attempt,
        workflow: run.workflow,
        event: run.event,
        branch: run.branch,
        title: run.commit_title,
        status: run.status,
        conclusion: run.conclusion,
        hit_time_limit: run.hit_time_limit,
        url: run.url,
        started: millis(run.started_at),
        ended: run.ended_at.map(millis),
        jobs_known: run.jobs_known,
        seen: millis(run.seen_at),
        waiting: spans(run.waiting),
        running: spans(run.running),
    }
}
