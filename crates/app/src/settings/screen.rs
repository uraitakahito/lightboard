//! 設定の画面: 左に分類、右に 1 つ（音・言語・見た目・現況・覚えている物・この画面について）。値は [`super::Settings`] と
//! 覚えている物の行（[`saved::Line`]）を読み、替えた値と押した物を返すだけで、覚えるのも消すのも画面の外（[`crate::App`]）。
use egui::{ComboBox, Panel, RichText, ScrollArea, Ui, WidgetInfo};
use lightboard_core::board::HOURS;
use lightboard_core::screen::{Screen as PageScreen, Topic};

use super::saved::{self, Group, KEPT};
use super::{Brightness, Crown, Motes, Motion, Repeat, Settings, Volume};
use crate::board::legend::{item_name, slot_name};
use crate::board::rules::{Rules, Slot};
use crate::i18n::{Lang, t, t_with};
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
    /// 覚えている物を消す（「戻す」「みな開く」も、消して既定にする）。
    pub forget: Option<Forget>,
    /// 「みな消す」の確かめの段に入る（`true`）・やめる（`false`）。
    pub asking: Option<bool>,
    /// 選んだスキン（[`Now::skins`] の番号。標準は `None`）。
    pub skin: Option<Option<usize>>,
}

/// 消す物。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forget {
    Group(Group),
    /// 覚えている物を、みな（確かめの段で「消す」を押した）。
    All,
}

/// 画面に出す、今の様子。
pub struct Now<'a> {
    pub settings: &'a Settings,
    pub lang: Lang,
    /// 音の様子（設定がオンでも、ブラウザがまだ鳴らさせないことがある）。
    pub sound: Sound,
    /// 覚えている物の行。
    pub saved: &'a [saved::Line],
    /// 「みな消す」の確かめの段にいる。
    pub asking: bool,
    /// server に在るスキン（folder の名の順）。
    pub skins: &'a [Choice],
    /// 今のスキンの欄のうち、合わずに読まなかった物（`colors.tpm` の形）。
    pub ignored: &'a [String],
}

/// 選べるスキン 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// 見せる名。
    pub name: String,
    /// 今、選んでいる。
    pub chosen: bool,
    /// 読めなかった訳（在れば選べない）。
    pub unread: Option<String>,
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

/// 中の板。`back` は「元の画面へ」の行き先。「この画面について」の中身は、読む物が画面の外に在るので `about` が描く。
pub fn body(
    ui: &mut Ui,
    topic: Topic,
    now: &Now<'_>,
    back: &str,
    follow: &mut Vec<Follow>,
    about: impl FnOnce(&mut Ui, &mut Vec<Follow>),
) -> Changes {
    let mut changes = Changes {
        settings: *now.settings,
        lang: now.lang,
        chime: false,
        forget: None,
        asking: None,
        skin: None,
    };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        link(ui, &t("settings-back"), back, follow);
        ui.add_space(6.0);
        match topic {
            Topic::Sound => sound_topic(ui, &mut changes, now.sound),
            Topic::Language => language_topic(ui, &mut changes),
            Topic::Look => look_topic(ui, &mut changes, now),
            Topic::Board => board_topic(ui, &mut changes, now.saved),
            Topic::Saved => saved_topic(ui, &mut changes, now),
            Topic::About => {
                heading(ui, t("settings-about"));
                about(ui, follow);
            }
        }
        ui.add_space(10.0);
        if topic != Topic::About {
            note(ui, t("settings-browser"));
        }
    });
    changes
}

/// 分類の名。
pub fn name(topic: Topic) -> String {
    match topic {
        Topic::Sound => t("settings-sound"),
        Topic::Language => t("settings-language"),
        Topic::Look => t("settings-look"),
        Topic::Board => t("settings-board"),
        Topic::Saved => t("settings-saved"),
        Topic::About => t("settings-about"),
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
    row(ui, &t("settings-repeat"), |ui| {
        for repeat in Repeat::ALL {
            let label = t_with("settings-repeat-times", [("count", repeat.times().into())]);
            ui.selectable_value(&mut settings.repeat, repeat, label);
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

fn language_topic(ui: &mut Ui, changes: &mut Changes) {
    heading(ui, t("settings-language"));
    // 間違えて替えた人が戻れるよう、どちらの言語でも同じ字で出す（訳さない）。
    row(ui, "言語 / Language", |ui| {
        for lang in Lang::ALL {
            ui.selectable_value(&mut changes.lang, lang, lang.name());
        }
    });
}

fn look_topic(ui: &mut Ui, changes: &mut Changes, now: &Now<'_>) {
    heading(ui, t("settings-look"));
    skin_rows(ui, changes, now);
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

/// スキン: 「標準」と、server に在るスキンから 1 つ選ぶ。読めないスキンは、訳を添えて下に並べる。
fn skin_rows(ui: &mut Ui, changes: &mut Changes, now: &Now<'_>) {
    row(ui, &t("settings-skin"), |ui| {
        let standard = now.skins.iter().all(|skin| !skin.chosen);
        if ui
            .selectable_label(standard, t("settings-skin-standard"))
            .clicked()
            && !standard
        {
            changes.skin = Some(None);
        }
        for (n, skin) in now.skins.iter().enumerate() {
            if skin.unread.is_some() {
                continue;
            }
            if ui.selectable_label(skin.chosen, &skin.name).clicked() && !skin.chosen {
                changes.skin = Some(Some(n));
            }
        }
    });
    if now.skins.is_empty() {
        note(ui, t("settings-skin-none"));
    } else {
        note(ui, t("settings-skin-note"));
    }
    for skin in now.skins {
        if let Some(why) = &skin.unread {
            note(
                ui,
                t_with(
                    "settings-skin-unread",
                    [
                        ("name", skin.name.clone().into()),
                        ("why", why.clone().into()),
                    ],
                ),
            );
        }
    }
    if !now.ignored.is_empty() {
        let names = now.ignored.join(&t("saved-join"));
        note(
            ui,
            t_with("settings-skin-ignored", [("names", names.into())]),
        );
    }
    ui.add_space(6.0);
}

fn volumes() -> [String; 3] {
    [
        t("settings-volume-low"),
        t("settings-volume-middle"),
        t("settings-volume-high"),
    ]
}

/// 行の中の、まとまり 1 つ。
fn line(saved: &[saved::Line], group: Group) -> Option<&saved::Line> {
    saved.iter().find(|line| line.group == group)
}

fn board_topic(ui: &mut Ui, changes: &mut Changes, saved: &[saved::Line]) {
    heading(ui, t("settings-board"));
    if let Some(folded) = line(saved, Group::Folded) {
        row(ui, &t("settings-board-folded"), |ui| {
            ui.label(folded.content.as_str());
            if ui
                .add_enabled(folded.kept, egui::Button::new(t("settings-board-unfold")))
                .clicked()
            {
                changes.forget = Some(Forget::Group(Group::Folded));
            }
        });
    }
    let settings = &mut changes.settings;
    row(ui, &t("settings-board-crown"), |ui| {
        let names = [
            t("settings-board-crown-rings"),
            t("settings-board-crown-disc"),
        ];
        for (crown, label) in Crown::ALL.into_iter().zip(names) {
            ui.selectable_value(&mut settings.crown, crown, label);
        }
    });
    note(ui, t("settings-board-crown-note"));
    row(ui, &t("settings-board-motes"), |ui| {
        let names = [
            t("settings-board-motes-off"),
            t("settings-board-motes-faint"),
            t("settings-board-motes-standard"),
            t("settings-board-motes-bright"),
        ];
        for (motes, label) in Motes::ALL.into_iter().zip(names) {
            ui.selectable_value(&mut settings.motes, motes, label);
        }
    });
    note(ui, t("settings-board-motes-note"));
    note(ui, t("settings-board-motion"));
    ui.add_space(12.0);
    plinth_rows(ui, settings);
    ui.add_space(12.0);
    rules_rows(ui, &mut settings.rules);
}

/// GitHub の台座の長さ: 並べる長さと、灰にする長さ（並べる長さより長い物は押せない）。
fn plinth_rows(ui: &mut Ui, settings: &mut Settings) {
    ui.label(RichText::new(t("settings-board-plinth")).strong());
    let hours = |hours: i64| t_with("settings-board-plinth-hours", [("hours", hours.into())]);
    let plinth = settings.plinth;
    row(ui, &t("settings-board-plinth-shown"), |ui| {
        for each in HOURS {
            if ui
                .selectable_label(plinth.shown() == each, hours(each))
                .clicked()
            {
                settings.plinth = plinth.with_shown(each);
            }
        }
    });
    row(ui, &t("settings-board-plinth-gray"), |ui| {
        for each in HOURS {
            let button = egui::Button::selectable(plinth.gray() == each, hours(each));
            if ui.add_enabled(each <= plinth.shown(), button).clicked() {
                settings.plinth = plinth.with_gray(each);
            }
        }
    });
    note(ui, t("settings-board-plinth-note"));
}

/// 図の割り当て: 置き場ごとに、置ける項目から 1 つ選ぶ。
fn rules_rows(ui: &mut Ui, rules: &mut Rules) {
    ui.label(RichText::new(t("settings-board-rules")).strong());
    note(ui, t("settings-board-rules-note"));
    for slot in Slot::ALL {
        let name = slot_name(slot);
        row(ui, &name, |ui| {
            let now = rules.get(slot);
            let combo = ComboBox::from_id_salt(("rules", slot.id()))
                .selected_text(item_name(now))
                .show_ui(ui, |ui| {
                    for item in slot.items() {
                        if ui
                            .selectable_label(*item == now, item_name(*item))
                            .clicked()
                        {
                            *rules = rules.with(slot, *item);
                        }
                    }
                });
            // 読み上げは「置き場の名」と「今の項目」（選ぶ箱の字だけだと、どの置き場かが分からない）。
            combo.response.widget_info(|| {
                let mut info = WidgetInfo::labeled(egui::accesskit::Role::ComboBox, true, &name);
                info.current_text_value = Some(item_name(now));
                info
            });
        });
    }
    let reset = egui::Button::new(t("settings-board-rules-reset"));
    if ui.add_enabled(*rules != Rules::STANDARD, reset).clicked() {
        *rules = Rules::STANDARD;
    }
}

fn saved_topic(ui: &mut Ui, changes: &mut Changes, now: &Now<'_>) {
    heading(ui, t("settings-saved"));
    note(ui, t("settings-saved-about"));
    for each in now.saved {
        row(ui, &each.group.title(), |ui| {
            ui.label(each.content.as_str());
            let reset = egui::Button::new(t("settings-saved-reset"));
            let response = ui.add_enabled(each.kept && !now.asking, reset);
            if response.on_hover_text(each.group.after()).clicked() {
                changes.forget = Some(Forget::Group(each.group));
            }
        });
    }
    ui.add_space(8.0);
    if !now.asking {
        if ui.button(t("settings-saved-all")).clicked() {
            changes.asking = Some(true);
        }
        return;
    }
    // 確かめの段: 消える物と、消した後に起きる事と、戻せない事を、押す前に並べる。
    egui::Frame::group(ui.style())
        .stroke(egui::Stroke::new(1.5, colors(ui).warn))
        .show(ui, |ui| {
            ui.label(
                RichText::new(t("settings-saved-ask"))
                    .strong()
                    .color(colors(ui).warn),
            );
            for group in Group::ALL {
                ui.label(t_with(
                    "settings-saved-ask-line",
                    [
                        ("name", group.title().into()),
                        ("after", group.after().into()),
                    ],
                ));
            }
            note(
                ui,
                t_with(
                    "settings-saved-kept",
                    [("names", KEPT.join(&t("saved-join")).into())],
                ),
            );
            ui.horizontal(|ui| {
                if ui.button(t("settings-saved-forget")).clicked() {
                    changes.forget = Some(Forget::All);
                    changes.asking = Some(false);
                }
                if ui.button(t("settings-saved-cancel")).clicked() {
                    changes.asking = Some(false);
                }
            });
        });
}
