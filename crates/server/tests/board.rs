//! `GET /api/board`: 何を聞くか・どれかが読めない時。まとめ方は core の試験で見る。
mod common;

use std::collections::HashMap;

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get as on_get;
use common::artifact_shelf::{PAGES, page};
use common::castlist::{asked, refusal};
use common::pagetray::{fixed, message};
use common::{Fake, NOWHERE, NOWHERE_TOO, get, problem, read, send, settings_with};
use lightboard_core::board::Board;
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::tasks::Status;
use lightboard_core::text::Text;
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

const LEAD: &str = "019a0000-0000-7000-8000-000000000001";
const MAKER: &str = "019a0000-0000-7000-8000-000000000002";

fn ago(minutes: i64) -> String {
    let at = OffsetDateTime::now_utc() - Duration::minutes(minutes);
    at.format(&Rfc3339).unwrap()
}

fn session(id: &str, name: &str, labels: Value) -> Value {
    json!({
        "id": id, "name": name, "kind": "ai", "issuer": "test", "sentAt": ago(60), "receivedAt": ago(60),
        "clockSkew": false, "labels": labels, "firstEnteredAt": ago(60), "present": true, "inferred": false,
        "url": format!("/graph/network?session={id}"),
    })
}

fn sessions() -> Value {
    let lead = json!({"tpm.project": "/w/garden", "tpm.role": "tpm"});
    let maker =
        json!({"tpm.project": "/w/garden", "tpm.role": "software-engineer", "tpm.key": "T-1"});
    json!({ "asOf": ago(0), "sessions": [
        session(LEAD, "garden-tpm.1", lead), session(MAKER, "t-1-swe.1", maker),
    ]})
}

fn frame() -> Value {
    let field = |name: &str| json!({ "name": name, "type": "string", "role": "dimension" });
    json!({
        "protocol": "heptascope/1",
        "source": { "name": "tool-use", "title": { "ja": "道具の呼び", "en": "Tool use" } },
        "from": ago(90), "to": ago(0), "asOf": ago(0),
        "fields": [field("time"), field("sessionId"), field("toolCalls")],
        "values": [[ago(80), ago(20), ago(20)], [MAKER, MAKER, LEAD], [3, 4, 5]],
        "truncated": false, "hints": {}, "notes": { "unboundRows": 0 },
    })
}

fn work() -> Value {
    let row = |id: &str, kind: &str, minutes: i64| {
        json!({
            "id": id, "sessionId": MAKER, "issuer": "test", "kind": kind, "occurredAt": ago(minutes), "key": "T-1",
            "target": "https://example.com/pull/1", "targetKind": "pr", "sentAt": ago(minutes),
            "receivedAt": ago(minutes), "clockSkew": false,
        })
    };
    json!({
        "asOf": ago(0), "work": [row("w-1", "merged", 9), row("w-2", "done", 3)],
        "sessions": [{ "id": MAKER, "name": "t-1-swe.1", "labels": {} }],
    })
}

fn castlist() -> Router {
    fixed("/api/sessions", StatusCode::OK, sessions())
        .merge(fixed("/api/frames/tool-use", StatusCode::OK, frame()))
        .merge(fixed("/api/work", StatusCode::OK, work()))
}

fn record(id: &str, heading: &str, [from, to]: [&str; 2], minutes: i64, state: &str) -> Value {
    let more = json!({
        "key": "T-1", "heading": heading, "from": from, "to": to, "sentAt": ago(minutes), "state": state,
    });
    message("-w-garden", id, more)
}

/// まだ届いていない物だけを聞かれたら `late` を、ほかは `all` を返す pagetray。
fn pagetray(all: Vec<Value>, late: Vec<Value>) -> Router {
    let route = on_get(
        move |Query(query): Query<HashMap<String, String>>| async move {
            let waiting = query.get("state").is_some_and(|state| state == "waiting");
            let list = if waiting { late } else { all };
            common::json(StatusCode::OK, &json!({ "messages": list }).to_string())
        },
    );
    Router::new().route("/api/messages", route)
}

/// 返事を待つ相手ごとに、違うページを返す置き場。
fn shelf() -> Router {
    let route = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        let n = match (query.get("reply"), query.get("on").map(String::as_str)) {
            (None, _) => 4,
            (Some(_), None) => 1,
            (Some(_), Some("review")) => 2,
            (Some(_), Some(_)) => 3,
        };
        let pages = json!({ "pages": [page("T-1", "confirm", n, json!({}))] });
        common::json(StatusCode::OK, &pages.to_string())
    });
    Router::new().route(PAGES, route)
}

fn app(castlist: &str, pagetray: &str, shelf: &str) -> Router {
    lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", castlist),
        ("LIGHTBOARD_PAGETRAY_URL", pagetray),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", shelf),
    ]))
}

#[tokio::test]
async fn 今居るメンバーと_流れと_待つ物と_片付いた物を_1_度に返す() {
    let asking = record("m-2", "ask-tpm", ["T-1", "tpm"], 2, "waiting");
    let brief = record("m-1", "brief", ["tpm", "T-1"], 30, "delivered");
    let castlist = Fake::start(castlist()).await;
    let pagetray = Fake::start(pagetray(vec![asking.clone(), brief], vec![asking])).await;
    let shelf = Fake::start(shelf()).await;
    let app = app(&castlist.url(), &pagetray.url(), &shelf.url());
    let board: Board = read(&app, "/api/board").await;

    let members = board.members.ready().unwrap();
    let names: Vec<_> = members.iter().map(|m| (&*m.name, m.calls)).collect();
    assert_eq!(names, [("garden-tpm.1", Some(5)), ("t-1-swe.1", Some(7))]);
    assert_eq!(members[1].lead.as_deref(), Some(LEAD));

    let flow = board.messages.ready().unwrap();
    let ends = |n: usize| {
        let hop = &flow.recent[n];
        (hop.from_id.as_deref(), hop.to_id.as_deref())
    };
    assert_eq!(ends(0), (Some(MAKER), Some(LEAD)));
    assert_eq!(ends(1), (Some(LEAD), Some(MAKER)));
    assert_eq!((flow.undelivered.len(), flow.cut), (1, false));
    assert!(matches!(flow.tasks[0].status, Status::Waiting(_)));

    let pages = board.pages.ready().unwrap();
    let first = |pages: &[lightboard_core::pages::Page]| pages[0].n.clone();
    let on = [
        &pages.waiting,
        &pages.reviews,
        &pages.escalated,
        &pages.recent,
    ];
    assert_eq!(on.map(|pages| first(pages)), ["1", "2", "3", "4"]);

    let done = board.work.ready().unwrap();
    assert_eq!((done.merged, done.done, done.cut), (1, 1, false));
    assert_eq!(done.recent[0].by.as_deref(), Some("t-1-swe.1"));
    // 聞く先の設定が無い。
    assert_eq!(board.ci, None);

    let present = asked(&castlist, "/api/sessions");
    assert_eq!(one(&present[0], "active"), Some("true"));
}

#[tokio::test]
async fn 読めない節にだけ_訳を入れる() {
    let refuse = |path: &str| {
        let no = || async { refusal(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", "x") };
        Router::new().route(path, on_get(no))
    };
    // 道具の呼びの数は、読めなくても、誤りにしない。
    let partly = fixed("/api/sessions", StatusCode::OK, sessions())
        .merge(refuse("/api/frames/tool-use"))
        .merge(refuse("/api/work"));
    let castlist = Fake::start(partly).await;
    let board: Board = read(&app(&castlist.url(), NOWHERE, NOWHERE_TOO), "/api/board").await;
    let members = board.members.ready().unwrap();
    assert!(members.iter().all(|member| member.calls.is_none()));
    let pagetray = Text::new("upstream-failed")
        .with("service", "pagetray")
        .with("why", Text::new("upstream-unreachable"));
    assert!(matches!(&board.messages, Section::Failed(why) if *why == pagetray));
    assert!(board.pages.failed().is_some() && board.work.failed().is_some());
}

#[tokio::test]
async fn 引数は受けない() {
    let app = app(NOWHERE, NOWHERE, NOWHERE_TOO);
    let (status, headers, body) = send(&app, get("/api/board?project=p")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    problem(&headers, &body, "ValidationException");
}
