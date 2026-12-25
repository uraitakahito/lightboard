//! 相関図で選んだ物のパネル: `GET /api/network/sessions/{id}` と `GET /api/network/tasks/{key}`。
mod common;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::castlist::{asked, page, refusal, row, usage_route};
use common::message_records::{FACETS, facets, fixed, list, message};
use common::network::{PM, STAFF, STRAY, SWE, TPM, drawn, link, ok, session, sessions_route};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::graph::panel::{Relative, SessionPanel, TaskPanel};
use lightboard_core::period::parse;
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};

const HOUR: i64 = 3_600_000;

fn app(castlist: &str, message_records: &str) -> Router {
    lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", castlist),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", message_records),
    ]))
}

/// 12-03 の `time`（`01:00`）。
fn at(time: &str) -> i64 {
    parse(&format!("2026-12-03T{time}:00Z")).unwrap()
}

fn iso(time: &str) -> String {
    format!("2026-12-03T{time}:00Z")
}

fn why(service: &str, why: Text) -> Text {
    Text::new("upstream-failed")
        .with("service", service)
        .with("why", why)
}

/// GetSession の答え。指定は opus、初めの実際は sonnet で、/clear で退いた。
fn detail() -> Value {
    let setting = |source: &str, model: &str, time: &str| {
        json!({
            "sessionId": SWE, "model": model, "effort": "high", "source": source,
            "sentAt": iso(time), "receivedAt": iso(time), "clockSkew": false,
        })
    };
    let event = |id: &str, kind: &str, detail: Value, sent: &str, time: &str| {
        json!({
            "id": id, "sessionId": SWE, "type": kind, "detail": detail,
            "sentAt": iso(sent), "receivedAt": iso(time), "clockSkew": sent != time,
        })
    };
    let binding = |kind: &str, value: &str, is_key: bool, time: &str| {
        json!({
            "issuer": "test", "type": kind, "value": value, "isKey": is_key,
            "sentAt": iso(time), "receivedAt": iso(time),
        })
    };
    json!({
        "id": SWE, "name": "app-12-swe.1", "kind": "ai", "issuer": "test", "cli": "claude",
        "sentAt": iso("01:00"), "receivedAt": iso("01:00"), "clockSkew": false,
        "labels": {"tpm.role": "software-engineer", "tpm.key": "APP-12", "note": "x"},
        "bindings": [
            binding("claude.session", "s-1", true, "01:00"),
            binding("cmux.workspace", "workspace:1", false, "01:00"),
            binding("cmux.workspace", "workspace:2", false, "02:00"),
        ],
        "currentBindings": [
            binding("claude.session", "s-1", true, "01:00"),
            binding("cmux.workspace", "workspace:2", false, "02:00"),
        ],
        "events": [
            event("e-1", "entered", json!({}), "01:00", "01:00"),
            event(
                "e-2", "compacted",
                json!({"source": "auto", "reason": "full", "preTokens": 900, "postTokens": 80}),
                "03:00", "03:00",
            ),
            event("e-3", "cleared", json!({"reason": "clear"}), "05:00", "04:00"),
        ],
        "settings": [
            setting("requested", "claude-opus-5-5", "01:00"),
            setting("observed", "claude-sonnet-5", "01:30"),
        ],
        "currentSettings": setting("observed", "claude-sonnet-5", "01:30"),
        "linksIn": [link("l1", "launched", TPM, SWE)],
        "linksOut": [link("l2", "launched", SWE, STAFF), link("l3", "continued", SWE, STRAY)],
        "state": {
            "presence": "cleared", "present": false, "inferred": false,
            "enteredAt": iso("01:00"), "exitedAt": iso("04:00"),
        },
        "asOf": iso("06:00"),
    })
}

/// GetSessionLineage の答え（`STRAY` の行は無い）。
fn lineage() -> Value {
    let mut pm = session(PM, "person.1", json!({}), false);
    pm["kind"] = json!("human");
    json!({
        "asOf": iso("06:00"), "sessionId": SWE,
        "nodes": [
            pm,
            session(TPM, "app-tpm.13", json!({}), true),
            session(SWE, "app-12-swe.1", json!({}), false),
            session(STAFF, "app-12-staff.1", json!({}), true),
        ],
        "edges": [
            link("l4", "launched", PM, TPM),
            link("l1", "launched", TPM, SWE),
            link("l2", "launched", SWE, STAFF),
            link("l3", "continued", SWE, STRAY),
        ],
    })
}

/// セッション `SWE` を、答え `detail` で返す道。
fn of_session(detail: Value) -> Router {
    let answer = route(move || async move { ok(&detail) });
    Router::new().route(&format!("/api/sessions/{SWE}"), answer)
}

fn lineage_route() -> Router {
    let answer = route(|| async { ok(&lineage()) });
    Router::new().route(&format!("/api/sessions/{SWE}/lineage"), answer)
}

fn used() -> Router {
    let rows = vec![
        row(SWE, None, &iso("01:10"), (3, 500, 61_000), &[]),
        row(SWE, None, &iso("01:40"), (1, 200, 230_000), &[]),
        row(SWE, Some("Explore"), &iso("02:10"), (4, 50, 900_000), &[]),
    ];
    let session = json!({"id": SWE, "name": "app-12-swe.1", "labels": {}});
    usage_route(vec![page(rows, vec![session], None)], None)
}

fn path() -> String {
    format!("/api/network/sessions/{SWE}")
}

#[tokio::test]
async fn セッションの記録を_表示の字に組まずに返す() {
    let castlist = Fake::start(of_session(detail()).merge(lineage_route()).merge(used())).await;
    let panel: SessionPanel = read(&app(&castlist.url(), NOWHERE), &path()).await;
    assert_eq!(
        (&*panel.id, &*panel.name, &*panel.kind, &*panel.issuer),
        (SWE, "app-12-swe.1", "ai", "test")
    );
    assert_eq!(panel.cli.as_deref(), Some("claude"));
    assert_eq!((panel.as_of, panel.registered), (at("06:00"), at("01:00")));
    assert_eq!(panel.task.as_deref(), Some("APP-12"));
    assert_eq!(
        (panel.on_axis, panel.key.as_deref()),
        (false, Some("APP-12"))
    );
    assert_eq!(panel.labels["note"], "x");
    assert_eq!((panel.present, panel.inferred), (false, false));
    assert_eq!(panel.presence.as_deref(), Some("cleared"));
    assert_eq!(
        (panel.entered, panel.exited),
        (Some(at("01:00")), Some(at("04:00")))
    );
    // 出来事 1 つの時計がずれている。
    assert!(panel.skewed);

    let settings: Vec<_> = panel
        .settings
        .iter()
        .map(|s| (&*s.source, &*s.model, s.mismatch))
        .collect();
    assert_eq!(
        settings,
        [
            ("requested", "claude-opus-5-5", false),
            ("observed", "claude-sonnet-5", true),
        ]
    );
    assert_eq!(panel.setting.unwrap().model, "claude-sonnet-5");

    let bindings: Vec<_> = panel
        .bindings
        .iter()
        .map(|b| (&*b.value, b.is_key, b.current))
        .collect();
    assert_eq!(
        bindings,
        [
            ("s-1", true, true),
            ("workspace:1", false, false),
            ("workspace:2", false, true),
        ]
    );

    let [entered, compacted, cleared] = &panel.events[..] else {
        panic!("{:?}", panel.events);
    };
    assert_eq!(
        (&*entered.kind, entered.detail.as_deref()),
        ("entered", None)
    );
    assert_eq!(compacted.reason.as_deref(), Some("full"));
    assert_eq!(compacted.source.as_deref(), Some("auto"));
    assert_eq!(compacted.tokens, Some((900, 80)));
    assert_eq!(
        compacted.detail.as_deref(),
        Some(r#"{"postTokens":80,"preTokens":900}"#)
    );
    assert_eq!((cleared.at, cleared.sent_at), (at("04:00"), at("05:00")));
    assert!(cleared.skewed && !compacted.skewed);
}

#[tokio::test]
async fn 分身で始まったセッションの最初の登場は_分身の時刻() {
    let mut forked = detail();
    forked["events"][0]["type"] = json!("forked");
    forked["state"].as_object_mut().unwrap().remove("enteredAt");
    let castlist = Fake::start(of_session(forked)).await;
    let panel: SessionPanel = read(&app(&castlist.url(), NOWHERE), &path()).await;
    assert_eq!(panel.entered, Some(at("01:00")));
}

#[tokio::test]
async fn 起こした人を根から並べ_名の分からない物は_id_だけにする() {
    let castlist = Fake::start(of_session(detail()).merge(lineage_route()).merge(used())).await;
    let panel: SessionPanel = read(&app(&castlist.url(), NOWHERE), &path()).await;
    let family = panel.family.ready().unwrap();
    let names = |relatives: &[Relative]| -> Vec<Option<String>> {
        relatives.iter().map(|r| r.name.clone()).collect()
    };
    let name = |name: &str| Some(name.to_owned());
    assert_eq!(
        names(&family.ancestors),
        [name("person.1"), name("app-tpm.13")]
    );
    assert_eq!(names(&family.children), [name("app-12-staff.1")]);
    assert_eq!(names(&family.after), [None]);
    assert_eq!(family.after[0].id, STRAY);
    assert!(family.before.is_empty());
}

#[tokio::test]
async fn 使用量は_直近_31_日のそのセッションの行から_数と時ごとの最大を返す() {
    let castlist = Fake::start(of_session(detail()).merge(lineage_route()).merge(used())).await;
    let panel: SessionPanel = read(&app(&castlist.url(), NOWHERE), &path()).await;
    let usage = panel.usage.ready().unwrap();
    assert_eq!(usage.window.to - usage.window.from, 31 * 24 * HOUR);
    assert_eq!(usage.window.to % HOUR, 0);
    let total = &usage.total;
    assert_eq!((total.cost, total.helper_cost), (750, 50));
    assert_eq!((total.api_request_count, total.helper_requests), (8, 4));
    let peaks: Vec<_> = usage.peaks.iter().map(|p| (p.at, p.tokens)).collect();
    assert_eq!(peaks, [(at("01:00"), 230_000)]);
    assert_eq!(usage.cut, None);
    let asked = asked(&castlist, "/api/usage");
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "sessionId"), Some(SWE));
    assert_eq!(one(&asked[0], "label"), None);
}

#[tokio::test]
async fn 線の先と使用量を読めなければ_その節にだけ訳を入れる() {
    let castlist = Fake::start(of_session(detail())).await;
    let panel: SessionPanel = read(&app(&castlist.url(), NOWHERE), &path()).await;
    let missing = why(
        "castlist",
        Text::new("upstream-returned").with("status", 404),
    );
    assert_eq!(panel.family, Section::Failed(missing.clone()));
    assert_eq!(panel.usage, Section::Failed(missing));
    assert_eq!(panel.events.len(), 3);
}

#[tokio::test]
async fn 無いセッションは_404_聞けなければ_503_知らない引数は_400() {
    let refused = |status, kind: &'static str| {
        let answer = route(move || async move { refusal(status, kind, "x") });
        Router::new().route("/api/sessions/{id}", answer)
    };
    let none = Fake::start(refused(StatusCode::NOT_FOUND, "NotFound")).await;
    let bad = Fake::start(refused(StatusCode::BAD_REQUEST, "ValidationException")).await;
    for (url, id) in [(none.url(), SWE), (bad.url(), "nope")] {
        let path = format!("/api/network/sessions/{id}");
        let (status, headers, body) = send(&app(&url, NOWHERE), get(&path)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        let expected = Text::new("network-session-none").with("id", id);
        assert_eq!(problem(&headers, &body, "NotFound").why, expected);
    }
    let app = app(NOWHERE, NOWHERE);
    let (status, _, body) = send(&app, get(&path())).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    for query in ["nope=1", "from=x", "to=x", "label=nocolon"] {
        let (status, _, body) = send(&app, get(&format!("{}?{query}", path()))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
    }
}

const DAY: &str = "from=2026-12-03T00:00:00Z&to=2026-12-04T00:00:00Z";

/// APP-12 の依頼書と、返事の無い頼み。
fn messages() -> Value {
    let of = |id: &str, more: Value| {
        let mut message = message("p", id, more);
        message["key"] = json!("APP-12");
        message
    };
    json!({"messages": [
        of("m-2", json!({"sentAt": iso("02:00"), "expectsReply": true})),
        of("m-1", json!({"heading": "brief", "from": "tpm", "to": "APP-12", "sentAt": iso("01:00")})),
    ]})
}

async fn message_records() -> Fake {
    Fake::start(list(messages()).merge(fixed(FACETS, StatusCode::OK, facets()))).await
}

#[tokio::test]
async fn 課題の筋のセッションと_メッセージの数を返す() {
    let castlist = Fake::start(drawn()).await;
    let message_records = message_records().await;
    let app = app(&castlist.url(), &message_records.url());
    let path = format!("/api/network/tasks/APP-12?label=team:x&{DAY}");
    let panel: TaskPanel = read(&app, &path).await;
    assert_eq!((&*panel.key, panel.truncated), ("APP-12", false));
    assert_eq!(panel.as_of, at("12:00"));
    assert_eq!(
        (panel.window.from, panel.window.to),
        (at("00:00"), at("00:00") + 24 * HOUR)
    );
    let lane = panel.lane.unwrap();
    // 稼働中のセッションが居ても、期間の終わりが過ぎていれば、筋は今まで伸びない。
    assert_eq!((lane.start, lane.live), (at("01:00"), false));
    assert_eq!(lane.end, panel.window.to);
    let members: Vec<_> = lane
        .sessions
        .iter()
        .map(|s| (&*s.id, s.role.as_deref(), s.present))
        .collect();
    assert_eq!(
        members,
        [
            (SWE, Some("software-engineer"), false),
            (STAFF, Some("staff-engineer"), true),
        ]
    );
    let counted = panel.messages.ready().unwrap().as_ref().unwrap();
    assert_eq!((&*counted.project, counted.count), ("p", 2));
    assert_eq!((counted.last, counted.partial), (at("02:00"), false));
    // 図と同じラベルと期間で聞く。
    let asked = asked(&castlist, "/api/sessions");
    let drawn = asked.iter().find(|q| one(q, "activeFrom").is_some());
    assert_eq!(drawn.and_then(|q| one(q, "label")), Some("team:x"));

    // 課題 1 つのやりとりの答えと、同じ数。
    let thread: lightboard_core::tasks::Thread = read(&app, "/api/tasks/APP-12").await;
    assert_eq!(counted.count, thread.messages.len());
    assert_eq!(counted.exchanges, thread.built.exchanges.len());
    assert_eq!(counted.waiting, thread.built.waiting().count());
}

#[tokio::test]
async fn 大小の違う_key_は_筋の字に合わせて_記録を読み直す() {
    let castlist = Fake::start(drawn()).await;
    let message_records = message_records().await;
    let path = format!("/api/network/tasks/app-12?{DAY}");
    let panel: TaskPanel = read(&app(&castlist.url(), &message_records.url()), &path).await;
    assert_eq!(panel.key, "APP-12");
    assert!(panel.lane.is_some());
    let asked = asked(&message_records, "/api/messages");
    let keys: Vec<_> = asked.iter().filter_map(|q| one(q, "key")).collect();
    // 1 組の Key（本体と .staff）は並べて聞くので、組の中の届く順は決まらない。守るのは、URL の字の組を読んだ後に、筋の字の
    // 組を読み直す順だけ。
    let group = |keys: &[&str]| -> Vec<String> {
        let mut keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        keys.sort_unstable();
        keys
    };
    assert_eq!(keys.len(), 4, "{keys:?}");
    assert_eq!(group(&keys[..2]), ["app-12", "app-12.staff"], "{keys:?}");
    assert_eq!(group(&keys[2..]), ["APP-12", "APP-12.staff"], "{keys:?}");
}

#[tokio::test]
async fn 筋も記録も無い課題は_無いと返す() {
    let castlist = Fake::start(drawn()).await;
    let none = list(json!({"messages": []})).merge(fixed(FACETS, StatusCode::OK, facets()));
    let message_records = Fake::start(none).await;
    let path = format!("/api/network/tasks/APP-99?{DAY}");
    let panel: TaskPanel = read(&app(&castlist.url(), &message_records.url()), &path).await;
    assert_eq!((&*panel.key, panel.lane), ("APP-99", None));
    assert_eq!(panel.messages, Section::Ready(None));
}

#[tokio::test]
async fn 期間のセッションを読み切れなければ_印を付ける() {
    let rows = (0..12).map(|n| session(&format!("s{n}"), "app-12-swe.1", json!({}), false));
    let castlist = Fake::start(sessions_route(rows.collect(), 1)).await;
    let path = format!("/api/network/tasks/APP-12?{DAY}");
    let panel: TaskPanel = read(&app(&castlist.url(), NOWHERE), &path).await;
    assert!(panel.truncated);
}

#[tokio::test]
async fn message_records_に聞けなければ_メッセージの節にだけ訳を入れる() {
    let castlist = Fake::start(drawn()).await;
    let silent = Router::new().fallback(std::future::pending::<StatusCode>);
    let silent = Fake::start(silent).await;
    let path = format!("/api/network/tasks/APP-12?{DAY}");
    for (url, reason) in [
        (NOWHERE.to_owned(), "upstream-unreachable"),
        (silent.url(), "upstream-slow"),
    ] {
        let panel: TaskPanel = read(&app(&castlist.url(), &url), &path).await;
        assert!(panel.lane.is_some());
        let expected = why("message-records", Text::new(reason));
        assert_eq!(panel.messages, Section::Failed(expected), "{reason}");
    }
}

#[tokio::test]
async fn 課題の形でない_key_は_404_castlist_に聞けなければ_503_誤った引数は_400() {
    let message_records = message_records().await;
    let app = app(NOWHERE, &message_records.url());
    for key in ["APP-12.staff", "APP-12%20x", "%E8%AA%B2%E9%A1%8C", "%FF"] {
        let (status, headers, body) = send(&app, get(&format!("/api/network/tasks/{key}"))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{key}: {body}");
        assert_eq!(
            problem(&headers, &body, "NotFound").why.key(),
            Some("tasks-none")
        );
    }
    assert!(message_records.seen().is_empty());
    let (status, _, body) = send(&app, get("/api/network/tasks/APP-12")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    for query in ["nope=1", "label=nocolon", "from=x"] {
        let path = format!("/api/network/tasks/APP-12?{query}");
        let (status, _, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
    }
}
