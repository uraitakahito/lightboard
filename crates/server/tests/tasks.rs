//! `GET /api/tasks` と `GET /api/tasks/{key}`: どこまで読むか・どの Key を読むか・誤り。まとめ方は core の試験で見る。
mod common;

use std::collections::HashMap;

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get as on_get;
use common::castlist::{active, asked, sessions_route};
use common::message_records::{FACETS, facets, fixed, list, message};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::exchanges::{Close, Holder};
use lightboard_core::query::one;
use lightboard_core::tasks::{DAY_MS, Status, Tasks, Thread};
use lightboard_core::text::Text;
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_MESSAGE_RECORDS_URL", url)]))
}

/// 今から `hours` 時間前。
fn ago(hours: i64) -> String {
    let at = common::now() - Duration::hours(hours);
    at.format(&Rfc3339).unwrap()
}

/// `hours` 時間前の依頼書。
fn brief(id: &str, key: &str, hours: i64) -> Value {
    let more =
        json!({"key": key, "heading": "brief", "from": "tpm", "to": key, "sentAt": ago(hours)});
    message("p", id, more)
}

/// ほかの project の TPM メンバーの返事と知らせの見出し（Director との物も）。
const REPLIES: [&str; 3] = ["notify-other-tpm", "director-notify", "report-director"];

/// 見出しで読む記録（ほかの project の TPM メンバーの返事と、Director の行の班の TPM の Key の無い記録）を聞かれたか。聞かれたら、
/// 偽の message-records は記録が無いと答える（Key の問いと同じ答えを返すと、見出しの問いが増えても試験に見えない）。
fn replies(query: &HashMap<String, String>) -> bool {
    query.contains_key("heading")
}

fn no_messages() -> axum::response::Response {
    common::json(StatusCode::OK, &json!({"messages": []}).to_string())
}

/// 続きの印（`nextToken`）の、番の答えを返す message-records。
fn pages(pages: Vec<Vec<Value>>) -> Router {
    let route = on_get(
        move |Query(query): Query<HashMap<String, String>>| async move {
            if replies(&query) {
                return no_messages();
            }
            let n: usize = query.get("nextToken").map_or(0, |at| at.parse().unwrap());
            let mut page = json!({ "messages": pages[n] });
            if n + 1 < pages.len() {
                page["nextToken"] = json!((n + 1).to_string());
            }
            common::json(StatusCode::OK, &page.to_string())
        },
    );
    Router::new().route("/api/messages", route)
}

fn keys(tasks: &Tasks) -> Vec<&str> {
    tasks.tasks.iter().map(|t| t.key.as_str()).collect()
}

#[tokio::test]
async fn 期間の始めまで続きを読み_それより前は読まない() {
    let message_records = Fake::start(pages(vec![
        vec![brief("m-4", "A-1", 1), brief("m-3", "B-2", 30)],
        vec![brief("m-2", "C-3", 60), brief("m-1", "D-4", 24 * 5)],
        vec![brief("m-0", "E-5", 24 * 40)],
    ]))
    .await;
    let app = app(&message_records.url());
    let answer: Tasks = read(&app, "/api/tasks?days=3&project=p").await;
    assert_eq!(keys(&answer), ["A-1", "B-2", "C-3"]);
    assert_eq!((answer.read, answer.partial), (3, false));
    let now = lightboard_core::clock::millis(OffsetDateTime::now_utc());
    assert!((now - 3 * DAY_MS - answer.from).abs() < 60_000);
    let (read_replies, asked): (Vec<_>, Vec<_>) = asked(&message_records, "/api/messages")
        .into_iter()
        .partition(|query| one(query, "heading").is_some());
    assert_eq!(asked.len(), 2, "期間より前の続きは聞かない");
    // ほかの project の TPM メンバーの返事は、見出しごとに（Director との物も）、どの project の物も読む。
    let mut headings: Vec<_> = read_replies
        .iter()
        .filter_map(|q| one(q, "heading"))
        .collect();
    headings.sort_unstable();
    let mut want = REPLIES.to_vec();
    want.sort_unstable();
    assert_eq!(headings, want);
    assert!(read_replies.iter().all(|q| one(q, "project").is_none()));
    for query in &asked {
        assert_eq!(one(query, "project"), Some("p"));
        assert_eq!(one(query, "maxResults"), Some("1000"));
    }

    // 既定は 7 日。30 日なら、終わりまで読む。
    let answer: Tasks = read(&app, "/api/tasks").await;
    assert_eq!(keys(&answer), ["A-1", "B-2", "C-3", "D-4"]);
    let answer: Tasks = read(&app, "/api/tasks?days=14").await;
    assert_eq!(answer.read, 4);
}

#[tokio::test]
async fn 続きが止まるか誤れば_読めた所までを返す() {
    let second = |n: &str| match n {
        "slow" => Some(std::time::Duration::from_secs(30)),
        _ => None,
    };
    for kind in ["slow", "refused"] {
        let wait = second(kind);
        let route = on_get(
            move |Query(query): Query<HashMap<String, String>>| async move {
                if replies(&query) {
                    return no_messages();
                }
                if !query.contains_key("nextToken") {
                    let page = json!({"messages": [brief("m-2", "A-1", 1)], "nextToken": "1"});
                    return common::json(StatusCode::OK, &page.to_string());
                }
                if let Some(wait) = wait {
                    tokio::time::sleep(wait).await;
                }
                common::json(StatusCode::INTERNAL_SERVER_ERROR, "{}")
            },
        );
        let routes = Router::new().route("/api/messages", route);
        let message_records =
            Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
        let app = app(&message_records.url());
        let (tasks, thread) = tokio::join!(
            read::<Tasks>(&app, "/api/tasks"),
            read::<Thread>(&app, "/api/tasks/A-1")
        );
        assert_eq!((keys(&tasks), tasks.partial), (vec!["A-1"], true), "{kind}");
        assert_eq!(tasks.from, tasks.tasks[0].last, "読めた所から後だけ");
        assert_eq!((thread.messages.len(), thread.partial), (1, true), "{kind}");
    }
}

#[tokio::test]
async fn 名指した_project_のやりとりを返し_同じ_key_の在るほかの_project_も挙げる() {
    let of = |project: &str, id: &str, hours: i64| {
        let mut row = brief(id, "A-1", hours);
        row["project"] = json!(project);
        row
    };
    let messages = json!({"messages": [of("q", "m-2", 1), of("p", "m-1", 5)]});
    let routes = list(messages).merge(fixed(FACETS, StatusCode::OK, facets()));
    let message_records = Fake::start(routes).await;
    let app = app(&message_records.url());
    for (path, project) in [("A-1", "q"), ("A-1?project=p", "p"), ("A-1?project=q", "q")] {
        let thread: Thread = read(&app, &format!("/api/tasks/{path}")).await;
        assert_eq!(thread.project, project);
        assert_eq!(thread.projects, ["p", "q"]);
        assert_eq!(thread.messages.len(), 1);
    }
    let (status, _, _) = send(&app, get("/api/tasks/A-1?project=r")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn 返事の先を付け始める前の頼みは_返事待ちにしない() {
    let messages = json!({"messages": [brief("m-2", "A-1", 1), brief("m-1", "B-2", 10)]});
    let message_records = Fake::start(list(messages)).await;
    let since = ago(5);
    let settings = settings_with(&[
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", &message_records.url()),
        ("LIGHTBOARD_EXCHANGES_SINCE", &since),
    ]);
    let answer: Tasks = read(&lightboard::app(&settings), "/api/tasks").await;
    let holders: Vec<_> = answer.tasks.iter().map(|t| t.status.holder()).collect();
    assert_eq!(holders, [Some(Holder::Member), None]);
}

#[tokio::test]
async fn 課題_1_つは_メンバーの_key_の記録も読む() {
    let route = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        let messages = match query["key"].as_str() {
            "A-1" => vec![
                message(
                    "p",
                    "q",
                    json!({"key": "A-1", "heading": "ask-review", "from": "A-1", "to": "A-1.staff", "sentAt": ago(3)}),
                ),
                brief("b", "A-1", 5),
            ],
            "A-1.staff" => vec![message(
                "p",
                "v",
                json!({"key": "A-1.staff", "heading": "review", "from": "A-1.staff", "to": "A-1", "sentAt": ago(2), "replyTo": "q"}),
            )],
            "A-1.api" => vec![brief("c", "A-1.api", 4)],
            other => panic!("聞かないはずの Key: {other}"),
        };
        common::json(StatusCode::OK, &json!({ "messages": messages }).to_string())
    });
    let mut counts = facets();
    counts["keys"] = json!([
        {"value": "A-1", "count": 2}, {"value": "A-1.api", "count": 1},
        {"value": "A-1.staff", "count": 1}, {"value": "A-12", "count": 9},
    ]);
    let routes = Router::new().route("/api/messages", route);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, counts))).await;
    let thread: Thread = read(&app(&message_records.url()), "/api/tasks/A-1").await;
    let ids: Vec<_> = thread.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["b", "c", "q", "v"]);
    let closes: Vec<_> = thread.built.exchanges.iter().map(|e| e.close).collect();
    assert_eq!(closes, [Close::Waiting, Close::Waiting, Close::Replied(3)]);
    assert!(matches!(thread.status, Status::Waiting(w) if w.count == 2));
    assert!(!thread.partial && !thread.unsure);
    assert_eq!(one(&asked(&message_records, FACETS)[0], "key"), Some("A-1"));
}

#[tokio::test]
async fn ほかの_project_の_tpm_の返事を見出しで読み_頼みを閉じる() {
    let route = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        let ask = |id: &str, key: &str, hours| {
            let more = json!({"key": key, "heading": "ask-other-tpm", "from": "tpm", "to": "tpm", "sentAt": ago(hours)});
            message("p", id, more)
        };
        // 返事は、課題の Key を付けずに返した物（tpm）も、返した側の課題の Key を付けた物も、見出しで読む。
        // 時刻は、どれも別の値にする（同じ「何時間前」を別々に作ると、ミリ秒の差で並びが替わる）。
        let reply = |id: &str, key: &str, to: &str, hours| {
            let more = json!({"key": key, "heading": "notify-other-tpm", "from": "tpm", "to": "tpm", "sentAt": ago(hours), "replyTo": to});
            message("o", id, more)
        };
        let messages = if replies(&query) {
            // 返事は notify-other-tpm の物だけ（Director との見出しの返事は無い）。
            match query.get("heading").map(String::as_str) {
                Some("notify-other-tpm") => {
                    vec![reply("r", "tpm", "a", 2), reply("k", "O-3", "a2", 1)]
                }
                _ => Vec::new(),
            }
        } else {
            match query.get("key").map(String::as_str) {
                Some("A-1") => vec![
                    ask("a2", "A-1", 3),
                    ask("a", "A-1", 4),
                    brief("b", "A-1", 5),
                ],
                None => vec![
                    ask("u", "tpm", 3),
                    ask("a2", "A-1", 3),
                    ask("a", "A-1", 4),
                    brief("b", "A-1", 5),
                ],
                Some(_) => Vec::new(),
            }
        };
        common::json(StatusCode::OK, &json!({ "messages": messages }).to_string())
    });
    let routes = Router::new().route("/api/messages", route);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let app = app(&message_records.url());

    let thread: Thread = read(&app, "/api/tasks/A-1").await;
    let ids: Vec<_> = thread
        .messages
        .iter()
        .map(|m| (m.project.as_str(), m.id.as_str()))
        .collect();
    assert_eq!(
        ids,
        [("p", "b"), ("p", "a"), ("p", "a2"), ("o", "r"), ("o", "k")]
    );
    assert_eq!(thread.projects, ["p"]);
    let closes: Vec<_> = thread.built.exchanges.iter().map(|e| e.close).collect();
    assert_eq!(
        closes,
        [Close::Waiting, Close::Replied(3), Close::Replied(4)]
    );
    // 返事は、いちばん古い頼みの時刻から後を読む。
    let read_replies: Vec<_> = asked(&message_records, "/api/messages")
        .into_iter()
        .filter(|q| one(q, "heading").is_some())
        .collect();
    assert_eq!(read_replies.len(), REPLIES.len());

    // 一覧も同じ。project で絞っても、返事はどの project の物も読む。課題の Key を付けずに送った頼み（tpm）は、その project の
    // TPM メンバーの行（tpm）に出て、返事が無ければ返事待ち。
    let tasks: Tasks = read(&app, "/api/tasks?project=p").await;
    // 並びは最新の記録の新しい順（A-1 には、足した返事が最新）。
    assert_eq!(keys(&tasks), ["A-1", "tpm"]);
    let holder = |n: usize| tasks.tasks[n].status.holder();
    assert_eq!(
        (holder(0), holder(1)),
        (Some(Holder::Member), Some(Holder::Tpm))
    );
}

/// 組織の名の project の、Director の行の記録。`more` に Key が無ければ、班の TPM の送った本物の形（Key 無し）。
fn org(id: &str, heading: &str, from: &str, to: &str, hours: i64, more: Value) -> Value {
    let mut out = json!({"heading": heading, "from": from, "to": to, "sentAt": ago(hours)});
    for (name, value) in more.as_object().unwrap() {
        out[name] = value.clone();
    }
    message("org", id, out)
}

/// Director の行を、Key（`director`）で引けば `keyed` を、見出しで引けば `headed` の見出しの物を返す message-records。
fn director_records(keyed: Vec<Value>, headed: Vec<Value>) -> Router {
    let route = on_get(
        move |Query(query): Query<HashMap<String, String>>| async move {
            let messages: Vec<Value> = match (query.get("key"), query.get("heading")) {
                (Some(key), _) if key == "director" => keyed.clone(),
                (_, Some(heading)) => headed
                    .iter()
                    .filter(|m| m["heading"] == heading.as_str())
                    .cloned()
                    .collect(),
                _ => Vec::new(),
            };
            common::json(StatusCode::OK, &json!({ "messages": messages }).to_string())
        },
    );
    Router::new().route("/api/messages", route)
}

/// 見出しで聞いた問いの、見出し（並べた物）。
fn headings_asked(message_records: &Fake) -> Vec<String> {
    let asked = asked(message_records, "/api/messages");
    let mut headings: Vec<String> = asked
        .iter()
        .filter_map(|q| one(q, "heading").map(str::to_owned))
        .collect();
    headings.sort_unstable();
    headings
}

#[tokio::test]
async fn director_の行は_班の_tpm_の_key_の無い問いと答えを見出しで読み_頼みを閉じる() {
    let director = json!({"key": "director"});
    let keyed = vec![
        org(
            "n",
            "director-notify",
            "director",
            "tpm/ai",
            1,
            json!({"key": "director", "replyTo": "u"}),
        ),
        org(
            "i",
            "instruct",
            "director",
            "tpm/web-capture",
            5,
            director.clone(),
        ),
    ];
    let headed = vec![
        // 班の TPM の本物の形（Key 無し・送り手 tpm/<班>）。
        org("u", "ask-director", "tpm/ai", "director", 3, json!({})),
        org(
            "r",
            "report-director",
            "tpm/web-capture",
            "director",
            4,
            json!({"replyTo": "i"}),
        ),
        // 前の形（Key tpm・ほかの project）は、Director の行に入れない。
        message(
            "o",
            "old",
            json!({"key": "tpm", "heading": "report-director", "from": "tpm", "to": "tpm", "sentAt": ago(2), "replyTo": "x"}),
        ),
    ];
    let routes = director_records(keyed, headed);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let thread: Thread = read(&app(&message_records.url()), "/api/tasks/director").await;
    let ids: Vec<_> = thread.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["i", "r", "u", "n"]);
    assert_eq!(thread.projects, ["org"]);
    // どの頼みも返事で閉じ、返事は頼みに結ばれる（singles に落ちない）。
    let closes: Vec<_> = thread.built.exchanges.iter().map(|e| e.close).collect();
    assert_eq!(closes, [Close::Replied(1), Close::Replied(3)]);
    assert!(
        thread.built.singles.is_empty(),
        "{:?}",
        thread.built.singles
    );
    assert!(
        !matches!(thread.status, Status::Waiting(_)),
        "{:?}",
        thread.status
    );
    // 班の TPM の記録は、Key の頼みの有る無しに依らず、2 つの見出しで読む（report-director は、ほかの project の返事の読みとも重なる）。
    let headings = headings_asked(&message_records);
    assert!(headings.iter().any(|h| h == "ask-director"), "{headings:?}");
    let reports = headings.iter().filter(|h| *h == "report-director").count();
    assert_eq!(reports, 2, "{headings:?}");
}

#[tokio::test]
async fn director_の行は_key_の記録が無くても_班の_tpm_の問いを返事待ちで返す() {
    let headed = vec![org("u", "ask-director", "tpm/ai", "director", 3, json!({}))];
    let routes = director_records(Vec::new(), headed);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let thread: Thread = read(&app(&message_records.url()), "/api/tasks/director").await;
    let ids: Vec<_> = thread.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["u"]);
    let closes: Vec<_> = thread.built.exchanges.iter().map(|e| e.close).collect();
    assert_eq!(closes, [Close::Waiting]);
    assert!(
        matches!(thread.status, Status::Waiting(w) if w.count == 1),
        "{:?}",
        thread.status
    );
}

#[tokio::test]
async fn director_の行は_班の_tpm_の記録を読めなければ誤りにする() {
    let director = json!({"key": "director"});
    let keyed = vec![org("i", "instruct", "director", "tpm/ai", 5, director)];
    let route = on_get(move |Query(query): Query<HashMap<String, String>>| {
        let keyed = keyed.clone();
        async move {
            if query.get("heading").is_some_and(|h| h == "ask-director") {
                return common::json(StatusCode::INTERNAL_SERVER_ERROR, "{}");
            }
            let messages = match query.get("key") {
                Some(key) if key == "director" => keyed,
                _ => Vec::new(),
            };
            common::json(StatusCode::OK, &json!({ "messages": messages }).to_string())
        }
    });
    let routes = Router::new().route("/api/messages", route);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let app = app(&message_records.url());
    let (status, _, _) = send(&app, get("/api/tasks/director")).await;
    assert!(status.is_server_error(), "{status}");
}

#[tokio::test]
async fn ほかの_key_では_班の_tpm_の記録を見出しで読まない() {
    let message_records = Fake::start(pages(vec![vec![brief("b", "A-1", 5)]])).await;
    let _: Thread = read(&app(&message_records.url()), "/api/tasks/A-1").await;
    let headings = headings_asked(&message_records);
    assert!(
        !headings.iter().any(|h| h == "ask-director"),
        "{headings:?}"
    );
}

#[tokio::test]
async fn ほかの_project_の_tpm_の返事が読めなくても_課題は返事無しで返す() {
    let route = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        if replies(&query) {
            return common::json(StatusCode::INTERNAL_SERVER_ERROR, "{}");
        }
        let more = json!({"key": "A-1", "heading": "ask-other-tpm", "from": "tpm", "to": "tpm", "sentAt": ago(3)});
        let messages = vec![message("p", "a", more)];
        common::json(StatusCode::OK, &json!({ "messages": messages }).to_string())
    });
    let routes = Router::new().route("/api/messages", route);
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let app = app(&message_records.url());
    let thread: Thread = read(&app, "/api/tasks/A-1").await;
    assert_eq!((thread.messages.len(), thread.partial), (1, false));
    assert_eq!(thread.status.holder(), Some(Holder::Tpm));
    let tasks: Tasks = read(&app, "/api/tasks").await;
    assert_eq!((keys(&tasks), tasks.partial), (vec!["A-1"], false));
}

#[tokio::test]
async fn 候補が引けない時と_候補に入りきらない古い課題は_メンバーの分の印を付けて返す() {
    let messages = || list(json!({"messages": [brief("b", "A-1", 5)]}));
    let refused = fixed(FACETS, StatusCode::INTERNAL_SERVER_ERROR, json!({}));
    let mut many = facets();
    let count = |n| json!({"value": format!("K-{n}"), "count": 1});
    many["keys"] = (0..101).map(count).collect();
    for facets in [refused, fixed(FACETS, StatusCode::OK, many)] {
        let message_records = Fake::start(messages().merge(facets)).await;
        let thread: Thread = read(&app(&message_records.url()), "/api/tasks/A-1?project=p").await;
        // どの Key を聞いても同じ記録を返す偽の message-records。同じ記録は 1 つにする。
        assert_eq!(thread.messages.len(), 1);
        assert!(thread.unsure && !thread.partial);
    }
}

#[tokio::test]
async fn 記録の無い課題と_課題の_key_でない名は_404() {
    let empty = list(json!({"messages": []}));
    let message_records = Fake::start(empty.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let app = app(&message_records.url());
    for (path, key) in [
        ("/api/tasks/A-9", "A-9"),
        ("/api/tasks/A.staff", "A.staff"),
        ("/api/tasks/%FF", "%FF"),
    ] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            problem(&headers, &body, "NotFound").why,
            Text::new("tasks-none").with("key", key)
        );
    }
    let asked = asked(&message_records, "/api/messages");
    assert!(
        asked
            .iter()
            .all(|query| one(query, "key") != Some("A.staff"))
    );
}

#[tokio::test]
async fn 知らない引数と_期間の候補に無い日数は_400() {
    let app = app(NOWHERE);
    for path in ["/api/tasks?days=2", "/api/tasks?days=x"] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let known = ["3", "7", "14", "30", "90"];
        let why = Text::new("params-days").with("name", "days");
        assert_eq!(
            problem(&headers, &body, "ValidationException").why,
            why.with("known", known.as_slice())
        );
    }
    for path in ["/api/tasks?waiting=1", "/api/tasks/A-1?at=x"] {
        assert_eq!(send(&app, get(path)).await.0, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn message_records_が止まっていれば_訳を添えて返す() {
    let app = app(NOWHERE);
    for path in ["/api/tasks", "/api/tasks/A-1"] {
        let (status, headers, body) = send(&app, get(path)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        problem(&headers, &body, "Unavailable");
    }
}

/// 偽の castlist の、`A-1` のメンバーのセッション（`exited` は、終わった時刻）。
fn member(exited: Option<String>) -> Value {
    let mut row = active()[0].clone();
    row["labels"] = json!({"tpm.key": "A-1", "tpm.project": "p"});
    row["present"] = json!(exited.is_none());
    if let Some(exited) = exited {
        row["lastExitedAt"] = json!(exited);
    }
    row
}

#[tokio::test]
async fn メンバーのセッションが終わった課題は_返事待ちにしない_castlist_が読めなければ待ちのまま() {
    let routes = list(json!({"messages": [brief("b", "A-1", 5)]}));
    let message_records = Fake::start(routes.merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let page = |sessions: Vec<Value>| json!({"asOf": "2026-11-22T06:00:00Z", "sessions": sessions});
    let refused = Router::new();
    let route = |page| sessions_route(page, std::time::Duration::ZERO);
    for (castlist, waits) in [
        (route(page(vec![member(Some(ago(4)))])), false),
        (route(page(vec![member(Some(ago(4))), member(None)])), true),
        (route(page(vec![member(Some(ago(6)))])), true),
        (refused, true),
    ] {
        let castlist = Fake::start(castlist).await;
        let app = lightboard::app(&settings_with(&[
            ("LIGHTBOARD_MESSAGE_RECORDS_URL", &message_records.url()),
            ("LIGHTBOARD_CASTLIST_URL", &castlist.url()),
        ]));
        let tasks: Tasks = read(&app, "/api/tasks").await;
        let thread: Thread = read(&app, "/api/tasks/A-1").await;
        for status in [tasks.tasks[0].status, thread.status] {
            assert_eq!(status.holder().is_some(), waits);
        }
        let asked = asked(&castlist, "/api/sessions");
        assert!(one(&asked[0], "activeFrom").is_some());
        assert_eq!(one(&asked[1], "label"), Some("tpm.key:A-1"));
    }
}
