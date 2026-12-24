//! 時間の軸の上の帯: 行の右の列に置き、どの行も同じ軸で見比べる。
//!
//! 軸は、その場で広げてずらせる（Ctrl か Cmd を押して送る・指を広げる・つかんで動かす・横に送る・釦）。
use egui::{
    Align2, Color32, CursorIcon, Pos2, Rangef, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextStyle, Ui, UiBuilder, pos2, vec2,
};
use lightboard_core::axis::Axis;
use lightboard_core::clock;
use lightboard_core::exchanges::{Holder, Span, held};

use crate::i18n::{lasted, t};
use crate::parts::{legend, note};
use crate::theme::{Colors, colors};

/// 列を出さない、画面の幅。
const NARROW: f32 = 760.0;
/// 列の幅の、画面の幅に対する比。
const SHARE: f32 = 0.45;
/// 字と列の間・列の右の余白。
const GAP: f32 = 16.0;
const RIGHT: f32 = 16.0;
/// 目盛りの字 1 つに要る幅。
const LABEL: f32 = 64.0;
/// 目盛りの字の高さ。
const LINE: f32 = 22.0;
/// 棒の、いちばん狭い幅。
const LEAST: f32 = 3.0;
/// 釦 1 つで広げる倍率。
const STEP: f64 = 2.0;

/// 持ち手の名。
pub fn holder(holder: Holder) -> String {
    match holder {
        Holder::Pm => t("holder-pm"),
        Holder::Staff => t("holder-staff"),
        Holder::Tpm => t("holder-tpm"),
        Holder::Member => t("holder-member"),
    }
}

/// 持ち手の色。Product Manager が目に入るように、課題のメンバー（いつも作業している）は控えめにする。
pub fn ink(colors: &Colors, holder: Holder) -> Color32 {
    colors.holders[match holder {
        Holder::Pm => 0,
        Holder::Staff => 1,
        Holder::Tpm => 2,
        Holder::Member => 3,
    }]
}

/// 初めに見せる長さ（全体が長いと、今の動きがつぶれる）。
const RECENT: i64 = 24 * 60 * 60 * 1000;

/// 軸の、見ている所。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tracks {
    /// 終わりまでの、この長さ（ミリ秒）。終わりが「今」なら、進むのに付いていく。
    Last(i64),
    Whole,
    /// 選んだ所。
    At(Axis),
}

impl Default for Tracks {
    fn default() -> Self {
        Self::Last(RECENT)
    }
}

/// 描く間の、列の所と軸。
#[derive(Clone, Copy)]
pub struct Track {
    pub axis: Axis,
    pub x: Rangef,
    /// 今の時刻（終わっていない棒の右の端）。
    pub now: i64,
}

impl Tracks {
    /// 列の頭（色の見方と、目盛り）を描き、残りの高さに目盛りの線を引く。狭い画面では、列を出さない。
    pub fn head(&mut self, ui: &mut Ui, whole: Axis, now: i64) -> Option<Track> {
        let rect = ui.available_rect_before_wrap();
        if rect.width() < NARROW {
            return None;
        }
        let right = rect.right() - RIGHT;
        let x = Rangef::new(right - rect.width() * SHARE, right);

        let left = Rect::from_min_max(rect.min, pos2(x.min - GAP, rect.bottom()));
        let mut side = ui.new_child(UiBuilder::new().max_rect(left));
        side.horizontal_wrapped(|ui| self.controls(ui, whole));
        let height = side.min_rect().height().max(LINE);
        ui.allocate_space(vec2(rect.width(), height));

        let bottom = ui.max_rect().bottom();
        let area = Rect::from_x_y_ranges(x, rect.top()..=bottom);
        let response = ui.interact(area, ui.scope_id().with("tracks"), Sense::drag());
        self.steer(ui, &response, x, whole);

        let track = Track {
            axis: self.axis(whole),
            x,
            now,
        };
        track.ticks(ui, Rangef::new(rect.top(), rect.top() + height), bottom);
        Some(track)
    }

    fn axis(self, whole: Axis) -> Axis {
        match self {
            Self::Last(span) => Axis::new(whole.to - span, whole.to).within(whole),
            Self::Whole => whole,
            Self::At(axis) => axis.within(whole),
        }
    }

    /// この範囲を見る。終わりまで見えているなら、終わりが進むのに付いていく。
    pub fn of(axis: Axis, whole: Axis) -> Self {
        if axis == whole {
            Self::Whole
        } else if axis.to == whole.to {
            Self::Last(axis.span())
        } else {
            Self::At(axis)
        }
    }

    /// この物に、前後の余白を付けて寄せる。まだ終わっていない（`now` まで続く）物なら、全体の終わりまで見せる。
    pub fn near(mut axis: Axis, whole: Axis, now: i64) -> Self {
        if axis.to >= now {
            axis.to = whole.to;
        }
        Self::of(axis.around(whole), whole)
    }

    /// 真ん中を留めて広げる。終わりまで見えている時は、終わりを留める（いちばん見たい、今の動きを外へ出さない）。
    fn step(self, by: f64, whole: Axis) -> Self {
        let axis = self.axis(whole);
        let place = if axis.to == whole.to { 1.0 } else { 0.5 };
        Self::of(axis.zoomed(place, by, whole), whole)
    }

    fn controls(&mut self, ui: &mut Ui, whole: Axis) {
        let colors = colors(ui);
        let keys = Holder::ALL.map(|each| (ink(colors, each), holder(each)));
        legend(ui, keys);
        note(ui, t("tracks-shapes"));
        if whole.span() > RECENT {
            ui.selectable_value(self, Self::Last(RECENT), t("tracks-recent"));
        }
        ui.selectable_value(self, Self::Whole, t("tracks-whole"));
        let wider = ui.small_button("－").on_hover_text(t("tracks-out"));
        let closer = ui.small_button("＋").on_hover_text(t("tracks-in"));
        if wider.clicked() {
            *self = self.step(1.0 / STEP, whole);
        }
        if closer.clicked() {
            *self = self.step(STEP, whole);
        }
    }

    /// つかむ・送る・指を広げる。押すのは、行に任せる。
    fn steer(&mut self, ui: &Ui, response: &Response, x: Rangef, whole: Axis) {
        let width = f64::from(x.span());
        let before = self.axis(whole);
        let mut axis = before;
        if response.contains_pointer()
            && let Some(at) = response.hover_pos()
        {
            let (zoom, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta()));
            if (zoom - 1.0).abs() > f32::EPSILON {
                let place = f64::from(at.x - x.min) / width;
                axis = axis.zoomed(place, zoom.into(), whole);
            }
            // 一覧を縦に送る指は、横にも少しぶれる。
            if scroll.x.abs() > scroll.y.abs() {
                axis = axis.moved(f64::from(-scroll.x) / width, whole);
            }
        }
        if response.dragged() {
            axis = axis.moved(f64::from(-response.drag_delta().x) / width, whole);
        }
        if axis != whole {
            let icon = if response.dragged() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            response.clone().on_hover_cursor(icon);
        }
        if axis != before || axis == whole {
            *self = Self::of(axis, whole);
        }
    }
}

impl Track {
    fn at(&self, at: i64) -> f32 {
        self.x.min + self.axis.place(at) as f32 * self.x.span()
    }

    fn ticks(&self, ui: &Ui, head: Rangef, bottom: f32) {
        let colors = colors(ui);
        let font = TextStyle::Small.resolve(ui.style());
        let most = (self.x.span() / LABEL).max(1.0) as usize;
        for tick in self.axis.ticks(most) {
            let x = self.at(tick.at);
            let line = Stroke::new(1.0, colors.line.gamma_multiply(0.6));
            ui.painter().vline(x, head.max..=bottom, line);
            let label = pos2(x, head.max - 4.0);
            let painter = ui.painter();
            painter.text(
                label,
                Align2::CENTER_BOTTOM,
                tick.label,
                font.clone(),
                colors.mute,
            );
        }
    }

    /// 棒 1 つ。`to` が無ければ今まで延ばし、縁を付ける（まだ終わっていない）。見えていなければ、描かない。
    pub fn bar(&self, ui: &Ui, y: Rangef, from: i64, to: Option<i64>, color: Color32) {
        let (left, right) = (self.at(from), self.at(to.unwrap_or(self.now)));
        if right < self.x.min || left > self.x.max {
            return;
        }
        let left = left.clamp(self.x.min, self.x.max - LEAST);
        let right = right.clamp(left + LEAST, self.x.max);
        let rect = Rect::from_x_y_ranges(left..=right, y);
        ui.painter().rect_filled(rect, 2.0, color);
        // 狭い棒は、縁だけになって色が見えない。
        if to.is_none() && rect.width() > 6.0 {
            let line = Stroke::new(1.5, colors(ui).fg);
            ui.painter()
                .rect_stroke(rect, 2.0, line, StrokeKind::Inside);
        }
    }

    /// 知らせ 1 つ（菱形）。
    pub fn mark(&self, ui: &Ui, y: f32, at: i64, color: Color32) {
        let x = self.at(at);
        if self.x.contains(x) {
            let points = [(0.0, -5.0), (5.0, 0.0), (0.0, 5.0), (-5.0, 0.0)];
            let points = points.map(|(dx, dy)| Pos2::new(x + dx, y + dy)).to_vec();
            let shape = Shape::convex_polygon(points, color, Stroke::NONE);
            ui.painter().add(shape);
        }
    }

    /// 球の持ち手の帯。重ねると、その時の持ち手と長さを書く。
    pub fn ball(&self, ui: &mut Ui, y: Rangef, spans: &[Span]) {
        let colors = colors(ui);
        for span in spans {
            self.bar(ui, y, span.from, span.to, ink(colors, span.holder));
        }
        // 見えている範囲の外にも在る事の印。
        let before = spans.iter().any(|span| span.from < self.axis.from);
        let after = spans.iter().any(|span| {
            let to = span.to.unwrap_or(self.now);
            to > self.axis.to
        });
        for (on, x, anchor, mark) in [
            (before, self.x.min - 4.0, Align2::RIGHT_CENTER, "‹"),
            (after, self.x.max + 4.0, Align2::LEFT_CENTER, "›"),
        ] {
            if on {
                let font = TextStyle::Body.resolve(ui.style());
                let at = pos2(x, y.center());
                ui.painter().text(at, anchor, mark, font, colors.mute);
            }
        }
        let rect = Rect::from_x_y_ranges(self.x, y).expand2(vec2(0.0, 4.0));
        let response = ui.interact(rect, ui.scope_id().with("ball"), Sense::hover());
        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let place = f64::from((pointer.x - self.x.min) / self.x.span());
        let at = self.axis.at(place);
        // 狭い棒も指せるように、描いた幅で当てる。
        let least = self.axis.at(f64::from(LEAST / self.x.span())) - self.axis.from;
        let under = spans.iter().find(|span| {
            let to = span.to.unwrap_or(self.now).max(span.from + least);
            (span.from..=to).contains(&at)
        });
        response.on_hover_ui_at_pointer(|ui| match under {
            Some(span) => {
                let to = span.to.unwrap_or(self.now);
                ui.strong(format!(
                    "{} {}",
                    holder(span.holder),
                    lasted(to - span.from)
                ));
                let to = span.to.map_or_else(|| t("tracks-now"), clock::short);
                ui.label(format!("{} – {to}", clock::short(span.from)));
            }
            None => {
                ui.label(clock::short(at));
            }
        });
    }
}

/// 持ち手ごとの、持っていた長さの字（持っていない者は書かない）。
pub fn sums(spans: &[Span], now: i64) -> Vec<(Holder, String)> {
    let sums = Holder::ALL.into_iter().zip(held(spans, now));
    let sums = sums.filter(|(_, held)| *held > 0);
    sums.map(|(each, held)| (each, lasted(held))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 今が見えている間は_広げても_今に付いていく() {
        let hour = 60 * 60 * 1000;
        let whole = |now| Axis::new(0, now);
        let tracks = Tracks::default().step(STEP, whole(100 * hour));
        assert_eq!(tracks, Tracks::Last(12 * hour));
        let later = tracks.axis(whole(101 * hour));
        assert_eq!(later, Axis::new(89 * hour, 101 * hour));
        // 端まで縮めたら、全体。
        assert_eq!(tracks.step(0.01, whole(100 * hour)), Tracks::Whole);
        // 前の所を見ている時は、真ん中を留め、今が進んでも動かない。
        let before = Tracks::At(Axis::new(10 * hour, 30 * hour));
        let closer = Tracks::At(Axis::new(15 * hour, 25 * hour));
        assert_eq!(before.step(STEP, whole(100 * hour)), closer);
        assert_eq!(closer.axis(whole(101 * hour)).to, 25 * hour);
    }

    #[test]
    fn 終わっていない短い物に寄せても_今に付いていく() {
        let hour = 60 * 60 * 1000;
        // 全体の終わりには、今の後ろに余白が在る。
        let whole = |now| Axis::new(-2 * hour, now + 2 * hour);
        let now = 100 * hour;
        let near = Tracks::near(Axis::new(now - hour, now), whole(now), now);
        assert!(matches!(near, Tracks::Last(_)), "{near:?}");
        let later = near.axis(whole(now + hour));
        assert_eq!(later.to, now + 3 * hour);
        // 終わった物なら、動かない。
        let near = Tracks::near(Axis::new(50 * hour, 60 * hour), whole(now), now);
        assert_eq!(near, Tracks::At(Axis::new(49 * hour, 61 * hour)));
    }
}
