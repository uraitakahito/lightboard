//! 時の順の図。1 本の線（[`Line`]）。
//!
//! 重ねると、いちばん近い区切りの値を、吹き出しに書く。
use egui::accesskit::Role;
use egui::{
    Color32, Mesh, Painter, Pos2, Rangef, Rect, Response, RichText, Sense, Shape, Stroke,
    TextStyle, Ui, WidgetInfo, pos2, vec2,
};

use crate::theme::colors;

/// 線の点 1 つ。
pub struct Point {
    /// 横の字（無ければ空。前の字とぶつかれば出さない）。
    pub name: String,
    pub value: f64,
    /// 重ねた時の字（見出しと、値）。
    pub tip: [String; 2],
}

/// 線の図。線は 1 本だけなので、凡例は無い（題が名）。
pub struct Line<'a> {
    /// 読み上げの名（何の図かと、いちばん大きい値）。
    pub about: &'a str,
    pub points: &'a [Point],
    /// 縦の目盛りの字（値と、刻みから）。
    pub tick: &'a dyn Fn(f64, f64) -> String,
    pub color: Color32,
}

const HEIGHT: f32 = 190.0;
/// 横の字の、間の空き。
const GAP: f32 = 16.0;

/// 目盛りと横の字を描いた、図の台。
struct Plot {
    painter: Painter,
    /// 値を描く所。
    area: Rect,
    /// 区切り 1 つの幅。
    slot: f32,
    count: usize,
    /// 縦の、いちばん上の値。
    top: f64,
}

impl Plot {
    /// 台を描く。
    fn new<'n>(
        ui: &Ui,
        rect: Rect,
        names: impl ExactSizeIterator<Item = &'n str>,
        largest: f64,
        tick: &dyn Fn(f64, f64) -> String,
    ) -> Self {
        let colors = colors(ui);
        let font = TextStyle::Small.resolve(ui.style());
        let painter = ui.painter().with_clip_rect(rect);
        let layout = |text: String| ui.painter().layout_no_wrap(text, font.clone(), colors.mute);

        // 縦の目盛り。いちばん大きい値を含む、切りのよい刻み。
        let (step, steps) = ticks(largest);
        let labels: Vec<_> = (0..=steps)
            .map(|n| layout(tick(step * f64::from(n), step)))
            .collect();
        let line_height = labels.first().map_or(12.0, |label| label.size().y);
        let gutter = labels.iter().map(|l| l.size().x).fold(0.0, f32::max) + 8.0;
        let area = Rect::from_min_max(
            rect.min + vec2(gutter, line_height / 2.0),
            rect.max - vec2(8.0, line_height + 6.0),
        );
        let plot = Self {
            painter,
            area,
            slot: area.width() / names.len().max(1) as f32,
            count: names.len(),
            top: step * f64::from(steps),
        };
        for (n, label) in labels.into_iter().enumerate() {
            let at = plot.y(step * n as f64);
            let ink = if n == 0 { colors.mute } else { colors.line };
            plot.painter
                .hline(area.x_range(), at, Stroke::new(1.0, ink));
            let corner = pos2(
                area.left() - 8.0 - label.size().x,
                at - label.size().y / 2.0,
            );
            plot.painter.galley(corner, label, colors.mute);
        }
        let mut free = rect.left();
        for (n, name) in names.enumerate().filter(|(_, name)| !name.is_empty()) {
            let name = layout(name.to_owned());
            let half = name.size().x / 2.0;
            let left = plot.x(n).min(rect.right() - half) - half;
            if left >= free {
                free = left + name.size().x + GAP;
                let corner = pos2(left, area.bottom() + 6.0);
                plot.painter.galley(corner, name, colors.mute);
            }
        }
        plot
    }

    /// 区切りの真ん中。
    fn x(&self, n: usize) -> f32 {
        self.area.left() + self.slot * (n as f32 + 0.5)
    }

    fn y(&self, value: f64) -> f32 {
        let share = (value / self.top) as f32;
        egui::lerp(self.area.bottom()..=self.area.top(), share)
    }

    /// 重ねている所に、いちばん近い区切り。
    fn near(&self, response: &Response) -> Option<usize> {
        let along = response.hover_pos()?.x - self.area.left();
        let last = self.count.checked_sub(1)?;
        Some(((along / self.slot).max(0.0) as usize).min(last))
    }
}

/// 図の場所を取り、読み上げの名を付ける。
fn place(ui: &mut Ui, width: f32, about: &str) -> (Rect, Response) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, ui.is_enabled(), about));
    (rect, response)
}

/// 吹き出し。
fn tip(response: Response, [head, value]: &[String; 2]) {
    response.on_hover_ui_at_pointer(|ui| {
        ui.label(RichText::new(value).size(15.0));
        ui.label(RichText::new(head).small().color(colors(ui).mute));
    });
}

impl Line<'_> {
    pub fn show(&self, ui: &mut Ui) {
        let (rect, response) = place(ui, ui.available_width(), self.about);
        if !ui.is_rect_visible(rect) {
            return;
        }
        let names = self.points.iter().map(|p| p.name.as_str());
        let largest = self.points.iter().map(|p| p.value).fold(0.0, f64::max);
        let plot = Plot::new(ui, rect, names, largest, self.tick);
        let dots: Vec<Pos2> = (self.points.iter().enumerate())
            .map(|(n, point)| pos2(plot.x(n), plot.y(point.value)))
            .collect();
        let bottom = plot.area.bottom();
        plot.painter
            .add(wash(&dots, bottom, self.color.gamma_multiply(0.12)));
        if let [only] = dots.as_slice() {
            plot.painter.circle_filled(*only, 4.0, self.color);
        } else {
            let line = Shape::line(dots.clone(), Stroke::new(2.0, self.color));
            plot.painter.add(line);
        }

        if let Some(near) = plot.near(&response) {
            let (dot, colors) = (dots[near], colors(ui));
            let span = Rangef::new(plot.area.top(), bottom);
            plot.painter
                .vline(dot.x, span, Stroke::new(1.0, colors.mute));
            plot.painter
                .circle(dot, 5.0, self.color, Stroke::new(2.0, colors.bg));
            tip(response, &self.points[near].tip);
        }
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
pub fn ticks(largest: f64) -> (f64, u32) {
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
