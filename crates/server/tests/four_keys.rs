//! `GET /api/four-keys`: 開発の 4 つの数。計算の細かい決まりは core の試験が見る。ここは、上流への問い・答えの形・
//! 上流の 1 つに聞けない時に、そこだけが訳になる事を見る。
mod common;

use axum::Router;
use axum::http::StatusCode;
use common::castlist::asked;
use common::four_keys::{FEW, MANY, costs, metrics_route, others, refusing_metrics};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::clock;
use lightboard_core::four_keys::{
    CostGap, FourKeys, Gap, Incident, Report, WEEK, changes_from, window,
};
use lightboard_core::period::parse;
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use time::OffsetDateTime;

const PATH: &str = "/api/four-keys";

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

fn app(castlist: &str, four_keys: &str) -> Router {
    lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", castlist),
        ("LIGHTBOARD_FOUR_KEYS_URL", four_keys),
    ]))
}

async fn live() -> (Fake, Fake) {
    let four_keys = Fake::start(others().merge(metrics_route())).await;
    (Fake::start(costs()).await, four_keys)
}

async fn report(app: &Router, path: &str) -> Report {
    read::<FourKeys>(app, path).await.report.expect("読んだ物")
}

/// `service` に聞けない訳。
fn unread(service: &str, why: Text) -> Text {
    Text::new("upstream-failed")
        .with("service", service)
        .with("why", why)
}

#[tokio::test]
async fn 週ごとと_repo_ごとの数と_今の状態を返す() {
    let (castlist, four_keys) = live().await;
    let answer: FourKeys = read(&app(&castlist.url(), &four_keys.url()), PATH).await;
    assert!(!answer.recorded);
    let now = clock::millis(OffsetDateTime::now_utc());
    assert!([window(now), window(now - 60_000)].contains(&answer.window));
    let report = answer.report.unwrap();
    assert_eq!(
        (
            &report.inferred_unread,
            &report.lead_time_unread,
            &report.cost_gap
        ),
        (&None, &None, &None)
    );
    let metrics = report.metrics.ready().unwrap();
    let weeks = &metrics.weeks;
    let deployments: Vec<_> = weeks.iter().map(|w| (w.deployments, w.inferred)).collect();
    assert_eq!(
        deployments,
        [(13, Some(2)), (24, Some(0)), (30, Some(0)), (7, Some(0))]
    );
    let lead_times: Vec<_> = weeks.iter().map(|w| w.lead_time).collect();
    assert_eq!(lead_times, [Some(37.0), Some(5.0), None, None]);
    let costs: Vec<_> = weeks.iter().map(|w| w.cost).collect();
    assert_eq!(costs, [Some(1_000_000), Some(2_500_000), Some(0), Some(0)]);
    assert_eq!((weeks[0].failed, weeks[0].inferred_failed), (1, 1));
    assert!(weeks[3].current && !weeks[2].current);
    let repos = &metrics.repos;
    assert_eq!((repos[0].name.as_str(), repos[0].recovery), (MANY, None));
    assert_eq!((repos[1].name.as_str(), repos[1].inferred), (FEW, Some(2)));
    assert_eq!(repos[1].recovery, Some(2.5));
    assert_eq!(repos[1].levels.lead_time.as_deref(), Some("high"));
    assert_eq!(
        report.incidents,
        Section::Ready(vec![Incident {
            repo: FEW.to_owned(),
            title: "壊れた版".to_owned(),
            started_at: at("2026-12-02T00:00:00Z"),
        }])
    );
    assert_eq!(
        report.gaps,
        Section::Ready(vec![Gap {
            repo: MANY.to_owned(),
            kind: "fix-without-incident".to_owned(),
            what: Some("v3.0.1".to_owned()),
            at: at("2026-12-03T20:55:59.666Z"),
        }])
    );
    // いちばん古い取り込み。変更でない回は見ない。
    let oldest = report.synced.ready().unwrap().oldest.clone();
    assert_eq!(oldest, Some((at("2026-12-03T20:35:02Z"), FEW.to_owned())));
}

#[tokio::test]
async fn どの問いも同じ窓で聞き_変更だけは_4_週前から聞く() {
    let (castlist, four_keys) = live().await;
    let answer: FourKeys = read(&app(&castlist.url(), &four_keys.url()), PATH).await;
    let window = answer.window;
    let times = |query: &[(String, String)]| {
        let time = |name| one(query, name).and_then(parse).unwrap();
        (time("from"), time("to"))
    };
    let metrics = asked(&four_keys, "/api/metrics");
    let mut recorded: Vec<_> = metrics.iter().map(|q| one(q, "recordedOnly")).collect();
    recorded.sort_unstable();
    assert_eq!(recorded, [None, Some("true")]);
    let usage = asked(&castlist, "/api/usage");
    assert_eq!(usage.len(), 1);
    for query in metrics.iter().chain(&usage) {
        assert_eq!(times(query), (window.from, window.to));
    }
    let changes = asked(&four_keys, "/api/changes");
    assert_eq!(times(&changes[0]), (changes_from(window), window.to));
    assert_eq!(window.to - window.from, 4 * WEEK);
    assert_eq!(
        one(&asked(&four_keys, "/api/incidents")[0], "open"),
        Some("true")
    );
    for repo in [MANY, FEW] {
        assert_eq!(
            asked(&four_keys, &format!("/api/repos/{repo}/sync-state")).len(),
            1
        );
    }
}

#[tokio::test]
async fn 記した物だけなら_その答えの数を出し_推し量りの数は無い() {
    let (castlist, four_keys) = live().await;
    let app = app(&castlist.url(), &four_keys.url());
    let answer: FourKeys = read(&app, "/api/four-keys?recorded=true").await;
    assert!(answer.recorded);
    let report = answer.report.unwrap();
    let metrics = report.metrics.ready().unwrap();
    assert_eq!(
        (metrics.weeks[0].deployments, metrics.weeks[0].inferred),
        (11, None)
    );
    assert_eq!(
        (metrics.repos[1].deployments, metrics.repos[1].inferred),
        (7, None)
    );
    // 既定の答えは使わないので、聞かない。
    let metrics = asked(&four_keys, "/api/metrics");
    assert_eq!(metrics.len(), 1);
}

#[tokio::test]
async fn 引数の誤りは_400_で_上流に聞かない() {
    let (castlist, four_keys) = live().await;
    let app = app(&castlist.url(), &four_keys.url());
    for (query, why) in [
        (
            "recorded=1",
            Text::new("params-true").with("name", "recorded"),
        ),
        (
            "week=1",
            Text::new("params-unknown")
                .with("name", "week")
                .with("known", ["recorded"]),
        ),
    ] {
        let (status, headers, body) = send(&app, get(&format!("{PATH}?{query}"))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert_eq!(problem(&headers, &body, "ValidationException").why, why);
    }
    assert!(castlist.seen().is_empty() && four_keys.seen().is_empty());
}

#[tokio::test]
async fn four_keys_に聞けなければ_所ごとに訳を返し_設定が無ければどこにも聞かない() {
    let castlist = Fake::start(costs()).await;
    let report = report(&app(&castlist.url(), NOWHERE), PATH).await;
    let why = unread("four-keys", Text::new("upstream-unreachable"));
    assert_eq!(report.metrics, Section::Failed(why.clone()));
    assert_eq!(report.inferred_unread, Some(why.clone()));
    assert_eq!(report.lead_time_unread, Some(why.clone()));
    assert_eq!(report.incidents, Section::Failed(why.clone()));
    assert_eq!(report.gaps, Section::Failed(why.clone()));
    assert_eq!(report.synced, Section::Failed(why));

    let castlist = Fake::start(costs()).await;
    let app = lightboard::app(&settings_with(&[(
        "LIGHTBOARD_CASTLIST_URL",
        &castlist.url(),
    )]));
    assert_eq!(read::<FourKeys>(&app, PATH).await.report, None);
    assert!(castlist.seen().is_empty());
}

#[tokio::test]
async fn 一部に聞けなくても_ほかの数は返す() {
    // castlist だけが止まっている: 額だけが無い。
    let four_keys = Fake::start(others().merge(metrics_route())).await;
    let got = report(&app(NOWHERE, &four_keys.url()), PATH).await;
    let why = unread("castlist", Text::new("upstream-unreachable"));
    assert_eq!(got.cost_gap, Some(CostGap::Unread(why)));
    let weeks = &got.metrics.ready().unwrap().weeks;
    assert!(weeks.iter().all(|w| w.cost.is_none()));
    assert_eq!(weeks[0].deployments, 13);

    // 数だけを断られた: 断った訳を持ち、今の状態は出す。
    let castlist = Fake::start(costs()).await;
    let four_keys = Fake::start(others().merge(refusing_metrics())).await;
    let got = report(&app(&castlist.url(), &four_keys.url()), PATH).await;
    let why = Text::new("upstream-rejected")
        .with("service", "four-keys")
        .with("detail", "断った訳");
    assert_eq!(got.metrics, Section::Failed(why));
    assert_eq!(got.gaps.ready().unwrap().len(), 1);

    // 数だけが読めない（道が無い）: 取り込みは出す。
    let four_keys = Fake::start(others()).await;
    let got = report(&app(&castlist.url(), &four_keys.url()), PATH).await;
    let why = unread(
        "four-keys",
        Text::new("upstream-returned").with("status", 404),
    );
    assert_eq!(got.metrics, Section::Failed(why));
    assert!(got.synced.ready().is_some());
}
