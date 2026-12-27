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
/// 下の 3 枚の板（と札）の下の端を、窓の下の端から離す幅。窓の右下の角の版の透かしの分を空ける（roster の t-6hm3）。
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
    /// 今の流れ（右上）。
    Flow,
    /// メンバー・CI・片付いた物（下に 3 枚）。
    Members,
    Checks,
    Done,
}

impl Card {
    pub const ALL: [Self; 5] = [
        Self::Waiting,
        Self::Flow,
        Self::Members,
        Self::Checks,
        Self::Done,
    ];

    /// 覚える時の名。
    fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Flow => "flow",
            Self::Members => "members",
            Self::Checks => "checks",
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
            Self::Flow => t("board-flow"),
            Self::Members => t("board-members"),
            Self::Checks => t("board-ci"),
            Self::Done => t("board-done"),
        }
    }

    fn below(self) -> bool {
        matches!(self, Self::Members | Self::Checks | Self::Done)
    }
}

/// どの板をたたんだか。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Folds([bool; 5]);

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
    /// 目を収める枠（開いた右と下の板を除いた所）と、左の板の列も除いた枠（左の板の下にメンバーが入る時に使う）。
    pub lens: Rect,
    pub narrow: Rect,
    /// たたんだ・開いた板が在れば、その後のたたみ方。
    pub flipped: Option<Folds>,
}

/// 窓 `area` の上に、板を置く。`folds` はたたみ方。
pub fn show(ui: &mut Ui, area: Rect, folds: Folds, lists: &mut Lists<'_>) -> Placed {
    let mut placed = Placed {
        cover: Vec::new(),
        lens: area,
        narrow: area,
        flipped: None,
    };
    let mut after = folds;
    let width = area.width();
    let below = Card::ALL.into_iter().filter(|card| card.below());
    let open_below = below.clone().any(|card| !folds.folded(card));
    // 下の 3 枚の高さは決めた値（中身の行の数で替えると、読み直すたびに図が上下に動く）。
    let low = (area.height() * 0.24).clamp(120.0, 200.0);
    let floor = if open_below {
        area.bottom() - BOTTOM - low
    } else {
        area.bottom() - BOTTOM - chip_height(ui)
    };
    let side = |share: f32, least: f32, most: f32| (width * share).clamp(least, most);
    let room = floor - GAP - (area.top() + GAP);
    let third = (width - 4.0 * GAP) / 3.0;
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
            Card::Flow => (
                area.right_top() + vec2(-GAP, GAP),
                Align2::RIGHT_TOP,
                vec2(side(0.24, 260.0, 420.0), room),
            ),
            _ => {
                let n = card.index() - Card::Members.index();
                let left = area.left() + GAP + (third + GAP) * n as f32;
                (
                    pos2(left, area.bottom() - BOTTOM),
                    Align2::LEFT_BOTTOM,
                    vec2(third, low),
                )
            }
        };
        // 板と札は、別の Area にする。同じ Area だと、たたんで開いた板が、覚えていた札の大きさで置かれ、
        // 低い所から始まって中身が切れたまま戻らなかった（roster の t-w6aq）。
        let id = ui.scope_id().with(("board-card", card.name()));
        let rect = if folded {
            chip(ui, id.with("chip"), at, pivot, card, lists, &mut after)
        } else {
            board(ui, id, at, pivot, size, card, lists, &mut after)
        };
        if card == Card::Flow && !folded {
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
                .auto_shrink([false, !card.below()]);
            scroll.show(ui, |ui| {
                if card.below() {
                    ui.set_min_height(inner.y);
                }
                match card {
                    Card::Waiting => lists.waiting(ui),
                    Card::Flow => lists.flow(ui),
                    Card::Members => lists.members(ui),
                    Card::Checks => lists.checks(ui),
                    Card::Done => lists.done(ui),
                }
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
        Card::Flow => {
            if let Some(routes) = lists.route_count() {
                faint(ui, routes);
            }
            if let Some(latest) = lists.latest() {
                faint(ui, latest);
            }
            if lists.cut {
                let cut = RichText::new(t("events-cut"))
                    .small()
                    .color(colors(ui).warn);
                ui.label(cut);
            }
        }
        Card::Members => {
            if let Some(n) = lists.board.members.ready().map(Vec::len) {
                ui.label(RichText::new(n.to_string()).strong());
            }
        }
        Card::Checks => {
            if let Some(numbers) = lists.check_numbers() {
                faint(ui, numbers);
            }
        }
        Card::Done => {
            if let Some(numbers) = lists.done_numbers() {
                faint(ui, numbers);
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

/// たたんだ札の高さ（下の札の上の端を、描く前に決めるため）。
fn chip_height(ui: &Ui) -> f32 {
    let row = ui.text_style_height(&egui::TextStyle::Body).max(14.0 * 1.3);
    row + 2.0 * 6.0 + 2.0
}
