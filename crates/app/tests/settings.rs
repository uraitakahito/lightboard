//! 設定: 値の読み書き（前の版の値の引き継ぎ・壊れた値）と、設定の画面（分類・戻る道・入り切り・回数・言語・明暗・動き・試しに鳴らす）。
mod common;

use egui::accesskit::Toggled;
use egui::{Key, ThemePreference};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use lightboard_app::board::cards::FOLDED;
use lightboard_app::board::rules::{Item, Rules, Slot};
use lightboard_app::settings::saved::Group;
use lightboard_app::settings::{
    Brightness, Crown, LANG, LANG_COOKIE, Motes, Motion, Plinth, Repeat, SETTINGS, SKIN, Settings,
    Tone, Volume,
};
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
    // 回数の既定は、前の版と同じ 1 回。
    assert_eq!(settings.repeat, Repeat::Once);
    assert_eq!(
        (settings.brightness, settings.motion),
        (Brightness::System, Motion::System)
    );
    // Director の段の形の既定は天球儀の環（CEO が選んだ）。
    assert_eq!(settings.crown, Crown::Rings);
    // 片付いた仕事の粒の既定は「ふつう」（HUMAN が選んだ）。
    assert_eq!(settings.motes, Motes::Standard);
    // 前の版の名のまま。
    settings.restore("sound", "off");
    assert!(!settings.sound);
    // 書いて読み直すと、同じ。
    let changed = Settings {
        sound: true,
        volume: Volume::High,
        repeat: Repeat::Thrice,
        ring_pages: false,
        ring_hands: true,
        brightness: Brightness::Light,
        motion: Motion::Calm,
        crown: Crown::Disc,
        motes: Motes::Faint,
        plinth: Plinth::default().with_shown(24).with_gray(6),
        rules: Rules::STANDARD
            .with(Slot::Height, Item::Still)
            .with(Slot::Color, Item::Model),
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
        r#"{"volume":"loud","repeat":4,"brightness":"light","ringPages":"no","motion":3,"crown":"cube","motes":"glare"}"#,
    );
    assert_eq!(read.repeat, Repeat::Once);
    assert_eq!(read.crown, Crown::Rings);
    assert_eq!(read.motes, Motes::Standard);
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
    // 前の版の値（回数の欄が無い）は 1 回。回数は数で覚える。
    let mut read = Settings::default();
    read.restore(SETTINGS, r#"{"volume":"high","repeat":"2"}"#);
    assert_eq!((read.volume, read.repeat), (Volume::High, Repeat::Once));
    read.restore(SETTINGS, r#"{"repeat":2}"#);
    assert_eq!(read.repeat, Repeat::Twice);
    assert_eq!(Repeat::ALL.map(Repeat::times), [1, 2, 3]);
    // 回の始めは 0.8 秒ごと。
    let starts: Vec<f64> = Repeat::Thrice.starts().collect();
    assert_eq!(starts, [0.0, 0.8, 1.6]);
    assert_eq!(Repeat::Once.starts().collect::<Vec<_>>(), [0.0]);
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
fn 設定の画面は_6_つの分類を左に出し_歯車と_esc_で元の画面へ戻る() {
    // 歯車で開くと、音の分類。元の画面へ戻る行き先は、開く前の画面。
    let mut harness = open("/messages");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("設定").click();
    harness.run();
    assert_eq!(pushed(&mut harness), ["/settings/sound"]);
    harness.run();
    assert_eq!(harness.state().status()["screen"], "/settings/sound");
    // 言語と見た目は、別の分類（前の版の「言葉と見た目」は無い）。
    for topic in ["音", "言語", "見た目", "覚えている物", "この画面について"] {
        harness.get_by_role_and_label(egui::accesskit::Role::Link, topic);
    }
    assert_eq!(harness.query_all_by_label("言葉と見た目").count(), 0);
    // 「現況」は、上の帯の札と分類の 2 つ。
    let board = harness.query_all_by_role_and_label(egui::accesskit::Role::Link, "現況");
    assert_eq!(board.count(), 2);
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
    // 大きさと回数と鳴らす時。
    harness.get_by_label("大").click();
    harness.run();
    harness.get_by_label("3 回").click();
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
        last.1.contains(r#""volume":"high""#)
            && last.1.contains(r#""repeat":3"#)
            && last.1.contains(r#""ringPages":false"#),
        "{last:?}"
    );
    harness.get_by_label("返事待ちの確認のページが増えた時、オフ");
    harness.get_by_label("試しに鳴らす").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    // 試しに鳴らすのも、大きさと回数に従う。
    let tone = Tone {
        volume: Volume::High,
        repeat: Repeat::Thrice,
    };
    assert!(effects.contains(&Effect::Chime(tone)), "{effects:?}");
    // 覚えた値で開き直しても、同じ回数。
    let mut reopened = open("/settings/sound");
    for (name, value) in harness.state().settings().saves() {
        reopened.state_mut().restore(name, &value);
    }
    reopened.run();
    assert_eq!(reopened.state().settings().repeat, Repeat::Thrice);
    // 英語の字。
    let mut english = common::harness(App::new(Lang::En, "/settings/sound", ""));
    english.run();
    english.get_by_label("Times");
    for label in ["Once", "Twice", "3 times"] {
        english.get_by_label(label);
    }
    // 音を切る。設定がオフの時は、今の状態も、そう言う。
    harness.get_by_label("音を鳴らす、オン").click();
    harness.run();
    assert!(saved(&mut harness).contains(&("sound", "off".to_owned())));
    harness.get_by_label("音を鳴らす、オフ");
    harness.get_by_label_contains("鳴らさない");
}

#[test]
fn 見た目の項は_明暗と動きが_その場で効き_言語は出さない() {
    let mut harness = open("/settings/look");
    harness.run();
    assert_eq!(harness.query_all_by_label("言語 / Language").count(), 0);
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

/// 釦が選ばれているか。
fn chosen(harness: &Harness<'_, App>, name: &str) -> bool {
    let node = harness.get_by_label(name).accesskit_node();
    node.toggled() == Some(Toggled::True) || node.is_selected() == Some(true)
}

#[test]
fn 言語の項は_言語だけを出し_選ぶと替える() {
    let mut harness = open("/settings/language");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("言語 / Language");
    // 明暗と動きは、見た目の項へ移した。
    for name in ["明暗", "動き"] {
        assert_eq!(harness.query_all_by_label(name).count(), 0, "{name}");
    }
    assert!(chosen(&harness, "日本語"));
    harness.get_by_label("English").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    assert!(effects.contains(&Effect::Lang(Lang::En)), "{effects:?}");
    // 英語でも、分類の名は「Language」と「Look」。
    harness.get_by_role_and_label(egui::accesskit::Role::Link, "Language");
    harness.get_by_role_and_label(egui::accesskit::Role::Link, "Look");
    harness.get_by_label("言語 / Language");
}

#[test]
fn 分ける前に覚えた言語と明暗と動きは_分けた後の項でも効く() {
    // 前の版（「言葉と見た目」が 1 つの項だった 1.21.0）が覚えた値を、そのまま渡す。覚える所の名（cookie と
    // lightboard-settings・lightboard-lang）は替えていない。言語は cookie から App::new に渡る。名は定数でなく字で書き、
    // 定数を替えると、ここで落ちるようにする（server の crates/server/src/lang.rs の COOKIE も同じ名）。
    assert_eq!(
        (LANG_COOKIE, SETTINGS, LANG),
        ("callboard-lang", "lightboard-settings", "lightboard-lang")
    );
    let before = r#"{"volume":"middle","repeat":1,"ringPages":true,"ringHands":true,"brightness":"dark","motion":"calm","crown":"rings"}"#;
    for path in ["/settings/language", "/settings/look"] {
        let mut harness = common::harness(App::new(Lang::En, path, ""));
        harness.state_mut().restore("lightboard-settings", before);
        harness.run();
        assert_eq!(harness.state().status()["lang"], "en", "{path}");
        assert_eq!(harness.state().settings().brightness, Brightness::Dark);
        assert_eq!(harness.state().settings().motion, Motion::Calm);
        let preference = harness.ctx.options(|options| options.theme_preference);
        assert_eq!(preference, ThemePreference::Dark, "{path}");
        if path == "/settings/language" {
            assert!(chosen(&harness, "English"));
        } else {
            assert!(chosen(&harness, "Dark") && chosen(&harness, "Reduced"));
        }
    }
}

#[test]
fn ほかの_tab_で替えた設定と言語は_この_tab_にも届く() {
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
fn 言語は_keyboard_だけでも替えられる() {
    let mut harness = open("/settings/language");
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
        ("/settings/language", false),
        ("/settings/look", false),
        ("/messages", false),
    ] {
        assert_eq!(App::new(Lang::Ja, path, "").wants_sound(), wants, "{path}");
    }
}

/// 消した物（名）。
fn forgot(harness: &mut Harness<'_, App>) -> Vec<&'static str> {
    let effects = harness.state_mut().take_effects().into_iter();
    let forgot = effects.filter_map(|effect| match effect {
        Effect::Forget(name) => Some(name),
        _ => None,
    });
    forgot.collect()
}

#[test]
fn 現況の項は_たたんだ板の名を出し_みな開くで覚えた値を消す() {
    let mut harness = open("/settings/board");
    harness.state_mut().restore(FOLDED, "waiting,done");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("人を待っている物、片付いた物（直近 24 時間）");
    harness.get_by_label("全て開く").click();
    harness.run();
    assert_eq!(forgot(&mut harness), [FOLDED]);
    harness.get_by_label("無し");
    assert_eq!(harness.state().status()["folded"], "");
}

#[test]
fn 現況の項で_director_の段の形を替え_覚える() {
    let mut harness = open("/settings/board");
    harness.run();
    harness.state_mut().take_effects();
    assert_eq!(harness.state().settings().crown, Crown::Rings);
    harness.get_by_label("天球儀の環");
    harness.get_by_label("円盤と柱").click();
    harness.run();
    assert_eq!(harness.state().settings().crown, Crown::Disc);
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(last.1.contains(r#""crown":"disc""#), "{last:?}");
}

#[test]
fn 現況の項で_片付いた仕事の粒の明るさを替え_覚え_前の版の値は既定になる() {
    let mut harness = open("/settings/board");
    harness.run();
    harness.state_mut().take_effects();
    assert_eq!(harness.state().settings().motes, Motes::Standard);
    for label in ["出さない", "淡い", "ふつう"] {
        harness.get_by_label(label);
    }
    harness.get_by_label("明るい").click();
    harness.run();
    assert_eq!(harness.state().settings().motes, Motes::Bright);
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(last.1.contains(r#""motes":"bright""#), "{last:?}");
    // 粒の欄の無い前の版の値は、既定の「ふつう」。
    let mut read = Settings::default();
    read.restore(SETTINGS, r#"{"crown":"disc"}"#);
    assert_eq!((read.crown, read.motes), (Crown::Disc, Motes::Standard));
    read.restore(SETTINGS, r#"{"motes":"off"}"#);
    assert_eq!(read.motes, Motes::Off);
}

#[test]
fn 台座の長さは_候補の内だけ読み_灰にする長さは並べる長さに下げる() {
    let spans = |value: &str| {
        let mut read = Settings::default();
        read.restore(SETTINGS, value);
        (read.plinth.shown(), read.plinth.gray())
    };
    // 前の版の値（欄が無い）は、どちらも 3 時間。
    assert_eq!(spans(r#"{"crown":"disc"}"#), (3, 3));
    assert_eq!(spans(r#"{"plinthHours":12,"plinthGrayHours":1}"#), (12, 1));
    // 並べる長さより長い灰は、並べる長さに下げる。
    assert_eq!(spans(r#"{"plinthHours":6,"plinthGrayHours":24}"#), (6, 6));
    assert_eq!(spans(r#"{"plinthHours":1}"#), (1, 1));
    // 候補に無い値と、数でない値は、その欄だけ既定。
    assert_eq!(spans(r#"{"plinthHours":5,"plinthGrayHours":"1"}"#), (3, 3));
    assert_eq!(spans(r#"{"plinthHours":24,"plinthGrayHours":2}"#), (24, 3));
}

#[test]
fn 現況の項で_台座の長さを替え_灰にする長さは並べる長さより長くできず_覚える() {
    let mut harness = open("/settings/board");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("GitHub の台座");
    let click = |harness: &mut Harness<'_, App>, row: usize, label: &str| {
        harness.get_all_by_label(label).nth(row).unwrap().click();
        harness.run();
    };
    let span = |harness: &Harness<'_, App>| {
        let plinth = harness.state().settings().plinth;
        (plinth.shown(), plinth.gray())
    };
    assert_eq!(span(&harness), (3, 3));
    // 並べる repo（1 つ目の行）を 24 時間に、灰にする（2 つ目の行）を 12 時間に。
    click(&mut harness, 0, "24 時間");
    click(&mut harness, 1, "12 時間");
    assert_eq!(span(&harness), (24, 12));
    // 並べる長さを 6 時間に下げると、灰も 6 時間に下がり、12 時間は押せない。
    click(&mut harness, 0, "6 時間");
    assert_eq!(span(&harness), (6, 6));
    let twelve = harness.get_all_by_label("12 時間").nth(1).unwrap();
    assert!(twelve.accesskit_node().is_disabled());
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(
        last.1.contains(r#""plinthHours":6"#) && last.1.contains(r#""plinthGrayHours":6"#),
        "{last:?}"
    );
}

#[test]
fn 図の割り当ては_置き場ごとに覚え_知らない置き場と置けない項目は_その置き場だけ既定() {
    let mut read = Settings::default();
    assert_eq!(read.rules, Rules::STANDARD);
    // 前の版の値（欄が無い）は既定。
    read.restore(SETTINGS, r#"{"crown":"disc"}"#);
    assert_eq!((read.crown, read.rules), (Crown::Disc, Rules::STANDARD));
    read.restore(
        SETTINGS,
        r#"{"rules":{"height":"model","color":"model","glow":7,"nowhere":"role","size":"effort","form":"nothing"}}"#,
    );
    let want = Rules::STANDARD
        .with(Slot::Color, Item::Model)
        .with(Slot::Size, Item::Effort);
    assert_eq!(read.rules, want);
    // 型の違う欄は、全て既定。
    read.restore(SETTINGS, r#"{"rules":["height","still"]}"#);
    assert_eq!(read.rules, Rules::STANDARD);
    // 覚える字は、置き場の名と項目の名。
    let saves = Settings {
        rules: want,
        ..Settings::default()
    }
    .saves();
    let stored: serde_json::Value = serde_json::from_str(&saves[1].1).unwrap();
    assert_eq!(stored["rules"]["color"], "model");
    assert_eq!(stored["rules"]["height"], "waiting");
    assert_eq!(stored["rules"].as_object().unwrap().len(), 7);
}

#[test]
fn 現況の項で_図の割り当てを置き場ごとに選び_覚え_既定に戻す() {
    use egui::accesskit::Role;
    let mut harness = open("/settings/board");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("図の割り当て");
    // 既定のままなら、「既定に戻す」は押せない。
    assert!(
        harness
            .get_by_label("既定に戻す")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_role_and_label(Role::ComboBox, "色").click();
    harness.run();
    harness.get_by_label("model").click();
    harness.run();
    let want = Rules::STANDARD.with(Slot::Color, Item::Model);
    assert_eq!(harness.state().settings().rules, want);
    let saves = saved(&mut harness);
    let last = saves
        .iter()
        .rev()
        .find(|(name, _)| *name == SETTINGS)
        .unwrap();
    assert!(last.1.contains(r#""color":"model""#), "{last:?}");
    harness.get_by_label("既定に戻す").click();
    harness.run();
    assert_eq!(harness.state().settings().rules, Rules::STANDARD);
}

#[test]
fn 覚えている物は中身ごと並べ_戻すと_その値だけを消す() {
    let (density, hidden) = (Group::Density.names()[0], Group::Hidden.names()[0]);
    let mut harness = open("/settings/saved");
    harness.state_mut().restore(density, "dense");
    harness
        .state_mut()
        .restore(hidden, r#"["proj-a","proj-b"]"#);
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("proj-a、proj-b");
    harness.get_by_label("詰める");
    // 戻すのは、既定と違う物だけ（並びは 外した project・未読・密度・たたみ・設定）。
    let resets: Vec<_> = harness.query_all_by_label("戻す").collect();
    assert_eq!(resets.len(), 5);
    assert_eq!(
        resets
            .iter()
            .map(|node| !node.accesskit_node().is_disabled())
            .collect::<Vec<_>>(),
        [true, false, true, false, false]
    );
    resets[2].click();
    harness.run();
    assert_eq!(forgot(&mut harness), [density]);
    harness.get_by_label("広げる");
    harness.get_by_label("proj-a、proj-b");
}

#[test]
fn みな消すは_確かめの段で消すを押した時だけ消し_言語の_cookie_と鳴らした記録は残す() {
    let mut harness = open("/settings/saved");
    harness
        .state_mut()
        .restore(Group::Density.names()[0], "dense");
    harness.run();
    harness.state_mut().take_effects();
    harness.get_by_label("全て消す…").click();
    harness.run();
    assert!(forgot(&mut harness).is_empty());
    // 押す前に、消える物と、消した後に起きる事と、戻せない事が読める。
    harness.get_by_label_contains("戻せません");
    harness.get_by_label_contains("ページの未読: 未読の始まりは次にページの一覧を開いた時になり");
    harness.get_by_label_contains("消さない物: callboard-lang、sound-rung");
    harness.get_by_label("やめる").click();
    harness.run();
    assert!(forgot(&mut harness).is_empty());
    assert_eq!(harness.query_all_by_label_contains("戻せません").count(), 0);
    harness.get_by_label("詰める");

    harness.get_by_label("全て消す…").click();
    harness.run();
    harness.get_by_label("消す（戻せない）").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    let forgot: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Forget(name) => Some(*name),
            _ => None,
        })
        .collect();
    // 消すのは決めた名だけ（言語の写しは消すが、cookie と sound-rung は入らない）。
    assert_eq!(
        forgot,
        [
            "lightboard-hidden-projects",
            "callboard.pages.since",
            "callboard.pages.seen",
            "lightboard-density",
            FOLDED,
            "sound",
            SETTINGS,
            LANG,
            SKIN
        ]
    );
    // 言語は替えない（cookie を書き直さない）。
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Lang(_)))
    );
    harness.run();
    harness.get_by_label("広げる");
}

#[test]
fn この画面については_版と上流と外の_link_の先を出し_server_が新しければそう言う() {
    use lightboard_core::home::{Home, Service, Status};
    let home = |version: &str| {
        serde_json::to_vec(&Home {
            version: version.to_owned(),
            services: vec![Service {
                id: "castlist".to_owned(),
                status: Status::Up {
                    version: "6.4.0".to_owned(),
                },
            }],
        })
        .unwrap()
    };
    let mine = env!("CARGO_PKG_VERSION");
    let shown = |version: &str| {
        let mut app = App::new(Lang::Ja, "/settings/about", "");
        common::answer_fetch(&mut app, "/api/home", Ok(home(version)));
        let mut harness = common::harness(app);
        harness.run();
        harness
    };
    let harness = shown(mine);
    harness.get_by_label(&format!("この画面の版: {mine}"));
    harness.get_by_label_contains("6.4.0");
    harness.get_by_label("heptascope");
    harness.get_by_label("説明書");
    assert_eq!(harness.query_all_by_label_contains("読み直すと").count(), 0);
    let harness = shown("99.0.0");
    harness.get_by_label("server は 99.0.0。読み直すと新しい版の画面になる");
}

#[test]
fn この画面については_設定に無い外の画面を_設定されていないと出す() {
    use lightboard_core::home::Home;
    let home = serde_json::to_vec(&Home {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        services: vec![],
    })
    .unwrap();
    // 名の行の右に並ぶ字（同じ行の label）を、名の行と同じ高さの物から引く。
    let unset = |links: &str| {
        let mut app = App::new(Lang::Ja, "/settings/about", "");
        common::answer_fetch_with(&mut app, "/api/home", Ok(home.clone()), links);
        let mut harness = common::harness(app);
        harness.run();
        let marks: Vec<f32> = harness
            .query_all_by_label("設定されていない")
            .map(|n| n.rect().center().y)
            .collect();
        [
            "stopwatch-view",
            "four-keys-view",
            "token-usage-view",
            "local-issues-view",
            "machine-metrics-view",
            "resource-scheduler-view",
            "glossary-view",
        ]
        .into_iter()
        .filter(|name| {
            harness
                .query_all_by_label(name)
                .any(|n| marks.iter().any(|y| (n.rect().center().y - y).abs() < 1.0))
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(
        unset(common::LINKS_WITH_STOPWATCH),
        [
            "four-keys-view",
            "token-usage-view",
            "local-issues-view",
            "machine-metrics-view",
            "resource-scheduler-view",
            "glossary-view"
        ]
    );
    assert_eq!(
        unset(common::LINKS),
        [
            "stopwatch-view",
            "four-keys-view",
            "token-usage-view",
            "local-issues-view",
            "machine-metrics-view",
            "resource-scheduler-view",
            "glossary-view"
        ]
    );
    assert_eq!(unset(common::LINKS_WITH_VIEWS), Vec::<&str>::new());
}

#[test]
fn 覚えている物の並べる区切りは_言語に合わせる() {
    let mut app = App::new(Lang::En, "/settings/saved", "");
    app.restore(Group::Hidden.names()[0], r#"["proj-a","proj-b"]"#);
    let mut harness = common::harness(app);
    harness.run();
    harness.get_by_label("proj-a, proj-b");
    harness.get_by_label("Delete all…").click();
    harness.run();
    harness.get_by_label_contains("Not deleted: callboard-lang, sound-rung");
}
