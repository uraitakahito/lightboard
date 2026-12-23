//! 相関図で選んだ物のパネル: `GET /api/network/sessions/{id}`（セッション）と `GET /api/network/tasks/{key}?label=…&from=…&to=…`
//! （課題。期間とラベルは、図と同じ物）。
//!
//! - セッション: 線を辿った先と、直近の使用量は、読めなければ、その節に訳を入れて返す。
//! - 課題: 筋は図と同じ計算で、メッセージの数は課題 1 つのやりとりと同じ読み方で出す。メッセージを読めなければ、その節に訳を入れて
//!   返す。形の合う Key なら、筋も記録も無くても 200。
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use aws_smithy_types::{Document, Number};
use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use castlist_client::operation::get_session::GetSessionOutput;
use castlist_client::operation::get_session_lineage::GetSessionLineageOutput;
use castlist_client::types::{Event as EventRow, Link, Setting as SettingRow};
use lightboard_core::clock;
use lightboard_core::graph::lanes::{self, Costs, Edge, Place, Row, fold};
use lightboard_core::graph::panel::{
    Binding, Event, Family, Member, Messages, SessionPanel, Setting, TaskLane, TaskPanel, Usage,
    family, mark_mismatches,
};
use lightboard_core::period::{MAX_DAYS, Window};
use lightboard_core::screen::is_task_key;
use lightboard_core::section::Section;
use lightboard_core::tasks::{DAY_MS, Thread};
use lightboard_core::text::Text;
use lightboard_core::usage::summary::{peaks, summarize};
use serde_json::Value;
use time::OffsetDateTime;
use tokio::time::{Instant, timeout_at};

use crate::REQUEST_TIMEOUT;
use crate::errors::Refusal;
use crate::network::{self, PARAMS};
use crate::params::Params;
use crate::tasks;
use crate::upstream::castlist::UsageRows;
use crate::upstream::{Failure, Upstreams, millis, slow};
use crate::usage;

/// 守りの層の時間切れ（[`REQUEST_TIMEOUT`]）より、これだけ先に、メッセージを待つのをやめる。
const ANSWER_MARGIN: Duration = Duration::from_millis(500);

type Key = Result<Path<String>, PathRejection>;

/// path の終わりの字（字に戻せなければ、そのままの字を誤りにする）。
fn last(path: Key, uri: &Uri) -> Result<String, String> {
    let raw = || uri.path().rsplit('/').next().unwrap_or_default().to_owned();
    path.map(|Path(last)| last).map_err(|_| raw())
}

pub async fn session(
    State(upstreams): State<Arc<Upstreams>>,
    path: Key,
    uri: Uri,
) -> Result<Json<SessionPanel>, Refusal> {
    Params::read(&uri, &[], &PARAMS)?;
    let none = |id: &str| Refusal {
        status: StatusCode::NOT_FOUND,
        kind: "NotFound",
        why: Text::new("network-session-none").with("id", id),
    };
    let id = last(path, &uri).map_err(|raw| none(&raw))?;
    let castlist = &upstreams.castlist;
    let to = clock::millis(OffsetDateTime::now_utc());
    let to = to + (-to).rem_euclid(HOUR);
    let window = Window {
        from: to - MAX_DAYS * DAY_MS,
        to,
    };
    let (session, lineage, usage) = tokio::join!(
        castlist.session(&id),
        castlist.lineage(&id),
        castlist.session_usage(window, &id),
    );
    let why = |e: Failure| e.refusal(castlist.name).why;
    let session = session.map_err(|e| e.refusal(castlist.name))?;
    let session = session.ok_or_else(|| none(&id))?;
    let family = lineage
        .map_err(why)
        .map(|lineage| relatives(&session, lineage));
    let usage = usage.map_err(why).map(|rows| used(window, rows));
    Ok(Json(panel(session, family.into(), usage.into())))
}

const HOUR: i64 = 3_600_000;

fn panel(
    session: GetSessionOutput,
    family: Section<Family>,
    usage: Section<Usage>,
) -> SessionPanel {
    let state = session.state;
    // 置き場は、図と同じ決まりで引く。
    let row = Row {
        name: session.name,
        kind: session.kind,
        labels: session.labels,
        ..Row::default()
    };
    let place = row.place();
    let mut settings: Vec<Setting> = session.settings.into_iter().map(setting).collect();
    mark_mismatches(&mut settings);
    let events: Vec<Event> = session.events.into_iter().map(event).collect();
    let current = session.current_bindings;
    let binding = |b: castlist_client::types::SessionBinding| Binding {
        current: current.contains(&b),
        at: millis(b.received_at),
        kind: b.r#type,
        value: b.value,
        is_key: b.is_key,
    };
    SessionPanel {
        as_of: millis(session.as_of),
        id: session.id,
        issuer: session.issuer,
        registered: millis(session.received_at),
        on_axis: place == Place::Axis,
        task: match place {
            Place::Lane(key) => Some(key),
            _ => None,
        },
        key: row.labels.get("tpm.key").filter(|k| !k.is_empty()).cloned(),
        name: row.name,
        kind: row.kind,
        labels: row.labels.into_iter().collect(),
        present: state.present,
        inferred: state.inferred,
        presence: state.presence,
        entered: state.entered_at.map(millis),
        exited: state.exited_at.map(millis),
        skewed: session.clock_skew
            || events.iter().any(|e| e.skewed)
            || settings.iter().any(|s| s.skewed),
        setting: session.current_settings.map(setting),
        settings,
        bindings: session.bindings.into_iter().map(binding).collect(),
        events,
        family,
        usage,
    }
}

fn setting(row: SettingRow) -> Setting {
    Setting {
        at: millis(row.received_at),
        model: row.model,
        effort: row.effort,
        source: row.source,
        mismatch: false,
        skewed: row.clock_skew,
    }
}

fn event(row: EventRow) -> Event {
    let mut detail = json(row.detail);
    let count = |name: &str| detail.get(name).and_then(Value::as_i64);
    let tokens = count("preTokens").zip(count("postTokens"));
    let mut take = |name: &str| match detail.as_object_mut()?.remove(name)? {
        Value::String(text) => Some(text),
        other => Some(other.to_string()),
    };
    let (reason, source) = (take("reason"), take("source"));
    let empty = detail.is_null() || detail.as_object().is_some_and(|rest| rest.is_empty());
    Event {
        at: millis(row.received_at),
        sent_at: millis(row.sent_at),
        kind: row.r#type,
        reason,
        source,
        detail: (!empty).then(|| detail.to_string()),
        tokens,
        skewed: row.clock_skew,
    }
}

fn json(document: Document) -> Value {
    match document {
        // 元の並びは決まっていないので、名の順にそろえる。
        Document::Object(map) => {
            let map: BTreeMap<_, _> = map.into_iter().collect();
            map.into_iter().map(|(k, v)| (k, json(v))).collect()
        }
        Document::Array(items) => items.into_iter().map(json).collect(),
        Document::Number(Number::PosInt(n)) => n.into(),
        Document::Number(Number::NegInt(n)) => n.into(),
        Document::Number(Number::Float(n)) => n.into(),
        Document::String(text) => text.into(),
        Document::Bool(b) => b.into(),
        Document::Null => Value::Null,
    }
}

fn relatives(session: &GetSessionOutput, lineage: GetSessionLineageOutput) -> Family {
    let edge = |link: &Link| Edge {
        id: link.id.clone(),
        kind: link.r#type.clone(),
        from: link.from.clone(),
        to: link.to.clone(),
    };
    let own = session.links_in.iter().chain(&session.links_out);
    let mut edges: Vec<Edge> = own.map(edge).collect();
    for link in &lineage.edges {
        if edges.iter().all(|edge| edge.id != link.id) {
            edges.push(edge(link));
        }
    }
    let nodes = lineage.nodes.into_iter();
    let names: HashMap<_, _> = nodes.map(|n| (n.id, (n.name, n.kind))).collect();
    family(&session.id, &edges, &names)
}

fn used(window: Window, read: UsageRows) -> Usage {
    let cut = read.cut;
    let rows: Vec<_> = read.rows.into_iter().map(usage::row).collect();
    Usage {
        window,
        total: summarize(&rows, &[]).total,
        peaks: peaks(&rows),
        cut,
    }
}

pub async fn task(
    State(upstreams): State<Arc<Upstreams>>,
    path: Key,
    uri: Uri,
) -> Result<Json<TaskPanel>, Refusal> {
    let deadline = Instant::now() + REQUEST_TIMEOUT - ANSWER_MARGIN;
    let params = Params::read(&uri, &[], &PARAMS)?;
    let label = params.labels()?.pop();
    let now = clock::millis(OffsetDateTime::now_utc());
    let window = network::period_of(&params, now)?;
    let key = last(path, &uri).map_err(|raw| tasks::none(&raw))?;
    if !is_task_key(&key) {
        return Err(tasks::none(&key));
    }
    let castlist = &upstreams.castlist;
    let messages = async |key: &str| {
        let found = timeout_at(deadline, tasks::find(&upstreams, key, None)).await;
        found.unwrap_or_else(|_| Err(Failure::Unavailable(slow())))
    };
    let (active, found) = tokio::join!(castlist.active(window, label.as_deref()), messages(&key));
    let active = active.map_err(|e| e.refusal(castlist.name))?;
    let rows: Vec<Row> = active.rows.into_iter().map(network::row).collect();
    let costs = Section::Ready(Costs::new(window, []));
    let mut placed = lanes::build(&rows, &[], window, now, costs);
    let at = placed
        .lanes
        .iter()
        .position(|lane| fold(&lane.key) == fold(&key));
    let lane = at.map(|at| placed.lanes.swap_remove(at));
    let shown = lane
        .as_ref()
        .map_or_else(|| key.clone(), |lane| lane.key.clone());
    // 記録の Key は、大小を区別する。筋の字が URL と違えば、筋の字で読み直す。
    let found = if shown == key {
        found
    } else {
        messages(&shown).await
    };
    let lane = lane.map(|lane| TaskLane {
        start: lane.start,
        end: lane.end,
        live: lane.live,
        sessions: placed
            .sessions
            .into_iter()
            .filter(|session| session.lane.as_ref() == Some(&shown))
            .map(|session| Member {
                id: session.id,
                name: session.name,
                role: session.role,
                present: session.present,
                inferred: session.inferred,
            })
            .collect(),
    });
    let found = found.map_err(|e| e.refusal(upstreams.pagetray.name).why);
    Ok(Json(TaskPanel {
        as_of: millis(active.as_of),
        window,
        key: shown,
        lane,
        truncated: active.truncated,
        messages: Section::from(found).map(|thread| thread.map(counted)),
    }))
}

fn counted(thread: Thread) -> Messages {
    Messages {
        count: thread.messages.len(),
        exchanges: thread.built.exchanges.len(),
        waiting: thread.built.waiting().count(),
        last: thread.messages.last().map_or(0, |m| m.sent_at),
        partial: thread.partial || thread.unsure,
        project: thread.project,
    }
}
