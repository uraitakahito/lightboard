//! Four Keys の画面。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::{answer_fetch, harness, opened};
use egui_kittest::{Harness, kittest::Queryable as _};
use lightboard_app::{App, Effect, Lang};
use lightboard_core::four_keys::{
    CostGap, FourKeys, Gap, Incident, Levels, Metrics, RepoRow, Report, Synced, WEEK, Week,
    week_name,
};
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use lightboard_core::usage::Cut;

/// 2026-11-30（月曜）の 0 時（UTC）。
const MONDAY: i64 = 1_795_996_800_000;

fn week(n: i64, deployments: i64, inferred: Option<i64>) -> Week {
    let monday = MONDAY + (n - 3) * WEEK;
    Week {
        monday,
        name: week_name(monday),
        current: n == 3,
        deployments,
        inferred,
        failed: 0,
        inferred_failed: 0,
        failure_rate: (deployments > 0).then_some(0.0),
        lead_time: None,
        cost: Some(0),
    }
}

fn report() -> Report {
    let weeks = vec![
        Week {
            failed: 1,
            inferred_failed: 1,
            failure_rate: Some(1.0 / 13.0),
            lead_time: Some(37.0),
            cost: Some(1_000_000),
            ..week(0, 13, Some(2))
        },
        week(1, 24, Some(0)),
        week(2, 0, Some(0)),
        week(3, 7, Some(0)),
    ];
    let repo = |name: &str| RepoRow {
        name: format!("o/{name}"),
        deployments: 9,
        inferred: Some(4),
        lead_time: Some(0.1),
        failure_rate: Some(4.0 / 9.0),
        inferred_failed: 2,
        recovery: Some(86.4),
        levels: Levels {
            deployment_frequency: Some("elite".to_owned()),
            lead_time: Some("odd".to_owned()),
            change_failure_rate: Some("low".to_owned()),
            recovery_time: None,
        },
    };
    Report {
        metrics: Section::Ready(Metrics {
            weeks,
            repos: vec![repo("few")],
        }),
        inferred_unread: None,
        lead_time_unread: None,
        cost_gap: None,
        incidents: Section::Ready(vec![Incident {
            repo: "o/few".to_owned(),
            title: "壊れた版".to_owned(),
            started_at: MONDAY,
        }]),
        gaps: Section::Ready(vec![Gap {
            repo: "o/many".to_owned(),
            kind: "open-too-long".to_owned(),
            what: Some("v3.0.1".to_owned()),
            at: MONDAY,
        }]),
        synced: Section::Ready(Synced {
            oldest: Some((MONDAY, "o/few".to_owned())),
            never: vec!["o/new".to_owned()],
        }),
    }
}

fn answer(recorded: bool, report: Option<Report>) -> Vec<u8> {
    let window = Window {
        from: MONDAY - 3 * WEEK,
        to: MONDAY + WEEK,
    };
    serde_json::to_vec(&FourKeys {
        window,
        recorded,
        report,
    })
    .unwrap()
}

/// 画面を開き、どの節も入る高さにする。
fn shown(lang: Lang, report: Option<Report>) -> Harness<'static, App> {
    let mut app = App::new(lang, "/four-keys/", "");
    answer_fetch(&mut app, "/api/four-keys", Ok(answer(false, report)));
    let mut harness = harness(app);
    harness.set_size(egui::vec2(1280.0, 2400.0));
    harness.run();
    harness
}

fn says(harness: &Harness<App>, texts: &[&str]) {
    for text in texts {
        assert!(
            harness.query_all_by_label_contains(text).next().is_some(),
            "{text} が無い"
        );
    }
}

#[test]
fn 週ごとと_repo_ごとの数と_今の状態を出す() {
    let harness = shown(Lang::Ja, Some(report()));
    says(
        &harness,
        &[
            "W46〜W49",
            "W49 途中",
            "13（推し量り 2）",
            "8%（推 1）",
            "37.0 時間",
            "$1.00",
            "9（推し量り 4）",
            "44%（推 2）",
            "6 分",
            "3.6 日",
            "エリート",
            // 知らない段の字は、そのまま。
            "odd",
            "壊れた版",
            "7 日を過ぎても閉じていない障害",
            "v3.0.1",
            "2026-11-30 09:00:00（few）",
            "取り込みの記録の無い repo: new",
        ],
    );
    let harness = shown(Lang::En, Some(report()));
    says(
        &harness,
        &["W49 (in progress)", "13 (inferred 2)", "37.0 h", "Elite"],
    );
}

#[test]
fn 棒は_重ねると_週の数を出す() {
    let mut harness = shown(Lang::Ja, Some(report()));
    let chart = harness
        .get_by_label("週ごとのデプロイの数。いちばん多いのは W47 の 24")
        .rect();
    // 初めの週の棒の所（左の端は、目盛りの字）。
    harness.hover_at(chart.left_center() + egui::vec2(chart.width() * 0.15, 0.0));
    harness.run();
    harness.get_by_label("デプロイ 13（推し量り 2）");
    harness.get_by_label("2026-W46（11-09 から）");
}

#[test]
fn 記した物だけに切り替える_link_と_heptascope_への_link() {
    let mut harness = shown(Lang::Ja, Some(report()));
    harness
        .get_by_label("heptascope で課題ごとに調べる ↗")
        .click();
    harness.run();
    harness.get_by_label("記した物だけを出す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Push("/four-keys/?recorded=true".to_owned())));
    assert!(effects.contains(&Effect::Open("http://127.0.0.1:8804/".to_owned())));

    let mut app = App::new(Lang::Ja, "/four-keys/", "?recorded=true");
    let url = "/api/four-keys?recorded=true";
    answer_fetch(&mut app, url, Ok(answer(true, Some(report()))));
    let mut harness = common::harness(app);
    harness.get_by_label("推し量りも含めて出す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Push("/four-keys/".to_owned())));
}

#[test]
fn 聞けない所には_その所にだけ訳を出す() {
    let why = || {
        Text::new("upstream-failed")
            .with("service", "four-keys")
            .with("why", Text::new("upstream-slow"))
    };
    let harness = shown(
        Lang::Ja,
        Some(Report {
            inferred_unread: Some(why()),
            lead_time_unread: Some(why()),
            cost_gap: Some(CostGap::Unread(why())),
            incidents: Section::Failed(why()),
            ..report()
        }),
    );
    says(
        &harness,
        &[
            "推し量りの分を出せません: four-keys に聞けません",
            "週のリードタイムを出せません: four-keys に聞けません",
            "週の額を出せません: four-keys に聞けません",
            "13（推し量り 2）",
            "7 日を過ぎても閉じていない障害",
            // 棒は、記した物と推し量りを分けられない。
            "デプロイ（推し量りの分は分けられません）",
            // 見出しに件数。
            "記し忘れの候補 1",
        ],
    );
    assert!(harness.query_by_label("記したデプロイ").is_none());
    let harness = shown(
        Lang::Ja,
        Some(Report {
            metrics: Section::Failed(why()),
            cost_gap: Some(CostGap::Cut {
                cut: Cut::Rows,
                read: 50_000,
            }),
            ..report()
        }),
    );
    says(&harness, &["読んだ 50,000 行の額です", "壊れた版"]);
    assert!(harness.query_by_label_contains("W49 途中").is_none());
}

#[test]
fn 無い物は_無いと出し_設定が無ければ_設定の名を出す() {
    let harness = shown(
        Lang::Ja,
        Some(Report {
            incidents: Section::Ready(Vec::new()),
            gaps: Section::Ready(Vec::new()),
            synced: Section::Ready(Synced::default()),
            ..report()
        }),
    );
    assert_eq!(harness.query_all_by_label("ありません").count(), 2);
    let harness = opened("/four-keys/", "/api/four-keys", Ok(answer(false, None)));
    says(&harness, &["LIGHTBOARD_FOUR_KEYS_URL"]);
}

#[test]
fn 広い画面では_週ごとと_repo_ごとを横に並べる() {
    let mut harness = shown(Lang::Ja, Some(report()));
    let top = |harness: &Harness<'_, App>, title: &str| {
        let rect = harness.get_by_label(title).rect();
        (rect.left(), rect.top())
    };
    let place = |harness: &Harness<'_, App>| {
        let weeks = top(harness, "週ごと（すべての repo の合計）");
        (weeks, top(harness, "repo ごと"))
    };
    let (weeks, repos) = place(&harness);
    assert!((weeks.1 - repos.1).abs() < 1.0, "{weeks:?} {repos:?}");
    assert!(weeks.0 < repos.0, "{weeks:?} {repos:?}");
    harness.set_size(egui::vec2(900.0, 800.0));
    harness.run();
    let (weeks, repos) = place(&harness);
    assert!(weeks.1 < repos.1, "{weeks:?} {repos:?}");
}
