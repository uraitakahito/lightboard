//! 設定の画面: 左に分類、右に 1 つ（1 段目は、音と、言葉と見た目）。値は [`super::Settings`] を読み、替えた値を返すだけで、
//! 覚えるのは画面の外（[`crate::App`]）。
use egui::{Panel, RichText, ScrollArea, Ui};
use lightboard_core::screen::{Screen as PageScreen, Topic};

use super::{Brightness, Motion, Settings, Volume};
use crate::i18n::{Lang, t};
use crate::link::{Follow, link, tab};
use crate::parts::{Switch, heading, note, switch};
use crate::sound::Sound;
use crate::theme::colors;

/// 分類を、左でなく上に並べる幅。
const NARROW: f32 = 800.0;

/// 画面で替えた物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changes {
    pub settings: Settings,
    pub lang: Lang,
    /// 「試しに鳴らす」を押した。
    pub chime: bool,
}

/// 分類の列（左。狭い窓では上）。中の板より先に描く。
pub fn topics(ui: &mut Ui, topic: Topic, follow: &mut Vec<Follow>) {
    let topics = |ui: &mut Ui, follow: &mut Vec<Follow>| {
        for each in Topic::ALL {
            let href = PageScreen::Settings(each).path();
            tab(ui, &name(each), each == topic, &href, follow);
        }
    };
    if ui.available_width() < NARROW {
        // 上と左の板は別の id にする（同じ id だと、幅が替わった時に、前の向きで覚えた大きさで中の板がつぶれる）。
        Panel::top("settings-topics-top").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| topics(ui, follow));
        });
    } else {
        Panel::left("settings-topics-left")
            .default_size(200.0)
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.vertical(|ui| topics(ui, follow));
            });
    }
}

/// 中の板。`back` は「元の画面へ」の行き先、`now` は今の設定・言葉・音の様子（設定がオンでも、ブラウザがまだ鳴らさせない
/// ことがある）。
pub fn body(
    ui: &mut Ui,
    topic: Topic,
    now: (&Settings, Lang, Sound),
    back: &str,
    follow: &mut Vec<Follow>,
) -> Changes {
    let (settings, lang, sound) = now;
    let mut changes = Changes {
        settings: *settings,
        lang,
        chime: false,
    };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        link(ui, &t("settings-back"), back, follow);
        ui.add_space(6.0);
        match topic {
            Topic::Sound => sound_topic(ui, &mut changes, sound),
            Topic::Look => look_topic(ui, &mut changes),
        }
        ui.add_space(10.0);
        note(ui, t("settings-browser"));
    });
    changes
}

/// 分類の名。
pub fn name(topic: Topic) -> String {
    match topic {
        Topic::Sound => t("settings-sound"),
        Topic::Look => t("settings-look"),
    }
}

/// 名と、その右の物の 1 行。
fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        // 名は左に寄せ、右の物の始まりを揃える。
        let width = ui.label(name).rect.width();
        ui.add_space((180.0 - width).max(8.0));
        add(ui);
    });
    ui.add_space(4.0);
}

/// 入り切りの 1 つ。押したら替える。
fn toggle(ui: &mut Ui, name: &str, on: &mut bool) {
    let (look, state) = if *on {
        (Switch::On, t("switch-on"))
    } else {
        (Switch::Off, t("switch-off"))
    };
    if switch(ui, look, name, &state).clicked() {
        *on = !*on;
    }
}

fn sound_topic(ui: &mut Ui, changes: &mut Changes, sound: Sound) {
    heading(ui, t("settings-sound"));
    note(ui, t("settings-sound-about"));
    let settings = &mut changes.settings;
    let name = t("settings-sound-on");
    row(ui, &name, |ui| toggle(ui, &name, &mut settings.sound));
    row(ui, &t("settings-sound-now"), |ui| match sound {
        Sound::On => {
            ui.label(t("settings-sound-ready"));
        }
        Sound::Locked => {
            ui.label(RichText::new(t("settings-sound-locked")).color(colors(ui).warn));
            // 押した事で、web の側が鳴らせるようにする（この釦でなくても、画面のどこを押してもよい）。
            let _ = ui.button(t("settings-sound-unlock"));
        }
        Sound::Off => {
            ui.label(t("settings-sound-off"));
        }
    });
    row(ui, &t("settings-volume"), |ui| {
        for (volume, label) in Volume::ALL.into_iter().zip(volumes()) {
            ui.selectable_value(&mut settings.volume, volume, label);
        }
    });
    let pages = t("settings-ring-pages");
    let hands = t("settings-ring-hands");
    row(ui, &t("settings-ring"), |ui| {
        ui.vertical(|ui| {
            // どれの入り切りかを、つまみの右に字でも出す。
            for (name, on) in [
                (&pages, &mut settings.ring_pages),
                (&hands, &mut settings.ring_hands),
            ] {
                ui.horizontal(|ui| {
                    toggle(ui, name, on);
                    ui.label(name.as_str());
                });
            }
        });
    });
    row(ui, "", |ui| {
        if ui.button(t("settings-chime")).clicked() {
            changes.chime = true;
        }
    });
}

fn look_topic(ui: &mut Ui, changes: &mut Changes) {
    heading(ui, t("settings-look"));
    // 間違えて替えた人が戻れるよう、どちらの言葉でも同じ字で出す（訳さない）。
    row(ui, "言葉 / Language", |ui| {
        for lang in Lang::ALL {
            ui.selectable_value(&mut changes.lang, lang, lang.name());
        }
    });
    let settings = &mut changes.settings;
    row(ui, &t("settings-brightness"), |ui| {
        let names = [
            t("settings-brightness-system"),
            t("settings-brightness-dark"),
            t("settings-brightness-light"),
        ];
        for (brightness, label) in Brightness::ALL.into_iter().zip(names) {
            ui.selectable_value(&mut settings.brightness, brightness, label);
        }
    });
    row(ui, &t("settings-motion"), |ui| {
        let names = [
            t("settings-motion-system"),
            t("settings-motion-calm"),
            t("settings-motion-moving"),
        ];
        for (motion, label) in Motion::ALL.into_iter().zip(names) {
            ui.selectable_value(&mut settings.motion, motion, label);
        }
    });
}

fn volumes() -> [String; 3] {
    [
        t("settings-volume-low"),
        t("settings-volume-middle"),
        t("settings-volume-high"),
    ]
}
