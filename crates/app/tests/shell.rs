//! 画面の骨: 上の帯・画面の行き来・入口・読みの成否・言語。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use common::{answer_fetch, harness, opened};
use egui::{
    Modifiers, PointerButton,
    accesskit::{Role, Toggled},
};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use lightboard_app::{App, Effect, Failure, Lang};
use lightboard_core::home::{Home, Service, Status};
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;

fn home() -> Vec<u8> {
    let service = |id: &str, status| Service {
        id: id.to_owned(),
        status,
    };
    let up = |version: &str| Status::Up {
        version: version.to_owned(),
    };
    serde_json::to_vec(&Home {
        version: "9.9.9".to_owned(),
        services: vec![
            service("castlist", up("6.0.0")),
            service("artifact-shelf", up("2.1.0")),
            service(
                "message-records",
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

    // 足の link は、画面の path でないので、新しいタブで開く。
    let mut harness = harness;
    harness.state_mut().take_effects();
    harness
        .get_by_role_and_label(Role::Link, "この画面に入っているソフトウェアのライセンス")
        .click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert_eq!(effects, [Effect::Open("/static/licenses.txt".to_owned())]);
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
    // 無い画面の URL は、そう書く。
    harness.state_mut().moved("/nowhere", "");
    harness.run();
    harness.get_by_label("この URL の画面はありません");
    // 行き止まりにしない。
    harness.get_by_label("入口へ").click();
    harness.run();
    harness.get_by_label("つながっています（版 6.0.0）");
}

#[test]
fn 入口から_どの画面へも_説明を読んで移れる() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    for name in [
        "現況",
        "相関図",
        "使用量",
        "Four Keys",
        "ページ",
        "メッセージ",
    ] {
        harness.get_by_role_and_label(Role::Link, &format!("{name} →"));
    }
    harness.get_by_label("相関図 →").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    let network = Effect::Push("/graph/network".to_owned());
    assert!(effects.contains(&network), "{effects:?}");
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
    harness.state_mut().moved("/messages/tasks/EA-1", "");
    harness.run();
    assert_eq!(harness.state().status()["screen"], "/messages/tasks/EA-1");
    let effects = harness.state_mut().take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Push(_))),
        "{effects:?}"
    );
}

#[test]
fn 言語を替えると_字が替わり_答えも取り直す() {
    // 言葉は設定の画面で替える。上流の断りの文は、取った時の言語に固まっているので、取り直す。
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.state_mut().moved("/settings/look", "");
    harness.run();
    harness.state_mut().take_effects();
    // 間違えて替えた人が戻れるよう、項の名はどちらの言葉でも同じ。
    harness.get_by_label("言葉 / Language");
    harness.get_by_label("English").click();
    harness.run();
    harness.get_by_role_and_label(Role::Link, "Usage");
    harness.get_by_label("言葉 / Language");
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Lang(Lang::En)), "{effects:?}");
    // 帯の言葉の切り替えは無い。
    let mut home = opened("/", "/api/home", Ok(home()));
    home.run();
    assert_eq!(home.query_all_by_label("English").count(), 0);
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
        "現況",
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

#[test]
fn 幅が替わって上の帯の段が増えても_切れずに描く() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.set_size(egui::vec2(1400.0, 700.0));
    harness.run();
    harness.set_size(egui::vec2(420.0, 700.0));
    harness.step();
    // 見えている字（描く字と、その切り取りの枠）。
    let seen = |text: &str| {
        let mut shapes = harness.output().shapes.iter();
        shapes.any(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => {
                shape.galley.text() == text && clipped.clip_rect.contains(shape.pos)
            }
            _ => false,
        })
    };
    // 帯の終わりの字（言葉の切り替えは、設定の画面へ移った）。
    assert!(seen("メッセージ"));
    assert!(seen("authzdesk ↗"));
}

#[test]
fn 今と同じ_url_の_link_は_履歴に積まずに読み直す() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.get_by_role_and_label(Role::Link, "入口").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        !effects.iter().any(|e| matches!(e, Effect::Push(_))),
        "{effects:?}"
    );
    assert!(
        effects
            .iter()
            .any(|e| matches!(e, Effect::Fetch(f) if f.url == "/api/home")),
        "{effects:?}"
    );
}

#[test]
fn 読み直しに失敗しても_前の答えを残して_訳を添える() {
    let mut harness = opened("/", "/api/home", Ok(home()));
    harness.state_mut().reload();
    assert_eq!(harness.state().status()["home"], "loading");
    answer_fetch(harness.state_mut(), "/api/home", Err(Failure::Unreachable));
    harness.run();
    harness.get_by_label("castlist");
    harness.get_by_label("lightboard に届きません");
    assert_eq!(harness.state().status()["home"], "failed");
}

#[test]
fn 外の画面の_url_を読めていなければ_読み直す時に一緒に読む() {
    let mut app = App::new(Lang::Ja, "/", "");
    for effect in app.take_effects() {
        if let Effect::Fetch(fetch) = effect {
            app.answered(fetch.id, Err(Failure::Unreachable));
        }
    }
    let asked = |app: &mut App| {
        app.reload();
        app.take_effects()
            .iter()
            .any(|e| matches!(e, Effect::Fetch(f) if f.url == "/api/links"))
    };
    assert!(asked(&mut app));
    // 読めた後は、読み直さない。
    app.reload();
    answer_fetch(&mut app, "/api/home", Ok(home()));
    assert!(!asked(&mut app));
}

#[test]
fn 日本語の引数でも_今と同じ_url_を見分ける() {
    // ブラウザは、開いた URL を % の形で返す。
    let mut app = App::new(Lang::Ja, "/usage/", "?label=tpm.role:%E5%BA%AD%E5%B8%AB");
    app.take_effects();
    app.moved("/usage/", "?label=tpm.role:庭師");
    let effects = app.take_effects();
    assert!(
        effects.iter().any(
            |e| matches!(e, Effect::Fetch(f) if f.url == "/api/usage?label=tpm.role:%E5%BA%AD%E5%B8%AB")
        ),
        "{effects:?}"
    );
}
