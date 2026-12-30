//! `GET /api/network/lanes`: 時系列の材料。上流に何を聞くか・節ごとの成否・誤りを見る。置き方の細かい決まりは core の試験
//! （`graph_lanes`・`graph_ci`）が見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::castlist::{asked, page, refusal, sessions as usage_sessions, usage_route};
use common::network::{
    DAY, PM, STAFF, STRAY, SWE, TPM, drawn, ok, session, sessions, sessions_route, spent,
    stopwatch, stopwatch_on, timeline, timeline_route, usage,
};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::clock;
use lightboard_core::graph::ci::{Ci, State};
use lightboard_core::graph::lanes::{Session, Spend};
use lightboard_core::graph::{Cost, Graph};
use lightboard_core::period::{Window, parse};
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};
use time::OffsetDateTime;

const HOUR: i64 = 3_600_000;

fn app(castlist: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_CASTLIST_URL", castlist)]))
}

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

fn whole_day() -> Window {
    Window {
        from: at("2026-12-03T00:00:00Z"),
        to: at("2026-12-04T00:00:00Z"),
    }
}

/// `routes` の castlist から読んだ、12-03 の答え。
async fn day(routes: Router) -> (Fake, Graph) {
    let castlist = Fake::start(routes).await;
    let graph = read(&app(&castlist.url()), DAY).await;
    (castlist, graph)
}

fn of<'a>(graph: &'a Graph, id: &str) -> &'a Session {
    let found = graph.sessions.iter().find(|s| s.id == id);
    found.unwrap_or_else(|| panic!("{id} が無い"))
}

fn why(service: &str, why: Text) -> Text {
    Text::new("upstream-failed")
        .with("service", service)
        .with("why", why)
}

#[tokio::test]
async fn セッションをみな引き_筋と軸に分け_出来事から帯を作る() {
    let (castlist, graph) = day(drawn().merge(usage_route(vec![usage()], None))).await;
    assert_eq!(graph.window, whole_day());
    assert_eq!(graph.as_of, at("2026-12-03T12:00:00Z"));
    assert_eq!((graph.truncated, graph.unplaced), (false, 1));
    assert_eq!(graph.lanes.len(), 1);
    assert_eq!(graph.lanes[0].key, "APP-12");
    assert_eq!(graph.lanes[0].sessions, [SWE, STAFF]);
    let axis: Vec<_> = graph
        .sessions
        .iter()
        .map(|s| (&*s.id, s.on_axis()))
        .collect();
    assert_eq!(
        axis,
        [(TPM, true), (SWE, false), (STAFF, false), (PM, true)]
    );
    let edges: Vec<_> = graph.edges.iter().map(|e| &*e.id).collect();
    assert_eq!(edges, ["l1", "l2", "l4"]);
    let spans = |id: &str| -> Vec<(i64, i64, bool)> {
        let spans = of(&graph, id).spans.iter();
        let minutes = |at: i64| (at - graph.window.from) / 60_000;
        spans
            .map(|s| (minutes(s.start), minutes(s.end), s.open))
            .collect()
    };
    assert_eq!(spans(SWE), [(60, 80, false), (100, 120, false)]);
    // 稼働中の物は、期間の終わりで切る。
    let end = graph.now.min(graph.window.to);
    assert_eq!(
        spans(STAFF),
        [(60, (end - graph.window.from) / 60_000, true)]
    );
    assert_eq!(of(&graph, SWE).model.as_deref(), Some("claude-opus-5-5"));

    let pages = asked(&castlist, "/api/sessions");
    let tokens: Vec<_> = pages.iter().map(|q| one(q, "nextToken")).collect();
    assert_eq!(tokens, [None, Some("2")]);
    for (name, value) in [
        ("label", "team:x"),
        ("activeFrom", "2026-12-03T00:00:00Z"),
        ("activeTo", "2026-12-04T00:00:00Z"),
        ("sort", "entered"),
        ("order", "asc"),
        ("maxResults", "1000"),
    ] {
        for page in &pages {
            assert_eq!(one(page, name), Some(value), "{name}");
        }
    }
    // 線と出来事は、筋のセッションの登録（11-20）まで遡らず、期間の 7 日前から。
    let timeline = asked(&castlist, "/api/timeline");
    assert_eq!(timeline.len(), 1);
    assert_eq!(one(&timeline[0], "label"), Some("team:x"));
    assert_eq!(one(&timeline[0], "from"), Some("2026-11-26T00:00:00Z"));
    assert_eq!(one(&timeline[0], "to"), Some("2026-12-04T00:00:00Z"));
}

#[tokio::test]
async fn 額は_図と同じ期間とラベルの使用量から載せる() {
    let (castlist, graph) = day(drawn().merge(usage_route(vec![usage()], None))).await;
    let swe = of(&graph, SWE);
    let hour = |hours: i64, cost| Spend {
        at: graph.window.from + hours * HOUR,
        cost,
    };
    assert_eq!(swe.spend, [hour(1, 1_750_000), hour(5, 750_000)]);
    assert_eq!((swe.cost, graph.lanes[0].cost), (2_500_000, 2_500_000));
    assert_eq!(of(&graph, STAFF).cost, 0);
    // 計には、置けなかったセッションの額を入れない。
    let cost = Cost {
        window: whole_day(),
        total: 5_500_000,
    };
    assert_eq!(graph.cost, Section::Ready(cost));
    let asked = asked(&castlist, "/api/usage");
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "label"), Some("team:x"));
    assert_eq!(one(&asked[0], "from"), Some("2026-12-03T00:00:00Z"));
    assert_eq!(one(&asked[0], "to"), Some("2026-12-04T00:00:00Z"));
}

#[tokio::test]
async fn 額の期間は_時の境に広げる() {
    let castlist = Fake::start(drawn().merge(usage_route(vec![usage()], None))).await;
    let path = "/api/network/lanes?from=2026-12-03T00:20:00Z&to=2026-12-03T05:40:00Z";
    let graph: Graph = read(&app(&castlist.url()), path).await;
    let wider = Window {
        from: at("2026-12-03T00:00:00Z"),
        to: at("2026-12-03T06:00:00Z"),
    };
    assert_eq!(graph.cost.ready().map(|cost| cost.window), Some(wider));
}

#[tokio::test]
async fn 額を読めない時と_読み切れない時は_額の節にだけ訳を入れる() {
    let broken = Router::new().route(
        "/api/usage",
        route(|| async { refusal(StatusCode::SERVICE_UNAVAILABLE, "Unavailable", "x") }),
    );
    let returned = Text::new("upstream-returned").with("status", 503);
    let mut first = usage();
    first["nextToken"] = json!("p1");
    let slow = usage_route(vec![first, usage()], Some((1, Duration::from_secs(10))));
    let rows = || vec![spent(SWE, "01:10", 1)];
    let session = || usage_sessions()[..1].to_vec();
    let many = (1..=60).map(|n| page(rows(), session(), Some(&format!("p{n}"))));
    let many = usage_route(many.collect(), None);
    let (broken, slow, many) = tokio::join!(
        day(drawn().merge(broken)),
        day(drawn().merge(slow)),
        day(drawn().merge(many)),
    );
    for ((_, graph), expected) in [
        (broken, why("castlist", returned)),
        // 読めた分だけの額は、見せない。
        (slow, Text::new("upstream-slow")),
        (many, Text::new("network-cost-rows")),
    ] {
        assert_eq!(graph.cost, Section::Failed(expected));
        assert_eq!((of(&graph, SWE).cost, graph.lanes[0].cost), (0, 0));
        assert_eq!(graph.lanes[0].sessions, [SWE, STAFF]);
    }
}

#[tokio::test]
async fn 期間が_31_日を越えれば_使用量を聞かず_訳を入れる() {
    let castlist = Fake::start(drawn().merge(usage_route(vec![usage()], None))).await;
    let path = "/api/network/lanes?from=2026-11-01T00:00:00Z&to=2026-12-04T00:00:00Z";
    let graph: Graph = read(&app(&castlist.url()), path).await;
    let long = Text::new("period-too-long").with("days", 31);
    assert_eq!(graph.cost, Section::Failed(long));
    assert_eq!(graph.lanes.len(), 1);
    assert!(asked(&castlist, "/api/usage").is_empty());
}

#[tokio::test]
async fn セッションが多すぎれば_10_ページで止めて_印を付ける() {
    let rows = (0..12).map(|n| session(&format!("s{n}"), "app-12-swe.1", json!({}), false));
    let routes = sessions_route(rows.collect(), 1).merge(timeline_route(timeline()));
    let (castlist, graph) = day(routes).await;
    assert_eq!(asked(&castlist, "/api/sessions").len(), 10);
    assert!(graph.truncated);
    assert_eq!(graph.sessions.len(), 10);
}

#[tokio::test]
async fn 期間が無ければ_直近_24_時間() {
    let castlist = Fake::start(drawn()).await;
    // 選んだ物は、期間が在れば効かない。
    for path in ["/api/network/lanes", "/api/network/lanes?task=APP-12"] {
        let graph: Graph = read(&app(&castlist.url()), path).await;
        assert_eq!(graph.window.to, graph.now, "{path}");
        assert_eq!(graph.window.to - graph.window.from, 24 * HOUR, "{path}");
        let now = clock::millis(OffsetDateTime::now_utc());
        assert!((0..10_000).contains(&(now - graph.now)), "{path}");
    }
    let path = format!("{DAY}&session={SWE}");
    let graph: Graph = read(&app(&castlist.url()), &path).await;
    assert_eq!(graph.window, whole_day());
    assert!(asked(&castlist, &format!("/api/sessions/{SWE}")).is_empty());
}

#[tokio::test]
async fn 期間が無く_セッションを名指したら_稼働した間から決める() {
    let one = |id: &str, events: Value, state: Value| {
        let body = json!({
            "id": id, "name": "app-12-swe.1", "kind": "ai", "issuer": "test",
            "sentAt": "2026-12-01T00:00:00Z", "receivedAt": "2026-12-01T00:00:00Z", "clockSkew": false,
            "labels": {}, "bindings": [], "currentBindings": [], "events": events, "settings": [],
            "linksIn": [], "linksOut": [], "state": state, "asOf": "2026-12-03T12:00:00Z",
        });
        let answer = route(move || async move { ok(&body) });
        Router::new().route(&format!("/api/sessions/{id}"), answer)
    };
    // 分身で始まったので、`enteredAt` は無い。
    let forked = json!([{
        "id": "e-1", "sessionId": SWE, "type": "forked", "detail": {}, "clockSkew": false,
        "sentAt": "2026-12-01T01:00:00Z", "receivedAt": "2026-12-01T01:00:00Z",
    }]);
    let stopped = json!({"present": false, "inferred": false, "exitedAt": "2026-12-03T02:00:00Z"});
    let bare = json!({"present": false, "inferred": false});
    let missing = Router::new().route(
        &format!("/api/sessions/{STRAY}"),
        route(|| async { refusal(StatusCode::NOT_FOUND, "NotFound", "x") }),
    );
    let routes = drawn()
        .merge(one(SWE, forked, stopped))
        .merge(one(PM, json!([]), bare))
        .merge(missing);
    let castlist = Fake::start(routes).await;
    let window = |id: &'static str| {
        let app = app(&castlist.url());
        async move {
            let path = format!("/api/network/lanes?session={id}");
            read::<Graph>(&app, &path).await
        }
    };
    assert_eq!(
        window(SWE).await.window,
        Window {
            from: at("2026-12-01T01:00:00Z"),
            to: at("2026-12-03T02:00:00Z"),
        }
    );
    // 登場の記録の無い人は、登録から今まで（長ければ 7 日）。
    let person = window(PM).await;
    assert_eq!(person.window.to, person.now);
    assert!(person.window.from >= at("2026-12-01T00:00:00Z"));
    // 無いセッションなら、いつもの期間。
    let missing = window(STRAY).await.window;
    assert_eq!(missing.to - missing.from, 24 * HOUR);
}

#[tokio::test]
async fn 誤った引数は_400_で_上流に聞かない() {
    let castlist = Fake::start(drawn()).await;
    let app = app(&castlist.url());
    let unknown = Text::new("params-unknown").with("name", "step");
    let unknown = unknown.with("known", ["label", "from", "to", "session", "task"]);
    for (query, expected) in [
        (
            "from=2026-12-04T00:00:00Z&to=2026-12-03T00:00:00Z",
            Text::new("period-not-after"),
        ),
        ("from=x", Text::new("params-time").with("name", "from")),
        (
            "to=9999-12-31T12:00:00Z",
            Text::new("params-time").with("name", "to"),
        ),
        (
            "label=nocolon",
            Text::new("params-label").with("value", "nocolon"),
        ),
        (
            "label=a:b&label=c:d",
            Text::new("params-once").with("name", "label"),
        ),
        ("step=1", unknown),
    ] {
        let path = format!("/api/network/lanes?{query}");
        let (status, headers, body) = send(&app, get(&path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}: {body}");
        let problem = problem(&headers, &body, "ValidationException");
        assert_eq!(problem.why, expected, "{path}");
    }
    assert!(castlist.seen().is_empty());
}

#[tokio::test]
async fn セッションか線を読めなければ_503() {
    let mut old = timeline();
    for event in old["events"].as_array_mut().unwrap() {
        event.as_object_mut().unwrap().remove("sessionId");
    }
    let old = sessions_route(sessions().to_vec(), 10).merge(timeline_route(old));
    let old = Fake::start(old).await;
    let alone = Fake::start(sessions_route(sessions().to_vec(), 10)).await;
    for (url, expected) in [
        (NOWHERE.to_owned(), Text::new("upstream-unreachable")),
        (old.url(), Text::new("upstream-unreadable")),
        (
            alone.url(),
            Text::new("upstream-returned").with("status", 404),
        ),
    ] {
        let (status, headers, body) = send(&app(&url), get(DAY)).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        let problem = problem(&headers, &body, "Unavailable");
        assert_eq!(problem.why, why("castlist", expected));
    }
}

#[tokio::test]
async fn 続けて聞く答えが_1_つずつは間に合っても_足して遅ければ_どこが遅いかを返す() {
    let late = axum::middleware::from_fn(|request, next: axum::middleware::Next| async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        next.run(request).await
    });
    let castlist = Fake::start(drawn().layer(late)).await;
    let (status, headers, body) = send(&app(&castlist.url()), get(DAY)).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let problem = problem(&headers, &body, "Unavailable");
    assert_eq!(problem.why, why("castlist", Text::new("upstream-slow")));
}

#[tokio::test]
async fn 期間を決める問いが遅い時も_額の遅れは_額の節の訳にする() {
    let session = Router::new().route(
        &format!("/api/sessions/{STRAY}"),
        route(|| async {
            tokio::time::sleep(Duration::from_secs(2)).await;
            refusal(StatusCode::NOT_FOUND, "NotFound", "x")
        }),
    );
    let first = common::castlist::page(vec![], vec![], None);
    let slow = usage_route(vec![first], Some((0, Duration::from_secs(10))));
    let castlist = Fake::start(drawn().merge(session).merge(slow)).await;
    let path = format!("/api/network/lanes?session={STRAY}");
    let graph: Graph = read(&app(&castlist.url()), &path).await;
    let slow = why("castlist", Text::new("upstream-slow"));
    assert_eq!(graph.cost, Section::Failed(slow));
}

/// actions-stopwatch の聞く先が `url` の時の、CI の節。
async fn ci(url: Option<&str>) -> Option<Section<Ci>> {
    let castlist = Fake::start(drawn()).await;
    let castlist = castlist.url();
    let mut settings = vec![("LIGHTBOARD_CASTLIST_URL", &*castlist)];
    settings.extend(url.map(|url| ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", url)));
    let graph: Graph = read(&lightboard::app(&settings_with(&settings)), DAY).await;
    assert_eq!(graph.lanes.len(), 1);
    graph.ci
}

#[tokio::test]
async fn ci_は_みなのページの試みを_筋の_key_と合わせて返す() {
    let stopwatch = Fake::start(stopwatch("running")).await;
    let Some(Section::Ready(ci)) = ci(Some(&stopwatch.url())).await else {
        panic!("読めない");
    };
    assert_eq!((ci.state, ci.truncated), (State::Running, false));
    assert_eq!(ci.state_since, Some(at("2026-12-03T00:30:00Z")));
    assert_eq!(ci.until, Some(at("2026-12-03T11:00:00Z")));
    assert_eq!(ci.since, Some(at("2026-12-03T02:00:00Z")));
    // 測っていない repo は出さない。
    assert_eq!(ci.repos.len(), 1);
    assert_eq!(
        (&*ci.repos[0].name, ci.repos[0].failures),
        ("octo/hello", 3)
    );
    let attempts: Vec<_> = ci
        .attempts
        .iter()
        .map(|a| (a.run, a.lane.as_deref(), a.live, a.running[0].end))
        .collect();
    assert_eq!(
        attempts,
        [
            (7, Some("APP-12"), false, at("2026-12-03T03:10:00Z")),
            // 終わっていない試みは、最後に見た時刻まで。
            (8, None, false, at("2026-12-03T12:00:00Z")),
        ]
    );
    let asked = asked(&stopwatch, "/api/run-timelines");
    assert_eq!(asked.len(), 2);
    assert_eq!(one(&asked[0], "from"), Some("2026-12-03T00:00:00Z"));
    assert_eq!(one(&asked[0], "to"), Some("2026-12-04T00:00:00Z"));
    assert_eq!(one(&asked[0], "maxResults"), Some("1000"));
}

#[tokio::test]
async fn ci_は_筋のセッションの外へ書く名でも筋に結ぶ() {
    // 名簿の Key は local-1、branch の頭は外へ書く名（EXAMPLE-1）。
    let stopwatch = Fake::start(stopwatch_on("running", "example-1/impl")).await;
    let labels = json!({"tpm.key": "local-1", "tpm.role": "software-engineer"});
    let mut swe = session(SWE, "se.1", labels, true);
    swe["externalKey"] = json!("EXAMPLE-1");
    let castlist = sessions_route(vec![swe], 2).merge(timeline_route(timeline()));
    let castlist = Fake::start(castlist).await;
    let (castlist, stopwatch) = (castlist.url(), stopwatch.url());
    let settings = settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", &*castlist),
        ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", &*stopwatch),
    ]);
    let graph: Graph = read(&lightboard::app(&settings), DAY).await;
    assert_eq!(graph.lanes.len(), 1);
    assert_eq!(graph.lanes[0].key, "local-1");
    let Some(Section::Ready(ci)) = graph.ci else {
        panic!("読めない");
    };
    let attempts: Vec<_> = ci
        .attempts
        .iter()
        .map(|a| (a.run, a.key.as_deref(), a.lane.as_deref()))
        .collect();
    assert_eq!(
        attempts,
        [(7, Some("example-1"), Some("local-1")), (8, None, None)]
    );
}

#[tokio::test]
async fn ci_が止まっていれば_そう言って_在る試みを返す() {
    // 知らない様子の語も、止まっているとする。
    for state in ["stopped", "dreaming"] {
        let stopwatch = Fake::start(stopwatch(state)).await;
        let Some(Section::Ready(ci)) = ci(Some(&stopwatch.url())).await else {
            panic!("{state}: 読めない");
        };
        assert_eq!((ci.state, ci.attempts.len()), (State::Stopped, 2));
    }
}

#[tokio::test]
async fn ci_の設定が無い時と_応えない時は_図のほかの所を出す() {
    assert_eq!(ci(None).await, None);
    let failed = |reason| Some(Section::Failed(why("actions-stopwatch", reason)));
    assert_eq!(
        ci(Some(NOWHERE)).await,
        failed(Text::new("upstream-unreachable"))
    );
    let silent = stopwatch("running").layer(axum::middleware::from_fn(
        |request, next: axum::middleware::Next| async move {
            tokio::time::sleep(Duration::from_secs(30)).await;
            next.run(request).await
        },
    ));
    let silent = Fake::start(silent).await;
    let started = Instant::now();
    assert_eq!(
        ci(Some(&silent.url())).await,
        failed(Text::new("upstream-slow"))
    );
    assert!(started.elapsed() < Duration::from_secs(3), "{started:?}");
}
