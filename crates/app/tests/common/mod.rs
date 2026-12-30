//! 画面の試験に共通の道具。
// 試験の file ごとに、使う物が違う。
#![allow(dead_code)]

use egui_kittest::Harness;
use lightboard_app::{App, Effect, Failure, Lang};

/// 外の画面の URL の頭（`/api/links` の答え）。任意の stopwatch-view・four-keys-view・token-usage-view・local-issues-view・machine-metrics-view は無い時。
pub const LINKS: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805"
}"#;

/// 試験の「今」: 2026-11-23 12:34:56.789（日本の時刻）。
pub const NOW: i64 = 1_795_404_896_789;

/// 画面を、試験の枠に載せる。日本語の字は試験の font に無いので、幅は見ない。
pub fn harness(app: App) -> Harness<'static, App> {
    sized(app, egui::vec2(1280.0, 800.0))
}

/// 画面を、大きさ `size` の枠に載せる。
pub fn sized(app: App, size: egui::Vec2) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(size)
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui, NOW), app);
    harness.run();
    harness
}

/// path を開き、初めの読み（`url`）に `answer` を渡した画面。
pub fn opened(path: &str, url: &str, answer: Result<Vec<u8>, Failure>) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, path, "");
    answer_fetch(&mut app, url, answer);
    harness(app)
}

/// 頼まれた読みのうち、`url` の物に答える（外の画面の URL の読みにも、在れば答える）。
pub fn answer_fetch(app: &mut App, url: &str, answer: Result<Vec<u8>, Failure>) {
    answer_fetch_with(app, url, answer, LINKS);
}

/// 外の画面の URL の頭に stopwatch-view も在る時。
pub const LINKS_WITH_STOPWATCH: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805",
    "stopwatchView": "http://127.0.0.1:9020"
}"#;

/// 外の画面の URL の頭に stopwatch-view・four-keys-view・token-usage-view・local-issues-view・machine-metrics-view も在る時（上の帯の link がいちばん多い時）。
pub const LINKS_WITH_VIEWS: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805",
    "stopwatchView": "http://127.0.0.1:9020",
    "fourKeysView": "http://127.0.0.1:9021",
    "tokenUsageView": "http://127.0.0.1:9022",
    "localIssuesView": "http://127.0.0.1:9023",
    "machineMetricsView": "http://127.0.0.1:9024"
}"#;

/// [`answer_fetch`] の、外の画面の URL の頭（`/api/links` の答え）を選べる物。
pub fn answer_fetch_with(app: &mut App, url: &str, answer: Result<Vec<u8>, Failure>, links: &str) {
    let effects = app.take_effects();
    for effect in &effects {
        if let Effect::Fetch(fetch) = effect
            && fetch.url == "/api/links"
        {
            app.answered(fetch.id, Ok(links.as_bytes().to_vec()));
        }
    }
    let id = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url == url => Some(fetch.id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{url} を読んでいない: {effects:?}"));
    app.answered(id, answer);
}
