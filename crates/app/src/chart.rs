//! 時の順の線の図。1 本だけなので、凡例は無い（題が名）。
//!
//! 重ねると、いちばん近い区切りに縦の線と点を出し、その値を吹き出しに書く。
use egui::accesskit::Role;
use egui::{
    Color32, Mesh, Pos2, Rangef, Rect, Sense, Shape, Stroke, TextStyle, Ui, WidgetInfo, pos2, vec2,
};

use crate::theme::colors;

/// 点 1 つ。
pub struct Point {
    /// 横の字（狭ければ、間を抜いて出す）。
    pub name: String,
    pub value: f64,
    /// 重ねた時の字（見出しと、値）。
    pub tip: [String; 2],
}

/// 図。
pub struct Line<'a> {
    /// 読み上げの名（何の図かと、いちばん大きい値）。
    pub about: &'a str,
    pub points: &'a [Point],
    /// 縦の目盛りの字。
    pub tick: &'a dyn Fn(f64) -> String,
    pub color: Color32,
}

const HEIGHT: f32 = 190.0;
/// 横の字の、間の空き。
const GAP: f32 = 16.0;

impl Line<'_> {
    pub fn show(&self, ui: &mut Ui) {
        let size = vec2(ui.available_width(), HEIGHT);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, ui.is_enabled(), self.about));
        if self.points.is_empty() || !ui.is_rect_visible(rect) {
            return;
        }
        let colors = colors(ui);
        let font = TextStyle::Small.resolve(ui.style());
        let painter = ui.painter().with_clip_rect(rect);
        let layout = |text: String| ui.painter().layout_no_wrap(text, font.clone(), colors.mute);

        // 縦の目盛り。いちばん大きい値を含む、切りのよい刻み。
        let largest = self.points.iter().map(|p| p.value).fold(0.0, f64::max);
        let (step, count) = ticks(largest);
        let top = step * f64::from(count);
        let labels: Vec<_> = (0..=count)
            .map(|n| layout((self.tick)(step * f64::from(n))))
            .collect();
        let line_height = labels.first().map_or(12.0, |label| label.size().y);
        let gutter = labels.iter().map(|l| l.size().x).fold(0.0, f32::max) + 8.0;
        let plot = Rect::from_min_max(
            rect.min + vec2(gutter, line_height / 2.0),
            rect.max - vec2(8.0, line_height + 6.0),
        );
        let y = |value: f64| {
            let share = if top > 0.0 { value / top } else { 0.0 };
            egui::lerp(plot.bottom()..=plot.top(), share as f32)
        };
        for (n, label) in labels.into_iter().enumerate() {
            let at = y(step * n as f64);
            let ink = if n == 0 { colors.mute } else { colors.line };
            painter.hline(plot.x_range(), at, Stroke::new(1.0, ink));
            let corner = pos2(
                plot.left() - 8.0 - label.size().x,
                at - label.size().y / 2.0,
            );
            painter.galley(corner, label, colors.mute);
        }

        // 点は、区切りの真ん中に置く。
        let slot = plot.width() / self.points.len() as f32;
        let x = |n: usize| plot.left() + slot * (n as f32 + 0.5);
        let dots: Vec<Pos2> = (self.points.iter().enumerate())
            .map(|(n, point)| pos2(x(n), y(point.value)))
            .collect();
        let names: Vec<_> = self.points.iter().map(|p| layout(p.name.clone())).collect();
        let widest = names.iter().map(|name| name.size().x).fold(0.0, f32::max);
        let every = ((widest + GAP) / slot).ceil().max(1.0) as usize;
        for (n, name) in names.into_iter().enumerate().step_by(every) {
            let half = name.size().x / 2.0;
            let middle = x(n).clamp(rect.left() + half, rect.right() - half);
            painter.galley(pos2(middle - half, plot.bottom() + 6.0), name, colors.mute);
        }

        painter.add(wash(&dots, plot.bottom(), self.color.gamma_multiply(0.12)));
        let stroke = Stroke::new(2.0, self.color);
        match dots.as_slice() {
            [only] => {
                painter.circle_filled(*only, 4.0, self.color);
            }
            _ => {
                painter.add(Shape::line(dots.clone(), stroke));
            }
        }

        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let near = ((pointer.x - plot.left()) / slot).max(0.0) as usize;
        let near = near.min(self.points.len() - 1);
        let dot = dots[near];
        let span = Rangef::new(plot.top(), plot.bottom());
        painter.vline(dot.x, span, Stroke::new(1.0, colors.mute));
        painter.circle(dot, 5.0, self.color, Stroke::new(2.0, colors.bg));
        let [head, value] = &self.points[near].tip;
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(egui::RichText::new(value).size(15.0));
            ui.label(egui::RichText::new(head).small().color(colors.mute));
        });
    }
}

/// 線の下の、薄い地。
fn wash(dots: &[Pos2], bottom: f32, color: Color32) -> Shape {
    let mut mesh = Mesh::default();
    for dot in dots {
        mesh.colored_vertex(*dot, color);
        mesh.colored_vertex(pos2(dot.x, bottom), color);
    }
    for n in 1..dots.len() as u32 {
        let (a, b) = (2 * (n - 1), 2 * n);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(a + 1, b, b + 1);
    }
    Shape::mesh(mesh)
}

/// 0 から `largest` までの目盛りの、刻み（1・2・5 × 10 の何乗か）と数（4 つまで）。
fn ticks(largest: f64) -> (f64, u32) {
    if largest <= 0.0 {
        return (1.0, 1);
    }
    let rough = largest / 4.0;
    let unit = 10_f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|n| n * unit)
        .find(|step| *step >= rough * (1.0 - 1e-9))
        .unwrap_or(10.0 * unit);
    let count = (largest / step * (1.0 - 1e-9)).ceil().max(1.0);
    (step, count as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 目盛りは_切りのよい刻みで_4_つまで() {
        for (largest, step, count) in [
            (0.0, 1.0, 1),
            (22.1, 10.0, 3),
            (4.0, 1.0, 4),
            (100.0, 50.0, 2),
            (0.07, 0.02, 4),
            (1367.0, 500.0, 3),
        ] {
            let (s, n) = ticks(largest);
            assert!((s - step).abs() < step * 1e-6, "{largest}: 刻み {s}");
            assert_eq!(n, count, "{largest}");
            assert!(s * f64::from(n) >= largest * (1.0 - 1e-6));
        }
    }
}
