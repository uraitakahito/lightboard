//! `GET /api/usage`: 使用量。まとめる計算の細かい決まりは core の試験（`usage_summary`）が見る。ここは、引数を castlist に
//! どう渡すか（時の境に揃えた期間・ページをまたいで引く）・答えの形・誤りを見る。
mod common;

use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::castlist::{
    SE1, active_page, asked, page, refusal, row, rows, sample, sessions, sessions_route, start,
    usage_route,
};
use common::{Fake, NOWHERE, get, problem, read, send, settings_with};
use lightboard_core::clock;
use lightboard_core::period::{Window, parse};
use lightboard_core::query::{all, one};
use lightboard_core::text::Text;
use lightboard_core::usage::summary::Effort;
use lightboard_core::usage::{Cut, Efforts, Usage};
use serde_json::json;

/// 見本の期間（日本の時刻の 10:30〜12:10）。
const WINDOW: &str = "/api/usage?from=2026-11-22T10:30&to=2026-11-22T12:10";

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_CASTLIST_URL", url)]))
}

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

/// 誤りの答えの訳。
async fn refused(url: &str, path: &str, status: StatusCode, kind: &str) -> Text {
    let (got, headers, body) = send(&app(url), get(path)).await;
    assert_eq!(got, status, "{path}: {body}");
    assert_eq!(headers["cache-control"], "no-store", "{path}");
    problem(&headers, &body, kind).why
}

#[tokio::test]
async fn 行を_全体と役割と課題と_model_ごとにまとめて返す() {
    let castlist = sample().await;
    let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
    assert_eq!(
        (usage.read, usage.cut, usage.efforts, usage.defaulted),
        (6, None, Efforts::All, false)
    );
    assert_eq!(usage.as_of, at("2026-11-22T06:00:00Z"));
    let tables = usage.tables.unwrap();
    let total = &tables.summary.total;
    assert_eq!(
        (total.sessions, total.api_request_count, total.cost),
        (4, 16, 7_260_000)
    );
    assert_eq!((total.helper_requests, total.helper_cost), (4, 250_000));
    let names = |names: Vec<&Option<String>>| -> Vec<String> {
        names
            .into_iter()
            .map(|name| name.clone().unwrap_or_else(|| "無し".to_owned()))
            .collect()
    };
    assert_eq!(
        names(tables.summary.roles.iter().map(|r| &r.name).collect()),
        ["software-engineer", "tpm", "無し"]
    );
    assert_eq!(
        names(tables.summary.subjects.iter().map(|s| &s.name).collect()),
        ["無し", "t-1", "t-2"]
    );
    assert_eq!(tables.matrix.models.len(), 1);
    // 時ごとの数は、時の順で、足すと全体の額になる。
    let hours = &tables.hours;
    assert!(hours.windows(2).all(|pair| pair[0].at < pair[1].at));
    assert!(
        hours
            .iter()
            .all(|h| h.at % 3_600_000 == 0 && (usage.window.from..usage.window.to).contains(&h.at))
    );
    assert_eq!(hours.iter().map(|h| h.total.cost).sum::<i64>(), total.cost);
    assert_eq!(
        tables.matrix.roles[0].efforts,
        [("high".to_owned(), 1), ("medium".to_owned(), 1)]
    );
    assert_eq!(tables.matrix.helpers[0].name.as_deref(), Some("Explore"));
}

#[tokio::test]
async fn 期間は時の境に揃えて_ラベルと一緒に_castlist_に聞く() {
    let castlist = sample().await;
    let path = "/api/usage?from=2026-11-22T10:30&to=2026-11-22T03:10:00Z&label=tpm.role:tpm&label=project:x&empty=";
    let usage: Usage = read(&app(&castlist.url()), path).await;
    assert_eq!(
        usage.window,
        Window {
            from: at("2026-11-22T01:00:00Z"),
            to: at("2026-11-22T04:00:00Z")
        }
    );
    let asked = asked(&castlist, "/api/usage");
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(one(&asked[0], "from"), Some("2026-11-22T01:00:00Z"));
    assert_eq!(one(&asked[0], "to"), Some("2026-11-22T04:00:00Z"));
    let labels: Vec<&str> = all(&asked[0], "label").collect();
    assert_eq!(labels, ["tpm.role:tpm", "project:x"]);
    assert_eq!(one(&asked[0], "maxResults"), Some("1000"));
    for name in ["nextToken", "sessionId"] {
        assert_eq!(one(&asked[0], name), None, "{name}");
    }
}

#[tokio::test]
async fn 期間が無ければ_直近_7_日で集めて_そう書く() {
    let castlist = sample().await;
    let usage: Usage = read(&app(&castlist.url()), "/api/usage").await;
    assert!(usage.defaulted);
    assert_eq!(usage.window.to - usage.window.from, 7 * 24 * 3_600_000);
    assert_eq!(usage.window.to % 3_600_000, 0);
    let now = clock::millis(time::OffsetDateTime::now_utc());
    assert!((0..=3_600_000).contains(&(usage.window.to - now)), "{now}");
}

#[tokio::test]
async fn ページは印をたどってみな引き_セッションはページをまたいで_1_つに数える() {
    let (rows, sessions) = (rows(), sessions());
    let castlist = start(vec![
        page(rows[..2].to_vec(), sessions[..1].to_vec(), Some("p1")),
        // 2 ページ目にも se.1 の行が在り、セッションの並びにも、もう 1 度出る。
        page(rows[2..4].to_vec(), sessions[..2].to_vec(), Some("p2")),
        page(rows[4..].to_vec(), sessions[2..].to_vec(), None),
    ])
    .await;
    let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
    let total = usage.tables.unwrap().summary.total;
    assert_eq!(
        (total.sessions, total.api_request_count, total.cost),
        (4, 16, 7_260_000)
    );
    let asked = asked(&castlist, "/api/usage");
    let tokens: Vec<_> = asked.iter().map(|q| one(q, "nextToken")).collect();
    assert_eq!(tokens, [None, Some("p1"), Some("p2")]);
    for page in &asked {
        assert_eq!(one(page, "from"), Some("2026-11-22T01:00:00Z"));
    }
}

#[tokio::test]
async fn ページが多すぎれば_50_ページで止めて_読めた分を返す() {
    let pages = (1..=60)
        .map(|n| {
            let row = row(
                SE1,
                None,
                "2026-11-22T01:40:00Z",
                (1, 1_000_000, 10_000),
                &[(0, 1, 1_000_000)],
            );
            page(vec![row], sessions()[..1].to_vec(), Some(&format!("p{n}")))
        })
        .collect();
    let castlist = start(pages).await;
    let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
    assert_eq!(asked(&castlist, "/api/usage").len(), 50);
    assert_eq!((usage.read, usage.cut), (50, Some(Cut::Rows)));
    assert_eq!(usage.tables.unwrap().summary.total.api_request_count, 50);
}

#[tokio::test]
async fn 途中のページが遅ければ_時間内に読めた分を返し_初めのページが遅ければ_503() {
    let pages = || {
        vec![
            page(rows(), sessions(), Some("p1")),
            page(rows(), sessions(), None),
        ]
    };
    let slow = |n| async move {
        let route = usage_route(pages(), Some((n, Duration::from_secs(8))));
        Fake::start(route.merge(sessions_route(active_page(), Duration::ZERO))).await
    };
    let (second, first) = (slow(1).await, slow(0).await);
    let started = Instant::now();
    let (second, first) = (second.url(), first.url());
    let second = app(&second);
    let (usage, why) = tokio::join!(
        read::<Usage>(&second, WINDOW),
        refused(
            &first,
            WINDOW,
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable"
        ),
    );
    assert!(started.elapsed() < Duration::from_secs(5), "{started:?}");
    assert_eq!((usage.read, usage.cut), (6, Some(Cut::Time)));
    assert_eq!(
        why,
        Text::new("upstream-failed")
            .with("service", "castlist")
            .with("why", Text::new("upstream-slow"))
    );
}

#[tokio::test]
async fn 行が無ければ_集計を付けない() {
    let castlist = start(vec![page(vec![], vec![], None)]).await;
    let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
    assert_eq!((usage.read, usage.tables), (0, None));
    // 候補は、行が無くても返す。
    assert_eq!(usage.choices.roles.len(), 2);
}

#[tokio::test]
async fn cli_の絞りは_castlist_に渡さず_引いた行を絞る() {
    let mut sessions = sessions();
    sessions[0]["cli"] = json!("claude");
    sessions[1]["cli"] = json!("codex");
    let mut rows = rows();
    rows[3]["effort"] = json!("xhigh");
    rows[3]["totalInputTokens"] = json!(900_000);
    let castlist = start(vec![page(rows, sessions, None)]).await;
    let app = app(&castlist.url());
    let ask = |cli: &'static str| {
        let app = &app;
        async move { read::<Usage>(app, &format!("{WINDOW}&cli={cli}")).await }
    };
    let (all, codex, none) = (ask("").await, ask("codex").await, ask("other").await);
    let total = |usage: &Usage| usage.tables.as_ref().map(|t| t.summary.total.cost);
    assert_eq!(
        [&all, &codex, &none].map(total),
        [Some(7_260_000), Some(2_000_000), None]
    );
    for usage in [&all, &codex, &none] {
        // 読んだ行と、CLI の候補は、絞る前の物。
        assert_eq!((usage.read, usage.clis.unknown), (6, 2));
        let known = usage.clis.known.iter().map(|c| (&*c.value, c.sessions));
        assert_eq!(
            known.collect::<Vec<_>>(),
            [("claude", Some(1)), ("codex", Some(1))]
        );
    }
    // effort は、行の値で分ける。total input tokens の和の無い行は、入力と cache の読みと書きを足す。
    let efforts = |usage: &Usage| -> Vec<_> {
        let efforts = usage.tables.as_ref().unwrap().efforts.iter();
        let row = |e: &Effort| (e.name.clone(), e.total_input_tokens, e.output_tokens);
        efforts.map(row).collect()
    };
    let xhigh = (Some("xhigh".to_owned()), 900_000, 20);
    assert_eq!(efforts(&all), [(None, 5 * 80, 5 * 20), xhigh.clone()]);
    assert_eq!(efforts(&codex), [xhigh]);
    for query in asked(&castlist, "/api/usage") {
        assert_eq!(one(&query, "cli"), None);
    }
}

#[tokio::test]
async fn 引数の誤りは_訳を付けた_400_で_castlist_に聞かない() {
    let castlist = sample().await;
    let time = |name: &str| Text::new("params-time").with("name", name);
    for (query, why) in [
        (
            "nope=1",
            Text::new("params-unknown")
                .with("name", "nope")
                .with("known", ["label", "cli", "from", "to"]),
        ),
        (
            "from=2026-11-22T10:00&from=2026-11-22T11:00",
            Text::new("params-once").with("name", "from"),
        ),
        (
            "label=nocolon",
            Text::new("params-label").with("value", "nocolon"),
        ),
        (
            "label=Tpm:x",
            Text::new("params-label").with("value", "Tpm:x"),
        ),
        (
            "cli=claude&cli=codex",
            Text::new("params-once").with("name", "cli"),
        ),
        (
            "cli=Codex!",
            Text::new("params-name").with("value", "Codex!"),
        ),
        ("from=yesterday", time("from")),
        ("to=2026-13-01T00:00", time("to")),
        // 時の境に揃えた後の長さで見る。
        (
            "from=2026-10-01T00:30&to=2026-11-01T00:10",
            Text::new("period-too-long").with("days", 31),
        ),
        ("from=2099-01-01T00:00", Text::new("period-starts-later")),
        (
            "from=2026-11-22T12:30&to=2026-11-22T12:10",
            Text::new("period-not-after"),
        ),
    ] {
        let path = format!("/api/usage?{query}");
        let got = refused(
            &castlist.url(),
            &path,
            StatusCode::BAD_REQUEST,
            "ValidationException",
        )
        .await;
        assert_eq!(got, why, "{query}");
    }
    assert!(castlist.seen().is_empty(), "{:?}", castlist.seen());
    // ちょうど 31 日は通る。
    let path = "/api/usage?from=2026-10-01T00:00&to=2026-11-01T00:00";
    let _: Usage = read(&app(&castlist.url()), path).await;
}

#[tokio::test]
async fn castlist_に聞けない訳を_いつも同じ形の誤りで返す() {
    let failed = |why: Text| {
        Text::new("upstream-failed")
            .with("service", "castlist")
            .with("why", why)
    };
    let unavailable = |url: String| async move {
        refused(&url, WINDOW, StatusCode::SERVICE_UNAVAILABLE, "Unavailable").await
    };
    assert_eq!(
        unavailable(NOWHERE.to_owned()).await,
        failed(Text::new("upstream-unreachable"))
    );
    // ListUsage を持たない古い castlist。
    let old = Fake::start(Router::new()).await;
    assert_eq!(
        unavailable(old.url()).await,
        failed(Text::new("upstream-returned").with("status", 404))
    );
    // 2 ページ目の印を断られた: 人の打った問いの誤りではないので、503。
    let lost = start(vec![page(rows(), sessions(), Some("gone"))]).await;
    assert_eq!(
        unavailable(lost.url()).await,
        failed(Text::new("upstream-next-page").with("detail", "nextToken が読めない"))
    );
    // castlist が引数を断った: castlist の訳を付けて、400。
    let strict = Fake::start(Router::new().route(
        "/api/usage",
        route(|| async {
            refusal(StatusCode::BAD_REQUEST, "ValidationException", "期間が長い")
        }),
    ))
    .await;
    assert_eq!(
        refused(
            &strict.url(),
            WINDOW,
            StatusCode::BAD_REQUEST,
            "ValidationException"
        )
        .await,
        Text::new("upstream-rejected")
            .with("service", "castlist")
            .with("detail", "期間が長い")
    );
}

#[tokio::test]
async fn 要る欄が無い答えは_既定の値で埋めずに_読めない答えにする() {
    let mut no_id = page(rows(), sessions(), None);
    no_id["usage"][2]
        .as_object_mut()
        .unwrap()
        .remove("sessionId");
    let mut no_sessions = page(rows(), sessions(), None);
    no_sessions.as_object_mut().unwrap().remove("sessions");
    for page in [no_id, no_sessions] {
        let castlist = start(vec![page]).await;
        let why = refused(
            &castlist.url(),
            WINDOW,
            StatusCode::SERVICE_UNAVAILABLE,
            "Unavailable",
        )
        .await;
        assert_eq!(
            why,
            Text::new("upstream-failed")
                .with("service", "castlist")
                .with("why", Text::new("upstream-unreadable"))
        );
    }
}

#[tokio::test]
async fn 候補は_同じ期間に稼働したセッションから_ラベルで絞らずに引く() {
    let castlist = sample().await;
    let path = format!("{WINDOW}&label=tpm.role:tpm");
    let usage: Usage = read(&app(&castlist.url()), &path).await;
    let asked = asked(&castlist, "/api/sessions");
    assert_eq!(asked.len(), 1, "{asked:?}");
    let mut pairs = asked[0].clone();
    pairs.sort();
    let want = [
        ("activeFrom", "2026-11-22T01:00:00Z"),
        ("activeTo", "2026-11-22T04:00:00Z"),
        ("maxResults", "1000"),
        ("order", "desc"),
        ("sort", "entered"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(pairs, want);
    let listed =
        |choices: &[lightboard_core::usage::labels::Choice]| -> Vec<(String, Option<usize>)> {
            choices
                .iter()
                .map(|c| (c.value.clone(), c.sessions))
                .collect()
        };
    assert_eq!(
        listed(&usage.choices.roles),
        [
            ("tpm.role:software-engineer".to_owned(), Some(2)),
            ("tpm.role:tpm".to_owned(), Some(1))
        ]
    );
    assert_eq!(
        listed(&usage.choices.others),
        [("tpm.key:t-2".to_owned(), Some(1))]
    );
}

#[tokio::test]
async fn 候補を引けない時と遅い時も_使用量は待たせずに返す() {
    let usage = || usage_route(vec![page(rows(), sessions(), None)], None);
    let mut more = active_page();
    more["nextToken"] = json!("more");
    for (routes, efforts) in [
        (usage(), Efforts::Unread),
        (
            usage().merge(sessions_route(active_page(), Duration::from_secs(3))),
            Efforts::Unread,
        ),
        (
            usage().merge(sessions_route(more, Duration::ZERO)),
            Efforts::Partial,
        ),
    ] {
        let castlist = Fake::start(routes).await;
        let started = Instant::now();
        let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
        assert!(started.elapsed() < Duration::from_secs(2), "{efforts:?}");
        assert_eq!(usage.efforts, efforts);
        assert_eq!(usage.choices.roles.is_empty(), efforts == Efforts::Unread);
        assert_eq!(usage.tables.unwrap().summary.total.cost, 7_260_000);
    }
}

#[tokio::test]
async fn 割増の欄の在る行は欄で_無い行は段で数え_片方だけの欄は無い物として読む() {
    let mut rows = rows();
    // castlist 6.4.0 の形の行（送り手が数えた数と余分と境）と、欄の無い前の行と、片方だけの欄の行。
    for (i, (count, extra, threshold)) in [
        (Some(3), Some(7_000), Some(100_000)),
        (None, None, None),
        (Some(9), None, Some(100_000)),
    ]
    .into_iter()
    .enumerate()
    {
        rows[i]["model"] = json!("claude-haiku-5-5");
        if let Some(count) = count {
            rows[i]["longRequestCount"] = json!(count);
        }
        if let Some(extra) = extra {
            rows[i]["longExtraCostMicroUsd"] = json!(extra);
        }
        if let Some(threshold) = threshold {
            rows[i]["longThresholdTokens"] = json!(threshold);
        }
    }
    // 行 3 は、段から数えれば越えた回が在る所に置く（片方だけの欄を読んだら 9 回になり、分かる）。
    rows[2]["buckets"] = json!([{"bucket": 4, "apiRequestCount": 4, "costMicroUsd": 250_000}]);
    let castlist = start(vec![page(rows, sessions(), None)]).await;
    let usage: Usage = read(&app(&castlist.url()), WINDOW).await;
    let long = usage.tables.unwrap().summary.long;
    let haiku = &long.models[0];
    assert_eq!(haiku.model, "claude-haiku-5-5");
    // 行 1 は欄の 3 回・7,000。行 2（段 9 の 2 回・500,000 × 4/5）と行 3（段 4 の 4 回・250,000 × 4/5。片方だけの欄は読まない）は段から。
    assert_eq!(
        (haiku.over, haiku.extra),
        (3 + 2 + 4, Some(7_000 + 400_000 + 200_000))
    );
    assert!(long.banded);
}
