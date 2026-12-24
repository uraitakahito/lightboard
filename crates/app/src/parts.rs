//! どの画面も使う、小さい部品。
use std::ops::Range;

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Area, CollapsingHeader, Color32, Event, Frame, IntoAtoms, Key, Label, Modifiers, Order,
    Panel, Response, RichText, ScrollArea, Sense, Stroke, TextEdit, TextStyle, Ui, vec2,
};
use lightboard_core::clock;
use lightboard_core::find::{hits, loose_hits};
use serde::de::DeserializeOwned;

use crate::i18n::{t, t_with, text};
use crate::remote::Remote;
use crate::table::Table;
use crate::theme::colors;

/// 絞り込みの列の幅と、列を畳む画面の幅。
const SIDE: f32 = 250.0;
const NARROW: f32 = 720.0;
/// 探す欄の幅。
const FIND: f32 = 220.0;

/// 絞り込みの列（狭い画面では、畳んで上に置く）。
pub fn side(ui: &mut Ui, id: &'static str, show: impl FnOnce(&mut Ui)) {
    if ui.available_width() < NARROW {
        Panel::top(id).show(ui, |ui| {
            CollapsingHeader::new(t("filters")).show(ui, show);
        });
    } else {
        Panel::left(id).default_size(SIDE).show(ui, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                // 中身がまだ無い時に、列が縮んだままにならないようにする。
                ui.set_min_width(ui.available_width());
                ui.add_space(4.0);
                show(ui);
            });
        });
    }
}

/// 読んだ物を出す。まだ無ければ「読み込み中」。読めなければ、訳と「読み直す」（前の答えが在れば、その上に添える）。
/// 読み直すを押したら `true`。
pub fn remote<T: DeserializeOwned>(
    ui: &mut Ui,
    remote: &Remote<T>,
    show: impl FnOnce(&mut Ui, &T),
) -> bool {
    let mut reload = false;
    if let Some(why) = remote.failed() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(text(why)).color(colors(ui).bad));
            reload = ui.button(t("reload")).clicked();
        });
    }
    if let Some(data) = remote.data() {
        show(ui, data);
    } else if remote.failed().is_none() {
        ui.label(RichText::new(t("loading")).color(colors(ui).mute));
    }
    reload
}

/// 一覧の右上に重ねて出す物: 新着の釦 `news` と、新着の知らせが切れている事。釦を押したら `true`。
pub fn over(ui: &Ui, news: Option<String>, cut: bool) -> bool {
    if news.is_none() && !cut {
        return false;
    }
    let corner = ui.available_rect_before_wrap().right_top() + vec2(-20.0, 8.0);
    let area = Area::new(ui.scope_id().with("over"))
        .order(Order::Middle)
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(corner);
    let shown = area.show(ui.ctx(), |ui| {
        Frame::popup(ui.style()).show(ui, |ui| {
            if cut {
                ui.label(RichText::new(t("events-cut")).small());
            }
            news.is_some_and(|news| {
                let news = RichText::new(news).color(colors(ui).accent);
                ui.button(news).clicked()
            })
        })
    });
    shown.inner.inner
}

/// 印を付ける四角。egui の四角は枠の線が無く、地に紛れるので、線を引く。
pub fn check<'a>(ui: &mut Ui, on: &'a mut bool, label: impl IntoAtoms<'a>) -> Response {
    let line = Stroke::new(1.0, colors(ui).mute);
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_stroke = line;
        ui.checkbox(on, label)
    })
    .inner
}

/// 節の見出し。
pub fn heading(ui: &mut Ui, text: String) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).size(17.0));
}

/// 注（控えめな字。幅で折り返す）。
pub fn note(ui: &mut Ui, text: String) -> Response {
    let text = RichText::new(text).small().color(colors(ui).mute);
    ui.add(Label::new(text).wrap())
}

/// 表の節。見出しと、「TSV で写す」と、表。
pub fn section(ui: &mut Ui, id: &str, title: String, table: &Table) {
    copyable(ui, title, table);
    table.show(ui, id);
}

/// 節の見出しと、`table` を写す釦。
pub fn copyable(ui: &mut Ui, title: String, table: &Table) {
    ui.add_space(12.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(title).size(17.0));
        if ui.small_button(t("copy-table")).clicked() {
            ui.ctx().copy_text(table.tsv());
        }
    });
}

/// 色の見方（色と、その名）。
pub fn legend(ui: &mut Ui, keys: impl IntoIterator<Item = (Color32, String)>) {
    ui.horizontal_wrapped(|ui| {
        for (color, text) in keys {
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            ui.painter().rect_filled(rect, 2.0, color);
            note(ui, text);
        }
    });
}

/// 期間の注。重ねると、UTC の時刻を出す。
pub fn span(ui: &mut Ui, text: String, from: i64, to: i64) {
    note(ui, text).on_hover_text(format!("{} – {}", clock::iso(from), clock::iso(to)));
}

/// 送り手が書いた時刻 `at` に重ねる説明。
pub fn moment(at: i64) -> String {
    t_with("sent-moment", [("at", clock::iso(at).into())])
}

/// 字に、探す字 `needle` の所の地の色を付けた物。`ink` は、ほかの所の字の色。
pub fn marked(ui: &Ui, text: &str, needle: &str, ink: Color32) -> LayoutJob {
    painted(ui, text, hits(text, needle), ink)
}

/// [`marked`] と同じ。ただし、英字の大文字と小文字を分けない。
pub fn loosely_marked(ui: &Ui, text: &str, needle: &str, ink: Color32) -> LayoutJob {
    painted(ui, text, loose_hits(text, needle), ink)
}

fn painted(
    ui: &Ui,
    text: &str,
    hits: impl IntoIterator<Item = Range<usize>>,
    ink: Color32,
) -> LayoutJob {
    let colors = colors(ui);
    let font = TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::default();
    let mut from = 0;
    for hit in hits {
        let plain = TextFormat::simple(font.clone(), ink);
        job.append(&text[from..hit.start], 0.0, plain);
        let found = TextFormat {
            background: colors.found,
            ..TextFormat::simple(font.clone(), colors.fg)
        };
        job.append(&text[hit.clone()], 0.0, found);
        from = hit.end;
    }
    job.append(&text[from..], 0.0, TextFormat::simple(font, ink));
    job
}

/// 探す欄。`/` か Cmd-F（Ctrl-F）で、ここに移る。Enter を押したら `true`。
pub fn find(ui: &mut Ui, id: &str, hint: String, text: &mut String) -> bool {
    let id = ui.scope_id().with(id);
    let typing = ui.memory(|memory| memory.focused().is_some());
    let called = ui.input_mut(|input| {
        let slash = !typing && input.consume_key(Modifiers::NONE, Key::Slash);
        if slash {
            // 移った欄に、斜線が打たれないようにする。
            let typed = |event: &Event| matches!(event, Event::Text(text) if text == "/");
            input.events.retain(|event| !typed(event));
        }
        slash || input.consume_key(Modifiers::COMMAND, Key::F)
    });
    let edit = TextEdit::singleline(text)
        .id(id)
        .hint_text(hint.clone())
        .desired_width(FIND);
    if called {
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let edit = ui.add(edit);
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_label(hint.clone()));
    edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

/// 入り切りの部品の見え方: オン・オフと、オンだが今は効かない（黄）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    On,
    Off,
    /// オンだが、今は効かない（音なら、ブラウザがまだ鳴らさせない）。
    Waiting,
}

/// 入り切りの部品（つまみと、状態の字）。押したら `clicked()`。読み上げは「名、オン」の形（`name` が名、`state` が状態の字）。
/// どの入り切りも、この 1 つの部品で描く。
pub fn switch(ui: &mut Ui, look: Switch, name: &str, state: &str) -> Response {
    let colors = colors(ui);
    let font = egui::TextStyle::Body.resolve(ui.style());
    let ink = match look {
        Switch::Waiting => colors.warn,
        Switch::On | Switch::Off => colors.fg,
    };
    let text = ui.painter().layout_no_wrap(state.to_owned(), font, ink);
    let track = egui::vec2(30.0, 16.0);
    let size = egui::vec2(track.x + 6.0 + text.size().x, track.y.max(text.size().y));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let on = look != Switch::Off;
    response.widget_info(|| {
        let label = t_with(
            "switch-label",
            [("name", name.into()), ("state", state.into())],
        );
        egui::WidgetInfo::selected(egui::accesskit::Role::Switch, ui.is_enabled(), on, label)
    });
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - track.y / 2.0),
            track,
        );
        let fill = match look {
            Switch::On => colors.accent,
            Switch::Waiting => colors.warn,
            Switch::Off => colors.line,
        };
        painter.rect_filled(bar, track.y / 2.0, fill);
        let knob_x = if on {
            bar.right() - track.y / 2.0
        } else {
            bar.left() + track.y / 2.0
        };
        painter.circle_filled(
            egui::pos2(knob_x, bar.center().y),
            track.y / 2.0 - 2.0,
            colors.bg,
        );
        if response.has_focus() {
            painter.rect_stroke(
                bar.expand(2.0),
                track.y / 2.0 + 2.0,
                Stroke::new(1.0, colors.accent),
                egui::StrokeKind::Outside,
            );
        }
        let at = egui::pos2(bar.right() + 6.0, rect.center().y - text.size().y / 2.0);
        painter.galley(at, text, ink);
    }
    response
}

/// 歯車の釦（設定）。`selected` なら、今の札と同じ地を付ける。読み上げの名は `name`。
pub fn gear(ui: &mut Ui, selected: bool, name: &str) -> Response {
    let size = egui::vec2(24.0, 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::accesskit::Role::Button,
            ui.is_enabled(),
            selected,
            name,
        )
    });
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact_selectable(&response, selected);
        let painter = ui.painter();
        if selected || response.hovered() || response.has_focus() {
            painter.rect_filled(rect, 4.0, visuals.weak_bg_fill);
        }
        let ink = visuals.text_color();
        let center = rect.center();
        // 円と、8 つの歯。
        for n in 0..8 {
            let angle = std::f32::consts::TAU * n as f32 / 8.0;
            let dir = egui::vec2(angle.cos(), angle.sin());
            painter.line_segment(
                [center + dir * 5.0, center + dir * 8.0],
                Stroke::new(2.5, ink),
            );
        }
        painter.circle_stroke(center, 5.0, Stroke::new(2.0, ink));
        painter.circle_filled(center, 2.0, ink);
    }
    response
}
