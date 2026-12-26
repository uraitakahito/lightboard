//! `GET /api/board`: 何を聞くか・どれかが読めない時。まとめ方は core の試験で見る。
mod common;

use std::collections::HashMap;

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get as on_get;
use common::artifact_shelf::{PAGES, page};
use common::castlist::{asked, refusal};
use common::message_records::{fixed, message};
use common::{Fake, NOWHERE, NOWHERE_TOO, get, problem, read, send, settings_with};
use lightboard_core::board::{Board, WaitKind};
use lightboard_core::org::Tier;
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
    let at = common::now() - Duration::minutes(minutes);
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
    let mut maker = session(MAKER, "t-1-swe.1", maker);
    maker["wait"] = json!({
        "kind": "work", "text": "作業中: 花壇の柵", "hand": false, "changedAt": ago(30), "skewed": false,
    });
    maker["lastActiveAt"] = json!(ago(4));
    // 来た順に並ぶので、来た時刻を分けておく（同じ「60 分前」でも、作る間にミリ秒が替わると、並びが逆になる）。
    maker["firstEnteredAt"] = json!(ago(59));
    // 待ちの無い行（前の版の castlist の行も、この形）。
    json!({ "asOf": ago(0), "sessions": [session(LEAD, "garden-tpm.1", lead), maker] })
}

fn work(query: &HashMap<String, String>) -> Value {
    let row = |id: &str, kind: &str, minutes: i64| {
        json!({
            "id": id, "sessionId": MAKER, "issuer": "test", "kind": kind, "occurredAt": ago(minutes), "key": "T-1",
            "target": "https://example.com/pull/1", "targetKind": "pr", "sentAt": ago(minutes),
            "receivedAt": ago(minutes), "clockSkew": false,
        })
    };
    let rows = [
        row("w-1", "merged", 20 * 60),
        row("w-2", "merged", 9),
        row("w-3", "done", 3),
    ];
    let time = |name: &str| OffsetDateTime::parse(&query[name], &Rfc3339).unwrap();
    let (from, to) = (time("from"), time("to"));
    let inside = |row: &Value| {
        let at = OffsetDateTime::parse(row["occurredAt"].as_str().unwrap(), &Rfc3339).unwrap();
        from <= at && at < to
    };
    let rows: Vec<Value> = rows.into_iter().filter(inside).collect();
    json!({
        "asOf": ago(0), "work": rows,
        "sessions": [{ "id": MAKER, "name": "t-1-swe.1", "labels": { "tpm.project": "/w/garden" } }],
    })
}

/// 期間の仕事の記録を返す道。`slow` は、終わりが今から何分より前の問いを、待たせるか。
fn work_route(slow: Option<i64>) -> Router {
    let route = on_get(
        move |Query(query): Query<HashMap<String, String>>| async move {
            let to = OffsetDateTime::parse(&query["to"], &Rfc3339).unwrap();
            let old = |minutes| to < OffsetDateTime::now_utc() - Duration::minutes(minutes);
            if slow.is_some_and(old) {
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            }
            common::json(StatusCode::OK, &work(&query).to_string())
        },
    );
    Router::new().route("/api/work", route)
}

fn castlist(work: Router) -> Router {
    fixed("/api/sessions", StatusCode::OK, sessions()).merge(work)
}

fn record(id: &str, heading: &str, [from, to]: [&str; 2], minutes: i64, state: &str) -> Value {
    let more = json!({
        "key": "T-1", "heading": heading, "from": from, "to": to, "sentAt": ago(minutes), "state": state,
    });
    message("-w-garden", id, more)
}

/// まだ届いていない物だけを聞かれたら `late` を、ほかは `all` を返す message-records。
fn message_records(all: Vec<Value>, late: Vec<Value>) -> Router {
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

fn app(castlist: &str, message_records: &str, shelf: &str) -> Router {
    lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", castlist),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", message_records),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", shelf),
    ]))
}

#[tokio::test]
async fn 今居るメンバーと_流れと_待つ物と_片付いた物を_1_度に返す() {
    let asking = record("m-2", "ask-tpm", ["T-1", "tpm"], 2, "waiting");
    // 何日も待っている頼みも、返事待ちに数える。
    let brief = record("m-1", "ask-tpm", ["T-1", "tpm"], 3 * 24 * 60, "delivered");
    let castlist = Fake::start(castlist(work_route(None))).await;
    let message_records =
        Fake::start(message_records(vec![asking.clone(), brief], vec![asking])).await;
    let shelf = Fake::start(shelf()).await;
    let app = app(&castlist.url(), &message_records.url(), &shelf.url());
    let board: Board = read(&app, "/api/board").await;

    let members = board.members.ready().unwrap();
    let names: Vec<_> = members.iter().map(|m| &*m.name).collect();
    assert_eq!(names, ["garden-tpm.1", "t-1-swe.1"]);
    assert_eq!((&members[0].wait, members[0].still), (&None, None));
    let wait = members[1].wait.as_ref().unwrap();
    assert_eq!(wait.kind, WaitKind::Work);
    assert_eq!(wait.text.as_deref(), Some("作業中: 花壇の柵"));
    assert_eq!((wait.hand, wait.skewed), (false, false));
    let still = members[1].still.unwrap();
    let minutes = |at: i64| (board.now - at) / 60_000;
    assert_eq!((minutes(still.since), still.told), (4, false));
    assert_eq!(minutes(wait.changed), 30);
    assert_eq!(members[1].lead.as_deref(), Some(LEAD));

    let flow = board.messages.ready().unwrap();
    let ends = |n: usize| {
        let hop = &flow.recent[n];
        (hop.from_id.as_deref(), hop.to_id.as_deref())
    };
    assert_eq!(ends(0), (Some(MAKER), Some(LEAD)));
    assert_eq!((flow.undelivered.len(), flow.cut), (1, false));
    assert!(!flow.partial);
    let Status::Waiting(waiting) = flow.tasks[0].status else {
        panic!("{:?}", flow.tasks);
    };
    assert_eq!(waiting.count, 2);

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
    assert_eq!((done.merged, done.done, done.cut), (2, 1, false));
    assert_eq!(done.recent[0].by.as_deref(), Some("t-1-swe.1"));
    // 送ったセッションのラベル tpm.project から、輪の名（folder の path を名にした物）を付け、1 時間ごとに数える。
    assert_eq!(done.recent[0].project.as_deref(), Some("-w-garden"));
    let merged = done.tally.iter().find(|t| t.kind == "merged").unwrap();
    assert_eq!(
        (merged.project.as_str(), merged.hours[0], merged.hours[20]),
        ("-w-garden", 1, 1)
    );
    // 聞く先の設定が無い。
    assert_eq!(board.ci, None);

    // 今居る物と、課題の一覧と同じ期間に居た物。
    let sessions = asked(&castlist, "/api/sessions");
    let with = |name: &str| sessions.iter().filter(|q| one(q, name).is_some()).count();
    assert_eq!((with("active"), with("activeFrom")), (1, 1));
    // 待ちは、今居る物を聞く時にだけ頼む。
    let present = sessions.iter().find(|q| one(q, "active").is_some());
    assert_eq!(one(present.unwrap(), "include"), Some("wait"));
    assert_eq!(with("include"), 1);
}

#[tokio::test]
async fn 読めない節にだけ_訳を入れる() {
    let refuse = |path: &str| {
        let no = || async { refusal(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", "x") };
        Router::new().route(path, on_get(no))
    };
    let partly = fixed("/api/sessions", StatusCode::OK, sessions()).merge(refuse("/api/work"));
    let castlist = Fake::start(partly).await;
    let board: Board = read(&app(&castlist.url(), NOWHERE, NOWHERE_TOO), "/api/board").await;
    assert_eq!(board.members.ready().unwrap().len(), 2);
    let message_records = Text::new("upstream-failed")
        .with("service", "message-records")
        .with("why", Text::new("upstream-unreachable"));
    assert!(matches!(&board.messages, Section::Failed(why) if *why == message_records));
    assert!(board.pages.failed().is_some() && board.work.failed().is_some());
}

#[tokio::test]
async fn メッセージの続きが読めなければ_読めた所からと_印を付けて返す() {
    let asking = record("m-2", "ask-tpm", ["T-1", "tpm"], 2, "delivered");
    let route = on_get(
        move |Query(query): Query<HashMap<String, String>>| async move {
            if query.contains_key("nextToken") {
                return common::json(StatusCode::INTERNAL_SERVER_ERROR, "{}");
            }
            let mut page = json!({ "messages": [asking] });
            if !query.contains_key("state") {
                page["nextToken"] = json!("1");
            }
            common::json(StatusCode::OK, &page.to_string())
        },
    );
    let message_records = Fake::start(Router::new().route("/api/messages", route)).await;
    let castlist = Fake::start(castlist(work_route(None))).await;
    let app = app(&castlist.url(), &message_records.url(), NOWHERE_TOO);
    let board: Board = read(&app, "/api/board").await;
    let flow = board.messages.ready().unwrap();
    assert_eq!((flow.partial, flow.from), (true, flow.recent[0].sent_at));
    assert_eq!(flow.tasks.len(), 1);
}

#[tokio::test]
async fn 仕事の記録の古い方が遅ければ_新しい方だけを_印を付けて返す() {
    let castlist = Fake::start(castlist(work_route(Some(60)))).await;
    let board: Board = read(&app(&castlist.url(), NOWHERE, NOWHERE_TOO), "/api/board").await;
    let done = board.work.ready().unwrap();
    assert_eq!((done.merged, done.done, done.cut), (1, 1, true));
    assert!(board.members.ready().is_some());
}

#[tokio::test]
async fn 仕事の記録の続きが_足して遅くても_ほかの節は返す() {
    // 1 つずつは間に合うが、続きが在り続ける。
    let route = on_get(|| async {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let page = json!({ "asOf": ago(0), "work": [], "sessions": [], "nextToken": "more" });
        common::json(StatusCode::OK, &page.to_string())
    });
    let castlist = castlist(Router::new().route("/api/work", route));
    let castlist = Fake::start(castlist).await;
    let board: Board = read(&app(&castlist.url(), NOWHERE, NOWHERE_TOO), "/api/board").await;
    let slow = Text::new("upstream-failed")
        .with("service", "castlist")
        .with("why", Text::new("upstream-slow"));
    assert_eq!(board.work.failed(), Some(&slow));
    assert!(board.members.ready().is_some());
}

#[tokio::test]
async fn 引数は受けない() {
    let app = app(NOWHERE, NOWHERE, NOWHERE_TOO);
    let (status, headers, body) = send(&app, get("/api/board?project=p")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    problem(&headers, &body, "ValidationException");
}

#[tokio::test]
async fn 組織の段の設定は_現況のメンバーの段まで届く() {
    let castlist = Fake::start(castlist(work_route(None))).await;
    let message_records = Fake::start(message_records(Vec::new(), Vec::new())).await;
    let shelf = Fake::start(shelf()).await;
    let settings = |director: Option<&str>| {
        let mut pairs = vec![
            ("LIGHTBOARD_CASTLIST_URL", castlist.url()),
            ("LIGHTBOARD_MESSAGE_RECORDS_URL", message_records.url()),
            ("LIGHTBOARD_ARTIFACT_SHELF_URL", shelf.url()),
        ];
        pairs.extend(director.map(|name| ("LIGHTBOARD_DIRECTOR_PROJECT", name.to_owned())));
        pairs
    };
    let tiers = async |director: Option<&str>| {
        let pairs = settings(director);
        let pairs: Vec<(&str, &str)> = pairs.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let board: Board = read(&lightboard::app(&settings_with(&pairs)), "/api/board").await;
        let members = board.members.ready().unwrap().clone();
        members.into_iter().map(|m| m.tier).collect::<Vec<_>>()
    };
    assert_eq!(tiers(Some("garden")).await, [Some(Tier::Director), None]);
    assert_eq!(tiers(None).await, [None, None]);
}
