//! `GET /api/messages`: メッセージの一覧。絞りの中身（どの記録が当たるか・候補の数え方）は message-records が決める。ここは、引数を
//! message-records にどう渡すか・答えの形・誤りを見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use common::castlist::{asked, refusal};
use common::message_records::{FACETS, facets, fixed, list, message};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::messages::{Count, Message, Messages};
use lightboard_core::period::parse;
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_MESSAGE_RECORDS_URL", url)]))
}

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

#[tokio::test]
async fn 記録と_続きの印と_絞り込みの候補を返す() {
    let full = message(
        "p",
        "m-2",
        json!({
            "key": "t-9.staff", "state": "delivered", "deliveredAt": "2026-11-24T00:01:00.5Z", "via": "wake",
            "deliveries": 3, "replyTo": "m-1", "toProject": "w-orchard", "routeId": "m-1", "causeBy": "reply", "relayedAt": "2026-11-24T00:00:30Z", "pmInputAt": "2026-11-24T00:00:40.5Z", "updatedAt": "2026-11-24T00:01:01Z",
            "sender": {
                "issuer": "test", "ref": "x", "resolvedAt": "2026-11-24T00:00:00Z",
                "session": { "id": "s-1", "name": "t-9-staff.1", "kind": "ai" },
            },
        }),
    );
    let found = json!({"messages": [full, message("q", "m-1", json!({}))], "nextToken": "6d65"});
    let message_records =
        Fake::start(list(found).merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let answer: Messages = read(&app(&message_records.url()), "/api/messages").await;
    let bare = Message {
        project: "q".to_owned(),
        id: "m-1".to_owned(),
        key: None,
        heading: "request".to_owned(),
        from: "t-1.swe.1".to_owned(),
        to: "tpm".to_owned(),
        text: "本文".to_owned(),
        sent_at: at("2026-11-24T00:00:00Z"),
        state: "waiting".to_owned(),
        delivered_at: None,
        via: None,
        deliveries: None,
        reply_to: None,
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
        updated_at: at("2026-11-24T00:00:01Z"),
    };
    let full = Message {
        project: "p".to_owned(),
        id: "m-2".to_owned(),
        key: Some("t-9.staff".to_owned()),
        state: "delivered".to_owned(),
        delivered_at: Some(at("2026-11-24T00:01:00.5Z")),
        via: Some("wake".to_owned()),
        deliveries: Some(3),
        reply_to: Some("m-1".to_owned()),
        to_project: Some("w-orchard".to_owned()),
        route_id: Some("m-1".to_owned()),
        cause_id: None,
        cause_by: Some("reply".to_owned()),
        relayed_at: Some(at("2026-11-24T00:00:30Z")),
        pm_input_at: Some(at("2026-11-24T00:00:40.5Z")),
        sender: Some("s-1".to_owned()),
        updated_at: at("2026-11-24T00:01:01Z"),
        ..bare.clone()
    };
    assert_eq!(answer.messages, [full, bare]);
    assert_eq!(answer.next.as_deref(), Some("6d65"));
    let counts = answer.counts.as_ref().and_then(Section::ready).unwrap();
    assert_eq!(counts.waiting(), 2);
    let count = |value: &str, count| Count {
        value: value.to_owned(),
        count,
    };
    assert_eq!(counts.states, [count("waiting", 2), count("delivered", 1)]);
    assert_eq!(counts.projects, [count("p", 4), count("q", 2)]);
}

#[tokio::test]
async fn 絞りは_そのまま_message_records_に渡し_候補は絞らずに聞く() {
    let found = json!({"messages": []});
    let message_records =
        Fake::start(list(found).merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let app = app(&message_records.url());
    let path = "/api/messages?project=p&key=t-1&to=tpm&from=pm.1&state=waiting&q=%20%E5%9B%B3%20a%26b&empty=";
    let answer: Messages = read(&app, path).await;
    assert_eq!((answer.messages.len(), answer.next), (0, None));
    let query = &asked(&message_records, "/api/messages")[0];
    for (name, value) in [
        ("project", "p"),
        ("key", "t-1"),
        ("to", "tpm"),
        ("from", "pm.1"),
        ("state", "waiting"),
        // 探す字は、前後の空白を落とす。
        ("q", "図 a&b"),
        ("maxResults", "200"),
    ] {
        assert_eq!(one(query, name), Some(value), "{name}");
    }
    assert_eq!(one(query, "nextToken"), None);
    assert_eq!(asked(&message_records, FACETS), [vec![]]);

    // 続きを聞く時は、候補をもう 1 度は聞かない。空白だけの探す字は、探さないのと同じ。
    let answer: Messages = read(&app, "/api/messages?q=%20&at=6d65").await;
    assert_eq!(answer.counts, None);
    let query = &asked(&message_records, "/api/messages")[1];
    assert_eq!(one(query, "nextToken"), Some("6d65"));
    assert_eq!(one(query, "q"), None);
    assert_eq!(asked(&message_records, FACETS).len(), 1);
}

#[tokio::test]
async fn 候補だけが読めなければ_一覧は返し_そこに訳を入れる() {
    let found = json!({"messages": [message("p", "m-1", json!({}))]});
    let broken = fixed(FACETS, StatusCode::INTERNAL_SERVER_ERROR, json!({}));
    let message_records = Fake::start(list(found).merge(broken)).await;
    let answer: Messages = read(&app(&message_records.url()), "/api/messages").await;
    assert_eq!(answer.messages.len(), 1);
    let why = Text::new("upstream-returned").with("status", 500);
    let why = Text::new("upstream-failed")
        .with("service", "message-records")
        .with("why", why);
    assert_eq!(answer.counts, Some(Section::Failed(why)));
}

#[tokio::test]
async fn 候補だけが遅ければ_一覧を待たせずに返す() {
    let found = json!({"messages": [message("p", "m-1", json!({}))]});
    let slow = axum::routing::get(|| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        StatusCode::OK
    });
    let message_records = Fake::start(list(found).route(FACETS, slow)).await;
    let started = Instant::now();
    let answer: Messages = read(&app(&message_records.url()), "/api/messages").await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(answer.messages.len(), 1);
    let why = Text::new("upstream-failed")
        .with("service", "message-records")
        .with("why", Text::new("upstream-slow"));
    assert_eq!(answer.counts, Some(Section::Failed(why)));
}

#[tokio::test]
async fn 引数の誤りと_聞けない時は_訳を返す() {
    for (query, why) in [
        (
            "nope=1",
            Text::new("params-unknown").with("name", "nope").with(
                "known",
                ["project", "key", "to", "from", "state", "q", "at"],
            ),
        ),
        ("to=a&to=b", Text::new("params-once").with("name", "to")),
    ] {
        let path = format!("/api/messages?{query}");
        let (status, headers, body) = send(&app(NOWHERE), get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert_eq!(problem(&headers, &body, "ValidationException").why, why);
    }
    let (status, headers, body) = send(&app(NOWHERE), get("/api/messages")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let why = Text::new("upstream-failed")
        .with("service", "message-records")
        .with("why", Text::new("upstream-unreachable"));
    assert_eq!(problem(&headers, &body, "Unavailable").why, why);

    // message-records が断った引数は、message-records の訳を添えて 400。
    let refusing = axum::routing::get(|| async {
        refusal(
            StatusCode::BAD_REQUEST,
            "ValidationException",
            "state が違う",
        )
    });
    let message_records = Fake::start(Router::new().route("/api/messages", refusing)).await;
    let request = get("/api/messages?state=done");
    let (status, headers, body) = send(&app(&message_records.url()), request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let why = Text::new("upstream-rejected")
        .with("service", "message-records")
        .with("detail", "state が違う");
    assert_eq!(problem(&headers, &body, "ValidationException").why, why);
}

#[tokio::test]
async fn 答えた時刻は_新しい名_ceo_input_at_を先に読み_無ければ前の名を読む() {
    let input = |id: &str, more: Value| message("p", id, more);
    let found = json!({"messages": [
        // 5.0.x の形（前の名だけ）。
        input("old", json!({"pmInputAt": "2026-11-24T00:00:10Z"})),
        // 新しい名だけ。
        input("new", json!({"ceoInputAt": "2026-11-24T00:00:20Z"})),
        // 両方（5.1.0 は同じ値を載せる。違っても新しい名を読む）。
        input("both", json!({"ceoInputAt": "2026-11-24T00:00:30Z", "pmInputAt": "2026-11-24T00:00:31Z"})),
        // どちらも無い。
        input("none", json!({})),
    ]});
    let message_records =
        Fake::start(list(found).merge(fixed(FACETS, StatusCode::OK, facets()))).await;
    let answer: Messages = read(&app(&message_records.url()), "/api/messages").await;
    let times: Vec<(&str, Option<i64>)> = answer
        .messages
        .iter()
        .map(|m| (m.id.as_str(), m.pm_input_at))
        .collect();
    assert_eq!(
        times,
        [
            ("old", Some(at("2026-11-24T00:00:10Z"))),
            ("new", Some(at("2026-11-24T00:00:20Z"))),
            ("both", Some(at("2026-11-24T00:00:30Z"))),
            ("none", None),
        ]
    );
}
