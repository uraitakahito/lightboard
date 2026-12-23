//! どの画面も使う、小さい部品。
use egui::{Color32, Label, Response, RichText, Sense, Ui, vec2};
use lightboard_core::clock;

use crate::i18n::t;
use crate::table::Table;
use crate::theme::colors;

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
