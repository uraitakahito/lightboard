//! 現況の、図の上に浮かべる板: まわりの一覧を、透けた角丸の板にして図の上に置く。板は 1 つずつたたむと、数だけの札になる。
//!
//! 板は図と別の層（egui の `Area`）に置くので、描く順に依らず図の上に出て、押しも先に取る。図は、板の枠を受け取って、名札を
//! 避け、目を板の外に収め、GPU で板の所だけをぼかす。
use egui::{
    Align2, Area, CornerRadius, Frame, Id, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, Ui, Vec2, pos2, vec2,
};
use lightboard_core::exchanges::Holder;

use super::lists::Lists;
use crate::i18n::{t, t_with};
use crate::tasks::dot;
use crate::theme::colors;

/// 覚える見せ方の名（たたんだ板の名を `,` で並べた物）。
pub const FOLDED: &str = "board-folded";

/// 窓の縁と、板どうしの間。
const GAP: f32 = 12.0;
/// 板の列の下の端を、窓の下の端から離す幅。窓の右下の角の版と日時の透かしの分を空ける（roster の t-6hm3）。
const BOTTOM: f32 = crate::mark::ROOM;
/// 板の角の丸み（GPU のぼかしと、egui の線で同じ値）。
pub const ROUND: f32 = 10.0;
/// 板の中の余白。
const PAD: i8 = 10;

/// 板。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    /// 人を待っている物（左上）。
    Waiting,
    /// 片付いた物（右上）。
    Done,
}

impl Card {
    pub const ALL: [Self; 2] = [Self::Waiting, Self::Done];

    /// 覚える時の名。
    fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Done => "done",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|card| *card == self).unwrap_or(0)
    }

    /// 読み上げと札の名。
    pub fn title(self) -> String {
        match self {
            Self::Waiting => t("board-waiting"),
            Self::Done => t("board-done"),
        }
    }
}

/// どの板をたたんだか。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Folds([bool; Card::ALL.len()]);

impl Folds {
    /// 覚えた値から戻す。知らない名は捨てる（壊れた値でも、読めた名のほかは開いた形）。
    pub fn restore(value: &str) -> Self {
        let mut folds = Self::default();
        for name in value.split(',').map(str::trim) {
            if let Some(card) = Card::ALL.into_iter().find(|card| card.name() == name) {
                folds.0[card.index()] = true;
            }
        }
        folds
    }

    /// 覚える値。
    pub fn saved(&self) -> String {
        let folded = Card::ALL.into_iter().filter(|card| self.folded(*card));
        folded.map(Card::name).collect::<Vec<_>>().join(",")
    }

    pub fn folded(&self, card: Card) -> bool {
        self.0[card.index()]
    }

    /// 板を開く。たたんでいたなら `true`（覚え直す）。
    pub fn open(&mut self, card: Card) -> bool {
        let folded = self.folded(card);
        self.0[card.index()] = false;
        folded
    }

    fn flip(&mut self, card: Card) {
        self.0[card.index()] ^= true;
    }
}

/// 板を置いた結果。
pub struct Placed {
    /// 図の上に出した、板と札の枠（GPU がぼかし、名札が避ける）。
    pub cover: Vec<Rect>,
    /// 目を収める枠（開いた右の板を除いた所）と、左の板の列も除いた枠（狭い枠。図の真ん中を左右の板の間に寄せる時に使う）。
    pub lens: Rect,
    pub narrow: Rect,
    /// たたんだ・開いた板が在れば、その後のたたみ方。
    pub flipped: Option<Folds>,
    /// 開いたメンバーの板の枠。
    pub drawer: Option<Rect>,
}

/// 窓 `area` の上に、板を置く。`folds` はたたみ方。メンバーの板を開いている間は、片付いた物の板（たたんだ札も）の代わりに、
/// 同じ所・同じ幅・上から下までの高さで、メンバーの板を置く（`calm` でなければ、右から滑り込む）。
pub fn show(ui: &mut Ui, area: Rect, folds: Folds, lists: &mut Lists<'_>, calm: bool) -> Placed {
    let mut placed = Placed {
        cover: Vec::new(),
        lens: area,
        narrow: area,
        flipped: None,
        drawer: None,
    };
    let mut after = folds;
    let width = area.width();
    let floor = area.bottom() - BOTTOM;
    let side = |share: f32, least: f32, most: f32| (width * share).clamp(least, most);
    let room = floor - GAP - (area.top() + GAP);
    let mut right_edge = area.right();
    let mut left_edge = area.left();
    for card in Card::ALL {
        let folded = folds.folded(card);
        let (at, pivot, size) = match card {
            Card::Waiting => (
                area.left_top() + vec2(GAP, GAP),
                Align2::LEFT_TOP,
                vec2(side(0.2, 240.0, 320.0), room),
            ),
            Card::Done => (
                area.right_top() + vec2(-GAP, GAP),
                Align2::RIGHT_TOP,
                vec2(side(0.24, 260.0, 420.0), room),
            ),
        };
        // 板と札は、別の Area にする。同じ Area だと、たたんで開いた板が、覚えていた札の大きさで置かれ、
        // 低い所から始まって中身が切れたまま戻らなかった（roster の t-w6aq）。
        let id = ui.scope_id().with(("board-card", card.name()));
        if card == Card::Done && lists.drawer.id().is_some() {
            let time = ui.input(|input| input.time);
            let share = lists.drawer.slide(time, calm);
            if share < 1.0 {
                ui.ctx().request_repaint();
            }
            let at = at + vec2(size.x * (1.0 - share), 0.0);
            let id = ui.scope_id().with("board-member");
            let rect = drawer(ui, id, at, size, lists);
            // 滑り込む間も、図は滑り込み終えた所を避ける（目が板の動きに付いて揺れないように）。
            let rest =
                Rect::from_min_size(rect.min - vec2(size.x * (1.0 - share), 0.0), rect.size());
            right_edge = rest.left();
            placed.drawer = Some(rest);
            placed.cover.push(rect);
            continue;
        }
        let rect = if folded {
            chip(ui, id.with("chip"), at, pivot, card, lists, &mut after)
        } else {
            board(ui, id, at, pivot, size, card, lists, &mut after)
        };
        if card == Card::Done && !folded {
            right_edge = rect.left();
        }
        if card == Card::Waiting && !folded {
            left_edge = rect.right();
        }
        placed.cover.push(rect);
    }
    placed.lens = Rect::from_min_max(
        area.min,
        pos2(
            right_edge.max(area.left() + 80.0),
            floor.max(area.top() + 80.0),
        ),
    );
    let mut narrow = placed.lens;
    narrow.min.x = left_edge.min(narrow.max.x - 80.0);
    placed.narrow = narrow;
    placed.flipped = (after != folds).then_some(after);
    placed
}

/// 開いた板。
#[allow(clippy::too_many_arguments)]
fn board(
    ui: &Ui,
    id: Id,
    at: Pos2,
    pivot: Align2,
    size: Vec2,
    card: Card,
    lists: &mut Lists<'_>,
    folds: &mut Folds,
) -> Rect {
    let colors = colors(ui);
    let frame = Frame::new()
        .inner_margin(Margin::same(PAD))
        .corner_radius(CornerRadius::same(ROUND as u8))
        .stroke(Stroke::new(1.0, colors.line));
    let inner = size - Vec2::splat(2.0 * f32::from(PAD));
    let shown = area(id, at, pivot).show(ui.ctx(), |ui| {
        frame.show(ui, |ui| {
            ui.set_width(inner.x);
            // 見出しの行の右に、たたむ釦を重ねる（見出しは一覧の側が描く）。
            let corner = ui.max_rect().right_top();
            let scroll = ScrollArea::vertical()
                .id_salt(("board-card-scroll", card.name()))
                .max_height(inner.y)
                .auto_shrink([false, true]);
            scroll.show(ui, |ui| match card {
                Card::Waiting => lists.waiting(ui),
                Card::Done => lists.done(ui),
            });
            let button = Rect::from_min_size(corner + vec2(-24.0, 0.0), Vec2::splat(24.0));
            let name = t_with("board-fold", [("name", card.title().into())]);
            let sign = RichText::new("—").size(13.0).color(colors.mute);
            let response = ui.put(button, egui::Button::new(sign).frame(false));
            let response = response.on_hover_text(&name);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &name)
            });
            if response.clicked() {
                folds.flip(card);
            }
        });
    });
    shown.response.rect
}

/// メンバーの板（広い窓）。右上に「× 閉じる」を重ねる。
fn drawer(ui: &Ui, id: Id, at: Pos2, size: Vec2, lists: &mut Lists<'_>) -> Rect {
    let frame = frame(ui);
    let inner = size - Vec2::splat(2.0 * f32::from(PAD));
    let shown = area(id, at, Align2::RIGHT_TOP).show(ui.ctx(), |ui| {
        frame.show(ui, |ui| {
            ui.set_width(inner.x);
            ui.set_min_height(inner.y);
            let corner = ui.max_rect().right_top();
            let scroll = ScrollArea::vertical()
                .id_salt("board-member-scroll")
                .max_height(inner.y)
                .auto_shrink([false, true]);
            scroll.show(ui, |ui| lists.member(ui));
            close(ui, corner, lists);
        });
    });
    shown.response.rect
}

/// メンバーの板（狭い窓）: 図の下の一覧のいちばん上に積む。返すのは板の枠（見える所まで送るため）。
pub fn stacked(ui: &mut Ui, lists: &mut Lists<'_>) -> egui::Response {
    let inside = frame(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let corner = ui.max_rect().right_top();
        lists.member(ui);
        close(ui, corner, lists);
    });
    inside.response
}

fn frame(ui: &Ui) -> Frame {
    Frame::new()
        .inner_margin(Margin::same(PAD))
        .corner_radius(CornerRadius::same(ROUND as u8))
        .stroke(Stroke::new(1.0, colors(ui).line))
}

/// 板の右上の「×」（閉じる）。
fn close(ui: &mut Ui, corner: Pos2, lists: &mut Lists<'_>) {
    let button = Rect::from_min_size(corner + vec2(-24.0, 0.0), Vec2::splat(24.0));
    let name = t("board-member-close");
    let sign = RichText::new("×").size(15.0).color(colors(ui).mute);
    let response = ui.put(button, egui::Button::new(sign).frame(false));
    let response = response.on_hover_text(&name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &name));
    if response.clicked() {
        lists.drawer.close();
    }
}

/// たたんだ札: 板の名と数。押すと開く。
fn chip(
    ui: &Ui,
    id: Id,
    at: Pos2,
    pivot: Align2,
    card: Card,
    lists: &mut Lists<'_>,
    folds: &mut Folds,
) -> Rect {
    let colors = colors(ui);
    let frame = Frame::new()
        .inner_margin(Margin::symmetric(PAD, 6))
        .corner_radius(CornerRadius::same(ROUND as u8))
        .stroke(Stroke::new(1.0, colors.line));
    let shown = area(id, at, pivot).show(ui.ctx(), |ui| {
        let inside = frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(card.title()).size(14.0));
                summary(ui, card, lists);
                ui.label(RichText::new("+").color(colors.mute));
            });
        });
        let name = t_with("board-unfold", [("name", card.title().into())]);
        let response = ui.interact(inside.response.rect, id.with("open"), Sense::click());
        let response = response.on_hover_text(&name);
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, &name));
        if response.hovered() {
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            folds.flip(card);
        }
    });
    shown.response.rect
}

/// 札の数の字。
fn summary(ui: &mut Ui, card: Card, lists: &Lists<'_>) {
    let mute = colors(ui).mute;
    let faint = |ui: &mut Ui, text: String| ui.label(RichText::new(text).small().color(mute));
    match card {
        Card::Waiting => {
            let counts = lists.waiting_counts();
            for (holder, n) in [
                Some(Holder::Pm),
                Some(Holder::Staff),
                Some(Holder::Tpm),
                None,
            ]
            .into_iter()
            .zip(counts)
            {
                match holder {
                    Some(holder) => dot(ui, holder),
                    None => {
                        faint(ui, "✉".to_owned());
                    }
                }
                let n = n.map_or_else(|| "–".to_owned(), |n| n.to_string());
                ui.label(RichText::new(n).strong());
            }
        }
        Card::Done => {
            if let Some(numbers) = lists.done_numbers() {
                faint(ui, numbers);
            }
            if lists.cut {
                let cut = RichText::new(t("events-cut"))
                    .small()
                    .color(colors(ui).warn);
                ui.label(cut);
            }
        }
    }
}

fn area(id: Id, at: Pos2, pivot: Align2) -> Area {
    Area::new(id)
        .order(Order::Middle)
        .movable(false)
        .pivot(pivot)
        .fixed_pos(at)
}
