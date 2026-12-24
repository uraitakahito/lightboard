//! 設定: 値の読み書き（前の版の値の引き継ぎ・壊れた値）と、設定の画面（分類・戻る道・入り切り・言葉・明暗・動き・試しに鳴らす）。
mod common;

use egui::{Key, ThemePreference};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightboard_app::settings::{Brightness, Motion, SETTINGS, Settings, Volume};
use lightboard_app::{App, Effect, Lang};

fn open(path: &str) -> Harness<'static, App> {
    common::harness(App::new(Lang::Ja, path, ""))
}

/// 覚えた値（名と値）。
fn saved(harness: &mut Harness<'_, App>) -> Vec<(&'static str, String)> {
    let effects = harness.state_mut().take_effects().into_iter();
    let saved = effects.filter_map(|effect| match effect {
        Effect::Save(name, value) => Some((name, value)),
        _ => None,
    });
    saved.collect()
}

fn pushed(harness: &mut Harness<'_, App>) -> Vec<String> {
    let effects = harness.state_mut().take_effects().into_iter();
    let pushed = effects.filter_map(|effect| match effect {
        Effect::Push(url) => Some(url),
        _ => None,
    });
    pushed.collect()
}

#[test]
fn 値は_前の版の音の入り切りを引き継ぎ_壊れた欄だけ既定にする() {
    let mut settings = Settings::default();
    assert!(settings.sound && settings.ring_pages && settings.ring_hands);
    assert_eq!(settings.volume, Volume::Middle);
    assert_eq!(
        (settings.brightness, settings.motion),
        (Brightness::System, Motion::System)
    );
    // 前の版の名のまま。
    settings.restore("sound", "off");
    assert!(!settings.sound);
    // 書いて読み直すと、同じ。
    let changed = Settings {
        sound: true,
        volume: Volume::High,
        ring_pages: false,
        ring_hands: true,
        brightness: Brightness::Light,
        motion: Motion::Calm,
    };
    let mut read = Settings::default();
    for (name, value) in changed.saves() {
        read.restore(name, &value);
    }
    assert_eq!(read, changed);
    // 壊れた値・知らない値の欄は、その欄だけ既定。読めない JSON は、みな既定（音の入り切りは別の名なので残る）。
    let mut read = Settings {
        sound: false,
        ..Settings::default()
    };
    read.restore(
        SETTINGS,
        r#"{"volume":"loud","brightness":"light","ringPages":"no","motion":3}"#,
    );
    assert_eq!(read.volume, Volume::Middle);
    assert_eq!(read.brightness, Brightness::Light);
    assert!(read.ring_pages);
    assert_eq!(read.motion, Motion::System);
    assert!(!read.sound);
    read.restore(SETTINGS, "{壊れた");
    assert_eq!(
        read,
        Settings {
            sound: false,
            ..Settings::default()
        }
    );
    assert_eq!(Volume::Middle.loudness(), 0.30);
}

#[test]
fn 鳴らす時と_動きと_明暗は_設定に従う() {
    let names = vec![
        "page /p/K/confirm-1.html".to_owned(),
        "hand s-1 鍵".to_owned(),
    ];
    let no_pages = Settings {
        ring_pages: false,
        ..Settings::default()
    };
    assert_eq!(no_pages.rings(names.clone()), ["hand s-1 鍵"]);
    let no_hands = Settings {
        ring_hands: false,
        ..Settings::default()
    };
    assert_eq!(no_hands.rings(names), ["page /p/K/confirm-1.html"]);
    let motion = |motion| Settings {
        motion,
        ..Settings::default()
    };
    assert!(motion(Motion::System).calm(true) && !motion(Motion::System).calm(false));
    assert!(motion(Motion::Calm).calm(false));
    assert!(!motion(Motion::Moving).calm(true));
    let brightness = |brightness| {
        Settings {
            brightness,
            ..Settings::default()
        }
        .theme()
    };
    assert_eq!(brightness(Brightness::Dark), ThemePreference::Dark);
    assert_eq!(brightness(Brightness::Light), ThemePreference::Light);
    assert_eq!(brightness(Brightness::System), ThemePreference::System);
}

#[test]
fn 設定の画面は_1_段目の分類だけを左に出し_歯車と_esc_で元の画面へ戻る() {
    // 歯車で開くと、音の分類。元の画面へ戻る行き先は、開く前の画面。
    let mut harness = open("/messages");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("設定").click();
    harness.run();
    assert_eq!(pushed(&mut harness), ["/settings/sound"]);
    harness.run();
    assert_eq!(harness.state().status()["screen"], "/settings/sound");
    for topic in ["音", "言葉と見た目"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Link, topic);
    }
    // 2 段目の分類は、まだ出さない。
    for later in ["覚えている物", "この画面について"] {
        assert_eq!(
            harness.query_all_by_label_contains(later).count(),
            0,
            "{later}"
        );
    }
    harness.get_by_label("← 元の画面へ（Esc）").click();
    harness.run();
    assert_eq!(pushed(&mut harness), ["/messages"]);

    let mut harness = open("/messages");
    harness.state_mut().moved("/settings/look", "");
    harness.run();
    harness.state_mut().take_effects();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(pushed(&mut harness), ["/messages"]);

    // 直に開いた時は、現況へ。/settings は音の分類。
    let mut harness = open("/settings");
    harness.run();
    assert_eq!(harness.state().status()["screen"], "/settings/sound");
    harness.state_mut().take_effects();
    harness.get_by_label("設定").click();
    harness.run();
    assert_eq!(pushed(&mut harness), ["/board"]);
}

#[test]
fn 音の項は_設定と_今の状態を分けて出し_替えた値を覚える() {
    let mut harness = open("/settings/sound");
    harness.run();
    harness.state_mut().take_effects();
    // 設定はオンでも、この tab はまだ鳴らせない。
    harness.get_by_label("音を鳴らす、オン");
    harness.get_by_label_contains("まだ鳴らせない");
    harness.get_by_label("鳴らせるようにする");
    harness.state_mut().audible(true);
    harness.run();
    harness.get_by_label("この tab で鳴らせる");
    // 大きさと鳴らす時。
    harness.get_by_label("大").click();
    harness.run();
    harness
        .get_by_label("返事待ちの確認のページが増えた時、オン")
        .click();
    harness.run();
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(
        last.1.contains(r#""volume":"high""#) && last.1.contains(r#""ringPages":false"#),
        "{last:?}"
    );
    harness.get_by_label("返事待ちの確認のページが増えた時、オフ");
    harness.get_by_label("試しに鳴らす").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(
        effects.contains(&Effect::Chime(Volume::High)),
        "{effects:?}"
    );
    // 音を切る。設定がオフの時は、今の状態も、そう言う。
    harness.get_by_label("音を鳴らす、オン").click();
    harness.run();
    assert!(saved(&mut harness).contains(&("sound", "off".to_owned())));
    harness.get_by_label("音を鳴らす、オフ");
    harness.get_by_label_contains("鳴らさない");
}

#[test]
fn 言葉と見た目の項は_明暗と動きが_その場で効く() {
    let mut harness = open("/settings/look");
    harness.run();
    harness.get_by_label("明るい").click();
    harness.run();
    let preference = harness.ctx.options(|options| options.theme_preference);
    assert_eq!(preference, ThemePreference::Light);
    harness.get_by_label("控えめ").click();
    harness.run();
    assert_eq!(harness.state().settings().motion, Motion::Calm);
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(
        last.1.contains(r#""brightness":"light""#) && last.1.contains(r#""motion":"calm""#),
        "{last:?}"
    );
}

#[test]
fn ほかの_tab_で替えた設定と言葉は_この_tab_にも届く() {
    let mut harness = open("/settings/look");
    harness.run();
    harness.state_mut().restore("lightboard-lang", "en");
    harness
        .state_mut()
        .restore(SETTINGS, r#"{"brightness":"dark"}"#);
    harness.run();
    harness.get_by_label("Dark");
    assert_eq!(harness.state().settings().brightness, Brightness::Dark);
    let preference = harness.ctx.options(|options| options.theme_preference);
    assert_eq!(preference, ThemePreference::Dark);
}

#[test]
fn 言葉は_keyboard_だけでも替えられる() {
    let mut harness = open("/settings/look");
    harness.run();
    harness.state_mut().take_effects();
    let mut focused = false;
    for _ in 0..40 {
        harness.key_press(Key::Tab);
        harness.run();
        if harness.get_by_label("English").is_focused() {
            focused = true;
            break;
        }
    }
    assert!(focused, "Tab で English に移れない");
    harness.key_press(Key::Space);
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Lang(Lang::En)), "{effects:?}");
}

#[test]
fn 押すと鳴らせるようにするのは_現況と_設定の音の項だけ() {
    for (path, wants) in [
        ("/board", true),
        ("/settings/sound", true),
        ("/settings/look", false),
        ("/messages", false),
    ] {
        assert_eq!(App::new(Lang::Ja, path, "").wants_sound(), wants, "{path}");
    }
}
