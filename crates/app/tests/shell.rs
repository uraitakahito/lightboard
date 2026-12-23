//! 画面の骨: 上の帯・画面の行き来・入口・読みの成否・言語。
#![cfg(not(target_arch = "wasm32"))]

use egui::{
    Modifiers, PointerButton,
    accesskit::{Role, Toggled},
};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};
use lightboard_app::{App, Effect, Failure, Lang};
use lightboard_core::home::{Home, Service, Status};
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;

const LINKS: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805"
}"#;

/// 画面を、試験の枠に載せる。日本語の字は試験の font に無いので、幅は見ない。
fn harness(app: App) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui), app);
    harness.run();
    harness
}

/// path を開き、初めの読み（`url`）に `answer` を渡した画面。
fn opened(path: &str, url: &str, answer: Result<Vec<u8>, Failure>) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, path, "");
    answer_fetch(&mut app, url, answer);
    harness(app)
}

/// 頼まれた読みのうち、`url` の物に答える（外の画面の URL の読みにも、在れば答える）。
fn answer_fetch(app: &mut App, url: &str, answer: Result<Vec<u8>, Failure>) {
    let effects = app.take_effects();
    for effect in &effects {
        if let Effect::Fetch(fetch) = effect
            && fetch.url == "/api/links"
        {
            app.answered(fetch.id, Ok(LINKS.as_bytes().to_vec()));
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

fn home() -> Vec<u8> {
    let service = |id: &str, status| Service {
        id: id.to_owned(),
        status,
    };
    let up = |version: &str| Status::Up {
        version: version.to_owned(),
    };
    serde_json::to_vec(&Home {
        services: vec![
            service("castlist", up("6.0.0")),
            service("artifact-shelf", up("2.1.0")),
            service(
                "pagetray",
                Status::Down {
                    why: Text::new("upstream-returned").with("status", 502),
                },
            ),
            service("four-keys", Status::Unset),
            service("actions-stopwatch", up("0.1.0")),
        ],
    })
    .unwrap()
}

#[test]
fn 入口は_上流ごとに_版か訳か設定が無いことを出す() {
    let harness = opened("/", "/api/home", Ok(home()));
    harness.get_by_label("castlist");
    harness.get_by_label("つながっています（版 6.0.0）");
    harness.get_by_label("届きません（502 が返りました）");
    harness.get_by_label("設定がありません");
}

#[test]
fn 読んでいる間は_読み込み中を出し_読めなければ訳を出す() {
    let mut app = App::new(Lang::Ja, "/", "");
    app.take_effects();
    harness(app).get_by_label("読み込み中…");

    // server が訳を返した。
    let problem = Problem::new(Text::new("errors-too-slow").with("seconds", 5));
    let body = serde_json::to_vec(&problem).unwrap();
    let failure = Failure::Answered { status: 503, body };
    opened("/", "/api/home", Err(failure))
        .get_by_label("時間がかかりすぎました（5 秒）。少し待ってから読み直してください");
    // server に届かない。
    opened("/", "/api/home", Err(Failure::Unreachable)).get_by_label("lightboard に届きません");
    // 答えの形が違う（画面を開いたまま、server の版が上がった、など）。
    opened("/", "/api/home", Ok(b"{}".to_vec()))
        .get_by_label("答えを読めません。画面を読み直してください");
}

#[test]
fn 読み直すを押すと_もう_1_度読む() {
    let mut harness = opened("/", "/api/home", Err(Failure::Unreachable));
    harness.get_by_label("読み直す").click();
    harness.run();
    answer_fetch(harness.state_mut(), "/api/home", Ok(home()));
    harness.run();
    harness.get_by_label("castlist");
}

#[test]
fn 遅れて届いた古い答えは_使わない() {
    let mut app = App::new(Lang::Ja, "/", "");
    let old = app
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url == "/api/home" => Some(fetch),
            _ => None,
        })
        .expect("入口を読む");
    app.reload();
    answer_fetch(&mut app, "/api/home", Ok(home()));
    app.answered(old.id, Err(Failure::Unreachable));
    harness(app).get_by_label("castlist");
}

#[test]
fn 上の帯を押すと_画面を替えて_url_を履歴に積む() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.get_by_role_and_label(Role::Link, "使用量").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects.contains(&Effect::Push("/usage/".to_owned())),
        "{effects:?}"
    );
    assert_eq!(harness.state().status()["screen"], "/usage/");
    // まだ作っていない画面は、そう書く。
    harness.get_by_label("この画面は、まだ作っていません");
}

#[test]
fn 今の画面の項目には_印を付ける() {
    let harness = opened("/", "/api/home", Ok(home()));
    let marked = |label: &str| {
        harness
            .get_by_role_and_label(Role::Link, label)
            .accesskit_node()
            .toggled()
    };
    assert_eq!(marked("入口"), Some(Toggled::True));
    assert_eq!(marked("使用量"), Some(Toggled::False));
}

#[test]
fn 中クリックと_修飾つきのクリックは_新しいタブで開く() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    let link = harness.get_by_role_and_label(Role::Link, "使用量");
    link.click_button(PointerButton::Middle);
    harness.run();
    let link = harness.get_by_role_and_label(Role::Link, "使用量");
    link.click_modifiers(Modifiers::COMMAND);
    harness.run();
    let opens = harness
        .state_mut()
        .take_effects()
        .into_iter()
        .filter(|effect| *effect == Effect::Open("/usage/".to_owned()))
        .count();
    assert_eq!(opens, 2);
    assert_eq!(harness.state().status()["screen"], "/");
}

#[test]
fn 右クリックの_menu_から_新しいタブで開き_url_を写せる() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness
        .get_by_role_and_label(Role::Link, "使用量")
        .click_secondary();
    harness.run();
    harness.get_by_label("新しいタブで開く").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects.contains(&Effect::Open("/usage/".to_owned())),
        "{effects:?}"
    );
    harness
        .get_by_role_and_label(Role::Link, "使用量")
        .click_secondary();
    harness.run();
    harness.get_by_label("URL を写す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects.contains(&Effect::CopyUrl("/usage/".to_owned())),
        "{effects:?}"
    );
}

#[test]
fn 戻る_進むで_url_が替わったら_画面を合わせ_履歴には積まない() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.state_mut().moved("/messages/tasks/AI-82", "");
    harness.run();
    assert_eq!(harness.state().status()["screen"], "/messages/tasks/AI-82");
    let effects = harness.state_mut().take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Push(_))),
        "{effects:?}"
    );
}

#[test]
fn 言語を替えると_字が替わり_答えも取り直す() {
    // 上流の断りの文は、取った時の言語に固まっているので、取り直す。
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.get_by_label("English").click();
    harness.run();
    harness.get_by_role_and_label(Role::Link, "Usage");
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Lang(Lang::En)), "{effects:?}");
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Fetch(f) if f.url == "/api/home")),
        "{effects:?}"
    );
}

#[test]
fn 画面ごとに_tab_の題を替える() {
    let mut app = App::new(Lang::Ja, "/usage/", "");
    let effects = app.take_effects();
    assert!(
        effects.contains(&Effect::Title("使用量 · lightboard".to_owned())),
        "{effects:?}"
    );
    app.moved("/", "");
    let effects = app.take_effects();
    assert!(
        effects.contains(&Effect::Title("入口 · lightboard".to_owned())),
        "{effects:?}"
    );
}

#[test]
fn 外の画面は_新しいタブで開く() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness
        .get_by_role_and_label(Role::Link, "heptascope ↗")
        .click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects.contains(&Effect::Open("http://127.0.0.1:8804/".to_owned())),
        "{effects:?}"
    );
}

#[test]
fn 狭い幅でも_上の帯の項目がみな在る() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.set_size(egui::vec2(375.0, 700.0));
    harness.run();
    for label in [
        "入口",
        "盤面",
        "相関図",
        "使用量",
        "Four Keys",
        "ページ",
        "メッセージ",
    ] {
        let rect = harness.get_by_role_and_label(Role::Link, label).rect();
        assert!(rect.max.x <= 375.0, "{label}: {rect:?}");
    }
    // link の字も、途中で折れない（1 行の高さ）。
    for label in ["heptascope ↗", "authzdesk ↗"] {
        let rect = harness.get_by_role_and_label(Role::Link, label).rect();
        assert!(
            rect.max.x <= 375.0 && rect.height() < 24.0,
            "{label}: {rect:?}"
        );
    }
}
