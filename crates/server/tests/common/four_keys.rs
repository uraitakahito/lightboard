//! 偽の four-keys（callboard の試験の見本から写した、作り物の data）。窓は server が今の時刻から決めるので、答えの時刻は、
//! どれも問いの引数から作る（数と使用量は `from` から、変更は `to` の 4 週前から）。
//!
//! | repo | 既定のデプロイ | 記した物だけ | 障害（うち推し量り） |
//! |---|---|---|---|
//! | many | 10・20・30・5 | 同じ | 0 |
//! | few | 3・4・0・2 | 1・4・0・2 | 1(1)・2(0)・0・1(1)（記した物だけは 0・2・0・0） |
use axum::Router;
use axum::extract::{Path, RawQuery};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use lightboard_core::clock;
use lightboard_core::four_keys::{WEEK, week_name};
use lightboard_core::period;
use lightboard_core::query::{one, parse};
use serde_json::{Value, json};

use super::castlist::{SE1, page, refusal, row, sessions};
use super::json as answer;

pub const MANY: &str = "o/many";
pub const FEW: &str = "o/few";

const HOUR: i64 = 3_600_000;

fn ok(body: &Value) -> Response {
    answer(StatusCode::OK, &body.to_string())
}

/// 問いの引数の時刻。
fn time(query: Option<&str>, name: &str) -> i64 {
    let pairs = parse(query.unwrap_or_default());
    let value = one(&pairs, name).unwrap_or_else(|| panic!("{name} が無い: {pairs:?}"));
    period::parse(value).unwrap_or_else(|| panic!("{name} を読めない: {value}"))
}

fn numbers((deployments, failed, inferred): (i64, i64, i64)) -> Value {
    json!({
        "deployments": deployments, "failedDeployments": failed, "inferredFailedDeployments": inferred,
        "changes": 0, "recoveries": 0,
    })
}

/// repo 1 つの答え。`weeks` と `total` は、デプロイ・障害・推し量りの障害の数。
fn repo(name: &str, from: i64, weeks: [(i64, i64, i64); 4], total: Value) -> Value {
    let weeks: Vec<Value> = (from..)
        .step_by(usize::try_from(WEEK).unwrap())
        .zip(weeks)
        .map(|(monday, week)| {
            json!({"week": week_name(monday), "monday": clock::iso(monday)[..10], "numbers": numbers(week)})
        })
        .collect();
    json!({
        "repo": name, "deployFrom": "container", "weeks": weeks, "total": total,
        "levels": {"deploymentFrequency": "elite", "leadTime": "high", "changeFailureRate": "low"},
    })
}

/// GetMetrics の答え。
fn metrics(from: i64, to: i64, recorded: bool) -> Value {
    let mut many = numbers((65, 0, 0));
    many["leadTimeMedianHours"] = json!(0.1);
    let (weeks, few) = if recorded {
        ([(1, 0, 0), (4, 2, 0), (0, 0, 0), (2, 0, 0)], (7, 2, 0))
    } else {
        ([(3, 1, 1), (4, 2, 0), (0, 0, 0), (2, 1, 1)], (9, 4, 2))
    };
    let mut few = numbers(few);
    few["leadTimeMedianHours"] = json!(5.94);
    few["recoveries"] = json!(1);
    few["recoveryMedianHours"] = json!(2.5);
    json!({
        "from": clock::iso(from), "to": clock::iso(to),
        "repos": [
            repo(MANY, from, [(10, 0, 0), (20, 0, 0), (30, 0, 0), (5, 0, 0)], many),
            repo(FEW, from, weeks, few),
        ],
    })
}

/// ListChanges の答え。merge の時が `from`〜`to` の変更だけを返す。リードタイムの中央は、初めの週が 37（窓の前に merge した
/// 72 時間の物を含む）、次の週が 5（bot の 100 時間は除く）。
fn changes(from: i64, to: i64) -> Value {
    let start = to - 4 * WEEK;
    let change = |merged: i64, lead: Option<i64>, bot: bool| {
        let mut change = json!({
            "repo": MANY, "number": 1, "title": "変更", "author": "a", "isBot": bot, "headRef": "b",
            "createdAt": clock::iso(merged), "mergedAt": clock::iso(merged), "mergeSha": "0123456789abcdef",
        });
        if let Some(hours) = lead {
            change["deployedAt"] = json!(clock::iso(merged + hours * HOUR));
            change["leadTimeHours"] = json!(hours);
        }
        (merged, change)
    };
    let changes: Vec<Value> = [
        change(start + HOUR, Some(2), false),
        change(start - 70 * HOUR, Some(72), false),
        change(start + WEEK + HOUR, Some(4), false),
        change(start + WEEK + HOUR, Some(6), false),
        change(start + WEEK + HOUR, Some(100), true),
        change(start + 3 * WEEK, None, false),
    ]
    .into_iter()
    .filter(|(merged, _)| (from..to).contains(merged))
    .map(|(_, change)| change)
    .collect();
    json!({ "changes": changes })
}

/// GetMetrics の道。
pub fn metrics_route() -> Router {
    let route = |RawQuery(query): RawQuery| async move {
        let query = query.as_deref();
        let recorded = query.is_some_and(|q| q.contains("recordedOnly=true"));
        ok(&metrics(time(query, "from"), time(query, "to"), recorded))
    };
    Router::new().route("/api/metrics", get(route))
}

/// GetMetrics を、いつも 400 で断る道。
pub fn refusing_metrics() -> Router {
    let route =
        || async { refusal(StatusCode::BAD_REQUEST, "ValidationException", "断った訳") };
    Router::new().route("/api/metrics", get(route))
}

/// GetMetrics のほかの道。
pub fn others() -> Router {
    let changes = |RawQuery(query): RawQuery| async move {
        let query = query.as_deref();
        ok(&changes(time(query, "from"), time(query, "to")))
    };
    let incidents = || async {
        ok(&json!({"incidents": [{
            "number": 3, "repo": FEW, "title": "壊れた版", "startedAt": "2026-12-02T00:00:00Z",
        }]}))
    };
    let gaps = || async {
        ok(&json!({"gaps": [{
            "repo": MANY, "kind": "fix-without-incident", "at": "2026-12-03T20:55:59.666Z", "what": "v3.0.1",
        }]}))
    };
    let repos = || async {
        ok(&json!({"repos": [
            {"name": MANY, "deployFrom": "merge", "updatedAt": "2026-12-03T19:42:37Z"},
            {"name": FEW, "deployFrom": "container", "updatedAt": "2026-12-03T19:42:37Z"},
        ]}))
    };
    let sync_state = |Path((_, name)): Path<(String, String)>| async move {
        let finished = if name == "many" {
            "2026-12-03T20:35:28Z"
        } else {
            "2026-12-03T20:35:02Z"
        };
        ok(&json!({"runs": [
            {"kind": "changes", "startedAt": "2026-12-03T20:34:54Z", "finishedAt": finished, "summary": "3 件"},
            {"kind": "commits", "startedAt": "2026-12-01T00:00:00Z", "finishedAt": "2026-12-01T00:00:01Z", "summary": "x"},
        ]}))
    };
    Router::new()
        .route("/api/changes", get(changes))
        .route("/api/incidents", get(incidents))
        .route("/api/gaps", get(gaps))
        .route("/api/repos", get(repos))
        .route("/api/repos/{owner}/{name}/sync-state", get(sync_state))
}

/// 使用量の行を、初めの週に $1.00、次の週に $2.50 返す castlist の道。
pub fn costs() -> Router {
    let usage = |RawQuery(query): RawQuery| async move {
        let from = time(query.as_deref(), "from");
        let row = |at: i64, cost: i64| row(SE1, None, &clock::iso(at), (1, cost, 0), &[]);
        let rows = vec![
            row(from + HOUR, 400_000),
            row(from + 2 * HOUR, 600_000),
            row(from + WEEK, 2_500_000),
        ];
        ok(&page(rows, sessions(), None))
    };
    Router::new().route("/api/usage", get(usage))
}
