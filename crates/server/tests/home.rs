//! `GET /api/home`: 上流ごとの、つながっているか。
mod common;

use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::{Fake, NOWHERE, NOWHERE_TOO, healthy, json, read, settings_with};
use lightboard_core::home::{Home, Status};
use lightboard_core::text::Text;

/// 上流の名と様子の並び。
async fn home(env: &[(&str, &str)]) -> Vec<(String, Status)> {
    let app = lightboard::app(&settings_with(env));
    let home: Home = read(&app, "/api/home").await;
    home.services
        .into_iter()
        .map(|service| (service.id, service.status))
        .collect()
}

fn up(version: &str) -> Status {
    Status::Up {
        version: version.to_owned(),
    }
}

fn down(why: Text) -> Status {
    Status::Down { why }
}

#[tokio::test]
async fn 上流_4_つの版を_決まった順に返す() {
    let (castlist, shelf, message_records, stopwatch) = (
        Fake::start(healthy("6.0.0")).await,
        Fake::start(healthy("2.1.0")).await,
        Fake::start(healthy("4.0.2")).await,
        Fake::start(healthy("0.1.0")).await,
    );
    let services = home(&[
        ("LIGHTBOARD_CASTLIST_URL", &castlist.url()),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", &shelf.url()),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", &message_records.url()),
        ("LIGHTBOARD_ACTIONS_STOPWATCH_URL", &stopwatch.url()),
    ])
    .await;
    assert_eq!(
        services,
        [
            ("castlist".to_owned(), up("6.0.0")),
            ("artifact-shelf".to_owned(), up("2.1.0")),
            ("message-records".to_owned(), up("4.0.2")),
            ("actions-stopwatch".to_owned(), up("0.1.0")),
        ]
    );
}

#[tokio::test]
async fn 上流には_host_127_0_0_1_と言語だけを付け_ブラウザの_header_を渡さない() {
    let castlist = Fake::start(healthy("6.0.0")).await;
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_CASTLIST_URL",
        &castlist.url(),
    )]));
    let mut request = common::get("/api/home");
    for (name, value) in [
        ("origin", "http://127.0.0.1:8080"),
        ("cookie", "callboard-lang=en; secret=1"),
        ("accept-language", "ja"),
        ("x-anything", "1"),
    ] {
        request.headers_mut().insert(name, value.parse().unwrap());
    }
    assert_eq!(common::send(&app, request).await.0, StatusCode::OK);
    let seen = castlist.seen();
    assert_eq!(seen.len(), 1, "送り直さない: {seen:?}");
    assert_eq!(
        (seen[0].method.as_str(), seen[0].uri.as_str()),
        ("GET", "/healthz")
    );
    assert_eq!(seen[0].header("host"), Some("127.0.0.1"));
    // 言語は、cookie がブラウザの言語より先。
    assert_eq!(seen[0].header("accept-language"), Some("en"));
    for name in ["origin", "cookie", "x-anything"] {
        assert_eq!(seen[0].header(name), None, "{name}");
    }
}

#[tokio::test]
async fn 任意の上流は_設定が無ければ_unset_で_届かなければ_down() {
    let services = home(&[]).await;
    assert_eq!(services[3], ("actions-stopwatch".to_owned(), Status::Unset));
    let services = home(&[("LIGHTBOARD_ACTIONS_STOPWATCH_URL", NOWHERE)]).await;
    assert_eq!(services[3].1, down(Text::new("upstream-unreachable")));
}

#[tokio::test]
async fn 届かない訳を_訳ごとに分ける() {
    let answers = |routes: Router| async move {
        let fake = Fake::start(routes).await;
        let services = home(&[("LIGHTBOARD_CASTLIST_URL", &fake.url())]).await;
        services[0].1.clone()
    };
    // だれも待っていない。
    assert_eq!(
        home(&[("LIGHTBOARD_CASTLIST_URL", NOWHERE_TOO)]).await[0].1,
        down(Text::new("upstream-unreachable"))
    );
    // 2xx でない。
    let broken = Router::new().route(
        "/healthz",
        route(|| async { json(StatusCode::BAD_GATEWAY, "{}") }),
    );
    assert_eq!(
        answers(broken).await,
        down(Text::new("upstream-returned").with("status", 502))
    );
    // JSON でない・要る欄が無い。
    for body in ["<html>", "{}", r#"{"status":"starting","version":"1"}"#] {
        let odd = Router::new().route(
            "/healthz",
            route(move || async move { json(StatusCode::OK, body) }),
        );
        assert_eq!(
            answers(odd).await,
            down(Text::new("upstream-unreadable")),
            "{body}"
        );
    }
}

#[tokio::test]
async fn 遅い上流は_1_秒で切り_ほかの上流は出す() {
    let slow = Fake::start(Router::new().route(
        "/healthz",
        route(|| async {
            tokio::time::sleep(Duration::from_secs(30)).await;
        }),
    ))
    .await;
    let message_records = Fake::start(healthy("4.0.2")).await;
    let started = std::time::Instant::now();
    let services = home(&[
        ("LIGHTBOARD_CASTLIST_URL", &slow.url()),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", &message_records.url()),
    ])
    .await;
    assert_eq!(services[0].1, down(Text::new("upstream-slow")));
    assert_eq!(services[2].1, up("4.0.2"));
    // server 自身の時間切れ（5 秒）より前に答える。
    assert!(started.elapsed() < lightboard::REQUEST_TIMEOUT);
}

#[tokio::test]
async fn 外の画面の_url_の頭は_設定の値を返す() {
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_HEPTASCOPE_LINK_URL",
        "http://127.0.0.1:9004",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(
        links,
        serde_json::json!({
            "artifactShelf": "http://127.0.0.1:8801",
            "heptascope": "http://127.0.0.1:9004",
            "authzdesk": "http://127.0.0.1:8805",
        })
    );
    // stopwatch-view は、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_STOPWATCH_VIEW_LINK_URL",
        "http://127.0.0.1:9020",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["stopwatchView"], "http://127.0.0.1:9020");
    // four-keys-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL",
        "http://127.0.0.1:9021",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["fourKeysView"], "http://127.0.0.1:9021");
    assert_eq!(links.get("stopwatchView"), None);
    // token-usage-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL",
        "http://127.0.0.1:9022",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["tokenUsageView"], "http://127.0.0.1:9022");
    assert_eq!(links.get("fourKeysView"), None);
    // local-issues-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL",
        "http://127.0.0.1:9023",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["localIssuesView"], "http://127.0.0.1:9023");
    assert_eq!(links.get("tokenUsageView"), None);
    // machine-metrics-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL",
        "http://127.0.0.1:9024",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["machineMetricsView"], "http://127.0.0.1:9024");
    assert_eq!(links.get("localIssuesView"), None);
    // resource-scheduler-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL",
        "http://127.0.0.1:9025",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["resourceSchedulerView"], "http://127.0.0.1:9025");
    assert_eq!(links.get("machineMetricsView"), None);
    // glossary-view も、書いた時だけ答えに載る。
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_GLOSSARY_VIEW_LINK_URL",
        "http://127.0.0.1:9026",
    )]));
    let links: serde_json::Value = read(&app, "/api/links").await;
    assert_eq!(links["glossaryView"], "http://127.0.0.1:9026");
    assert_eq!(links.get("resourceSchedulerView"), None);
}

#[test]
fn 上流を待つ長さは_server_自身の時間切れより短い() {
    use lightboard::upstream::{HEALTH_TIMEOUT, TIMEOUT};
    assert!(HEALTH_TIMEOUT < TIMEOUT && TIMEOUT < lightboard::REQUEST_TIMEOUT);
}

#[tokio::test]
async fn 答えに_server_の版を付ける() {
    let app = lightboard::app(&settings_with(&[]));
    let home: Home = read(&app, "/api/home").await;
    assert_eq!(home.version, env!("CARGO_PKG_VERSION"));
}
