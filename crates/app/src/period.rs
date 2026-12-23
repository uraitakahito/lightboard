//! 期間の欄: 日時を打つ欄と暦、すぐ選べる期間。
use egui::{Button, Grid, Id, Key, Popup, PopupCloseBehavior, RichText, TextEdit, Ui};
use lightboard_core::clock::{self, OFFSET};
use lightboard_core::period::{self, Quick, Window};
use lightboard_core::query::Pairs;
use time::{Date, Duration, OffsetDateTime};

use crate::i18n::{t, t_with};
use crate::link::{Follow, link};
use crate::theme::colors;

/// 期間の 2 つの欄の字。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Period {
    pub from: String,
    pub to: String,
}

impl Period {
    /// URL の `from`・`to` から。読める時刻は、日本の時刻の字に揃える（読めなければ、そのままの字）。
    pub fn read(from: Option<&str>, to: Option<&str>) -> Self {
        let field = |text: Option<&str>| {
            let text = text.unwrap_or_default();
            period::parse(text).map_or_else(|| text.to_owned(), period::field)
        };
        Self {
            from: field(from),
            to: field(to),
        }
    }

    /// 期間 `window` の欄。
    pub fn of(window: Window) -> Self {
        Self {
            from: period::field(window.from),
            to: period::field(window.to),
        }
    }

    /// URL の引数（空の欄は付けない）。日付と時刻の間は `T`。読めない字は、そのまま送る（訳は server が返す）。
    pub fn write(&self, pairs: &mut Pairs) {
        for (name, text) in [("from", &self.from), ("to", &self.to)] {
            let text = text.trim();
            if !text.is_empty() {
                let value = period::parse(text).map_or_else(
                    || text.to_owned(),
                    |at| period::field(at).replacen(' ', "T", 1),
                );
                pairs.push((name.to_owned(), value));
            }
        }
    }

    /// 2 つの欄を描く。Enter を押したら `true`。
    pub fn ui(&mut self, ui: &mut Ui, now: i64) -> bool {
        let from = field(
            ui,
            t("period-from"),
            t("period-from-day"),
            &mut self.from,
            now,
        );
        let to = field(ui, t("period-to"), t("period-to-day"), &mut self.to, now);
        from || to
    }
}

/// すぐ選べる期間の link。`href` は、その期間にした今の画面の URL。
pub fn quick(ui: &mut Ui, now: i64, href: impl Fn(&Period) -> String, follow: &mut Vec<Follow>) {
    ui.horizontal_wrapped(|ui| {
        for quick in Quick::ALL {
            let name = match quick {
                Quick::Hour => t("period-hour"),
                Quick::Today => t("period-today"),
                Quick::Yesterday => t("period-yesterday"),
                Quick::Week => t("period-week"),
            };
            link(ui, &name, &href(&Period::of(quick.window(now))), follow);
        }
    });
}

/// 日時の欄 1 つと、暦の釦。Enter を押したら `true`。
fn field(ui: &mut Ui, name: String, day: String, text: &mut String, now: i64) -> bool {
    let label = ui.label(RichText::new(name).small().color(colors(ui).mute));
    ui.horizontal(|ui| {
        let button = 28.0;
        let width = ui.available_width() - button - ui.spacing().item_spacing.x;
        let edit = TextEdit::singleline(text)
            .hint_text(clock::local(now).get(..16).unwrap_or_default().to_owned())
            .desired_width(width);
        let edit = ui.add(edit).labelled_by(label.id);
        let submitted = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

        let button = ui.add_sized([button, edit.rect.height()], Button::new("▾"));
        button.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, ui.is_enabled(), &day)
        });
        Popup::menu(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                if calendar(ui, button.id.with("month"), text, now) {
                    ui.close();
                }
            });
        submitted
    })
    .inner
}

/// 暦。日を選ぶと、欄の日付を替えて（時刻は残す）`true`。
fn calendar(ui: &mut Ui, id: Id, text: &mut String, now: i64) -> bool {
    let day = |at: i64| clock::at(at).to_offset(OFFSET);
    let chosen = period::parse(text).map(day);
    let today = day(now).date();
    let first = |date: Date| date.replace_day(1).unwrap_or(date);
    let mut month = ui
        .data(|data| data.get_temp::<Option<Date>>(id).flatten())
        .unwrap_or_else(|| first(chosen.map_or(today, OffsetDateTime::date)));

    ui.horizontal(|ui| {
        if step(ui, "◀", &t("period-month-before")) {
            month = first(month.saturating_sub(Duration::DAY));
        }
        if step(ui, "▶", &t("period-month-after")) {
            month = first(month.saturating_add(Duration::days(31)));
        }
        ui.label(t_with(
            "period-month",
            [
                ("year", month.year().into()),
                ("month", u8::from(month.month()).into()),
            ],
        ));
    });
    let mut picked = None;
    Grid::new(id.with("days")).show(ui, |ui| {
        for name in t("period-weekdays").split(' ') {
            ui.vertical_centered(|ui| ui.label(RichText::new(name).small().color(colors(ui).mute)));
        }
        ui.end_row();
        let blank = month.weekday().number_days_from_sunday();
        for _ in 0..blank {
            ui.label("");
        }
        for n in 1..=month.month().length(month.year()) {
            let Ok(date) = month.replace_day(n) else {
                continue;
            };
            let selected = chosen.is_some_and(|chosen| chosen.date() == date);
            let mut button =
                Button::selectable(selected, n.to_string()).min_size([28.0, 0.0].into());
            if date == today {
                button = button.stroke(egui::Stroke::new(1.0, colors(ui).accent));
            }
            if ui.add(button).clicked() {
                picked = Some(date);
            }
            if (blank + n).is_multiple_of(7) {
                ui.end_row();
            }
        }
    });
    ui.data_mut(|data| data.insert_temp(id, Some(month)));
    let Some(date) = picked else { return false };
    let time = chosen.map_or(time::Time::MIDNIGHT, OffsetDateTime::time);
    *text = period::field(clock::millis(date.with_time(time).assume_offset(OFFSET)));
    ui.data_mut(|data| data.insert_temp(id, None::<Date>));
    true
}

fn step(ui: &mut Ui, sign: &str, name: &str) -> bool {
    let button = ui.small_button(sign);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, ui.is_enabled(), name)
    });
    button.clicked()
}
