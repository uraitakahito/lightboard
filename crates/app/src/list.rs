//! 高さの違う行の一覧。見えている所と、その前後の少しの行だけを描く。
//!
//! - 行の高さは、描いて初めて分かる（本文の折り返しで決まる）。描いた行の高さを覚え、まだ描いていない行は見込みで置く。
//! - 送った所は、px でなく「見えている行が、どの高さに居るか」で覚える。上の行の高さが見込みと違っても、上に新しい行が足されて
//!   も、見ている行は動かない（頭の行が無くなれば、次に見えていた行で合わせる）。先頭に居る時だけは、先頭に留まる（足された行
//!   が見える。留まらないなら [`List::hold`]）。
use std::collections::HashMap;

use egui::{Id, Key, Modifiers, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};

/// まだ描いていない行の高さの見込み。
const GUESS: f32 = 90.0;
/// 見えている所の上と下に、余分に描く高さ。
const BEYOND: f32 = 400.0;
/// 矢印の鍵で送る高さ。
const STEP: f32 = 60.0;
/// これより小さい高さの違いは、同じとみなす。
const SAME: f32 = 0.5;

#[derive(Default)]
pub struct List {
    heights: HashMap<Id, f32>,
    /// 高さを測った時の幅。
    width: f32,
    at: At,
    /// 見えている行（上から順）と、その頭の、見えている所の頭からの高さ。
    seen: Vec<(Id, f32)>,
}

/// 送った所。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum At {
    #[default]
    Top,
    /// 途中（[`List::seen`] の行で合わせる）。
    Middle,
    /// この行を頭に（終わりに近ければ、見える所に）。
    Row(Id),
    End,
}

impl List {
    /// 先頭に居るか。
    pub fn at_top(&self) -> bool {
        self.at == At::Top
    }

    /// 先頭へ送る。
    pub fn to_top(&mut self) {
        self.at = At::Top;
    }

    /// 見えている行。
    pub fn seen(&self) -> impl Iterator<Item = &Id> {
        self.seen.iter().map(|(row, _)| row)
    }

    /// 先頭に居ても、今見えている行で合わせる（次に描く時、上に行が足されていても、読んでいる所は動かない）。
    pub fn hold(&mut self) {
        if self.at == At::Top {
            self.at = At::Middle;
        }
    }

    /// この行を頭に見せる。
    pub fn to(&mut self, row: Id) {
        self.at = At::Row(row);
    }

    /// 描く。`rows` は行の印（一覧の中で 1 つだけの物）。`draw` は、渡された `ui` に、その番の行を描く。
    pub fn show(
        &mut self,
        ui: &mut Ui,
        id: &str,
        rows: &[Id],
        mut draw: impl FnMut(&mut Ui, usize),
    ) {
        let page = ui.available_height();
        let pushed = self.keys(ui, page);
        let tops = self.tops(rows);
        // 送った所の行（見えていた行がみな無くなっていれば先頭）と、その px。
        let (anchor, offset) = match self.at {
            At::Top => (0, 0.0),
            At::Middle => {
                let mut left = self.seen.iter().filter_map(|(row, top)| {
                    let n = rows.iter().position(|id| id == row)?;
                    // 畳んで低くなった行は、頭から見せる。
                    let folded = -top >= tops[n + 1] - tops[n];
                    Some((n, tops[n] - if folded { 0.0 } else { *top }))
                });
                left.next().unwrap_or((0, 0.0))
            }
            At::Row(row) => {
                let n = rows.iter().position(|id| *id == row).unwrap_or(0);
                (n, tops[n])
            }
            At::End => (rows.len(), tops[rows.len()]),
        };
        let offset = (offset + pushed).clamp(0.0, (tops[rows.len()] - page).max(0.0));

        // 描いた行の、高さの違い。
        let mut changed: Vec<(usize, f32)> = Vec::new();
        let mut resized = false;
        let output = ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink(false)
            .vertical_scroll_offset(offset)
            .show_viewport(ui, |ui, view| {
                let area = ui.max_rect();
                resized = (area.width() - self.width).abs() > SAME;
                if resized {
                    self.width = area.width();
                    self.heights.clear();
                }
                let first = tops.partition_point(|top| *top <= view.top() - BEYOND);
                let mut n = first.saturating_sub(1);
                let mut top = tops[n];
                while n < rows.len() && top < view.bottom() + BEYOND {
                    let corner = pos2(area.left(), area.top() + top);
                    let rect = Rect::from_min_size(corner, vec2(area.width(), GUESS));
                    // 印を id にする（上の行が増えても、選んだ字や、打っている欄が、ほかの行に移らない）。
                    let mut row = ui.new_child(UiBuilder::new().scope_id(rows[n]).max_rect(rect));
                    draw(&mut row, n);
                    let height = row.min_rect().height();
                    let before = self.heights.insert(rows[n], height).unwrap_or(GUESS);
                    if (height - before).abs() > SAME {
                        changed.push((n, height - before));
                    }
                    top += height;
                    n += 1;
                }
                ui.set_height(top + tops[rows.len()] - tops[n]);
            });
        if resized {
            // 高さの見込みから、みなやり直す。
            ui.ctx().request_discard("一覧の幅が替わった");
            return;
        }
        // 送った所より上の行の高さが違った分だけ、見ている行がずれて描かれた。
        let above = changed.iter().filter(|(n, _)| *n < anchor);
        let shift: f32 = above.map(|(_, by)| by).sum();
        if shift.abs() > SAME {
            ui.ctx().request_discard("一覧の、上の行の高さが違った");
        }
        if matches!(self.at, At::Row(_) | At::End) && !changed.is_empty() {
            // 高さが決まるまで、同じ所へ送り直す。
            ui.ctx().request_repaint();
            return;
        }
        let tops = self.tops(rows);
        let offset = output.state.clamped_offset().y + shift;
        self.at = if offset <= SAME || rows.is_empty() {
            At::Top
        } else {
            At::Middle
        };
        let first = tops.partition_point(|top| *top <= offset);
        let tops = rows.iter().zip(&tops).skip(first.saturating_sub(1));
        let seen = tops.take_while(|(_, top)| **top < offset + page);
        self.seen = seen.map(|(id, top)| (*id, top - offset)).collect();
    }

    /// 行の頭の高さ（終わりに、全部の高さ）。
    fn tops(&self, rows: &[Id]) -> Vec<f32> {
        let mut top = 0.0;
        let heights = rows.iter().map(|id| self.heights.get(id).unwrap_or(&GUESS));
        let ends = heights.map(|height| {
            top += height;
            top
        });
        std::iter::once(0.0).chain(ends).collect()
    }

    /// 鍵で送る（どこかの欄に打っている間は、しない）。返すのは、送る px。
    fn keys(&mut self, ui: &Ui, page: f32) -> f32 {
        if ui.memory(|memory| memory.focused().is_some()) {
            return 0.0;
        }
        // 1 行だけ重ねて送る。
        let page = (page - STEP).max(STEP);
        ui.input_mut(|input| {
            let mut pressed = |modifiers, key| input.consume_key(modifiers, key);
            if pressed(Modifiers::NONE, Key::Home) {
                self.at = At::Top;
            }
            if pressed(Modifiers::NONE, Key::End) {
                self.at = At::End;
            }
            let mut by = 0.0;
            for (modifiers, key, step) in [
                (Modifiers::SHIFT, Key::Space, -page),
                (Modifiers::NONE, Key::Space, page),
                (Modifiers::NONE, Key::PageUp, -page),
                (Modifiers::NONE, Key::PageDown, page),
                (Modifiers::NONE, Key::ArrowUp, -STEP),
                (Modifiers::NONE, Key::ArrowDown, STEP),
            ] {
                if pressed(modifiers, key) {
                    by += step;
                }
            }
            by
        })
    }
}
