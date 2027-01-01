//! 指の下の物の説明（1 行目は名）。
use lightboard_core::clock::local;
use lightboard_core::graph::Graph;
use lightboard_core::graph::ci::Attempt;
use lightboard_core::graph::lanes::{Session, Span};
use lightboard_core::number::dollars;
use lightboard_core::section::Section;

use super::stage::{Role, What};
use crate::i18n::{t, t_with};

/// 役割の名。
pub fn role(role: Role) -> String {
    match role {
        Role::Tpm => "TPM".to_owned(),
        Role::Director => "Director".to_owned(),
        Role::SoftwareEngineer => "Software Engineer".to_owned(),
        Role::StaffEngineer => "Staff Engineer".to_owned(),
        Role::TechLead => "Tech Lead".to_owned(),
        Role::DevopsEngineer => "DevOps Engineer".to_owned(),
        Role::SustainingEngineer => "Sustaining Engineer".to_owned(),
        Role::Auditor => "Auditor".to_owned(),
        Role::ManagingEditor => "Managing Editor".to_owned(),
        Role::Human => t("network-human"),
        Role::Unknown => t("network-no-role"),
    }
}

/// model の短い名。
pub fn model(name: &str) -> &str {
    name.strip_prefix("claude-").unwrap_or(name)
}

pub fn what(graph: &Graph, what: What) -> Vec<String> {
    match what {
        What::Session(n) => session(&graph.sessions[n]),
        What::Span {
            session,
            span,
            cost,
        } => {
            let session = &graph.sessions[session];
            self::span(session, &session.spans[span], cost)
        }
        What::Attempt(n) => attempt_at(graph, n).map(attempt).unwrap_or_default(),
    }
}

pub fn attempt_at(graph: &Graph, n: usize) -> Option<&Attempt> {
    match &graph.ci {
        Some(Section::Ready(ci)) => ci.attempts.get(n),
        _ => None,
    }
}

pub fn session_of(graph: &Graph, id: &str) -> Vec<String> {
    let found = graph.sessions.iter().find(|session| session.id == id);
    found.map(session).unwrap_or_default()
}

fn cost(micro: i64) -> Option<String> {
    (micro > 0).then(|| t_with("network-cost", [("cost", dollars(micro).into())]))
}

/// セッションの説明: 名・役割・model と effort・今の様子・期間の額。
fn session(session: &Session) -> Vec<String> {
    let setting = match &session.model {
        Some(name) => {
            let effort = session.effort.clone();
            let effort = effort.unwrap_or_else(|| t("network-no-record"));
            format!("{}・{effort}", model(name))
        }
        None => t("network-no-model"),
    };
    let state = if session.present {
        t("network-present")
    } else if session.inferred {
        t("network-lost")
    } else {
        t("network-gone")
    };
    let mut lines = vec![
        session.name.clone(),
        role(Role::of(session)),
        setting,
        state,
    ];
    lines.extend(cost(session.cost));
    lines
}

/// 居た間の説明: 名・始まりと終わり・その所の 1 時間の額。
fn span(session: &Session, span: &Span, hour: i64) -> Vec<String> {
    let (start, end) = (local(span.start), local(span.end));
    let when = if !span.open {
        between(start, end)
    } else if session.live {
        t_with("network-since", [("start", start.into())])
    } else {
        // 過去の期間。期間の終わりで切っただけで、その後も居た。
        t_with(
            "network-beyond",
            [("start", start.into()), ("end", end.into())],
        )
    };
    let mut lines = vec![session.name.clone(), when];
    if span.inferred {
        lines.push(t("network-lost"));
    }
    if hour > 0 {
        lines.push(t_with("network-hour", [("cost", dollars(hour).into())]));
    }
    lines
}

fn between(start: String, end: String) -> String {
    t_with(
        "network-between",
        [("start", start.into()), ("end", end.into())],
    )
}

/// 課題の説明: Key・始まりと終わり・セッションの数・期間の額。
pub fn lane(graph: &Graph, key: &str) -> Vec<String> {
    let Some(lane) = graph.lanes.iter().find(|lane| lane.key == key) else {
        return vec![key.to_owned()];
    };
    let (start, end) = (local(lane.start), local(lane.end));
    let when = if lane.live {
        t_with("network-since", [("start", start.into())])
    } else {
        between(start, end)
    };
    let sessions = i64::try_from(lane.sessions.len()).unwrap_or(i64::MAX);
    let sessions = t_with("network-sessions", [("count", sessions.into())]);
    let mut lines = vec![lane.key.clone(), when, sessions];
    lines.extend(cost(lane.cost));
    lines
}

/// CI の試みの説明: repo と workflow・題・始まりと終わり・結び・runner を待った長さ・図に無い課題。
pub fn attempt(attempt: &Attempt) -> Vec<String> {
    let file = attempt.workflow.rsplit('/').next().unwrap_or_default();
    let file = file.trim_end_matches(".yml").trim_end_matches(".yaml");
    let mut name = format!("{}・{file}", attempt.repo);
    if attempt.attempt > 1 {
        let n = attempt.attempt.into();
        name = t_with("network-ci-again", [("name", name.into()), ("n", n)]);
    }
    let mut lines = vec![name];
    lines.extend(attempt.title.clone().or_else(|| attempt.branch.clone()));
    let start = local(attempt.start);
    let spans = attempt.running.iter().chain(&attempt.waiting);
    let seen = spans.map(|span| span.end).max();
    lines.push(match (attempt.live, attempt.end, seen) {
        (true, ..) => t_with("network-ci-live", [("start", start.into())]),
        (_, Some(end), _) => between(start, local(end)),
        (_, None, seen) => {
            let end = local(seen.unwrap_or(attempt.start));
            t_with(
                "network-ci-seen",
                [("start", start.into()), ("end", end.into())],
            )
        }
    });
    lines.extend(outcome(attempt));
    let waited: i64 = attempt.waiting.iter().map(|s| s.end - s.start).sum();
    if waited > 0 {
        let minutes = (waited + 30_000) / 60_000;
        lines.push(t_with("network-ci-waited", [("minutes", minutes.into())]));
    }
    if attempt.lane.is_none() {
        lines.push(match &attempt.key {
            Some(key) => t_with("network-ci-other", [("key", key.as_str().into())]),
            None => t("network-ci-loose"),
        });
    }
    lines
}

/// 終わった試みの結び。
pub fn outcome(attempt: &Attempt) -> Option<String> {
    match attempt.conclusion.as_deref() {
        _ if attempt.hit_time_limit => Some(t("network-ci-limit")),
        Some("success") => Some(t("network-ci-success")),
        Some("failure") => Some(t("network-ci-failure")),
        Some("cancelled") => Some(t("network-ci-cancelled")),
        // ほかの結びは、GitHub の語のまま。
        other => other.map(str::to_owned),
    }
}
