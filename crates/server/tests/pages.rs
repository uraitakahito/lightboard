//! `GET /api/pages`: ページの一覧。絞りの中身と、候補の数え方は artifact-shelf が決める。ここは、引数をどう渡すか・答えの形・
//! 一覧に添える物が読めない時を見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::artifact_shelf::{
    FACETS, FILES, PAGES, REVIEWS, RULES, SESSION, SHRINK, facets, file, page, rules, sender,
    shelf, shrink,
};
use common::castlist::{asked, refusal};
use common::message_records::fixed;
use common::{Fake, NOWHERE_TOO, get, problem, read, send, settings_with};
use lightboard_core::pages::{
    Choice, File, FileType, Files, Page, Pages, Party, Reply, Review, Sender, Session, Shrink,
    ShrinkRun, ShrinkState,
};
use lightboard_core::period::parse;
use lightboard_core::query::{all, one};
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_ARTIFACT_SHELF_URL", url)]))
}

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

fn none() -> Value {
    json!({"reviews": []})
}

#[tokio::test]
async fn ページと_見たレビューと_候補を返す() {
    let full = page(
        "A-1",
        "review",
        2,
        json!({
            "title": "", "workspace": "", "createdAt": "2026-11-24T15:30:00.5Z",
            "askedAt": "2026-11-24T16:00:00Z", "waitsOn": "tpm", "verdict": "concerns",
            "targets": ["/p/A-1/plan-1.html", "https://example.com/x"], "sender": sender(SESSION, "t-1-swe.1"),
        }),
    );
    let answered = json!({"askedAt": "2026-11-24T01:00:00Z", "answeredAt": "2026-11-24T02:00:00Z"});
    let pages = json!({
        "pages": [full, page("A-1", "confirm", 1, answered), page("A-1", "plan", 1, json!({}))],
        "nextToken": "6d65",
    });
    let reviews = json!({"reviews": [
        {"target": "/p/A-1/plan-1.html", "path": "/p/A-1/review-2.html", "verdict": "concerns"},
        {"target": "/p/A-1/plan-1.html", "path": "/q/Z-9/review-4.html"},
    ]});
    let upstream = Fake::start(shelf(pages, reviews)).await;
    let answer: Pages = read(&app(&upstream.url()), "/api/pages").await;

    let plain = Page {
        path: "/p/A-1/plan-1.html".to_owned(),
        project: "p".to_owned(),
        key: "A-1".to_owned(),
        kind: "plan".to_owned(),
        n: "1".to_owned(),
        title: "plan の題".to_owned(),
        role: "software-engineer".to_owned(),
        workspace: "workspace:1".to_owned(),
        created_at: at("2026-11-24T00:00:00Z"),
        sender: None,
        reply: None,
        verdict: None,
        targets: Vec::new(),
    };
    let confirm = Page {
        path: "/p/A-1/confirm-1.html".to_owned(),
        kind: "confirm".to_owned(),
        title: "confirm の題".to_owned(),
        reply: Some(Reply {
            answered: true,
            on: Party::ProductManager,
        }),
        ..plain.clone()
    };
    let review = Page {
        path: "/p/A-1/review-2.html".to_owned(),
        kind: "review".to_owned(),
        n: "2".to_owned(),
        title: String::new(),
        workspace: String::new(),
        created_at: at("2026-11-24T15:30:00.5Z"),
        sender: Some(Sender {
            reference: "ref:a".to_owned(),
            session: Some(Session {
                id: SESSION.to_owned(),
                name: "t-1-swe.1".to_owned(),
            }),
        }),
        reply: Some(Reply {
            answered: false,
            on: Party::Tpm,
        }),
        verdict: Some("concerns".to_owned()),
        targets: vec![
            "/p/A-1/plan-1.html".to_owned(),
            "https://example.com/x".to_owned(),
        ],
        ..plain.clone()
    };
    assert_eq!(answer.pages, [review, confirm, plain]);
    assert_eq!(answer.next.as_deref(), Some("6d65"));
    let seen = |path: &str, verdict: Option<&str>| Review {
        target: "/p/A-1/plan-1.html".to_owned(),
        path: path.to_owned(),
        verdict: verdict.map(str::to_owned),
    };
    let reviews = [
        seen("/p/A-1/review-2.html", Some("concerns")),
        seen("/q/Z-9/review-4.html", None),
    ];
    assert_eq!(answer.reviews.ready().unwrap(), &reviews);
    let paths = [
        "/p/A-1/review-2.html",
        "/p/A-1/confirm-1.html",
        "/p/A-1/plan-1.html",
    ];
    let query = &asked(&upstream, REVIEWS)[0];
    assert_eq!(all(query, "target").collect::<Vec<_>>(), paths);

    let counts = answer.counts.as_ref().and_then(Section::ready).unwrap();
    let numbers = [
        counts.waiting,
        counts.answered,
        counts.review_waiting,
        counts.escalated,
    ];
    assert_eq!(numbers, [2, 1, 3, 4]);
    let choice = |value: &str, count, note: Option<&str>| Choice {
        value: value.to_owned(),
        count,
        note: note.map(str::to_owned),
    };
    assert_eq!(counts.senders, [choice(SESSION, 2, Some("t-1-swe.1"))]);
    // 書かずに置いたページの候補（空の値）は出さない。
    assert_eq!(
        counts.workspaces,
        [choice("workspace:1", 3, Some("A-1, B-2"))]
    );
    assert_eq!(counts.verdicts[1], choice("approve", 2, None));
    assert_eq!(answer.files, None);
    let shrunk = Shrink {
        enabled: true,
        running: false,
        threshold_bytes: 52_428_800,
        pending_count: 3,
        pending_bytes: 1_048_576,
        shrunk_count: 513,
        saved_bytes: 99_443_650,
        last_shrunk_at: Some(at("2026-12-26T21:34:57Z")),
        last_run: Some(ShrinkRun {
            finished_at: at("2026-12-26T21:34:57Z"),
            shrunk: 13,
            skipped: 0,
            failed: 0,
            stopped: None,
        }),
        state: ShrinkState::Fine,
    };
    assert_eq!(
        answer.shrink.as_ref().and_then(Section::ready),
        Some(&shrunk)
    );
}

#[tokio::test]
async fn 縮めの今を見立てて添え_続きの答えと_縮めを持たない置き場では添えない() {
    let pages = json!({"pages": [page("A-1", "plan", 1, json!({}))]});
    let answered = |more: Value| {
        let routes = fixed(PAGES, StatusCode::OK, pages.clone())
            .merge(fixed(REVIEWS, StatusCode::OK, none()))
            .merge(fixed(FACETS, StatusCode::OK, facets()))
            .merge(fixed(SHRINK, StatusCode::OK, shrink(more)));
        async move {
            let upstream = Fake::start(routes).await;
            let answer: Pages = read(&app(&upstream.url()), "/api/pages").await;
            answer.shrink.unwrap().ready().unwrap().state
        }
    };
    let failed = json!({"lastRun": {"startedAt": "2026-12-26T21:34:56Z", "finishedAt": "2026-12-26T21:34:57Z",
        "shrunk": 99, "savedBytes": 1, "skipped": 0, "failed": 1}});
    assert_eq!(answered(failed).await, ShrinkState::Failed);
    let spawn = json!({"lastRun": {"startedAt": "2026-12-26T21:34:56Z", "finishedAt": "2026-12-26T21:34:57Z",
        "shrunk": 0, "savedBytes": 0, "skipped": 0, "failed": 0, "stopped": "spawn: No such file"}});
    assert_eq!(answered(spawn).await, ShrinkState::Failed);
    // 候補が線を越えて、前に縮めたのも前の回の終わりも 2 日より前（2020 年）。走っていれば黄にしない。
    let old = |running: bool| {
        json!({"pendingBytes": 60_000_000, "lastShrunkAt": "2020-01-01T00:00:00Z", "running": running,
            "lastRun": {"startedAt": "2020-01-01T00:00:00Z", "finishedAt": "2020-01-01T00:00:01Z",
                "shrunk": 1, "savedBytes": 1, "skipped": 0, "failed": 0}})
    };
    assert_eq!(answered(old(false)).await, ShrinkState::Behind);
    assert_eq!(answered(old(true)).await, ShrinkState::Fine);
    assert_eq!(answered(json!({"enabled": false})).await, ShrinkState::Off);

    // 続きの答えには添えない（縮めの道に聞かない）。
    let routes = fixed(PAGES, StatusCode::OK, pages.clone())
        .merge(fixed(REVIEWS, StatusCode::OK, none()))
        .merge(fixed(SHRINK, StatusCode::OK, shrink(json!({}))));
    let upstream = Fake::start(routes).await;
    let answer: Pages = read(&app(&upstream.url()), "/api/pages?at=6d65").await;
    assert_eq!(answer.shrink, None);
    assert!(asked(&upstream, SHRINK).is_empty());

    // 縮めを持たない前の版（2.2.x）の置き場: 一覧は返し、縮めは読めなかった訳になる。
    let routes = fixed(PAGES, StatusCode::OK, pages)
        .merge(fixed(REVIEWS, StatusCode::OK, none()))
        .merge(fixed(FACETS, StatusCode::OK, facets()));
    let upstream = Fake::start(routes).await;
    let answer: Pages = read(&app(&upstream.url()), "/api/pages").await;
    assert_eq!(answer.pages.len(), 1);
    assert!(answer.shrink.unwrap().failed().is_some());
}

#[tokio::test]
async fn 絞りは_そのまま_artifact_shelf_に渡し_候補は絞らずに聞く() {
    let upstream = Fake::start(shelf(json!({"pages": []}), none())).await;
    let app = app(&upstream.url());
    let path = "/api/pages?project=p&kind=plan&role=tpm&workspace=workspace:1&q=%20%E5%9B%B3%20a&reply=waiting&on=review&verdict=approve&session=s-1&key=";
    let answer: Pages = read(&app, path).await;
    assert_eq!((answer.pages.len(), answer.next), (0, None));
    let query = &asked(&upstream, PAGES)[0];
    for (name, value) in [
        ("project", "p"),
        ("kind", "plan"),
        ("role", "tpm"),
        ("workspace", "workspace:1"),
        ("q", "図 a"),
        ("reply", "waiting"),
        ("on", "review"),
        ("verdict", "approve"),
        ("session", "s-1"),
        ("maxResults", "200"),
    ] {
        assert_eq!(one(query, name), Some(value), "{name}");
    }
    // 並びは、いつも新しい順（artifact-shelf の既定）。
    assert_eq!(one(query, "sort"), None);
    assert_eq!((one(query, "key"), one(query, "nextToken")), (None, None));
    assert_eq!(asked(&upstream, FACETS), [vec![]]);
    // 行が無ければ、見たレビューは聞かない。
    assert_eq!(answer.reviews, Section::Ready(Vec::new()));
    assert!(asked(&upstream, REVIEWS).is_empty());

    // 続きを聞く時は、候補も file も聞かない。
    let answer: Pages = read(&app, "/api/pages?project=p&key=A-1&at=6d65").await;
    assert_eq!((answer.counts, answer.files), (None, None));
    assert_eq!(one(&asked(&upstream, PAGES)[1], "nextToken"), Some("6d65"));
    assert_eq!(asked(&upstream, FACETS).len(), 1);
    assert!(asked(&upstream, FILES).is_empty());
}

#[tokio::test]
async fn project_と_key_を選ぶと_file_と上げられる物を添える() {
    let files = json!({
        "files": [
            file("screen", "png", "image/png", json!({"n": "3", "sender": sender(SESSION, "")})),
            file("notes", "txt", "text/plain; charset=utf-8", json!({})),
        ],
        "nextToken": "6d65",
    });
    let routes = shelf(json!({"pages": []}), none())
        .merge(fixed(FILES, StatusCode::OK, files))
        .merge(fixed(RULES, StatusCode::OK, rules()));
    let upstream = Fake::start(routes).await;
    let app = app(&upstream.url());
    let answer: Pages = read(&app, "/api/pages?project=p&key=A-1&kind=plan").await;
    let notes = File {
        path: "/p/A-1/files/notes-1.txt".to_owned(),
        name: "notes-1.txt".to_owned(),
        media: "text/plain; charset=utf-8".to_owned(),
        size: 512,
        role: "tpm".to_owned(),
        created_at: at("2026-11-23T15:00:00Z"),
        sender: None,
    };
    let screen = File {
        path: "/p/A-1/files/screen-1.png".to_owned(),
        name: "screen-3.png".to_owned(),
        media: "image/png".to_owned(),
        // 名の無いセッションは、確かめられなかった送り手。
        sender: Some(Sender {
            reference: "ref:a".to_owned(),
            session: None,
        }),
        ..notes.clone()
    };
    let expected = Files {
        files: vec![screen, notes],
        cut: true,
        types: vec![FileType {
            ext: "png".to_owned(),
            media: "image/png".to_owned(),
        }],
        max_bytes: 16_777_216,
    };
    assert_eq!(answer.files, Some(Section::Ready(expected)));
    // file は、ほかの絞りに依らない。
    let query = &asked(&upstream, FILES)[0];
    assert_eq!(
        (one(query, "project"), one(query, "key")),
        (Some("p"), Some("A-1"))
    );
    assert_eq!((one(query, "maxResults"), query.len()), (Some("200"), 3));

    // 片方だけ・file を置けない project では、聞かない。
    for path in ["project=p", "key=A-1", "project=api&key=A-1"] {
        let answer: Pages = read(&app, &format!("/api/pages?{path}")).await;
        assert_eq!(answer.files, None, "{path}");
    }
    assert_eq!(asked(&upstream, FILES).len(), 1);
}

#[tokio::test]
async fn 添える物が読めない時と遅い時は_一覧を返し_そこに訳を入れる() {
    let broken = |path| fixed(path, StatusCode::INTERNAL_SERVER_ERROR, json!({}));
    let slow = route(|| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        StatusCode::OK
    });
    let pages = json!({"pages": [page("A-1", "plan", 1, json!({}))]});
    let routes = fixed(PAGES, StatusCode::OK, pages)
        .merge(broken(FACETS))
        .merge(fixed(FILES, StatusCode::OK, json!({"files": []})))
        .merge(broken(RULES))
        .route(REVIEWS, slow);
    let upstream = Fake::start(routes).await;
    let started = Instant::now();
    let answer: Pages = read(&app(&upstream.url()), "/api/pages?project=p&key=A-1").await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(answer.pages.len(), 1);
    let why = |why: Text| {
        Text::new("upstream-failed")
            .with("service", "artifact-shelf")
            .with("why", why)
    };
    let returned = why(Text::new("upstream-returned").with("status", 500));
    assert_eq!(
        answer.reviews.failed(),
        Some(&why(Text::new("upstream-slow")))
    );
    assert_eq!(answer.counts.unwrap().failed(), Some(&returned));
    assert_eq!(answer.files.unwrap().failed(), Some(&returned));
}

#[tokio::test]
async fn 引数の誤りと_一覧を聞けない時は_訳を返す() {
    let app_down = app(NOWHERE_TOO);
    let (status, headers, body) = send(&app_down, get("/api/pages?open=x")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let why = problem(&headers, &body, "ValidationException").why;
    assert!(format!("{why:?}").contains("params-unknown"), "{why:?}");

    let (status, headers, body) = send(&app_down, get("/api/pages")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let why = Text::new("upstream-failed")
        .with("service", "artifact-shelf")
        .with("why", Text::new("upstream-unreachable"));
    assert_eq!(problem(&headers, &body, "Unavailable").why, why);

    // artifact-shelf が断った引数は、その訳を添えて 400。
    let refusing = route(|| async {
        refusal(
            StatusCode::BAD_REQUEST,
            "ValidationException",
            "kind が違う",
        )
    });
    let routes =
        Router::new()
            .route(PAGES, refusing)
            .merge(fixed(FACETS, StatusCode::OK, facets()));
    let upstream = Fake::start(routes).await;
    let (status, headers, body) = send(&app(&upstream.url()), get("/api/pages?kind=x")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let why = Text::new("upstream-rejected")
        .with("service", "artifact-shelf")
        .with("detail", "kind が違う");
    assert_eq!(problem(&headers, &body, "ValidationException").why, why);
    assert_eq!(one(&asked(&upstream, PAGES)[0], "kind"), Some("x"));
}
