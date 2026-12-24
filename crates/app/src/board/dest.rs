//! 現況の一覧の、押すと飛ぶ行の行き先の印: GitHub（GitHub の印）・置き場のページ（紙）・画面の中（→）・外（↗。上の帯と揃える）。
//!
//! GitHub の印は、GitHub が配る白の Invertocat（`assets/github-mark.alpha`。作り方と元は `ci/github-mark.py`）を、形を変えずに、
//! 暗く塗った角の上に置く（印 12 点・まわり 3 点）。GitHub へ飛ぶ行だけに使い、ほかの意味には使わない。印は GitHub の商標で、
//! lightboard の license は及ばない（NOTICE）。印を外す時は [`Destination::of`] の GitHub の行だけを替える。
use egui::{
    Color32, ColorImage, CornerRadius, Painter, Pos2, Rect, Stroke, TextureHandle, TextureOptions,
    Ui, Vec2, pos2, vec2,
};

use crate::theme::colors;

/// 印の濃さの絵（36 × 36。いちばん高い倍率 3 で 12 点）。
const MARK: &[u8] = include_bytes!("../../assets/github-mark.alpha");
const MARK_SIZE: usize = 36;
/// 行の右に空ける幅（点）。
pub const ROOM: f32 = 24.0;
/// GitHub の印の角と、印の大きさ（点）。まわりの空きは、印の大きさの 25%（GitHub の決まり）。
const TILE: f32 = 18.0;
const MARK_POINTS: f32 = 12.0;
/// 角の地（印を、透けた板の地に直に置かない）。
const TILE_GROUND: Color32 = Color32::from_rgb(36, 41, 47);

/// 行き先。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    GitHub,
    /// 置き場のページ（ページの画面の中で開く）。
    Page,
    /// lightboard の別の画面。
    Inside,
    /// 外（新しい tab）。
    Outside,
}

impl Destination {
    /// 行の URL から決める。GitHub の印をやめるなら、ここで GitHub を [`Self::Outside`] にする（ほかは替えない）。
    pub fn of(href: &str) -> Self {
        if href.starts_with("https://github.com/") {
            Self::GitHub
        } else if href.starts_with("http://") || href.starts_with("https://") {
            Self::Outside
        } else if href.starts_with("/pages/") && href.contains("open=") {
            Self::Page
        } else {
            Self::Inside
        }
    }

    /// 行の右の `room` に、印を描く。
    pub fn paint(self, ui: &Ui, room: Rect) {
        let painter = ui.painter();
        let center = room.center();
        let mute = colors(ui).mute;
        match self {
            Self::GitHub => github(ui, painter, center),
            Self::Page => paper(painter, center, mute),
            Self::Inside => arrow(painter, center, mute, "→"),
            Self::Outside => arrow(painter, center, mute, "↗"),
        }
    }
}

/// GitHub の印: 暗く塗った角の上に、白の印。
fn github(ui: &Ui, painter: &Painter, center: Pos2) {
    let tile = Rect::from_center_size(center, Vec2::splat(TILE));
    painter.rect_filled(tile, CornerRadius::same(3), TILE_GROUND);
    let texture = mark(ui);
    let mark = Rect::from_center_size(center, Vec2::splat(MARK_POINTS));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(texture.id(), mark, uv, Color32::WHITE);
}

/// 印の texture（1 度だけ作る）。
fn mark(ui: &Ui) -> TextureHandle {
    let id = egui::Id::unique("board-github-mark");
    if let Some(texture) = ui.ctx().data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let pixels = MARK.iter().map(|alpha| Color32::from_white_alpha(*alpha));
    let image = ColorImage::new([MARK_SIZE, MARK_SIZE], pixels.collect());
    let texture = ui
        .ctx()
        .load_texture("github-mark", image, TextureOptions::LINEAR);
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

/// 紙の印: 右上の角を折った縦長の四角。
fn paper(painter: &Painter, center: Pos2, ink: Color32) {
    let (w, h, fold) = (9.0, 12.0, 3.0);
    let left = center.x - w / 2.0;
    let top = center.y - h / 2.0;
    let points = vec![
        pos2(left, top),
        pos2(left + w - fold, top),
        pos2(left + w, top + fold),
        pos2(left + w, top + h),
        pos2(left, top + h),
        pos2(left, top),
    ];
    let line = Stroke::new(1.2, ink);
    painter.line(points, line);
    let corner = vec![
        pos2(left + w - fold, top),
        pos2(left + w - fold, top + fold),
        pos2(left + w, top + fold),
    ];
    painter.line(corner, line);
}

fn arrow(painter: &Painter, center: Pos2, ink: Color32, sign: &str) {
    let font = egui::FontId::proportional(12.0);
    painter.text(
        center + vec2(0.0, 0.5),
        egui::Align2::CENTER_CENTER,
        sign,
        font,
        ink,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 行き先は_url_で決まる() {
        assert_eq!(
            Destination::of("https://github.com/example/garden/pull/7"),
            Destination::GitHub
        );
        assert_eq!(
            Destination::of("https://github.example.com/x"),
            Destination::Outside
        );
        assert_eq!(
            Destination::of("/pages/?open=%2Fw%2FK%2Fplan-1.html"),
            Destination::Page
        );
        assert_eq!(
            Destination::of("/messages/tasks/K?project=w"),
            Destination::Inside
        );
    }

    #[test]
    fn 印の絵は_決めた大きさで_塗った所と空いた所が在る() {
        assert_eq!(MARK.len(), MARK_SIZE * MARK_SIZE);
        let full = MARK.iter().filter(|alpha| **alpha == 255).count();
        let empty = MARK.iter().filter(|alpha| **alpha == 0).count();
        assert!(full > MARK.len() / 4 && empty > MARK.len() / 4);
        // まわりの空きは、印の大きさの 25%。
        const { assert!((TILE - MARK_POINTS) / 2.0 >= MARK_POINTS * 0.25) };
    }
}
