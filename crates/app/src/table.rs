//! 数の表。見出し 1 行と、行と、計の行。
//!
//! - 幅が足りなければ、表だけを横に送る。縦は、画面の側が送る（表の中では送らない）。見えている行だけを描く。
//! - 字は選んで写せる。升の右クリックで、その升か、表の全部を写せる。
use egui::{
    Align, Color32, CursorIcon, FontId, Id, Label, Layout, Rect, RichText, ScrollArea, Sense,
    Shape, TextStyle, Ui, UiBuilder, Vec2, pos2, vec2,
};

use crate::i18n::t;
use crate::theme::colors;

/// 見出しを折り返す幅。
const HEAD_WIDTH: f32 = 130.0;
/// 升の中の空き。
const PAD: Vec2 = vec2(10.0, 5.0);

/// 列。
pub struct Column {
    pub head: String,
    /// 数の列（右に寄せる）。
    pub number: bool,
}

impl Column {
    /// 字の列。
    pub fn text(head: String) -> Self {
        Self {
            head,
            number: false,
        }
    }

    /// 数の列。
    pub fn number(head: String) -> Self {
        Self { head, number: true }
    }
}

/// 升。
#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub text: String,
    /// 下に小さく添える字。
    pub sub: Option<String>,
    /// 字を控えめにする（値が無い、など）。
    pub quiet: bool,
    /// 地の色。
    pub ground: Option<Color32>,
    /// 重ねると出す説明。
    pub about: Option<String>,
    /// 説明が在ることを、点線の下線で示す。
    pub marked: bool,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    /// 控えめな字の升。
    pub fn quiet(text: impl Into<String>) -> Self {
        Self {
            quiet: true,
            ..Self::new(text)
        }
    }

    /// 値の升。無ければ「記録なし」。
    pub fn maybe(value: Option<String>) -> Self {
        value.map_or_else(|| Self::quiet(t("no-record")), Self::new)
    }

    /// 字と添え字の間（点線の下線が、添え字に重ならない分）。
    fn gap(&self) -> f32 {
        if self.marked && self.sub.is_some() {
            3.0
        } else {
            0.0
        }
    }

    /// 写す時の字（添えた字は、空きを挟んで後ろに続ける）。
    fn copied(&self) -> String {
        match &self.sub {
            Some(sub) => format!("{} {sub}", self.text),
            None => self.text.clone(),
        }
    }
}

/// 表。
#[derive(Default)]
pub struct Table {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Cell>>,
    /// 計の行（線で分けて、下に出す）。
    pub foot: Vec<Vec<Cell>>,
}

impl Table {
    /// タブで分けた字（表計算の道具に貼れる）。升の中のタブと改行は、空きにする。
    pub fn tsv(&self) -> String {
        let clean = |text: String| text.replace(['\t', '\n', '\r'], " ");
        let head: Vec<String> = self.columns.iter().map(|c| clean(c.head.clone())).collect();
        let rows = self.rows.iter().chain(&self.foot);
        let mut lines = vec![head.join("\t")];
        lines.extend(rows.map(|row| {
            let cells: Vec<String> = row.iter().map(|cell| clean(cell.copied())).collect();
            cells.join("\t")
        }));
        lines.join("\n") + "\n"
    }

    /// 描く。`id` は、画面の中で 1 つだけの名。
    pub fn show(&self, ui: &mut Ui, id: &str) {
        ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, true])
            .show(ui, |ui| self.grid(ui, ui.scope_id().with(id)));
    }

    fn grid(&self, ui: &mut Ui, id: Id) {
        let fonts = Fonts::of(ui);
        let heads: Vec<Vec2> = self
            .columns
            .iter()
            .map(|c| fonts.size(ui, &c.head, &fonts.small, HEAD_WIDTH))
            .collect();
        let mut widths: Vec<f32> = heads.iter().map(|size| size.x).collect();
        let mut heights = Vec::new();
        for row in self.rows.iter().chain(&self.foot) {
            let mut height = 0.0_f32;
            for (cell, width) in row.iter().zip(&mut widths) {
                let size = fonts.cell(ui, cell);
                *width = width.max(size.x);
                height = height.max(size.y);
            }
            heights.push(height + 2.0 * PAD.y);
        }
        for width in &mut widths {
            *width = (*width + 2.0 * PAD.x).ceil();
        }
        let head = heads.iter().map(|size| size.y).fold(0.0, f32::max) + 2.0 * PAD.y;
        let size = vec2(widths.iter().sum(), head + heights.iter().sum::<f32>());
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());

        let colors = colors(ui);
        let mut top = area.top();
        let line = |ui: &Ui, y: f32| {
            ui.painter()
                .hline(area.x_range(), y, egui::Stroke::new(1.0, colors.line));
        };
        let head_rect = Rect::from_min_size(area.min, vec2(area.width(), head));
        ui.painter().rect_filled(head_rect, 0.0, colors.card);
        for (column, rect) in self.columns.iter().zip(split(head_rect, &widths)) {
            let text = RichText::new(&column.head)
                .font(fonts.small.clone())
                .color(colors.mute);
            let align = if column.number {
                Align::Max
            } else {
                Align::Min
            };
            inside(
                ui,
                rect,
                align,
                id.with(("head", rect.left() as i32)),
                |ui| {
                    ui.with_layout(Layout::bottom_up(align), |ui| {
                        ui.add(Label::new(text).wrap().halign(align));
                    });
                },
            );
        }
        top += head;

        for (n, (row, height)) in self.rows.iter().chain(&self.foot).zip(heights).enumerate() {
            let rect = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), height));
            top += height;
            if ui.is_rect_visible(rect) {
                for (c, (cell, rect)) in row.iter().zip(split(rect, &widths)).enumerate() {
                    let number = self.columns.get(c).is_some_and(|column| column.number);
                    self.cell(ui, &fonts, id.with((n, c)), rect, cell, number);
                }
                line(ui, rect.top());
            }
        }
        line(ui, area.bottom());
    }

    fn cell(&self, ui: &mut Ui, fonts: &Fonts, id: Id, rect: Rect, cell: &Cell, number: bool) {
        if let Some(ground) = cell.ground {
            ui.painter().rect_filled(rect, 0.0, ground);
        }
        let colors = colors(ui);
        let ink = if cell.quiet { colors.mute } else { colors.fg };
        let align = if number { Align::Max } else { Align::Min };
        // 字の外でも、升のどこでも、説明と menu が出る。
        let mut response = ui.interact(rect, id, Sense::click());
        inside(ui, rect, align, id.with("text"), |ui| {
            let spare = ui.available_height() - fonts.cell(ui, cell).y;
            ui.add_space((spare / 2.0).max(0.0));
            let text = RichText::new(&cell.text)
                .font(fonts.body.clone())
                .color(ink);
            let label = ui.add(Label::new(text).extend());
            if cell.marked {
                let y = label.rect.bottom();
                let ends = [pos2(label.rect.left(), y), pos2(label.rect.right(), y)];
                ui.painter()
                    .extend(Shape::dotted_line(&ends, colors.mute, 3.0, 0.6));
            }
            response |= label;
            if let Some(sub) = &cell.sub {
                ui.add_space(cell.gap());
                // 控えめな字の色は、濃い地の上では読めない。
                let ink = if cell.ground.is_some() {
                    colors.fg
                } else {
                    colors.mute
                };
                let text = RichText::new(sub).font(fonts.small.clone()).color(ink);
                response |= ui.add(Label::new(text).extend());
            }
        });
        response.context_menu(|ui| {
            if ui.button(t("copy-cell")).clicked() {
                ui.ctx().copy_text(cell.copied());
                ui.close();
            }
            if ui.button(t("copy-table")).clicked() {
                ui.ctx().copy_text(self.tsv());
                ui.close();
            }
        });
        if let Some(about) = &cell.about {
            response
                .on_hover_cursor(CursorIcon::Help)
                .on_hover_text(about);
        }
    }
}

/// 表の字の大きさ。
struct Fonts {
    body: FontId,
    small: FontId,
}

impl Fonts {
    fn of(ui: &Ui) -> Self {
        Self {
            body: TextStyle::Body.resolve(ui.style()),
            small: TextStyle::Small.resolve(ui.style()),
        }
    }

    /// 字の幅と高さ（egui が、同じ字の並べを覚えている）。
    fn size(&self, ui: &Ui, text: &str, font: &FontId, width: f32) -> Vec2 {
        ui.painter()
            .layout(text.to_owned(), font.clone(), Color32::PLACEHOLDER, width)
            .size()
    }

    fn cell(&self, ui: &Ui, cell: &Cell) -> Vec2 {
        let text = self.size(ui, &cell.text, &self.body, f32::INFINITY);
        let sub = cell.sub.as_ref().map_or(Vec2::ZERO, |sub| {
            self.size(ui, sub, &self.small, f32::INFINITY)
        });
        vec2(text.x.max(sub.x), text.y + cell.gap() + sub.y)
    }
}

/// 行を、列の幅で分ける。
fn split<'a>(row: Rect, widths: &'a [f32]) -> impl Iterator<Item = Rect> + use<'a> {
    let mut left = row.left();
    widths.iter().map(move |width| {
        let rect = Rect::from_min_size(pos2(left, row.top()), vec2(*width, row.height()));
        left += width;
        rect
    })
}

/// 升の中に、上から並べて置く。
fn inside(ui: &mut Ui, rect: Rect, align: Align, id: Id, add: impl FnOnce(&mut Ui)) {
    let builder = UiBuilder::new()
        .id_salt(id)
        .max_rect(rect.shrink2(PAD))
        .layout(Layout::top_down(align));
    let mut child = ui.new_child(builder);
    child.spacing_mut().item_spacing = Vec2::ZERO;
    add(&mut child);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsv_は_升の中のタブと改行を空きにし_添えた字を続ける() {
        let table = Table {
            columns: vec![
                Column {
                    head: "名".to_owned(),
                    number: false,
                },
                Column {
                    head: "額".to_owned(),
                    number: true,
                },
            ],
            rows: vec![vec![
                Cell::new("a\tb\nc"),
                Cell {
                    sub: Some("2 回".to_owned()),
                    ..Cell::new("$1.00")
                },
            ]],
            foot: vec![vec![Cell::new("計"), Cell::new("$1.00")]],
        };
        assert_eq!(table.tsv(), "名\t額\na b c\t$1.00 2 回\n計\t$1.00\n");
    }
}
