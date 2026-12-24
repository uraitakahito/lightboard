//! 相関図を見せる枠: 目を動かす手・字・指の下の物の説明・時間の帯。
use egui::{
    Align2, Color32, FontId, Key, LayerId, Painter, PointerButton, Popup, PopupAnchor, Pos2, Rect,
    Response, RichText, Sense, Stroke, TextWrapMode, Tooltip, Ui, WidgetInfo, pos2, vec2,
};
use lightboard_core::clock;
use lightboard_core::graph::Graph;

use super::describe;
use super::stage::{self, DEPTH, Label, Look, Pick, Stage, What, depth, moment};
use crate::i18n::{t, t_with};
use crate::link::{self, Follow};
use crate::scene::{Camera, View};

/// 図の地の色（明るい画面でも暗い。光が映えるように）。
pub const GROUND: Color32 = Color32::from_rgb(2, 3, 8);
const INK: Color32 = Color32::from_rgb(143, 179, 214);
const FAINT: Color32 = Color32::from_rgb(58, 82, 112);
/// 時間の帯の高さ。
const STRIP: f32 = 46.0;
/// 過去から今へ進む長さ（秒）。
const FLIGHT: f32 = 16.0;
/// 目の、行き先へ寄る速さ（1 秒あたり）。
const EASE: f32 = 5.0;

/// 目と、置き終えた図。
#[derive(Default)]
pub struct Viewer {
    stage: Option<Stage>,
    camera: Option<Camera>,
    /// 目の行き先。
    goal: Option<Camera>,
    /// 過去から今へ進んでいる時の、進んだ秒。
    flight: Option<f32>,
    /// 次に描く時に、目を寄せる先を決める。
    seek: Option<Seek>,
    /// 右のボタンで押した物の URL（指が離れても、メニューはその物の物）。
    menu: Option<String>,
}

#[derive(Clone, Copy)]
enum Seek {
    /// 図の全部。
    Whole,
    /// 選んだ物。
    Pick,
}

/// 見せる物。
pub struct Shown<'a> {
    pub graph: &'a Graph,
    pub look: &'a Look,
    pub pick: Option<&'a Pick>,
    /// 動きを減らす。
    pub calm: bool,
    /// 選んだ（外した）時の URL。
    pub href: &'a dyn Fn(Option<&Pick>) -> String,
}

impl Viewer {
    /// 図の中身が替わった。
    pub fn stale(&mut self) {
        self.stage = None;
    }

    /// 選んだ物が替わった。
    pub fn seek(&mut self) {
        (self.seek, self.stage) = (Some(Seek::Pick), None);
    }

    /// 図を忘れる（ほかの期間に替わった）。
    pub fn reset(&mut self) {
        (self.stage, self.camera, self.goal, self.flight) = (None, None, None, None);
    }

    /// 見えている数。
    pub fn counts(&self) -> Option<stage::Counts> {
        Some(self.stage.as_ref()?.shown)
    }

    /// 図の全部が入る所へ、目を戻す。
    pub fn whole(&mut self) {
        self.seek = Some(Seek::Whole);
    }

    /// 過去から今へ進む（進んでいれば、止める）。
    pub fn fly(&mut self) {
        self.goal = None;
        self.flight = match self.flight {
            None => Some(0.0),
            Some(_) => None,
        };
    }

    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }

    /// 図と、時間の帯を描く。
    pub fn show(&mut self, ui: &mut Ui, shown: &Shown<'_>, follow: &mut Vec<Follow>) {
        let size = ui.available_size().max(vec2(80.0, 160.0));
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        let cut = all.bottom() - STRIP;
        let figure = Rect::from_min_max(all.min, pos2(all.right(), cut));
        let strip = Rect::from_min_max(pos2(all.left(), cut), all.max);
        let id = ui.scope_id();
        let response = ui.interact(figure, id.with("figure"), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, t("nav-network"))
        });
        self.stage
            .get_or_insert_with(|| stage::build(shown.graph, shown.look, shown.pick));
        let aspect = figure.width() / figure.height().max(1.0);
        let mut camera = *self.camera.get_or_insert_with(|| stage::whole(aspect));
        let to = match self.seek.take() {
            Some(Seek::Whole) => Some(stage::whole(aspect)),
            Some(Seek::Pick) => shown
                .pick
                .and_then(|pick| stage::close(shown.graph, pick, &camera, aspect)),
            None => None,
        };
        if to.is_some() {
            (self.goal, self.flight) = (to, None);
        }
        self.held(ui, &response, &mut camera);
        self.strip(ui, strip, shown.graph, &mut camera);
        self.advance(ui, shown.calm, stage::whole(aspect), &mut camera);
        self.camera = Some(camera);

        let view = camera.view(figure);
        let painter = ui.painter_at(figure);
        painter.rect_filled(figure, 0.0, GROUND);
        let Some(stage) = &self.stage else { return };
        #[cfg(target_arch = "wasm32")]
        crate::scene::paint::Frame {
            view,
            scene: stage.scene.clone(),
            // 1 時間で初めに戻す（f32 で細かさを保つ）。
            time: if shown.calm {
                0.0
            } else {
                ui.input(|input| input.time % 3600.0) as f32
            },
            frost: crate::scene::Frost::default(),
        }
        .paint(&painter);
        let on_tag = tags(ui, &painter, &view, stage, shown, follow);
        let under = if on_tag {
            None
        } else {
            pointed(ui, &painter, &response, &view, stage, shown)
        };
        if response.secondary_clicked() {
            self.menu.clone_from(&under);
        }
        if let Some(href) = &under {
            link::press(&response, href, follow);
        }
        if let Some(href) = &self.menu {
            link::menu(&response, href, follow);
        }
        let moving = !(stage.scene.sparks.is_empty() && stage.scene.marks.is_empty());
        if self.goal.is_some() || self.flight.is_some() || (moving && !shown.calm) {
            ui.ctx().request_repaint();
        }
    }

    /// 手で目を動かす。動かしたら、行き先と進みは取りやめる。
    fn held(&mut self, ui: &Ui, response: &Response, camera: &mut Camera) {
        let mut touched = false;
        if response.dragged() {
            let shift = ui.input(|input| input.modifiers.shift);
            if response.dragged_by(PointerButton::Primary) && !shift {
                camera.turn(response.drag_delta());
            } else {
                camera.shift(response.drag_delta(), response.rect);
            }
            touched = true;
        }
        if response.contains_pointer() {
            let (wheel, pinch) =
                ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
            let factor = (wheel * 0.002).exp() * pinch;
            if (factor - 1.0).abs() > 1e-4 {
                camera.zoom(factor);
                touched = true;
            }
        }
        // 字を打っていない時の、左右の鍵で、時間に沿って進む。
        if ui.memory(|memory| memory.focused().is_none()) {
            let step = ui.input(|input| {
                let pressed = |key| i32::from(input.key_down(key));
                pressed(Key::ArrowRight) - pressed(Key::ArrowLeft)
            });
            if step != 0 {
                let by = step as f32 * DEPTH * 0.35 * ui.input(|input| input.stable_dt.min(0.05));
                camera.target[2] = (camera.target[2] + by).clamp(-DEPTH, 0.0);
                ui.ctx().request_repaint();
                touched = true;
            }
        }
        if touched {
            (self.goal, self.flight) = (None, None);
        }
    }

    /// 行き先へ寄る・過去から今へ進む。
    fn advance(&mut self, ui: &Ui, calm: bool, whole: Camera, camera: &mut Camera) {
        let dt = ui.input(|input| input.stable_dt.min(0.05));
        if let Some(at) = &mut self.flight {
            *at += dt;
            let share = (*at / FLIGHT).min(1.0);
            // 筒の中の少し上から、今の方を見て進む。着いたら、全体に戻る。
            let path = Camera {
                target: [0.0, 0.0, -DEPTH * (1.0 - share)],
                yaw: 0.45 - std::f32::consts::PI,
                pitch: 0.2,
                distance: 620.0,
            };
            let ease = if calm { 1.0 } else { 1.0 - (-dt * 3.0).exp() };
            *camera = camera.toward(&path, ease);
            if share >= 1.0 {
                (self.flight, self.goal) = (None, Some(whole));
            }
        } else if let Some(goal) = self.goal {
            let left = (camera.distance - goal.distance).abs()
                + (camera.yaw - goal.yaw).abs() * 100.0
                + (camera.pitch - goal.pitch).abs() * 100.0
                + (0..3)
                    .map(|i| (camera.target[i] - goal.target[i]).abs())
                    .sum::<f32>();
            if calm || left < 0.5 {
                (*camera, self.goal) = (goal, None);
            } else {
                *camera = camera.toward(&goal, 1.0 - (-dt * EASE).exp());
            }
        }
    }

    /// 時間の帯: 稼働中のセッションの数の山と、目盛りと、今見ている所。押す（引く）と、その時刻へ進む。
    fn strip(&mut self, ui: &Ui, rect: Rect, graph: &Graph, camera: &mut Camera) {
        let id = ui.scope_id().with("strip");
        let response = ui.interact(rect, id, Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Slider, true, t("network-strip"))
        });
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, GROUND);
        let track = rect.shrink2(vec2(14.0, 0.0));
        let x = |z: f32| track.left() + track.width() * (1.0 + z / DEPTH);
        let z =
            |x: f32| ((x - track.left()) / track.width().max(1.0) - 1.0).clamp(-1.0, 0.0) * DEPTH;
        let (top, floor) = (rect.top() + 6.0, rect.bottom() - 16.0);
        painter.hline(track.x_range(), floor, Stroke::new(1.0, FAINT));
        let busy = self.stage.as_ref().map(|stage| stage.busy.as_slice());
        let busy = busy.unwrap_or_default();
        let most = busy.iter().copied().max().unwrap_or(0).max(1) as f32;
        let wide = track.width() / busy.len().max(1) as f32;
        for (n, count) in busy.iter().enumerate().filter(|(_, count)| **count > 0) {
            let left = track.left() + wide * n as f32;
            let high = (floor - top) * *count as f32 / most;
            let bar = Rect::from_min_max(pos2(left, floor - high), pos2(left + wide - 1.0, floor));
            painter.rect_filled(bar, 1.0, FAINT);
        }
        let mut free = f32::NEG_INFINITY;
        for (n, at) in graph.ticks.iter().enumerate() {
            let x = x(depth(graph.window, *at));
            painter.vline(x, floor..=floor + 3.0, Stroke::new(1.0, INK));
            let text = painter.layout_no_wrap(tick(graph, n), FontId::proportional(11.0), INK);
            let left = (x - text.size().x / 2.0).clamp(rect.left(), rect.right() - text.size().x);
            if left > free {
                free = left + text.size().x + 10.0;
                painter.galley(pos2(left, floor + 2.0), text, INK);
            }
        }
        let here = x(camera.target[2].clamp(-DEPTH, 0.0));
        painter.vline(here, top - 4.0..=floor, Stroke::new(2.0, Color32::WHITE));
        painter.circle_filled(pos2(here, top - 1.0), 4.0, Color32::WHITE);

        let Some(at) = response.hover_pos() else {
            return;
        };
        if response.is_pointer_button_down_on() {
            let mut to = self.goal.unwrap_or(*camera);
            to.target[2] = z(at.x);
            (self.goal, self.flight) = (Some(to), None);
        }
        painter.vline(at.x, top..=floor, Stroke::new(1.0, INK));
        let n = ((at.x - track.left()) / wide).clamp(0.0, busy.len() as f32 - 1.0) as usize;
        let count = busy.get(n).copied().unwrap_or(0);
        let lines = [
            clock::short(moment(graph.window, z(at.x))),
            t_with("network-busy", [("count", count.into())]),
        ];
        tooltip(ui, id, &lines);
    }
}

/// 目盛りの字: 1 日より細かい間は時刻で、日が替わる所は日付も。
pub fn tick(graph: &Graph, n: usize) -> String {
    const DAY: i64 = 24 * 3_600_000;
    let text = clock::short(graph.ticks[n]);
    let (day, time) = text.split_once(' ').unwrap_or((&text, ""));
    let before = n.checked_sub(1).map(|n| clock::short(graph.ticks[n]));
    if graph.step >= DAY {
        day.to_owned()
    } else if before.is_some_and(|before| before.starts_with(day)) {
        time.to_owned()
    } else {
        text
    }
}

/// 図の上の字。大事な順に置き、前の字と重なる物は出さない。指が、押せる字の上に在れば `true`。
fn tags(
    ui: &Ui,
    painter: &Painter,
    view: &View,
    stage: &Stage,
    shown: &Shown<'_>,
    follow: &mut Vec<Follow>,
) -> bool {
    let mut placed = Vec::<Rect>::new();
    let mut on = false;
    for tag in &stage.tags {
        let Some(at) = view.place(tag.at) else {
            continue;
        };
        let text = match &tag.text {
            Label::Name(name) => name.clone(),
            Label::Tick(n) => tick(shown.graph, *n),
            Label::Loose => t("network-ci-loose"),
        };
        let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(12.0), tag.color);
        let center = at + vec2(0.0, tag.drop);
        let rect = Align2::CENTER_CENTER.anchor_size(center, galley.size());
        let ground = rect.expand2(vec2(4.0, 1.0));
        let inside = view.rect.contains_rect(ground);
        if !inside || placed.iter().any(|other| other.intersects(ground)) {
            continue;
        }
        placed.push(ground);
        let mut color = tag.color;
        if let Some(pick) = &tag.pick {
            let id = ui.scope_id().with(("tag", &text));
            let response = ui.interact(ground, id, Sense::click());
            let role = egui::accesskit::Role::Link;
            response.widget_info(|| WidgetInfo::labeled(role, true, &text));
            link::act(&response, &(shown.href)(Some(pick)), follow);
            if response.hovered() {
                (color, on) = (Color32::WHITE, true);
                ui.set_cursor_icon(egui::CursorIcon::PointingHand);
                let lines = match pick {
                    Pick::Task(key) => describe::lane(shown.graph, key),
                    Pick::Session(id) => describe::session_of(shown.graph, id),
                };
                tooltip(ui, id, &lines);
            }
        }
        painter.rect_filled(ground, 3.0, GROUND.gamma_multiply(0.72));
        painter.galley_with_override_text_color(rect.min, galley, color);
    }
    on
}

/// 指の下の物を明るく縁取り、説明を出す。返すのは、押した時に移る URL（選ぶ。CI は、GitHub の画面）。
fn pointed(
    ui: &Ui,
    painter: &Painter,
    response: &Response,
    view: &View,
    stage: &Stage,
    shown: &Shown<'_>,
) -> Option<String> {
    let at = response.hover_pos().filter(|_| !response.dragged())?;
    let what = stage.hit(view, at)?;
    ui.set_cursor_icon(egui::CursorIcon::PointingHand);
    for line in stage.outline(what) {
        if let Some([(from, _), (to, _)]) = view.line(line.0, line.1) {
            mark(painter, from, to);
        }
    }
    let graph = shown.graph;
    tooltip(ui, response.id, &describe::what(graph, what));
    match what {
        What::Session(n) | What::Span { session: n, .. } => {
            let pick = Pick::Session(graph.sessions[n].id.clone());
            Some((shown.href)(Some(&pick)))
        }
        What::Attempt(n) => Some(describe::attempt_at(graph, n)?.url.clone()),
    }
}

fn mark(painter: &Painter, from: Pos2, to: Pos2) {
    let line = Stroke::new(1.5, Color32::WHITE);
    if from.distance(to) < 1.0 {
        painter.circle_stroke(from, 9.0, line);
    } else {
        painter.line_segment([from, to], line);
    }
}

/// 指の横に、すぐ出す説明。1 行目は、名。メニューを開いている間は、重なるので出さない。
pub fn tooltip(ui: &Ui, id: egui::Id, lines: &[String]) {
    if Popup::is_any_open(ui.ctx()) {
        return;
    }
    let layer = LayerId::background();
    Tooltip::always_open(ui.ctx().clone(), layer, id, PopupAnchor::Pointer)
        .gap(14.0)
        .show(|ui| {
            // 端の近くでも、折らずに、内へ寄せて出す。
            ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
            for (n, line) in lines.iter().enumerate() {
                let text = RichText::new(line);
                ui.label(if n == 0 { text } else { text.small() });
            }
        });
}
