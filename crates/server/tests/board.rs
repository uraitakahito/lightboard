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
        "url": format!("/timeline?session={id}"),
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
async fn 知らない引数と_候補に無い_hours_は_400() {
    let app = app(NOWHERE, NOWHERE, NOWHERE_TOO);
    let (status, headers, body) = send(&app, get("/api/board?project=p")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    problem(&headers, &body, "ValidationException");
    for path in [
        "/api/board?hours=0",
        "/api/board?hours=2",
        "/api/board?hours=25",
        "/api/board?hours=x",
    ] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        let known = ["1", "3", "6", "12", "24"];
        let why = Text::new("params-hours").with("name", "hours");
        assert_eq!(
            problem(&headers, &body, "ValidationException").why,
            why.with("known", known.as_slice()),
            "{path}"
        );
    }
}

/// 終わった試み 1 つ（`start` 分前に始まり、その 10 分後に終わった）。
fn attempt(
    run: i64,
    workflow: &str,
    event: &str,
    branch: &str,
    conclusion: &str,
    start: i64,
) -> Value {
    json!({
        "repo": "octo/hello", "runId": run, "attempt": 1, "runNumber": run,
        "workflow": format!(".github/workflows/{workflow}.yml"), "event": event, "branch": branch,
        "status": "completed", "conclusion": conclusion,
        "url": format!("https://github.com/octo/hello/actions/runs/{run}"),
        "startedAt": ago(start), "endedAt": ago(start - 10), "hitTimeLimit": false, "jobsKnown": true,
        "seenAt": ago(start - 10), "waiting": [], "running": [{"start": ago(start), "end": ago(start - 10)}],
    })
}

/// `attempts` の試みを返す actions-stopwatch。
fn stopwatch(attempts: Vec<Value>) -> Router {
    let collector = json!({"state": "running", "since": ago(48 * 60), "repos": []});
    let repos = json!({"repos": [{"name": "octo/hello", "recordedSince": ago(48 * 60)}]});
    let timelines = json!({ "timelines": attempts });
    Router::new()
        .route(
            "/api/collector",
            on_get(move || async move { common::json(StatusCode::OK, &collector.to_string()) }),
        )
        .route(
            "/api/repos",
            on_get(move || async move { common::json(StatusCode::OK, &repos.to_string()) }),
        )
        .route(
            "/api/run-timelines",
            on_get(move || async move { common::json(StatusCode::OK, &timelines.to_string()) }),
        )
}

#[tokio::test]
async fn hours_の長さだけ_ci_を聞き_merged_を切らずに渡し_試みの区間は空にする() {
    let castlist = Fake::start(castlist(work_route(None))).await;
    let stopwatch = Fake::start(stopwatch(vec![attempt(
        7, "ci", "push", "main", "success", 30,
    )]))
    .await;
    let app = lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", &castlist.url()),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", NOWHERE),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", NOWHERE_TOO),
        ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", &stopwatch.url()),
    ]));
    let hours_of = |query: &[(String, String)]| {
        let time = |name: &str| OffsetDateTime::parse(one(query, name).unwrap(), &Rfc3339).unwrap();
        (time("to") - time("from")).whole_minutes()
    };
    // 無ければ 3 時間。仕事の記録の merged は、20 時間前の w-1 を入れず、9 分前の w-2 だけ。
    let board: Board = read(&app, "/api/board").await;
    let asked = asked(&stopwatch, "/api/run-timelines");
    assert_eq!(hours_of(&asked[0]), 3 * 60);
    let done = board.work.ready().unwrap();
    let ids: Vec<&str> = done.merges.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["w-2"]);
    let ci = board.ci.as_ref().unwrap().ready().unwrap();
    assert_eq!(ci.attempts.len(), 1);
    assert!(ci.attempts[0].running.is_empty() && ci.attempts[0].waiting.is_empty());

    // 24 時間なら、20 時間前の w-1 も入る（片付いた物の数と recent は、長さに依らない）。
    let board: Board = read(&app, "/api/board?hours=24").await;
    let asked = common::castlist::asked(&stopwatch, "/api/run-timelines");
    assert_eq!(hours_of(asked.last().unwrap()), 24 * 60);
    let done = board.work.ready().unwrap();
    let ids: Vec<&str> = done.merges.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["w-2", "w-1"]);
    assert_eq!((done.merged, done.recent.len()), (2, 3));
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

#[tokio::test]
async fn ci_の試みは_台座が読む物だけを_workflow_ごとに残す() {
    let castlist = Fake::start(castlist(work_route(None))).await;
    let attempts = vec![
        // ci.yml: push の 1・2 は、後の PR の 6 に替わる（塊の色は event を分けない）。
        attempt(1, "ci", "push", "main", "success", 100),
        attempt(2, "ci", "push", "main", "failure", 80),
        // docs.yml は別の workflow なので残る。いちばん新しい取り消しと、その前の数える物の両方を残す。
        attempt(3, "docs", "push", "main", "success", 70),
        attempt(4, "docs", "push", "main", "cancelled", 60),
        // 課題の PR: Key と workflow ごとに、いちばん新しい物。
        attempt(5, "ci", "pull_request", "app-1/impl", "failure", 50),
        attempt(6, "ci", "pull_request", "app-1/impl", "success", 40),
        // release の tag: tag と workflow ごとに。
        attempt(7, "release", "push", "v1.2.0", "success", 30),
    ];
    let stopwatch = Fake::start(stopwatch(attempts)).await;
    let app = lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", &castlist.url()),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", NOWHERE),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", NOWHERE_TOO),
        ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", &stopwatch.url()),
    ]));
    let board: Board = read(&app, "/api/board").await;
    let ci = board.ci.as_ref().unwrap().ready().unwrap();
    let runs: Vec<i64> = ci.attempts.iter().map(|a| a.run).collect();
    // 塊の色は event を分けずに workflow ごとの最新を見るので、ci.yml は push の 1・2 より後の PR の 6 だけが要る。
    assert_eq!(runs, [3, 4, 6, 7]);
}

#[tokio::test]
async fn ci_の試みは_長く走る物と_同じ_key_の_pr_の_workflow_ごとの物を残す() {
    let castlist = Fake::start(castlist(work_route(None))).await;
    // 2 時間前から走っている ci.yml の push。後に始まって先に終わった push の 21 には、始まりで負けても終わりで勝つ。
    let mut long = attempt(20, "ci", "push", "main", "success", 120);
    long["status"] = json!("in_progress");
    long["running"] = json!([{ "start": ago(120) }]);
    long["seenAt"] = json!(ago(0));
    for name in ["endedAt", "conclusion"] {
        long.as_object_mut().unwrap().remove(name);
    }
    let attempts = vec![
        long,
        attempt(21, "ci", "push", "main", "success", 100),
        // 同じ Key の PR で、ci.yml が落ち、docs.yml が通った。どちらも残る（21 は 22 に、始まりでも終わりでも負ける）。
        attempt(22, "ci", "pull_request", "app-2/impl", "failure", 15),
        attempt(23, "docs", "pull_request", "app-2/impl", "success", 14),
    ];
    let stopwatch = Fake::start(stopwatch(attempts)).await;
    let app = lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", &castlist.url()),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", NOWHERE),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", NOWHERE_TOO),
        ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", &stopwatch.url()),
    ]));
    let board: Board = read(&app, "/api/board").await;
    let ci = board.ci.as_ref().unwrap().ready().unwrap();
    let runs: Vec<(i64, bool)> = ci.attempts.iter().map(|a| (a.run, a.live)).collect();
    assert_eq!(runs, [(20, true), (22, false), (23, false)]);
}
