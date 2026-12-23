//! どの画面も使う、小さい部品。
use egui::{
    CollapsingHeader, Color32, Label, Panel, Response, RichText, ScrollArea, Sense, Ui, vec2,
};
use lightboard_core::clock;
use serde::de::DeserializeOwned;

use crate::i18n::{t, text};
use crate::remote::Remote;
use crate::table::Table;
use crate::theme::colors;

/// 絞り込みの列の幅と、列を畳む画面の幅。
const SIDE: f32 = 250.0;
const NARROW: f32 = 720.0;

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
