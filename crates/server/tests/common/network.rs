//! 時系列の試験の、偽の castlist と actions-stopwatch（作り物の data）。
//!
//! 2026-12-03 に稼働したのは、軸の tpm（稼働中）・筋 APP-12 の swe（1 度止まって、また来た）と staff（稼働中）・どこにも
//! 置けない stray。人の pm は、線の端にだけ居る。
use axum::Router;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use lightboard_core::query::{one, parse};
use serde_json::{Value, json};

use super::castlist::refusal;
use super::json as answer;

pub const PM: &str = "019a0000-0000-7000-8000-0000000000a1";
pub const TPM: &str = "019a0000-0000-7000-8000-0000000000a2";
pub const SWE: &str = "019a0000-0000-7000-8000-0000000000a3";
pub const STAFF: &str = "019a0000-0000-7000-8000-0000000000a4";
pub const STRAY: &str = "019a0000-0000-7000-8000-0000000000a5";

/// 12-03（UTC）の 1 日。
pub const DAY: &str =
    "/api/network/lanes?label=team:x&from=2026-12-03T00:00:00Z&to=2026-12-04T00:00:00Z";

pub fn ok(body: &Value) -> Response {
    answer(StatusCode::OK, &body.to_string())
}

/// ListSessions の行。01 時に来て、`present` でなければ 02 時に止まった。
pub fn session(id: &str, name: &str, labels: Value, present: bool) -> Value {
    let mut row = json!({
        "id": id, "name": name, "kind": "ai", "issuer": "test",
        "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false,
        "labels": labels, "firstEnteredAt": "2026-12-03T01:00:00Z", "present": present, "inferred": false,
        "model": "claude-opus-5-5", "effort": "high", "url": format!("http://127.0.0.1/sessions/{id}"),
    });
    if !present {
        row["lastExitedAt"] = json!("2026-12-03T02:00:00Z");
    }
    row
}

pub fn sessions() -> [Value; 4] {
    let mut swe = session(
        SWE,
        "app-12-swe.1",
        json!({"tpm.key": "APP-12", "tpm.role": "software-engineer"}),
        false,
    );
    // 期間の 7 日前より前の登録。
    swe["receivedAt"] = json!("2026-11-20T00:00:00Z");
    [
        session(TPM, "app-tpm.13", json!({"tpm.role": "tpm"}), true),
        swe,
        session(
            STAFF,
            "app-12-staff.1",
            json!({"tpm.subject": "APP-12", "tpm.key": "APP-12.staff", "tpm.role": "staff-engineer"}),
            true,
        ),
        session(STRAY, "se.1", json!({}), false),
    ]
}

pub fn link(id: &str, kind: &str, from: &str, to: &str) -> Value {
    json!({
        "id": id, "type": kind, "from": from, "to": to,
        "sentAt": "2026-12-03T00:00:00Z", "receivedAt": "2026-12-03T00:00:00Z", "clockSkew": false,
    })
}

/// GetTimeline の答え。
pub fn timeline() -> Value {
    let event = |id: &str, kind: &str, at: &str| json!({"sessionId": id, "type": kind, "receivedAt": format!("2026-12-03T{at}:00Z"), "inferred": false});
    json!({
        "asOf": "2026-12-03T12:00:00Z",
        "nodes": [{
            "id": PM, "name": "person.1", "kind": "human", "issuer": "test",
            "sentAt": "2026-11-20T00:00:00Z", "receivedAt": "2026-11-20T00:00:00Z", "clockSkew": false,
            "state": {"present": false, "inferred": false},
        }],
        "edges": [
            link("l1", "launched", TPM, SWE),
            link("l2", "launched", SWE, STAFF),
            link("l3", "launched", TPM, "019a0000-0000-7000-8000-0000000000ff"),
            link("l4", "launched", PM, TPM),
        ],
        "events": [
            event(TPM, "entered", "01:00"),
            event(SWE, "entered", "01:00"),
            event(SWE, "compacted", "01:10"),
            event(SWE, "cleared", "01:20"),
            event(SWE, "reentered", "01:40"),
            event(SWE, "exited", "02:00"),
            event(STAFF, "entered", "01:00"),
        ],
        "settings": [],
    })
}

/// ListSessions の道。`size` 個ずつのページで返す。
pub fn sessions_route(rows: Vec<Value>, size: usize) -> Router {
    Router::new().route(
        "/api/sessions",
        get(move |RawQuery(query): RawQuery| {
            let pairs = parse(query.as_deref().unwrap_or_default());
            let from: usize = one(&pairs, "nextToken").map_or(0, |token| token.parse().unwrap());
            let to = rows.len().min(from + size);
            let mut page = json!({"asOf": "2026-12-03T12:00:00Z", "sessions": rows[from..to]});
            if to < rows.len() {
                page["nextToken"] = json!(to.to_string());
            }
            async move { ok(&page) }
        }),
    )
}

pub fn timeline_route(timeline: Value) -> Router {
    Router::new().route(
        "/api/timeline",
        get(move || {
            let body = timeline.clone();
            async move { ok(&body) }
        }),
    )
}

/// 見本のセッションと線を返す castlist の道（使用量の道は無い）。
pub fn drawn() -> Router {
    sessions_route(sessions().to_vec(), 2).merge(timeline_route(timeline()))
}

/// ListUsage の行 1 つ（main）。
pub fn spent(session: &str, at: &str, cost: i64) -> Value {
    let at = format!("2026-12-03T{at}:00Z");
    super::castlist::row(session, None, &at, (1, cost, 10_000), &[(0, 1, cost)])
}

/// 使用量の 1 ページ。
pub fn usage() -> Value {
    let rows = vec![
        spent(SWE, "01:10", 1_500_000),
        spent(SWE, "01:50", 250_000),
        spent(SWE, "05:00", 750_000),
        spent(TPM, "02:30", 3_000_000),
        spent(STRAY, "02:30", 9_000_000),
    ];
    let sessions = [SWE, TPM, STRAY].map(|id| json!({"id": id, "name": id, "labels": {}}));
    super::castlist::page(rows, sessions.to_vec(), None)
}

/// ListRunTimelines の試み 1 つ。`end` が無ければ、12 時に見た時は、まだ動いていた。
fn attempt(run: i64, branch: &str, start: &str, end: Option<&str>) -> Value {
    let at = |at: &str| format!("2026-12-03T{at}:00Z");
    let mut out = json!({
        "repo": "octo/hello", "runId": run, "attempt": 1, "runNumber": run,
        "workflow": ".github/workflows/ci.yml", "event": "pull_request", "branch": branch,
        "status": if end.is_some() { "completed" } else { "in_progress" },
        "url": format!("https://github.com/octo/hello/actions/runs/{run}"),
        "startedAt": at(start), "hitTimeLimit": false, "jobsKnown": true, "seenAt": at(end.unwrap_or("12:00")),
        "waiting": [], "running": [{"start": at(start)}],
    });
    if let Some(end) = end {
        out["endedAt"] = json!(at(end));
        out["conclusion"] = json!("success");
        out["running"][0]["end"] = json!(at(end));
    }
    out
}

/// 収集の様子が `state` の actions-stopwatch。試みは 2 ページ。測っていない repo も 1 つ在る。
pub fn stopwatch(state: &'static str) -> Router {
    stopwatch_on(state, "app-12/impl")
}

/// [`stopwatch`] の、初めのページの試み（7）の branch を `branch` にした物。
pub fn stopwatch_on(state: &'static str, branch: &'static str) -> Router {
    let collector = json!({
        "state": state, "since": "2026-12-03T00:30:00Z",
        "repos": [{"name": "octo/hello", "listedAt": "2026-12-03T11:00:00Z", "failures": 3}],
    });
    let repos = json!({
        "repos": [{"name": "octo/hello", "recordedSince": "2026-12-03T02:00:00Z"}, {"name": "octo/once"}],
    });
    let page = move |RawQuery(query): RawQuery| async move {
        let pairs = parse(query.as_deref().unwrap_or_default());
        match one(&pairs, "nextToken") {
            None => ok(&json!({
                "timelines": [attempt(7, branch, "03:00", Some("03:10"))], "nextToken": "p2",
            })),
            Some("p2") => ok(&json!({"timelines": [attempt(8, "main", "05:00", None)]})),
            Some(_) => refusal(StatusCode::BAD_REQUEST, "ValidationException", "nextToken"),
        }
    };
    Router::new()
        .route("/api/collector", get(move || async move { ok(&collector) }))
        .route("/api/repos", get(move || async move { ok(&repos) }))
        .route("/api/run-timelines", get(page))
}
