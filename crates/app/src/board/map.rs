//! 現況の中央の図: メンバーの間を飛ぶメッセージ・だれの返事待ちか・手を動かしているか。
use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Align2, Color32, CursorIcon, FontId, Painter, PointerButton, Pos2, Rect, Sense, Ui, Vec2,
    WidgetInfo, vec2,
};
use lightboard_core::board::{Board, Flow, Hop, Member, Pace, ROUTES, Turn};
use lightboard_core::clock;
use lightboard_core::exchanges::Holder;
use lightboard_core::routes::{End, Route, Step};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::{Answerer, Status};

use super::crown;
use super::href;
use super::legend;
use super::lists::Lists;
use super::motes;
use super::plan::{CLEAR, Hub, Island, MARK, Plan, role, ruled};
use super::routes::{Run, Shown};
use super::rules::{Facts, Rules, Slot, Tints};
use super::turns;
use super::waits;
use crate::i18n::{lasted, t, t_with, text};
use crate::link::{self, Follow};
use crate::network::describe;
use crate::network::stage::{LIVE, Role};
use crate::network::view::{GROUND, tooltip};
use crate::scene::{
    Beam, Camera, Ground, Ink, Mark, Patch, Point, Scene, Sign, Solid, Spark, View, curve, grow,
};
use crate::settings::Crown;
use crate::task;
use crate::tasks::{comet, kind, status_name};

/// 飛ぶ長さと、着いた所の光の輪が消えるまで（秒）。飛ぶ長さは、札の字を目で追えるように 2.6 秒から倍にした（CEO の頼み、
/// t-nast brief-140）。
const FLY: f64 = 5.2;
const LAND: f64 = 1.4;
/// 続けて飛ばす時の間（秒）と、1 度に飛ばす数。
const NEXT: f64 = 0.35;
const MOST: usize = 12;
/// 置き場と目が、行き先へ寄る速さ（1 秒あたり）。
const EASE: f32 = 4.0;
/// 目の、見下ろす角（43°。4 層の扇を手前の上から見下ろす。前の 24° では層が重なって写る。AI-137）。
const PITCH: f32 = 0.75;
/// 粒の尾の数。
const TAIL: usize = 9;
/// 答える番の線の粒が、画面の上で 1 秒に進む長さの上限（点）。
const BEAD: f32 = 60.0;
/// 答える番の光がふくらむ周期（秒）。
const PULSE: f64 = 2.4;

/// 床の格子・段の板・着地の輪の色。
const FLOOR: Color32 = Color32::from_rgb(52, 96, 150);
const PLATE: Color32 = Color32::from_rgb(90, 150, 220);
const FOOT: Color32 = Color32::from_rgb(120, 170, 230);
/// 床の格子の間と、輪のまわりに足す床の余り。
const GRID: f32 = 75.0;
const MARGIN: f32 = 300.0;
/// 垂線の破線の 1 節（ほかの破線と見分ける）と、真下に物が在るとみなす水平の離れ。
pub(crate) const DROP: f32 = 9.0;
const BENEATH: f32 = 30.0;
/// 段の縁の明るい輪の線: 色（前の輪の線の RGB 70・118・172 と足元の [`FOOT`] の間）・太さ・棒の数（前の輪の線と同じ 72）。
const RIM: Color32 = Color32::from_rgb(100, 152, 212);
const RIM_WIDTH: f32 = 1.1;
pub(crate) const RIM_SIDES: usize = 72;
/// 段の厚みの帯: 縁から下への長さ・1 層の縦の棒の数・棒の太さ（棒の間より太くし、横から縦縞でなく面に見えるように）。
const BAND: f32 = 22.0;
pub(crate) const BAND_SIDES: usize = 192;
const BAND_WIDTH: f32 = 4.0;
/// 全体が入る目の、段の並べの半径（[`super::plan::Hub::reach`]）の外の余り（陣の円の 18 と名札の分）。
const FIT: f32 = 40.0;
/// 全体が入る目で、看板のモデルの上の端と、収める枠の上の端の間に空ける幅（点。上の帯に掛けない）。
const SIGN_ROOM: f32 = 12.0;
/// 影のずれ（影の半径あたり）。
const SLANT: f32 = 0.25;
const LINES: Color32 = Color32::from_rgb(48, 82, 118);
const INK: Color32 = Color32::from_rgb(196, 212, 232);
const MUTE: Color32 = Color32::from_rgb(125, 145, 170);
const MAIL: Color32 = Color32::from_rgb(240, 192, 96);

/// 今居るメンバーと、その値を引く時の事実（立体の色を、飛ぶメッセージと道が引く時に渡す）。
type Crowd<'a> = (&'a [Member], &'a Facts<'a>);

/// 飛んでいる（着いたばかりの）メッセージ。
struct Flight {
    hop: Hop,
    start: f64,
}

/// 今描く段: 輪の真ん中と、島を並べる真ん中（メンバーと一緒に寄る）と、島の物の外を回る縁の半径（広がる時はすぐ、狭まる時
/// だけ寄る）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct Edge {
    at: Point,
    base: Point,
    rim: f32,
}

/// 図の様子（答えが替わっても続く物）。
#[derive(Default)]
pub struct Map {
    /// 最後に読めたメンバーと、その置き方（番号で引くので、いつも一緒に替える）。読めない回も、これで描く。
    members: Arc<[Member]>,
    plan: Plan,
    /// メンバーの id ごとの、今の置き場（行き先へ、なめらかに寄る）。
    spots: HashMap<String, Point>,
    /// project ごとの、今描く段の真ん中・島を並べる真ん中・縁の半径（[`Self::settle`]。2 つの真ん中はメンバーと一緒に寄り、
    /// 縁は島を並べる真ん中から測って、広がる時はすぐ、狭まる時だけ寄る）。
    edges: HashMap<String, Edge>,
    camera: Option<Camera>,
    /// 手で目を動かした（図の広がりが替わっても、動かさない）。
    held: bool,
    flights: Vec<Flight>,
    /// 次に描く時に飛ばす物（古い順）。
    news: Vec<Hop>,
    /// 右のボタンで押したメンバーの URL（指が離れても、メニューはその物の物）。
    menu: Option<String>,
    /// 答える番の線ごとの粒の位置（頼みの id → 弧の上の割合。0〜1）。位置の続きはここで持ち、毎回の速さが替わっても粒が跳ばない
    /// ようにする（GPU には位置だけを渡す）。
    beads: HashMap<String, f32>,
    /// 動きを止める（動きを減らす設定の時）。粒を進めず、光もふくらませない。
    still: bool,
    /// Director の段の形（設定）。
    crown: Crown,
    /// 片付いた仕事の粒の明るさ（設定）。
    motes: crate::settings::Motes,
    /// GitHub の台座の長さ（設定）。
    span: crate::settings::Plinth,
    /// 置き場ごとのルール（設定）。替わったら、その場で置き直す（[`Self::rule`]）。
    rules: Rules,
    /// 今居るメンバーの、色の項目の値ごとの色（メンバーかルールが替わる時に決め直す）。
    tints: Tints,
    /// 描いた道の跡の、画面の上の点（押して選ぶため。道の id ごと）。
    trail_hits: Vec<(String, Vec<Pos2>)>,
    /// 描いたメンバーの立体の、画面の上の点（メンバーの id ごと。試験が押す）。
    member_hits: Vec<(String, Pos2)>,
    /// 目を収める枠の、描く枠の内での余り（左上と右下）。板をたたむ・開くと替わるので、目と同じ速さで寄せる。描く枠に対する
    /// 余りで持つので、描く枠が動いても（巻き取り・窓の大きさ）、収める枠は遅れずに付いてくる。
    inset: Option<[Vec2; 2]>,
    /// カーソルの合った返事待ちの線（頼みの id。その回だけ）と、押して留めた線。どちらの粒も止める。
    bead_near: Option<String>,
    bead_pin: Option<String>,
    /// 前の回に出した線の札の枠（札の上では、図の当たりを見ない）。
    card_rect: Option<Rect>,
    /// 前の回に、粒から離した札へ引いた引き線（粒・札の端）。カーソルがこの上に居る間も札を残す（粒から札へ、ホバーのまま
    /// 移れるように。review-88 の指摘 1）。
    card_lead: Option<(Pos2, Pos2)>,
    /// 線の札の「左の一覧で見る」で押した、一覧の行の id（現況の画面が取り、行へ送って光らせる）。
    reveal: Option<String>,
    /// CI の設定が在る（読めた時は GitHub の台座を、読めない・止まった時は台座の所に 1 行を描く）。在る時だけ、全体が
    /// 入る目に台座の所の空の頭も収める。
    sky: bool,
    /// 看板のモデル（か、読めない訳の札）を出す。出す時だけ、全体が入る目に看板のモデルの所も収める。
    stand: bool,
}

/// 図の上に浮かべた板。
pub struct Cover<'a> {
    /// 図を描く枠。
    pub area: Rect,
    /// 目を収める枠と、左の板の列も除いた枠。
    pub lens: Rect,
    pub narrow: Rect,
    /// 板と札の枠（名札が避け、GPU がぼかす）。
    pub rects: &'a [Rect],
    /// 開いたメンバーの板の枠（押されたメンバーの名札か立体から、破線を引く）。
    pub drawer: Option<Rect>,
}

/// 図の上の字。
struct Tag {
    at: Point,
    /// 1 行目と、2 行目・3 行目（控えめな大きさで、色を付ける）。
    name: String,
    under: Option<(String, Color32)>,
    more: Option<(String, Color32)>,
    href: Option<String>,
    /// メンバー 1 人の札なら、その者の id と役割の色（押すとメンバーの板を開き、板に出しているメンバーなら縁を役割の色にする）。
    member: Option<(String, Color32)>,
}

impl Map {
    /// 新しい答えに合わせる。`news` は、新しいメッセージ（古い順）。
    /// `turns` は今の答える番（浮く段を、名札と同じ頼みで決める）。
    #[cfg(test)]
    pub fn renew(&mut self, members: &[Member], news: Vec<Hop>, turns: &[&Turn]) {
        self.renew_at(members, news, &Facts::of(turns));
    }

    /// [`Self::renew`] の、値を引く時の事実 `facts`（番・時刻・メッセージの流れ）を渡す形。ルール（[`Self::rule`]）が、止まって
    /// いる時間や届いていない数で置く時に使う。
    pub fn renew_at(&mut self, members: &[Member], mut news: Vec<Hop>, facts: &Facts<'_>) {
        self.members = members.into();
        self.tints = Tints::of(self.rules.get(Slot::Color), members);
        self.plan = ruled(members, facts, &self.rules);
        self.spots
            .retain(|id, _| members.iter().any(|member| member.id == *id));
        news.drain(..news.len().saturating_sub(MOST));
        self.news.extend(news);
    }

    /// 飛んでいる物と、待っている物を捨てる。
    pub fn clear(&mut self) {
        self.flights.clear();
        self.news.clear();
    }

    /// 道 `id` の跡の、画面の点の 1 つ（真ん中の点。描いていなければ `None`。試験が、跡を押して道を選ぶのに使う）。
    pub fn trail_point(&self, id: &str) -> Option<Pos2> {
        let (_, points) = self.trail_hits.iter().find(|(hit, _)| hit == id)?;
        points.get(points.len() / 2).copied()
    }

    /// メンバー `id` の立体の、画面の点。
    pub fn member_point(&self, id: &str) -> Option<Pos2> {
        let (_, at) = self.member_hits.iter().find(|(hit, _)| hit == id)?;
        Some(*at)
    }

    /// 留めた線の札を外す。留めていたなら `true`（Esc は 1 度に 1 つだけ外す）。
    pub fn unpin(&mut self) -> bool {
        self.bead_pin.take().is_some()
    }

    /// 線の札の「左の一覧で見る」で押した、一覧の行の id（1 度だけ返す）。
    pub fn take_reveal(&mut self) -> Option<String> {
        self.reveal.take()
    }

    /// GitHub の台座の長さ（設定）を受ける。
    pub fn span(&mut self, span: crate::settings::Plinth) {
        self.span = span;
    }

    /// ルールを替える。替わった時は、次の読み直しを待たずに、今のメンバーをその場で置き直す。
    pub fn rule(&mut self, rules: Rules, board: &Board) {
        if rules == self.rules {
            return;
        }
        self.rules = rules;
        let members = Arc::clone(&self.members);
        self.tints = Tints::of(rules.get(Slot::Color), &members);
        let turns: Vec<_> = turns::all(board).collect();
        self.plan = ruled(&members, &facts(board, &turns, &self.tints), &rules);
    }

    /// 描く。`cover` は、図の上に浮かべた板（在れば、ホイールで寄る）。
    pub fn show(
        &mut self,
        ui: &mut Ui,
        size: Vec2,
        lists: &mut Lists<'_>,
        calm: bool,
        crown: Crown,
        cover: Option<&Cover<'_>>,
    ) {
        let (board, now) = (lists.board, lists.now);
        let follow = &mut *lists.follow;
        let members = &*Arc::clone(&self.members);
        let flow = board.messages.ready();
        let sense = Sense::click_and_drag();
        let (rect, response) = match cover {
            // 板の下まで、窓いっぱいに描く。
            Some(cover) => (cover.area, ui.allocate_rect(cover.area, sense)),
            None => ui.allocate_exact_size(size.max(vec2(80.0, 160.0)), sense),
        };
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, t("nav-board"))
        });
        let (time, dt) = ui.input(|input| (input.time, input.stable_dt.min(0.05)));
        let rects = cover.map_or(&[][..], |cover| cover.rects);
        let lens = match cover {
            Some(cover) => self.lens(rect, choose(cover), dt, calm),
            // 板が無ければ、描く枠そのもの（寄せない）。
            None => {
                self.inset = None;
                rect
            }
        };
        self.start(time, calm);
        self.settle(members, dt, calm);
        if response.double_clicked() {
            // 全体が入る所へ、目を戻す。
            self.held = false;
        }
        self.sky = board.ci.is_some();
        self.stand = !matches!(lists.prop, super::prop::Stand::None);
        let painter = ui.painter_at(rect);
        // 凡例（ルールが既定と違う時だけ）。左の板を除いた枠の左下に置く（板の下に隠れず、板をたたんでも滑らない）。
        // 目は、板と同じに凡例の下からもメンバーを出し、矢・名札・札・注も凡例を避け、凡例の上では図の物を拾わない（ホイールで
        // 寄るのは、板の上でなければ、凡例の上でもよい）。
        let bounds = cover.map_or(rect, |cover| cover.narrow);
        let legend = legend::lay(&painter, bounds, &legend::lines(&self.rules, members));
        let cards = rects;
        let with_legend: Vec<Rect>;
        let rects = match &legend {
            Some(laid) => {
                with_legend = rects.iter().copied().chain([laid.frame]).collect();
                &with_legend[..]
            }
            None => rects,
        };
        self.look(
            ui,
            &response,
            [rect, lens],
            [cards, rects],
            dt,
            calm,
            cover.is_some(),
        );
        let Some(camera) = self.camera else { return };
        let view = camera.view_in(rect, lens);
        painter.rect_filled(rect, 0.0, GROUND);
        lists.trails.start(time, calm);
        self.still = hushed(calm, lists.trails);
        self.advance(board, &view, dt);
        self.crown = crown;
        self.motes = lists.motes;
        let mut scene = self.scene(members, board, time);
        // 看板のモデルは宙に浮くので、床に影を落とさない。
        scene.prop =
            super::prop::prop(&self.plan, &view, lists.prop, if calm { 0.0 } else { time });
        // 看板のモデルの画面の四角（札と名札の置き場が避ける）。
        let sign = scene
            .prop
            .as_ref()
            .and_then(|_| super::prop::screen(&view, &self.plan));
        let turns: Vec<_> = turns::all(board).collect();
        // 道を描く間に self を書き換えるので、色の組は写して持つ（数は今居る値の数だけ）。
        let tints = self.tints.clone();
        let facts = facts(board, &turns, &tints);
        let shown = flow.map(|flow| lists.trails.shown(flow));
        if let Some(shown) = &shown {
            self.trails(
                &mut scene,
                &view,
                (members, &facts),
                shown,
                lists.trails.running(time),
                now,
            );
        }
        #[cfg(target_arch = "wasm32")]
        crate::scene::paint::Frame {
            view,
            scene: Arc::new(scene),
            time: if calm { 0.0 } else { (time % 3600.0) as f32 },
            frost: frost(ui, rects),
        }
        .paint(&painter);
        #[cfg(not(target_arch = "wasm32"))]
        drop(Arc::new(scene));
        words(&painter, lens, board, members.is_empty());
        let legend = legend.map(|laid| legend::paint(&painter, laid));
        self.arrows(&painter, &view, board, rects);
        let plinth = self.plinth(members, board);
        let tags = self.tags(members, flow, board, now);
        // 名札は、板と、立体と、Director の段の灯を避ける。段の名は、名札と板を避ける。
        let lamps = self.lamps(&view, members, board);
        let chosen = lists.drawer.id().map(str::to_owned);
        let mut pressed = None;
        let (on_tag, placed) = self.write(
            ui,
            (&painter, &view),
            tags,
            (rects, &lamps),
            (chosen.as_deref(), cover.and_then(|cover| cover.drawer)),
            (follow, &mut pressed),
        );
        self.member_hits = members
            .iter()
            .filter_map(|member| Some((member.id.clone(), view.place(self.spot(&member.id)?)?)))
            .collect();
        let tier_names = self.tiers(&painter, &view, &placed);
        // GitHub の台座の札は、名札と段の名と板を避ける（出なかった塊の札は、カーソルを合わせた時に出す）。
        let pointer = response.hover_pos().filter(|_| !response.dragged());
        // 看板のモデルの四角も避ける（札をモデルの上に載せない。review-16 の指摘 1）。
        let mut named: Vec<Rect> = placed
            .iter()
            .chain(&tier_names)
            .chain(&sign)
            .chain(&legend)
            .copied()
            .collect();
        // CI を読めない・止まった時の 1 行。名札・段の名・看板のモデルを避けて置き、台座の札がそれを避ける（t-kjxc）。
        if let Some(note) = self.ci_note(ui, &painter, &view, board, &plinth, bounds, sign, &named)
        {
            named.push(note);
        }
        // 並べる repo が無い時の 1 行（CI を読めない・止まった時は、その 1 行の方を出す）。
        if let Some(note) = self.empty_note(ui, &painter, &view, board, &plinth, bounds) {
            named.push(note);
        }
        // 看板のモデルを読めない・一部を読まなかった時の 1 行。看板のモデルの所に出し、台座の札がそれを避ける。
        if let Some(note) = self.prop_note(ui, &painter, &view, lists.prop, bounds, &named) {
            named.push(note);
        }
        let moving = if self.still {
            0.0
        } else {
            (time % 3600.0) as f32
        };
        plinth.labels(&painter, &view, [rects, &named], pointer, moving);
        // 選んだ道の字は、名札の上に（名札に隠れないように、地を敷いて）。
        if let Some(route) = shown.as_ref().and_then(|shown| shown.picked) {
            self.steps(&painter, &view, route, rects);
        }
        self.headings(&painter, &view, (members, &facts), rects, time);
        let under = response.hover_pos().filter(|_| !response.dragged());
        // 線の札の上では、図の物を拾わない（札のボタンが受ける）。
        let on_card = under.is_some_and(|at| on_card(at, self.card_rect, self.card_lead));
        let under = under.filter(|_| !on_card);
        // 凡例の上でも拾わない（字を読もうとして押した人を、下の物のページへ飛ばさない）。
        let under = under.filter(|at| legend.is_none_or(|frame| !frame.contains(*at)));
        let hit = under.and_then(|at| self.hit(&view, members, at));
        let hit = hit.filter(|_| !on_tag).map(|n| &members[n]);
        if response.secondary_clicked() {
            self.menu = hit.map(|member| session_href(&member.id));
        }
        // 押した所にメンバーが居なければ、道の跡を選ぶ。
        let trail = under.filter(|_| hit.is_none() && !on_tag);
        let trail = trail.and_then(|at| self.trail_at(at));
        if trail.is_some() {
            ui.set_cursor_icon(CursorIcon::PointingHand);
        }
        // メンバーにも跡にも合わなければ、返事待ちの線を拾う（先の順: 玉 > 跡 > 線）。
        let line = under.filter(|_| hit.is_none() && !on_tag && trail.is_none());
        let line = line.and_then(|at| self.line_at(&view, board, at));
        if line.is_some() {
            ui.set_cursor_icon(CursorIcon::PointingHand);
        }
        if response.clicked() && !on_card {
            let other = hit.is_some() || trail.is_some() || on_tag;
            self.bead_pin = pinned(self.bead_pin.take(), line.as_deref(), other);
        }
        // 札の上へカーソルを動かしても、合わせた線の札を残す（ボタンを押せるように）。
        if !on_card {
            self.bead_near = line;
        }
        let mut avoid = rects.to_vec();
        avoid.extend_from_slice(&placed);
        self.card(ui, &painter, &view, board, now, &avoid, follow);
        if let Some(id) = trail.filter(|_| response.clicked())
            && let Some(route) = flow.and_then(|flow| flow.routes.iter().find(|r| r.id == id))
        {
            lists.trails.pick(route);
        }
        if let Some(member) = hit {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            tooltip(ui, response.id, &about(member, flow, now));
            // 押すとメンバーの板を開く（URL は替えない）。Ctrl・Cmd・中のボタンなら、今どおり新しいタブで時系列を開く。
            if response.clicked_with_open_in_background() {
                follow.push(Follow::Open(session_href(&member.id)));
            } else if response.clicked() {
                pressed = Some(member.id.clone());
            }
        }
        if let Some(id) = pressed {
            lists.drawer.open(&id);
        }
        if let Some(href) = &self.menu {
            link::menu(&response, href, follow);
        }
        if calm {
            // 動きは止めるが、経った時間の字は進める。
            ui.ctx().request_repaint_after_secs(20.0);
        } else {
            ui.ctx().request_repaint();
        }
    }

    /// 待っている物を飛ばし、終わった物を片付ける。動きを減らす時は、飛ばさない。
    fn start(&mut self, time: f64, calm: bool) {
        self.flights
            .retain(|flight| time - flight.start < FLY + LAND);
        let news = std::mem::take(&mut self.news);
        if !calm {
            let flights = news.into_iter().enumerate().map(|(n, hop)| Flight {
                hop,
                start: time + NEXT * n as f64,
            });
            self.flights.extend(flights);
        }
    }

    /// 置き場を、行き先へ寄せる。
    fn settle(&mut self, members: &[Member], dt: f32, calm: bool) {
        let share = if calm { 1.0 } else { 1.0 - (-dt * EASE).exp() };
        for (member, to) in members.iter().zip(&self.plan.spots) {
            let at = self.spots.entry(member.id.clone()).or_insert(*to);
            *at = std::array::from_fn(|i| at[i] + (to[i] - at[i]) * share);
        }
        // 段の真ん中はメンバーと同じ寄せ方で寄る（板・縁・帯とメンバーが一緒に動く）。縁は、新しい人が来たその時に行き先へ置か
        // れるので、広がる時はすぐ（広がる途中の縁が来たばかりの人を横切らない）、狭まる時（去った人はもう居ない）だけ寄る。
        // 真ん中が寄る間に人が来ても、今の真ん中から今の置き場までも測り、縁はいつも今描いている物の外を回る（t-nast plan-20）。
        let hubs = &self.plan.hubs;
        self.edges
            .retain(|project, _| hubs.iter().any(|hub| &hub.project == project));
        for hub in hubs {
            let edge = self.edges.entry(hub.project.clone()).or_insert(Edge {
                at: hub.at,
                base: hub.base,
                rim: hub.rim,
            });
            let ease = |at: &mut Point, to: Point| {
                *at = std::array::from_fn(|i| at[i] + (to[i] - at[i]) * share);
            };
            ease(&mut edge.at, hub.at);
            ease(&mut edge.base, hub.base);
            let base = edge.base;
            let ends = hub.islands.iter().flat_map(|island| &island.members);
            let ends = ends.filter_map(|n| {
                let member = members.get(*n)?;
                let spot = self.spots.get(&member.id)?;
                Some(across(base, *spot) + self.rules.radius(member) * MARK + CLEAR)
            });
            let to = ends.fold(hub.rim, f32::max);
            edge.rim = if to >= edge.rim {
                to
            } else {
                edge.rim + (to - edge.rim) * share
            };
        }
    }

    /// 今描く段（[`Self::settle`] の前は、行き先の値）。
    fn edge(&self, hub: &Hub) -> Edge {
        self.edges.get(&hub.project).copied().unwrap_or(Edge {
            at: hub.at,
            base: hub.base,
            rim: hub.rim,
        })
    }

    /// 今描く段の板（板・縁の線と帯・陣の円・Director の円盤と灯・粒・垂線の頭）の真ん中と半径。班の輪の板は TPM の層の
    /// 小さい板（[`Hub::ring`]。島は床に在り、その縁は [`floor_arc`] で描く）、Director の輪の板は島の物の外を回る縁。
    fn plate(&self, hub: &Hub) -> (Point, f32) {
        let edge = self.edge(hub);
        (edge.at, if hub.director { edge.rim } else { hub.ring })
    }

    /// 目を収める枠を、`to` へ寄せる。
    fn lens(&mut self, rect: Rect, to: Rect, dt: f32, calm: bool) -> Rect {
        let share = if calm { 1.0 } else { 1.0 - (-dt * EASE).exp() };
        let (inset, lens) = ease_inset(self.inset, rect, to, share);
        self.inset = Some(inset);
        lens
    }

    /// 目を動かす（引くと回り、ホイールで寄る）。触っていなければ、全体が入る所へ寄せる。`rect` は描く枠、`lens` は収める枠、
    /// `rects` は図の上の板（その上ではホイールで寄らない）、`avoid` は全体が入る目がメンバーを出す四角（板と凡例）。
    #[allow(clippy::too_many_arguments)]
    fn look(
        &mut self,
        ui: &Ui,
        response: &egui::Response,
        [rect, lens]: [Rect; 2],
        [rects, avoid]: [&[Rect]; 2],
        dt: f32,
        calm: bool,
        wheel: bool,
    ) {
        let whole = self.fitted(lens.width() / lens.height().max(1.0));
        let (whole, _) = self.uncover(whole, [rect, lens], avoid, 6);
        let camera = self.camera.get_or_insert(whole);
        if response.dragged() {
            let shift = ui.input(|input| input.modifiers.shift);
            if response.dragged_by(PointerButton::Primary) && !shift {
                camera.turn(response.drag_delta());
            } else {
                camera.shift(response.drag_delta(), lens);
            }
            self.held = true;
        }
        let pointer = ui.input(|input| input.pointer.hover_pos());
        let on_card = pointer.is_some_and(|at| rects.iter().any(|card| card.contains(at)));
        if wheel && response.contains_pointer() && !on_card {
            let (wheel, pinch) =
                ui.input(|input| (input.smooth_scroll_delta().y, input.zoom_delta()));
            let factor = (wheel * 0.002).exp() * pinch;
            if (factor - 1.0).abs() > 1e-4 {
                camera.zoom(factor);
                self.held = true;
            }
        }
        if !self.held {
            let share = if calm { 1.0 } else { 1.0 - (-dt * EASE).exp() };
            *camera = camera.toward(&whole, share);
        }
    }

    /// 全体が入る目 `camera` で、メンバーが板（凡例も）の下に入るか、看板のモデルが収める枠の上の端から [`SIGN_ROOM`] の内に
    /// 掛かるなら、出るまで少しずつ引く（`tries` 回まで）。出せたかも返す。
    fn uncover(
        &self,
        mut camera: Camera,
        [rect, lens]: [Rect; 2],
        rects: &[Rect],
        tries: usize,
    ) -> (Camera, bool) {
        // 輪の物の縁（床の島の縁の弧と TPM の層の板の縁）も、板から離す（メンバーの点だけを見ると、縁の線が板の下を通る）。
        let rings = self.plan.outline(0.0);
        // 答えを待って浮いた者は、浮く前の置き場で見る（浮いた分で目を引かない）。
        let spots = self.members.iter().enumerate().filter_map(|(n, member)| {
            let [x, y, z] = *self.spots.get(&member.id)?;
            let rise = self.plan.rises.get(n).copied().unwrap_or(0.0);
            Some([x, y - rise, z])
        });
        let points: Vec<Point> = spots.chain([self.plan.person]).chain(rings).collect();
        let under = |camera: &Camera| {
            let view = camera.view_in(rect, lens);
            let mut spots = points.iter().filter_map(|at| view.place(*at));
            // 看板のモデルは、画面で延ばした大きさ（24 点の下限）でも、収める枠の上の端から離す（上の帯に掛けない）。
            let sign = self.stand.then(|| super::prop::screen(&view, &self.plan));
            let high = sign
                .flatten()
                .is_some_and(|sign| sign.top() < lens.top() + SIGN_ROOM);
            // 点のまわりの輪と名札の分も、板から離す。
            high || spots.any(|at| rects.iter().any(|card| card.expand(36.0).contains(at)))
        };
        for _ in 0..tries {
            if !under(&camera) {
                return (camera, true);
            }
            camera.zoom(1.0 / 1.08);
        }
        let clear = !under(&camera);
        (camera, clear)
    }

    /// みなが、枠の真ん中に入る目。
    fn fitted(&self, aspect: f32) -> Camera {
        let person = self.plan.person;
        // 輪の物の縁（班の輪は、床の島の縁の開きの分の弧と TPM の層の板。目に入れない奥の空きを入れない）。
        let ends = self.plan.outline(FIT).into_iter();
        let top = [person[0], person[1] + 40.0, person[2]];
        // HUMAN の横に居る者と、その名札の分（HUMAN から外の側）。
        let beside = self.plan.beside.iter().map(|n| self.plan.spots[*n]);
        let out = |x: f32| if x < person[0] { x - 70.0 } else { x + 70.0 };
        let beside = beside.map(|[x, y, z]| [out(x), y, z]);
        // 奥の空の GitHub の台座の所の頭（t-c53r の案 D）。読めない時の 1 行もその下に出す（t-kjxc）。CI の設定が無く
        // 何も描かない時は、目を引かない（看板のモデルが在れば、その端を stand で収める）。
        let sky = self
            .sky
            .then_some(&self.plan)
            .and_then(super::github::sky_top);
        let stand = self.stand.then(|| super::prop::ends(&self.plan));
        let ends = ends.chain([top]).chain(beside).chain(sky);
        let ends: Vec<Point> = ends.chain(stand.into_iter().flatten()).collect();
        let square = Rect::from_center_size(Pos2::ZERO, vec2(aspect, 1.0) * 1000.0);
        let mut camera = Camera {
            target: [person[0], 0.0, 0.0],
            yaw: 0.0,
            pitch: PITCH,
            distance: 0.0,
        };
        // 奥と手前で縮みが違うので、上下の余りが揃うまで、少しずつ寄せる。
        for _ in 0..4 {
            camera = camera.fit(ends.iter().copied(), aspect);
            let view = camera.view(square);
            let spots = ends.iter().filter_map(|at| Some(view.place(*at)?.y));
            let (top, bottom) = spots.fold((f32::MAX, f32::MIN), |(top, bottom), y| {
                (top.min(y), bottom.max(y))
            });
            camera.shift(vec2(0.0, -(top + bottom) / 2.0), square);
        }
        camera.fit(ends, aspect)
    }

    fn spot(&self, id: &str) -> Option<Point> {
        self.spots.get(id).copied()
    }

    /// 飛ぶ道の両端。片方のメンバーが居なければ、居る方の上から（へ）。
    fn ends(&self, hop: &Hop) -> Option<[Point; 2]> {
        let find = |id: &Option<String>| self.spot(id.as_deref()?);
        let away = |[x, y, z]: Point| [x, y + 130.0, z];
        Some(match (find(&hop.from_id), find(&hop.to_id)) {
            (Some(from), Some(to)) => [from, to],
            (Some(from), None) => [from, away(from)],
            (None, Some(to)) => [away(to), to],
            (None, None) => return None,
        })
    }

    fn scene(&self, members: &[Member], board: &Board, time: f64) -> Scene {
        let mut scene = Scene::default();
        let turns: Vec<_> = turns::all(board).collect();
        let facts = facts(board, &turns, &self.tints);
        self.ground(&mut scene, members);
        self.crowns(&mut scene, members, board, time);
        self.motes(&mut scene, board);
        for hub in &self.plan.hubs {
            // 段の縁: 明るい輪の線と、縁から下へ薄れる厚みの帯（CEO の決め、t-nast confirm-10 の B）。
            let (at, rim) = self.plate(hub);
            rim_line(&mut scene, at, rim);
            band(&mut scene, at, rim);
            if !hub.director {
                let edge = self.edge(hub);
                floor_arc(&mut scene, edge.base, edge.rim, hub.open);
            }
            // 答えを待って浮いた者から、島の面（班の輪は床、Director の輪は輪の面）へ、待つ相手の色の細い糸を下ろす（浮く途中でも
            // 面の下へ伸びない）。
            // 高さを待つ相手のほかの項目で決める時は、糸に色を付けない（待ちは名札の字で読む）。
            for n in hub.islands.iter().flat_map(|island| &island.members) {
                let member = &members[*n];
                let rise = self.plan.rises.get(*n).copied().unwrap_or(0.0);
                let (level, color) = self.rules.lift(member, &facts);
                let (true, Some(at)) = (level > 0, self.spot(&member.id)) else {
                    continue;
                };
                if rise > 0.0 && at[1] > hub.base[1] {
                    let foot = [at[0], hub.base[1], at[2]];
                    scene
                        .beams
                        .push(beam(foot, at, 0.9, Ink::new(color, 0.85, 1.0)));
                }
            }
            // 上の居ない TPM（Director と、組織の段の無い時の TPM）は、CEO へ線を引く。Director の下の TPM の線は、メンバーの
            // 上への線（[`Self::member`]）で引く。
            let tops = hub.leads.iter().map(|n| &members[*n]);
            let tops = tops.filter(|lead| lead.lead.is_none());
            for lead in tops.filter_map(|lead| self.spot(&lead.id)) {
                let ink = Ink::new(LINES, 0.45, 0.8);
                scene.beams.push(beam(lead, self.plan.person, 0.7, ink));
            }
        }
        for at in self
            .plan
            .beside
            .iter()
            .filter_map(|n| self.spot(&members[*n].id))
        {
            let ink = Ink::new(LINES, 0.45, 0.8);
            scene.beams.push(beam(self.plan.person, at, 0.7, ink));
        }
        for (n, member) in members.iter().enumerate() {
            self.member(&mut scene, n, member, members, &facts);
        }
        self.balls(&mut scene, board, time);
        self.person(&mut scene, board, time);
        for flight in &self.flights {
            self.comet(&mut scene, flight, (members, &facts), time);
        }
        let moving = if self.still {
            0.0
        } else {
            (time % 3600.0) as f32
        };
        self.plinth(members, board).scene(&mut scene, moving);
        scene
    }

    /// CI の記録を読めない・止まった時の 1 行の札（[`super::github::note_rect`]）を描き、その四角を返す。重ねると、切らない字と
    /// repo ごとの取れた所を出す。記録が良い時・CI の設定が無い時は描かない。
    #[allow(clippy::too_many_arguments)]
    fn ci_note(
        &self,
        ui: &Ui,
        painter: &Painter,
        view: &View,
        board: &Board,
        plinth: &super::github::Plinth,
        bounds: Rect,
        sign: Option<Rect>,
        avoid: &[Rect],
    ) -> Option<Rect> {
        let health = board.ci.as_ref().map(crate::network::health)?;
        if health.fine {
            return None;
        }
        let color = crate::theme::colors(ui).warn;
        let galley = super::github::note_galley(painter, &health.text, color, bounds.width());
        let rect =
            super::github::note_rect(view, &self.plan, plinth, galley.size(), bounds, sign, avoid)?;
        super::github::paint_note(painter, rect, galley, color);
        let mut full = health.text.clone();
        for repo in &health.repos {
            full.push('\n');
            full.push_str(repo);
        }
        let response = ui.interact(rect, ui.scope_id().with("board-ci-note"), Sense::hover());
        response
            .widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Label, true, &health.text));
        response.on_hover_text(full);
        Some(rect)
    }

    /// 並べる repo が無い時の 1 行（[`super::github::Plinth::empty`]）を描き、その四角を返す。CI の記録が良くない時（読めない・
    /// 止まった。[`Self::ci_note`] が出す）は描かない。
    fn empty_note(
        &self,
        ui: &Ui,
        painter: &Painter,
        view: &View,
        board: &Board,
        plinth: &super::github::Plinth,
        bounds: Rect,
    ) -> Option<Rect> {
        let hours = plinth.empty?;
        if !crate::network::health(board.ci.as_ref()?).fine {
            return None;
        }
        let text = super::github::empty_text(hours);
        let color = Color32::PLACEHOLDER;
        let galley = super::github::note_galley(painter, &text, color, bounds.width());
        let rect = super::github::empty_rect(view, &self.plan, galley.size(), bounds)?;
        super::github::paint_empty(painter, rect, galley);
        let response = ui.interact(
            rect,
            ui.scope_id().with("board-plinth-empty"),
            Sense::hover(),
        );
        response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Label, true, &text));
        Some(rect)
    }

    /// 看板のモデル（[`super::prop`]）を読めない・一部を読まなかった時の 1 行の札を描き、その四角を返す。重ねると、細かい訳を
    /// 出す。CI の札（[`Self::ci_note`]）と同じ形。看板のモデルが無い時・全て読めた時は描かない。
    fn prop_note(
        &self,
        ui: &Ui,
        painter: &Painter,
        view: &View,
        stand: &super::prop::Stand,
        bounds: Rect,
        avoid: &[Rect],
    ) -> Option<Rect> {
        let (text, detail) = super::prop::note(stand)?;
        let color = crate::theme::colors(ui).warn;
        let galley = super::github::note_galley(painter, &text, color, bounds.width());
        let size = galley.size() + 2.0 * super::github::NOTE_PAD;
        let empty = matches!(stand, super::prop::Stand::Unread(_));
        let rect = super::prop::note_rect(view, &self.plan, size, bounds, avoid, empty);
        super::github::paint_note(painter, rect, galley, color);
        let full = std::iter::once(text.clone()).chain(detail);
        let full = full.collect::<Vec<_>>().join("\n");
        let response = ui.interact(rect, ui.scope_id().with("board-prop-note"), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Label, true, &text));
        response.on_hover_text(full);
        Some(rect)
    }

    /// GitHub の台座（[`super::github`]）。
    fn plinth(&self, members: &[Member], board: &Board) -> super::github::Plinth {
        let spots: Vec<Option<Point>> = members.iter().map(|m| self.spot(&m.id)).collect();
        super::github::Plinth::of(&self.plan, members, &spots, board, self.span)
    }

    /// 段の飾り: 輪ごとの陣の円と、Director の段の形（[`crown`]）。
    fn crowns(&self, scene: &mut Scene, members: &[Member], board: &Board, time: f64) {
        let hubs = &self.plan.hubs;
        let Some(floor) = self.plan.floor() else {
            return;
        };
        let time = if self.still { 0.0 } else { time };
        let counts = crown::Counts::of(board, members);
        for hub in hubs {
            let top = hub.director && hub.at[1] > floor;
            // 円盤と柱の時は、円盤の縁が段の縁を示すので、陣の円を重ねない（円を増やさない。CEO）。
            let (at, rim) = self.plate(hub);
            if !(top && self.crown == Crown::Disc) {
                crown::sigil(scene, at, rim, hub.director);
            }
            if top {
                crown::crown(scene, self.crown, at, rim, floor, time, &counts);
            }
        }
    }

    /// 円盤と柱の時の、Director の段の縁の灯の画面の円（名札が灯を隠さないように、避ける物に入れる）。環の玉は回って
    /// 動くので入れない（避けると名札が跳ねる）。
    fn lamps(&self, view: &View, members: &[Member], board: &Board) -> Vec<(Pos2, f32)> {
        let floor = self.plan.floor();
        let Some(hub) = self.plan.hubs.iter().find(|hub| {
            self.crown == Crown::Disc
                && hub.director
                && floor.is_some_and(|floor| hub.at[1] > floor)
        }) else {
            return Vec::new();
        };
        let n = crown::Counts::of(board, members).requests.len();
        let ([x, y, z], rim) = self.plate(hub);
        let spot = |a: f32| {
            let at = [x + rim * a.cos(), y + 1.0, z + rim * a.sin()];
            let unit = view.unit(view.depth(at));
            view.place(at).map(|on| (on, (8.0 * unit).max(6.0)))
        };
        crown::lamps(n).into_iter().filter_map(spot).collect()
    }

    /// 片付いた仕事の粒（[`motes`]）。輪ごとに、その project の数から描く。
    fn motes(&self, scene: &mut Scene, board: &Board) {
        let (Some(done), Some(power)) = (board.work.ready(), self.motes.power()) else {
            return;
        };
        for hub in &self.plan.hubs {
            let rows: Vec<_> = done
                .tally
                .iter()
                .filter(|row| row.project == hub.project)
                .collect();
            // 班の輪の粒は TPM の層の板（ring）の上に撒く（島の並べの半径では、板の外の空に散る）。Director の輪は今までどおり。
            let spread = if hub.director { hub.radius } else { hub.ring };
            motes::draw(scene, self.plate(hub).0, spread, &rows, done.cut, power);
        }
    }

    /// 床・段の板・影・垂線（止まった画面でも、段の上下と前後が読めるように）。床は、いちばん低い段の高さに、輪がみな入る広さで
    /// 敷く。板は低い高さから、同じ高さでは床と板を先に、影を後に並べる（影は、先に描いた板の明るさを減らすので）。垂線は、CEO と
    /// 床より上の段の真ん中から床へ引くが、真下に物が居れば引かない（その物への線が、もう縦に通る）。
    fn ground(&self, scene: &mut Scene, members: &[Member]) {
        let hubs = &self.plan.hubs;
        let Some(floor) = self.plan.floor() else {
            return;
        };
        let Some([left, right, back, front]) = self.plan.extent() else {
            return;
        };
        let (low, high) = ([left, back], [right, front]);
        let middle = [(low[0] + high[0]) / 2.0, floor, (low[1] + high[1]) / 2.0];
        let half = (high[0] - low[0]).max(high[1] - low[1]) / 2.0 + MARGIN;
        // （高さ・床と板なら 0、影なら 1・板）
        let mut patches = vec![(
            floor,
            0,
            Patch::new(Ground::Grid(GRID), middle, half, Ink::new(FLOOR, 0.5, 1.0)),
        )];
        // `at` の真下の、いちばん高い面（段の板か床）の高さ。
        let surface = |at: Point| {
            let under = hubs.iter().filter(|hub| {
                hub.at[1] <= at[1] + 0.5 && across(hub.at, at) <= hub.ring + 2.0 * BENEATH
            });
            under.map(|hub| hub.at[1]).fold(floor, f32::max)
        };
        let shadow = |at: Point, radius: f32, dark: f32, grows: bool| {
            let y = surface(at);
            // 高い所の影ほど、広く、淡く。
            let lift = 1.0 + (at[1] - y) / 300.0;
            let ink = Ink::new(Color32::BLACK, dark / lift, 1.0);
            // 光は左の奥の上から: 影は、右の手前へ少しずれる（立体の縁から覗く）。
            let r = radius * lift;
            let at = [at[0] + r * SLANT, y, at[2] + r * SLANT];
            (y, 1, Patch::new(Ground::Shadow(grows), at, r, ink))
        };
        for hub in hubs {
            let ink = Ink::new(PLATE, if hub.director { 0.3 } else { 0.1 }, 1.0);
            let (at, rim) = self.plate(hub);
            patches.push((at[1], 0, Patch::new(Ground::Plate, at, rim, ink)));
            if hub.at[1] > floor {
                let [x, _, z] = at;
                patches.push(shadow([x, at[1] - 1.0, z], rim * 0.7, 0.45, false));
            }
        }
        for member in members {
            if let Some(at) = self.spot(&member.id) {
                patches.push(shadow(at, self.rules.radius(member) * 2.6, 0.85, true));
            }
        }
        patches.push(shadow(self.plan.person, 17.0 * 2.6, 0.85, true));
        patches.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        scene
            .patches
            .extend(patches.into_iter().map(|(_, _, patch)| patch));

        let spots: Vec<Point> = members.iter().filter_map(|m| self.spot(&m.id)).collect();
        let tops = hubs.iter().filter(|hub| hub.at[1] > floor);
        let tops = tops
            .map(|hub| (self.plate(hub).0, 17.0))
            .chain([(self.plan.person, 17.0)]);
        for (top, radius) in tops {
            let below = spots.iter().chain([&self.plan.person]);
            let beneath = below
                .filter(|at| at[1] < top[1] - 1.0)
                .any(|at| across(*at, top) < BENEATH);
            if beneath {
                continue;
            }
            let [x, y, z] = top;
            let ink = Ink::new(FOOT, 0.55, 0.9);
            scene.beams.push(Beam {
                from: [x, y - radius * 1.2, z],
                radius: 0.7,
                to: [x, floor, z],
                dash: DROP,
                ink,
            });
            ring(scene, [x, floor, z], 22.0, 24, Ink::new(FOOT, 0.7, 1.0));
        }
    }

    fn member(
        &self,
        scene: &mut Scene,
        n: usize,
        member: &Member,
        members: &[Member],
        facts: &Facts<'_>,
    ) {
        let Some(at) = self.spot(&member.id) else {
            return;
        };
        let radius = self.rules.radius(member);
        let busy = member.pace == Pace::Busy;
        let lead = member.lead.as_deref();
        if let Some(lead) = lead.and_then(|id| self.spot(id)) {
            let same = |other: &&Member| Some(&other.id) == member.lead.as_ref();
            let near = members.iter().find(same).is_some_and(|other| {
                // 同じ島の中の線は、少し明るく。
                other.task.is_some() && other.task == member.task
            });
            let ink = Ink::new(LINES, if near { 0.9 } else { 0.55 }, 1.0);
            scene.beams.push(beam(lead, at, 0.8, ink));
        }
        let power = self.rules.glow(member, facts);
        let solid = Solid {
            at,
            radius,
            ink: Ink::new(self.rules.color(member, facts), 1.0, power),
        };
        scene.solids.push((self.rules.form(member), solid));
        if busy {
            let live = Sign::Live(n as f32 * 0.37);
            let ink = Ink::new(LIVE, 0.9, 1.2);
            scene.marks.push(Mark::new(live, at, radius * MARK, ink));
        }
        // まだ届いていない物は、受け手の上に点で。
        let late = facts.flow.map_or(0, |flow| late(flow, &member.id));
        if late > 0 {
            let dots = Sign::Dots(u8::try_from(late.min(5)).unwrap_or(5));
            let ink = Ink::new(MAIL, 1.0, 1.4);
            let mark = Mark::new(dots, at, 13.0, ink);
            scene.marks.push(mark.shifted(0.0, radius + 14.0));
        }
    }

    /// 返事待ち: 頼んだ側から、持ち手へ、持ち手の色の粒が流れる線。
    fn balls(&self, scene: &mut Scene, board: &Board, time: f64) {
        let mut owed: Vec<(Point, Answerer)> = Vec::new();
        for turn in turns::all(board) {
            let Some([from, to]) = self.turn_ends(turn) else {
                continue;
            };
            if turn.answerer != Answerer::Pm && !owed.iter().any(|(at, _)| *at == to) {
                owed.push((to, turn.answerer));
            }
            let color = turns::color(turn.answerer);
            let bend = arch(from, to, 0.18);
            let ink = Ink::new(color, 0.55, 1.1);
            // ほかの project の TPM メンバーと Director への問いは、破線。
            let dash = if turns::across(turn.answerer) {
                12.0
            } else {
                0.0
            };
            arc(scene, [from, bend, to], 1.0, ink, dash);
            // 線 1 本に粒 1 つ。位置は [`Self::advance`] が進める（GPU では動かさない）。
            scene.sparks.push(Spark {
                from,
                phase: self.beads.get(&turn.id).copied().unwrap_or_default(),
                bend,
                radius: 4.0,
                to,
                speed: 0.0,
                ink: Ink::new(color, 1.0, 2.0),
            });
        }
        // 答える番の在る者は、答える者の色で光る（CEO は [`Self::person`]）。光は、ゆっくりふくらむ。
        for (at, answerer) in owed {
            let glow = Ink::new(turns::color(answerer), 0.4, 1.4);
            scene
                .marks
                .push(Mark::new(Sign::Glow, at, self.halo(time), glow));
        }
    }

    /// 答える番の光の大きさ（`time` は秒）。止める時は、ふくらまない。
    fn halo(&self, time: f64) -> f32 {
        HALO * self.swell(time)
    }

    /// 答える番の光の、ふくらみの倍率（1 の前後 1 割。止める時は 1）。CEO の光も同じ倍率でふくらむ。
    fn swell(&self, time: f64) -> f32 {
        if self.still {
            return 1.0;
        }
        let wave = (time / PULSE * std::f64::consts::TAU).sin() as f32;
        1.0 + 0.1 * wave
    }

    /// 答える番の線の粒を、`dt` 秒ぶん進める。速さは、粒の今の所での、弧の割合あたりの画面の長さから決め（2 次の弧は割合あたりの
    /// 速さが一様でないので、平均でなく今の所で）、画面の上で [`BEAD`] を越えない。止める時は進めない。無くなった番の粒は捨てる。
    fn advance(&mut self, board: &Board, view: &View, dt: f32) {
        const STEPS: usize = 4;
        let mut beads = HashMap::new();
        for turn in turns::all(board) {
            let mut at = self.beads.get(&turn.id).copied().unwrap_or_default();
            // カーソルの合った線と、留めた線の粒は止める。
            let held = [&self.bead_near, &self.bead_pin]
                .iter()
                .any(|id| id.as_deref() == Some(turn.id.as_str()));
            if let Some([from, to]) = self.turn_ends(turn).filter(|_| !self.still && !held) {
                let arc = [from, arch(from, to, 0.18), to];
                for _ in 0..STEPS {
                    let pace = screen_pace(view, arc, at);
                    if pace <= 1.0 {
                        break;
                    }
                    at = (at + dt / STEPS as f32 * BEAD / pace).fract();
                }
            }
            beads.insert(turn.id.clone(), at);
        }
        self.beads = beads;
    }

    /// 道の段の両端（CEO は人の所）。どちらかの居ない段は無い。
    fn step_ends(&self, step: &Step) -> Option<[Point; 2]> {
        let at = |end: &End| {
            if end.pm {
                Some(self.plan.person)
            } else {
                self.spot(end.id.as_deref()?)
            }
        };
        Some([at(&step.from)?, at(&step.to)?])
    }

    /// 送り手の立体の色。
    fn sender(&self, hop: &Hop, (members, facts): Crowd<'_>) -> Color32 {
        let from = members
            .iter()
            .find(|member| Some(&member.id) == hop.from_id.as_ref());
        from.map_or(INK, |member| self.rules.color(member, facts))
    }

    /// 道の色: 今の持ち手の色（閉じた道は、図の字の色）。
    fn route_color(&self, route: &Route, (members, facts): Crowd<'_>) -> Color32 {
        let Some(holder) = &route.holder else {
            return INK;
        };
        if holder.pm {
            return Role::Human.color();
        }
        let member = members.iter().find(|m| Some(&m.id) == holder.id.as_ref());
        member.map_or(MUTE, |member| self.rules.color(member, facts))
    }

    /// 通った道の跡（矢と粒の線の下）。選んだ道は持ち手の色の太い跡、ほかは灰の細い跡。どちらも新しい段ほど明るく、
    /// [`ROUTES`] で灰まで薄れる。点線は、時刻を代えた段と、道の欄の無い返事で足した段。`run` の段は、光の頭まで描く（画面で
    /// [`TRAIL_RUN`] を越える段は、走らせずに跡を灯す）。
    fn trails(
        &mut self,
        scene: &mut Scene,
        view: &View,
        crowd: Crowd<'_>,
        shown: &Shown<'_>,
        run: Option<(&Run, f32)>,
        now: i64,
    ) {
        self.trail_hits.clear();
        let others = shown.others.iter().map(|route| (*route, false));
        for (route, picked) in others.chain(shown.picked.map(|route| (route, true))) {
            let color = self.route_color(route, crowd);
            let mut points = Vec::new();
            for step in &route.steps {
                let Some([from, to]) = self.step_ends(step) else {
                    continue;
                };
                let line = [from, arch(from, to, 0.18), to];
                let fresh = 1.0 - ((now - step.at) as f32 / ROUTES as f32).clamp(0.0, 1.0);
                let mut ink = if picked {
                    let color = lerp_color(MUTE, color, fresh);
                    Ink::new(color, 0.35 + 0.65 * fresh, 1.0 + 0.8 * fresh)
                } else {
                    Ink::new(MUTE, 0.12 + 0.33 * fresh, 0.8)
                };
                let radius = if picked { 1.8 } else { 0.7 };
                let dash = if step.dotted || step.estimated {
                    10.0
                } else {
                    0.0
                };
                let mut upto = 1.0;
                if let Some((_, t)) =
                    run.filter(|(run, _)| run.route == route.id && run.step == step.id)
                {
                    if screen_length(view, line) > TRAIL_RUN {
                        ink = Ink::new(if picked { color } else { MUTE }, 0.12 + 0.6 * t, 1.0);
                    } else {
                        upto = t;
                        let head = curve(line[0], line[1], line[2], t);
                        scene.marks.push(Mark::new(
                            Sign::Glow,
                            head,
                            18.0,
                            Ink::new(color, 0.9, 1.6),
                        ));
                    }
                }
                arc_part(scene, line, upto, radius, ink, dash);
                let pieces = (0..=8).map(|n| curve(line[0], line[1], line[2], n as f32 / 8.0));
                points.extend(pieces.filter_map(|point| view.place(point)));
            }
            self.trail_hits.push((route.id.clone(), points));
        }
    }

    /// 返事待ちの線 `turn` の、画面の上の点（32 の区間で 33 点）と粒の所。
    fn line_points(&self, view: &View, turn: &Turn) -> Option<(Vec<Pos2>, Pos2)> {
        let [from, to] = self.turn_ends(turn)?;
        let bend = arch(from, to, 0.18);
        let points: Vec<Pos2> = (0..=LINE_PARTS)
            .filter_map(|k| view.place(curve(from, bend, to, k as f32 / LINE_PARTS as f32)))
            .collect();
        let phase = self.beads.get(&turn.id).copied().unwrap_or_default();
        let bead = view.place(curve(from, bend, to, phase))?;
        (points.len() >= 2).then_some((points, bead))
    }

    /// 画面の点 `at` に合う返事待ちの線（いちばん近い 1 本の頼みの id）。
    fn line_at(&self, view: &View, board: &Board, at: Pos2) -> Option<String> {
        let near = turns::all(board).filter_map(|turn| {
            let (points, bead) = self.line_points(view, turn)?;
            line_reach(at, &points, bead).map(|far| (far, turn))
        });
        let best = near.min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|(_, turn)| turn.id.clone())
    }

    /// カーソルの合った線か、留めた線の札を出す: 線を太くし、札に頭（英字）・題・誰から誰へ・待った長さ・重なり・2 つの
    /// ボタンを出す。札の置き場は粒のまわりの 6 か所から、板と名札（`avoid`）に掛からない所を選ぶ。
    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &Ui,
        painter: &Painter,
        view: &View,
        board: &Board,
        now: i64,
        avoid: &[Rect],
        follow: &mut Vec<Follow>,
    ) {
        self.card_rect = None;
        self.card_lead = None;
        let Some(id) = self.bead_near.clone().or_else(|| self.bead_pin.clone()) else {
            return;
        };
        let flow = board.messages.ready();
        let tasks = flow.into_iter().flat_map(|flow| &flow.tasks);
        let mut pairs = tasks.flat_map(|task| task.turns.iter().map(move |turn| (task, turn)));
        let Some((task, turn)) = pairs.find(|(_, turn)| turn.id == id) else {
            // 答えが来て線が消えた。
            if self.bead_pin.as_deref() == Some(id.as_str()) {
                self.bead_pin = None;
            }
            return;
        };
        let Some((points, bead)) = self.line_points(view, turn) else {
            return;
        };
        let color = turns::color(turn.answerer);
        painter.add(egui::Shape::line(points, egui::Stroke::new(3.0, color)));
        painter.circle_stroke(bead, 9.0, egui::Stroke::new(1.5, color));
        let director = self.plan.hubs.iter().any(|hub| hub.director);
        let card = card_text(board, task, turn, now, director);
        let font = FontId::proportional(12.5);
        let head = painter.layout_no_wrap(card.head.clone(), FontId::proportional(13.0), color);
        let key = painter.layout_no_wrap(format!("・{}", card.key), font.clone(), INK);
        let rows: Vec<_> = [
            card.title.clone(),
            Some(card.way.clone()),
            Some(card.waited.clone()),
            card.same.clone(),
        ]
        .into_iter()
        .flatten()
        .map(|row| painter.layout_no_wrap(row, font.clone(), INK))
        .collect();
        let open = painter.layout_no_wrap(t("board-bead-open"), font.clone(), INK);
        let reveal =
            painter.layout_no_wrap(format!("{} →", t("board-bead-reveal")), font.clone(), INK);
        const PAD: f32 = 8.0;
        const GAP: f32 = 3.0;
        let button = |galley: &std::sync::Arc<egui::Galley>, room: f32| {
            vec2(galley.size().x + room + 12.0, galley.size().y + 6.0)
        };
        let buttons = [button(&open, super::dest::ROOM), button(&reveal, 0.0)];
        let width = [
            head.size().x + key.size().x,
            buttons[0].x + buttons[1].x + 8.0,
        ]
        .into_iter()
        .chain(rows.iter().map(|row| row.size().x))
        .fold(0.0, f32::max);
        let height = head.size().y
            + rows.iter().map(|row| row.size().y + GAP).sum::<f32>()
            + GAP * 2.0
            + buttons[0].y;
        let size = vec2(width, height) + Vec2::splat(PAD * 2.0);
        let (rect, far) = card_spot(bead, size, avoid, view.rect);
        self.card_rect = Some(rect);
        // 離した輪に出した札へは、粒から細い引き線を引く（どの粒の札かを示し、カーソルの通り道にする）。
        let end = rect.clamp(bead);
        if far {
            painter.line_segment([bead, end], egui::Stroke::new(1.5, color));
            self.card_lead = Some((bead, end));
        }
        painter.rect_filled(rect, 6.0, GROUND.gamma_multiply(0.94));
        painter.rect_stroke(
            rect,
            6.0,
            egui::Stroke::new(1.0, color),
            egui::StrokeKind::Inside,
        );
        let mut at = rect.min + Vec2::splat(PAD);
        let head_height = head.size().y;
        let head_width = head.size().x;
        painter.galley(at, head, color);
        painter.galley(
            at + vec2(head_width, (head_height - key.size().y) / 2.0),
            key,
            INK,
        );
        at.y += head_height + GAP;
        for row in rows {
            let high = row.size().y;
            painter.galley(at, row, INK);
            at.y += high + GAP;
        }
        at.y += GAP;
        let open_rect = Rect::from_min_size(at, buttons[0]);
        let reveal_rect = Rect::from_min_size(at + vec2(buttons[0].x + 8.0, 0.0), buttons[1]);
        let pressed = |name: &str, button: Rect| {
            let id = ui.scope_id().with(("bead-card", name, &turn.id));
            let response = ui.interact(button, id, Sense::click());
            let fill = if response.hovered() || response.has_focus() {
                color.gamma_multiply(0.35)
            } else {
                color.gamma_multiply(0.18)
            };
            painter.rect_filled(button, 4.0, fill);
            response.on_hover_cursor(CursorIcon::PointingHand)
        };
        let response = pressed("open", open_rect);
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Link, true, t("board-bead-open"))
        });
        painter.galley(open_rect.min + vec2(6.0, 3.0), open, INK);
        let mark = Rect::from_min_size(
            open_rect.right_top() - vec2(super::dest::ROOM + 4.0, 0.0),
            vec2(super::dest::ROOM, open_rect.height()),
        );
        super::dest::Destination::of(&card.href).paint(ui, mark);
        link::act(&response, &card.href, follow);
        let response = pressed("reveal", reveal_rect);
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Button, true, t("board-bead-reveal"))
        });
        painter.galley(reveal_rect.min + vec2(6.0, 3.0), reveal, INK);
        if response.clicked() {
            self.reveal = Some(card.row);
        }
    }

    /// 押した所 `at` の近くの道の跡（選んだ道を先に、近い物）。
    fn trail_at(&self, at: Pos2) -> Option<String> {
        const REACH: f32 = 6.0;
        let near = self.trail_hits.iter().rev().filter_map(|(id, points)| {
            let far = points
                .iter()
                .map(|point| point.distance(at))
                .min_by(f32::total_cmp)?;
            (far <= REACH).then_some((far, id))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id.clone())
    }

    /// 選んだ道の字: 段の弧の中ほどに番号（同じ 2 人の間を行き来した段は、弧が重なるので 1 か所にまとめる）、受け手の上に
    /// 持った長さ（見立ては「≈」を付ける。同じ受け手の上には段の順に積む）。名札の上に、地を敷いて書く。板に重なる所では
    /// 書かない。
    fn steps(&self, painter: &Painter, view: &View, route: &Route, rects: &[Rect]) {
        let font = FontId::proportional(11.0);
        let free = |at: Pos2| !rects.iter().any(|card| card.contains(at));
        let label = |at: Pos2, align: Align2, text: String, color: Color32| {
            let galley = painter.layout_no_wrap(text, font.clone(), color);
            let rect = align.anchor_size(at, galley.size());
            painter.rect_filled(
                rect.expand2(vec2(4.0, 1.0)),
                4.0,
                GROUND.gamma_multiply(0.8),
            );
            painter.galley(rect.min, galley, color);
        };
        let mut mids: Vec<(Point, Point, Vec<String>)> = Vec::new();
        let mut above: HashMap<String, f32> = HashMap::new();
        for (n, step) in route.steps.iter().enumerate() {
            let Some([from, to]) = self.step_ends(step) else {
                continue;
            };
            match mids
                .iter_mut()
                .find(|(a, b, _)| (*a, *b) == (from, to) || (*a, *b) == (to, from))
            {
                Some((_, _, numbers)) => numbers.push(numbered(n + 1)),
                None => mids.push((from, to, vec![numbered(n + 1)])),
            }
            let Some(held) = step.held else { continue };
            let Some(at) = view.place(to).filter(|at| free(*at)) else {
                continue;
            };
            let shift = above.entry(format!("{:?}", step.to)).or_insert(0.0);
            let mark = if step.estimated { "≈" } else { "" };
            let text = format!("{} {mark}{}", numbered(n + 1), lasted(held));
            label(
                at - vec2(0.0, 30.0 + *shift),
                Align2::CENTER_BOTTOM,
                text,
                MUTE,
            );
            *shift += 16.0;
        }
        for (from, to, numbers) in mids {
            let mid = view.place(curve(from, arch(from, to, 0.18), to, 0.5));
            if let Some(mid) = mid.filter(|at| free(*at)) {
                label(mid, Align2::CENTER_BOTTOM, numbers.join(" "), INK);
            }
        }
    }

    /// 答える番の、待つ者と答える者の置き場。答える者の居ない番（宛先の分からない・居ない）は無い。
    fn turn_ends(&self, turn: &Turn) -> Option<[Point; 2]> {
        let from = self.spot(turn.from_id.as_deref()?)?;
        let to = match turn.answerer {
            Answerer::Pm => self.plan.person,
            _ => self.spot(turn.to_id.as_deref()?)?,
        };
        Some([from, to])
    }

    /// 答える番の弧の終わりに、向きの矢じりを描く（板に重なる所では描かない）。
    fn arrows(&self, painter: &Painter, view: &View, board: &Board, rects: &[Rect]) {
        for turn in turns::all(board) {
            let Some([from, to]) = self.turn_ends(turn) else {
                continue;
            };
            let bend = arch(from, to, 0.18);
            let (Some(tip), Some(back)) = (
                view.place(curve(from, bend, to, 0.86)),
                view.place(curve(from, bend, to, 0.8)),
            ) else {
                continue;
            };
            let along = (tip - back).normalized();
            if !along.is_finite() || rects.iter().any(|card| card.contains(tip)) {
                continue;
            }
            let across = along.rot90();
            let size = 7.0;
            let points = vec![
                tip + along * size,
                tip - along * size * 0.6 + across * size * 0.8,
                tip - along * size * 0.6 - across * size * 0.8,
            ];
            let color = turns::color(turn.answerer);
            painter.add(egui::Shape::convex_polygon(
                points,
                color,
                egui::Stroke::NONE,
            ));
        }
    }

    fn person(&self, scene: &mut Scene, board: &Board, time: f64) {
        // 答える番が在る時だけ光る（返事待ちの確認のページか、開いた CEO への問い）。
        let waiting = turns::pm_owed(board) > 0;
        let (at, color) = (self.plan.person, Role::Human.color());
        let solid = Solid {
            at,
            radius: 17.0,
            ink: Ink::new(color, 1.0, if waiting { 1.6 } else { 0.6 }),
        };
        scene.solids.push((Role::Human.form(), solid));
        if waiting {
            let glow = Ink::new(color, 0.35, 1.0);
            let radius = 44.0 * self.swell(time);
            scene.marks.push(Mark::new(Sign::Glow, at, radius, glow));
        }
    }

    /// 飛んでいるメッセージ: 光る頭と、短くなる尾。着くと、輪が広がる。
    fn comet(&self, scene: &mut Scene, flight: &Flight, crowd: Crowd<'_>, time: f64) {
        let Some([from, to]) = self.ends(&flight.hop) else {
            return;
        };
        let color = self.sender(&flight.hop, crowd);
        let share = (time - flight.start) / FLY;
        if share < 0.0 {
            return;
        }
        if share >= 1.0 {
            let left = 1.0 - (time - flight.start - FLY) / LAND;
            let ink = Ink::new(color, left.clamp(0.0, 1.0) as f32, 1.8);
            let radius = 20.0 + 26.0 * (1.0 - left as f32);
            scene.marks.push(Mark::new(Sign::Chosen, to, radius, ink));
            return;
        }
        let bend = arch(from, to, 0.42);
        let head = ease(share as f32);
        for n in 0..TAIL {
            let t = head - n as f32 * 0.018;
            if t < 0.0 {
                break;
            }
            let left = 1.0 - n as f32 / TAIL as f32;
            let ink = Ink::new(color, 0.85 * left, 1.0 + 1.6 * left);
            let mark = Mark::new(Sign::Glow, curve(from, bend, to, t), 13.0 * left + 3.0, ink);
            scene.marks.push(mark);
        }
        let core = Ink::new(Color32::WHITE, 1.0, 2.4);
        let at = curve(from, bend, to, head);
        scene.marks.push(Mark::new(Sign::Glow, at, 6.0, core));
    }

    /// 飛んでいるメッセージに添える、見出しの字（板に重なる所では出さない）。
    fn headings(
        &self,
        painter: &Painter,
        view: &View,
        crowd: Crowd<'_>,
        rects: &[Rect],
        time: f64,
    ) {
        // 先に飛び立った物の札を先に置き、後の札が重なるなら出さない（遅く飛ぶと、同じ時に飛ぶ物が増えるため）。
        // 並びは届いた束の順なので、飛び立った時で並べ直す。
        let mut flights: Vec<&Flight> = self.flights.iter().collect();
        flights.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut placed: Vec<Rect> = Vec::new();
        for flight in flights {
            let share = (time - flight.start) / FLY;
            if !(0.0..1.0).contains(&share) {
                continue;
            }
            let Some([from, to]) = self.ends(&flight.hop) else {
                continue;
            };
            let at = curve(from, arch(from, to, 0.42), to, ease(share as f32));
            let Some(at) = view.place(at) else { continue };
            let color = self.sender(&flight.hop, crowd);
            let font = FontId::proportional(12.0);
            let text = painter.layout_no_wrap(comet(&flight.hop.heading), font, INK);
            let rect = Align2::LEFT_CENTER.anchor_size(at + vec2(16.0, -14.0), text.size());
            let over = (rect.right() + 8.0 - view.rect.right()).max(0.0);
            let rect = rect.translate(vec2(-over, 0.0));
            if rects.iter().any(|card| card.intersects(rect.expand(6.0))) {
                continue;
            }
            if !clear_of(rect, &placed) {
                continue;
            }
            placed.push(rect);
            painter.rect_filled(
                rect.expand2(vec2(5.0, 2.0)),
                4.0,
                GROUND.gamma_multiply(0.8),
            );
            painter.vline(
                rect.left() - 5.0,
                rect.y_range(),
                egui::Stroke::new(2.0, color),
            );
            painter.galley(rect.min, text, INK);
        }
    }

    fn tags(&self, members: &[Member], flow: Option<&Flow>, board: &Board, now: i64) -> Vec<Tag> {
        let waiting = turns::pm_owed(board);
        let under = (waiting > 0).then(|| {
            let text = t_with("board-turns-pm", [("count", waiting.into())]);
            (text, Role::Human.color())
        });
        let mut tags = vec![Tag {
            at: self.plan.person,
            name: "HUMAN".to_owned(),
            under,
            more: None,
            href: Some(href(&PageScreen::Pages, "reply", "waiting")),
            member: None,
        }];
        let turns: Vec<&Turn> = turns::all(board).collect();
        let names: Vec<&str> = self.plan.hubs.iter().map(|hub| &*hub.project).collect();
        let shared = lightboard_core::tasks::shared_head(&names);
        for hub in &self.plan.hubs {
            let name = hub.project.strip_prefix(shared).unwrap_or(&hub.project);
            let lead = hub.leads.last().map(|n| &members[*n]);
            let id = lead.map(|lead| lead.id.as_str());
            // 席の字の色は、席の持ち手の役の色（Director の段なら Director の色）。
            let seat = if hub.director {
                Role::Director
            } else {
                Role::Tpm
            };
            // 答える番が在れば、project の名に添える。
            let owed = turns
                .iter()
                .filter(|turn| turn.to_id.as_deref() == id && id.is_some());
            let owed = owed.count();
            let mut under = name.to_owned();
            let mut ink = MUTE;
            if owed > 0 {
                let count = t_with("board-turns", [("count", owed.into())]);
                under = if name.is_empty() {
                    count
                } else {
                    format!("{name}・{count}")
                };
                ink = seat.color();
            }
            // TPM メンバー自身の待ち: ほかの project の TPM への開いた問い（いちばん古い物）か、自分で言う待ち。
            let asking = turns.iter().find(|turn| {
                turns::across(turn.answerer) && turn.from_id.as_deref() == id && id.is_some()
            });
            let more = match asking {
                Some(turn) => {
                    let text = t_with(
                        "board-tpm-asking",
                        [
                            ("to", turns::other_name(turn, shared, board).into()),
                            ("heading", kind(&turn.heading).into()),
                            ("lasted", lasted(now - turn.since).into()),
                        ],
                    );
                    Some((text, seat.color()))
                }
                // CEO の待ちは、その組織の返事待ちの確認の数で字と色を決める（確認が 0 件なら灰。t-baw9）。
                None => lead.and_then(|lead| {
                    let owed = turns::pm_owed_by(board, lead).map(|owed| (owed, MUTE));
                    waits::brief(lead, now, INK, owed)
                }),
            };
            let title = if hub.director { "Director" } else { "TPM" };
            tags.push(Tag {
                at: lead.and_then(|lead| self.spot(&lead.id)).unwrap_or(hub.at),
                name: title.to_owned(),
                under: (!under.is_empty()).then_some((under, ink)),
                more,
                href: lead.map(|lead| session_href(&lead.id)),
                member: lead.map(|lead| (lead.id.clone(), role(lead).color())),
            });
            for island in &hub.islands {
                let first = &members[island.members[0]];
                let Some(at) = self.spot(&first.id) else {
                    continue;
                };
                let status = flow.and_then(|flow| status(flow, island));
                // 名札の字（[`told`]）が無ければ、メッセージから組んだ様子。
                let under = told(&turns, board, first, now)
                    .or_else(|| status.map(|status| spoken(status, now)));
                let task = island.task.as_ref();
                let href = task.map(|key| task::href(key, &island.project, None));
                tags.push(Tag {
                    at,
                    name: island.name.clone(),
                    under,
                    more: None,
                    href: href.or_else(|| Some(session_href(&first.id))),
                    // 島の名札はメンバー 1 人の札ではないので、板にしない（今どおり課題か先頭のメンバーへ）。
                    member: None,
                });
            }
        }
        // HUMAN の横に居る者（Auditor・Managing Editor）。名は宛先の名（無ければセッションの名）、下は島の名札と同じ字（[`told`]）。
        for member in self.plan.beside.iter().map(|n| &members[*n]) {
            let Some(at) = self.spot(&member.id) else {
                continue;
            };
            tags.push(Tag {
                at,
                name: member
                    .address
                    .clone()
                    .unwrap_or_else(|| member.name.clone()),
                under: told(&turns, board, member, now),
                more: None,
                href: Some(session_href(&member.id)),
                member: Some((member.id.clone(), role(member).color())),
            });
        }
        tags
    }

    /// 名札を置く（proposal-12 の案 1「引き出し線と輪」）: 立体を状態の色の細い輪で囲み、輪から同じ色の線で、札を立体の
    /// 斜め上の横に出す。置き場は、前の札・板・どの立体の円・Director の段の灯（`lamps`）とも重ならない所を、右上・左上・
    /// 右・左・下・上の順に選ぶ。どこも立体か灯に掛かるなら、札と板だけを避けた所に薄く出す（どこも札か板に掛かるなら
    /// 描かない）。立体の円に掛からない所が無ければ、先に、立体の芯（半径の半分）を隠さない所を濃いまま選ぶ。指が、押せる字
    /// の上に在れば `true`。
    fn write(
        &self,
        ui: &Ui,
        (painter, view): (&Painter, &View),
        tags: Vec<Tag>,
        (rects, lamps): (&[Rect], &[(Pos2, f32)]),
        (chosen, drawer): (Option<&str>, Option<Rect>),
        (follow, pressed): (&mut Vec<Follow>, &mut Option<String>),
    ) -> (bool, Vec<Rect>) {
        let mut placed = rects.to_vec();
        let mut on = false;
        // 押されたメンバーの印を名札に付けたか（付けなければ、立体から板へ破線を引く）。
        let mut marked = false;
        // 立体の画面の円（真ん中と半径）。
        let solid = |at: Point| {
            let depth = view.depth(at);
            let radius = view.unit(depth) * 20.0 * grow(depth);
            view.place(at).map(|on| (on, radius))
        };
        let solids: Vec<(Pos2, f32)> = tags.iter().filter_map(|tag| solid(tag.at)).collect();
        for tag in tags {
            let Some((at, radius)) = solid(tag.at) else {
                continue;
            };
            let small = FontId::proportional(11.0);
            let name = painter.layout_no_wrap(tag.name.clone(), FontId::proportional(13.0), INK);
            let parts: Vec<(String, Color32)> = [tag.under.clone(), tag.more.clone()]
                .into_iter()
                .flatten()
                .collect();
            let lay = |fade: f32| {
                let lay = |(text, color): &(String, Color32)| {
                    painter.layout_no_wrap(text.clone(), small.clone(), color.gamma_multiply(fade))
                };
                parts.iter().map(lay).collect::<Vec<_>>()
            };
            let lines = lay(1.0);
            let wide = lines
                .iter()
                .map(|text| text.size().x)
                .fold(name.size().x, f32::max);
            let tall = lines.iter().map(|text| text.size().y).sum::<f32>();
            let size = vec2(wide, name.size().y + tall);
            let spots = spots(at, radius, size).map(|rect| {
                // 端では、内へ寄せる。
                let rect = rect.expand2(vec2(5.0, 2.0));
                let over = (rect.right() - view.rect.right()).max(0.0);
                let under = (view.rect.left() - rect.left()).max(0.0);
                rect.translate(vec2(under - over, 0.0))
            });
            let fits = |rect: &Rect| {
                view.rect.contains_rect(*rect)
                    && !placed.iter().any(|other| other.intersects(*rect))
            };
            let open: Vec<Rect> = spots.into_iter().filter(fits).collect();
            let Some((ground, faint)) = pick(&open, &solids, lamps) else {
                continue;
            };
            placed.push(ground);
            // 輪と引き出し線（状態の色。動いている者の緑の輪より細く、離して）。
            let state = tag.under.as_ref().map_or(INK, |(_, color)| *color);
            let fade = if faint { 0.45 } else { 1.0 };
            let stroke = egui::Stroke::new(1.0, state.gamma_multiply(0.85 * fade));
            let ring = radius + 5.0;
            painter.circle_stroke(at, ring, stroke);
            let near = ground.clamp(at);
            let toward = (near - at).normalized();
            if (near - at).length() > ring + 2.0 {
                painter.line_segment([at + toward * ring, near], stroke);
            }
            let mut ink = INK;
            if let Some(href) = &tag.href {
                let id = ui.scope_id().with(("board-tag", &tag.name, href));
                let response = ui.interact(ground, id, Sense::click());
                let role = egui::accesskit::Role::Link;
                response.widget_info(|| WidgetInfo::labeled(role, true, &tag.name));
                match &tag.member {
                    // メンバー 1 人の札: 押すとメンバーの板。Ctrl・Cmd・中のボタンと右クリックは、今どおり時系列の URL。
                    Some((member, _)) => {
                        if response.clicked_with_open_in_background() {
                            follow.push(Follow::Open(href.clone()));
                        } else if response.clicked() {
                            *pressed = Some(member.clone());
                        }
                        link::menu(&response, href, follow);
                    }
                    None => link::act(&response, href, follow),
                }
                if response.hovered() {
                    (ink, on) = (Color32::WHITE, true);
                    ui.set_cursor_icon(CursorIcon::PointingHand);
                }
            }
            ink = ink.gamma_multiply(fade);
            let lines = if faint { lay(fade) } else { lines };
            painter.rect_filled(ground, 4.0, GROUND.gamma_multiply(0.72 * fade));
            if let Some((_, color)) = tag.member.as_ref().filter(|(id, _)| Some(&**id) == chosen) {
                // 押されたメンバーの名札: 縁を役割の色にし、名札から板の左の縁へ淡い破線を引く。
                let edge = egui::Stroke::new(1.5, *color);
                painter.rect_stroke(ground, 4.0, edge, egui::StrokeKind::Outside);
                if let Some(drawer) = drawer {
                    dashed(painter, ground.right_center(), drawer, *color);
                }
                marked = true;
            }
            let inside = ground.shrink2(vec2(5.0, 2.0));
            let center = |width: f32| inside.center().x - width / 2.0;
            let left = center(name.size().x);
            let height = name.size().y;
            painter.galley_with_override_text_color(Pos2::new(left, inside.top()), name, ink);
            let mut top = inside.top() + height;
            for text in lines {
                let at = Pos2::new(center(text.size().x), top);
                top += text.size().y;
                painter.galley(at, text, INK);
            }
        }
        // 名札を持たない者（島の 2 人目など）は、立体から板へ破線だけを引く。
        if let (false, Some(id), Some(drawer)) = (marked, chosen, drawer)
            && let Some(at) = self.spot(id).and_then(|spot| view.place(spot))
        {
            let color = self.members.iter().find(|m| m.id == id);
            let color = color.map_or(INK, |member| role(member).color());
            dashed(painter, at, drawer, color);
        }
        (on, placed)
    }

    /// 段の名（組織の段が在る時だけ）: 段ごとに、いちばん右の輪の右の縁（描く縁。[`Self::edge`]）に。そこが `placed` の字と板か、メンバーの形に
    /// 重なるなら、いちばん左の輪の左の縁、輪の手前の縁の順に試し、どこも重なれば描かない。
    /// 段の名を描き、置いた四角を返す。
    fn tiers(&self, painter: &Painter, view: &View, placed: &[Rect]) -> Vec<Rect> {
        const GAP: f32 = 12.0;
        let mut drawn = Vec::new();
        if !self.plan.hubs.iter().any(|hub| hub.director) {
            return drawn;
        }
        let shapes: Vec<Pos2> = self
            .spots
            .values()
            .chain([&self.plan.person])
            .filter_map(|at| view.place(*at))
            .collect();
        let names = [
            (true, t("board-tier-director")),
            (false, t("board-tier-tpm")),
        ];
        for (director, name) in names {
            let tier = || self.plan.hubs.iter().filter(|hub| hub.director == director);
            let by_x = |a: &&Hub, b: &&Hub| a.at[0].total_cmp(&b.at[0]);
            let (Some(right), Some(left)) = (tier().max_by(by_x), tier().min_by(by_x)) else {
                continue;
            };
            let text = painter.layout_no_wrap(name, FontId::proportional(11.0), MUTE);
            let (right_rim, left_rim) = (self.plate(right).1, self.plate(left).1);
            let edge = |hub: &Hub, [dx, dz]: [f32; 2], align: Align2| {
                let [x, y, z] = self.plate(hub).0;
                let at = view.place([x + dx, y, z + dz])?;
                Some(align.anchor_size(at, text.size()))
            };
            let spots = [
                edge(right, [right_rim + GAP, 0.0], Align2::LEFT_CENTER),
                edge(left, [-left_rim - GAP, 0.0], Align2::RIGHT_CENTER),
                edge(right, [0.0, right_rim + GAP], Align2::CENTER_TOP),
            ];
            let free = |rect: &Rect| {
                let wide = rect.expand(4.0);
                view.rect.contains_rect(*rect)
                    && !placed.iter().any(|other| other.intersects(wide))
                    && !shapes.iter().any(|at| wide.expand(14.0).contains(*at))
            };
            if let Some(rect) = spots.into_iter().flatten().find(free) {
                painter.galley(rect.min, text, MUTE);
                drawn.push(rect);
            }
        }
        drawn
    }

    /// 指の下のメンバー（いちばん近い者）。
    fn hit(&self, view: &View, members: &[Member], at: Pos2) -> Option<usize> {
        let near = members.iter().enumerate().filter_map(|(n, member)| {
            let spot = self.spot(&member.id)?;
            let depth = view.depth(spot);
            let reach = view.unit(depth) * self.rules.radius(member) * grow(depth) + 7.0;
            let far = view.place(spot)?.distance(at);
            (far <= reach).then_some((far, n))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, n)| n)
    }
}

/// `from` から、メンバーの板 `drawer` の左の縁へ、淡い破線を引く（板の縁の上の、`from` にいちばん近い点へ）。
fn dashed(painter: &Painter, from: Pos2, drawer: Rect, color: Color32) {
    let to = Pos2::new(
        drawer.left(),
        from.y.clamp(drawer.top() + 12.0, drawer.bottom() - 12.0),
    );
    if to.x - from.x < 8.0 {
        return;
    }
    let stroke = egui::Stroke::new(1.0, color.gamma_multiply(0.55));
    painter.extend(egui::Shape::dashed_line(&[from, to], stroke, 5.0, 4.0));
}

/// 名札の置き場の候補（字の大きさ `size`、立体の画面の円の真ん中 `at` と半径 `radius`）: 右上・左上（斜め上の横）・右・
/// 左・下・上の順。
fn spots(at: Pos2, radius: f32, size: Vec2) -> [Rect; 6] {
    let gap = radius * 0.75 + 10.0;
    let side = radius + 12.0;
    let drop = radius + 6.0;
    [
        Rect::from_min_size(at + vec2(gap, -gap - size.y), size),
        Rect::from_min_size(at + vec2(-gap - size.x, -gap - size.y), size),
        Rect::from_min_size(at + vec2(side, -size.y / 2.0), size),
        Rect::from_min_size(at + vec2(-side - size.x, -size.y / 2.0), size),
        Rect::from_min_size(at + vec2(-size.x / 2.0, drop), size),
        Rect::from_min_size(at - vec2(size.x / 2.0, drop + size.y), size),
    ]
}

/// 札と板に掛からない候補 `open`（順に）から置き場を選ぶ: 立体の円（`solids`）に掛からない所、無ければ立体の芯
/// （半径の半分）を隠さない所を濃く、それも無ければ初めの候補を薄く（`true`）。灯（`lamps`）は小さいので、2 段目でも
/// 円のまま避ける（半分にすると、灯の半ばが札に隠れる）。
fn pick(open: &[Rect], solids: &[(Pos2, f32)], lamps: &[(Pos2, f32)]) -> Option<(Rect, bool)> {
    let clear = |share: f32| {
        move |rect: &&Rect| {
            let solid = solids.iter().any(|(c, r)| touches(**rect, *c, r * share));
            !solid && !lamps.iter().any(|(c, r)| touches(**rect, *c, *r))
        }
    };
    let found = open
        .iter()
        .find(clear(1.0))
        .or_else(|| open.iter().find(clear(0.5)));
    match found {
        Some(rect) => Some((*rect, false)),
        None => open.first().map(|rect| (*rect, true)),
    }
}

/// 四角が円（真ん中 `center`・半径 `radius`）に掛かるか。
fn touches(rect: Rect, center: Pos2, radius: f32) -> bool {
    rect.distance_sq_to_pos(center) < radius * radius
}

/// メンバーが居ない・読めない時の訳（収める枠 `rect` の中。図が空なら真ん中、前の図が在れば上の端）。
/// 図の見方の行は描かない（印の意味は docs の「画面」に書く。CEO の言葉で消した。roster の t-w6aq）。
fn words(painter: &Painter, rect: Rect, board: &Board, empty: bool) {
    let wide = rect.width() - 24.0;
    let why = match &board.members {
        Section::Ready(members) if members.is_empty() => t("board-nobody"),
        Section::Ready(_) => return,
        Section::Failed(why) => t_with("board-members-unread", [("why", text(why).into())]),
    };
    let why = painter.layout(why, FontId::proportional(13.0), INK, wide);
    let middle = rect.center() - why.size() / 2.0;
    let at = if empty {
        middle
    } else {
        Pos2::new(middle.x, rect.top() + 12.0)
    };
    painter.galley(at, why, INK);
}

/// 目を収める枠: 右と下の板だけを除いた広い枠の大きさのまま、真ん中を左右の板の間（左の板の列も除いた枠）の真ん中へ
/// ずらす。CEO と Director の軸が、班の数に依らず板の間の真ん中に来る（前は広い枠と狭い枠を選び、広い枠では軸が左に寄った。
/// CEO が選んだ proposal-24 の案 2）。ずらした枠が右の板に掛かれば、[`Map::uncover`] が引く。左の板が無ければ、ずれは無い。
fn choose(cover: &Cover<'_>) -> Rect {
    let (wide, narrow) = (cover.lens, cover.narrow);
    wide.translate(vec2(narrow.center().x - wide.center().x, 0.0))
}

/// 描く枠 `rect` の内の、収める枠の余り `at` を、行き先 `to` の余りへ `share`（0〜1）だけ寄せる。寄せた余りと、それを `rect` に
/// 当てた収める枠を返す。
fn ease_inset(at: Option<[Vec2; 2]>, rect: Rect, to: Rect, share: f32) -> ([Vec2; 2], Rect) {
    let goal = [to.min - rect.min, rect.max - to.max];
    let inset = at.map_or(goal, |at| [0, 1].map(|i| at[i] + (goal[i] - at[i]) * share));
    (
        inset,
        Rect::from_min_max(rect.min + inset[0], rect.max - inset[1]),
    )
}

/// 板の所の、ぼかしと地（色の組の値で）。
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn frost(ui: &Ui, rects: &[Rect]) -> crate::scene::Frost {
    let glass = crate::theme::colors(ui).glass;
    crate::scene::Frost {
        rects: rects.to_vec(),
        round: super::cards::ROUND,
        ground: glass.ground,
        opacity: glass.opacity,
        limit: glass.limit,
        floor: glass.light,
    }
}

fn beam(from: Point, to: Point, radius: f32, ink: Ink) -> Beam {
    Beam {
        from,
        radius,
        to,
        dash: 0.0,
        ink,
    }
}

/// 水平な輪（着地の輪）。`sides` 本の棒で描く。
fn ring(scene: &mut Scene, [x, y, z]: Point, radius: f32, sides: usize, ink: Ink) {
    let point = |n: usize| {
        let (sin, cos) = (n as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        [x + radius * cos, y, z + radius * sin]
    };
    let pieces = (0..sides).map(|n| beam(point(n), point(n + 1), 0.8, ink));
    scene.beams.extend(pieces);
}

/// 段の縁の明るい輪の線（前の輪の線より明るく太い。新しい線は引かない。t-nast plan-20）。
fn rim_line(scene: &mut Scene, at: Point, rim: f32) {
    let pieces = circle_points(at, rim, RIM_SIDES);
    let ink = Ink::new(RIM, 1.0, 1.0);
    scene.beams.extend(
        pieces
            .windows(2)
            .map(|pair| beam(pair[0], pair[1], RIM_WIDTH, ink)),
    );
}

/// 段の縁から下へ薄れる厚みの帯: 縁に沿って隙間なく並べた短い縦の棒の面を 2 層（帯の全体を淡く、上の半分を明るく）重ね、
/// 下へ薄れて見せる。輪を重ねないので、真上からは縁の線 1 本だけが見え、横からは段が厚みのある盤に見える（t-nast plan-20）。
fn band(scene: &mut Scene, at: Point, rim: f32) {
    for (depth, opacity) in [(BAND, 0.22), (BAND / 2.0, 0.32)] {
        let ink = Ink::new(RIM, opacity, 1.0);
        let tops = circle_points(at, rim, BAND_SIDES);
        scene.beams.extend(tops.iter().take(BAND_SIDES).map(|top| {
            let foot = [top[0], top[1] - depth, top[2]];
            beam(*top, foot, BAND_WIDTH, ink)
        }));
    }
}

/// 班の輪の島の、床の縁の淡い弧: 島を並べる真ん中 `base` のまわりの、半径 `rim` の、手前を真ん中に `open` の開きの弧。
fn floor_arc(scene: &mut Scene, [x, y, z]: Point, rim: f32, open: f32) {
    let sides = ((RIM_SIDES as f32 * open / std::f32::consts::TAU).ceil() as usize).max(2);
    let point = |n: usize| {
        let angle = open * (n as f32 / sides as f32 - 0.5);
        [x + rim * angle.sin(), y, z + rim * angle.cos()]
    };
    let ink = Ink::new(RIM, 0.45, 1.0);
    let pieces = (0..sides).map(|n| beam(point(n), point(n + 1), RIM_WIDTH * 0.6, ink));
    scene.beams.extend(pieces);
}

/// 水平な円の上の `sides + 1` 点（初めと終わりは同じ点）。
fn circle_points([x, y, z]: Point, radius: f32, sides: usize) -> Vec<Point> {
    (0..=sides)
        .map(|n| {
            let (sin, cos) = (n as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
            [x + radius * cos, y, z + radius * sin]
        })
        .collect()
}

/// 水平の離れ（上下を見ない）。
fn across([ax, _, az]: Point, [bx, _, bz]: Point) -> f32 {
    (ax - bx).hypot(az - bz)
}

/// 答える番の粒と光を止めるか: 動きを減らす時と、道を出している（選んだ）間。
fn hushed(calm: bool, trails: &super::routes::Trails) -> bool {
    calm || trails.picked.is_some()
}

/// 走らせて辿る段の、画面の上の長さの限り（点）。これを越える段は、跡を灯す。
const TRAIL_RUN: f32 = 250.0;

/// 段の番号の字（20 まで丸数字）。
fn numbered(n: usize) -> String {
    match u32::try_from(n) {
        Ok(n @ 1..=20) => {
            char::from_u32(0x2460 + n - 1).map_or_else(|| n.to_string(), String::from)
        }
        _ => format!("({n})"),
    }
}

/// 2 つの色の間（`share` が 1 なら `to`）。
fn lerp_color(from: Color32, to: Color32, share: f32) -> Color32 {
    let [a, b] = [from.to_array(), to.to_array()];
    let mix =
        |i: usize| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * share).round() as u8;
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

/// 弧の、画面の上の長さ。
fn screen_length(view: &View, [from, bend, to]: [Point; 3]) -> f32 {
    const PIECES: usize = 14;
    let points: Vec<Pos2> = (0..=PIECES)
        .filter_map(|n| view.place(curve(from, bend, to, n as f32 / PIECES as f32)))
        .collect();
    points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum()
}

/// 弧の、始めから割合 `upto` までの所。
fn arc_part(
    scene: &mut Scene,
    [from, bend, to]: [Point; 3],
    upto: f32,
    radius: f32,
    ink: Ink,
    dash: f32,
) {
    const PIECES: usize = 14;
    let point = |n: usize| curve(from, bend, to, upto * n as f32 / PIECES as f32);
    let pieces = (0..PIECES).map(|n| Beam {
        dash,
        ..beam(point(n), point(n + 1), radius, ink)
    });
    scene.beams.extend(pieces);
}

/// 答える番の光の、ふくらまない時の大きさ。
const HALO: f32 = 40.0;

/// 弧の割合 `t` の所で、割合 1 あたりに画面の上を進む長さ（点）。目の後ろに抜ける所は 0。
fn screen_pace(view: &View, [from, bend, to]: [Point; 3], t: f32) -> f32 {
    const EPS: f32 = 1e-3;
    let (a, b) = (t.min(1.0 - EPS), t.min(1.0 - EPS) + EPS);
    let place = |t: f32| view.place(curve(from, bend, to, t));
    match (place(a), place(b)) {
        (Some(a), Some(b)) => a.distance(b) / EPS,
        _ => 0.0,
    }
}

/// 上へ弧を描く線の、引く点。`high` は、道のりに対する高さ。
fn arch(from: Point, to: Point, high: f32) -> Point {
    let far: f32 = (0..3).map(|i| (to[i] - from[i]).powi(2)).sum::<f32>();
    let mut bend: Point = std::array::from_fn(|i| (from[i] + to[i]) / 2.0);
    bend[1] += far.sqrt() * high * 2.0;
    bend
}

/// 弧。`dash` が 0 でなければ、その長さごとに切れる破線。
fn arc(scene: &mut Scene, [from, bend, to]: [Point; 3], radius: f32, ink: Ink, dash: f32) {
    const PIECES: usize = 14;
    let point = |n: usize| curve(from, bend, to, n as f32 / PIECES as f32);
    let pieces = (0..PIECES).map(|n| Beam {
        dash,
        ..beam(point(n), point(n + 1), radius, ink)
    });
    scene.beams.extend(pieces);
}

/// 返事待ちの線を画面に写す区間の数。
const LINE_PARTS: usize = 32;

/// 線の当たり: 粒のまわり 14px か、線の 8px の内。線の両端（頼んだ者と答える者の玉・名札の所）は、24px か画面の線の長さの
/// 20% の短い方を外す（短い線でも、真ん中の 60% は残る。粒のまわりは両端でも合う）。合えば、カーソルからの長さ。
fn line_reach(at: Pos2, line: &[Pos2], bead: Pos2) -> Option<f32> {
    let near_bead = bead.distance(at);
    if near_bead <= 14.0 {
        return Some(near_bead);
    }
    let (first, last) = (line.first()?, line.last()?);
    let length: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let cut = (length * 0.2).min(24.0);
    if first.distance(at) < cut || last.distance(at) < cut {
        return None;
    }
    let near = line
        .windows(2)
        .map(|w| segment(at, w[0], w[1]))
        .fold(f32::MAX, f32::min);
    (near <= 8.0).then_some(near)
}

/// 点 `at` と線分 `a`〜`b` の間の長さ。
fn segment(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let share = ((at - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * share).distance(at)
}

/// 押した後に留める線: 線を押せばその線（留めた線をもう 1 度押せば外す）、何も無い所を押せば外す。メンバー・跡・名札を押した
/// 時（`other`）は今のまま。
fn pinned(pin: Option<String>, line: Option<&str>, other: bool) -> Option<String> {
    match line {
        Some(id) if pin.as_deref() == Some(id) => None,
        Some(id) => Some(id.to_owned()),
        None if other => pin,
        None => None,
    }
}

/// 線の札の字と行き先。本文は持たない（頼みの記録の本文を読まない。題は左の一覧に出ている物と同じ）。
#[derive(Debug, PartialEq)]
struct CardText {
    /// 頭: 光の尾の札と同じ英字（日英の画面とも。CEO の決め、t-nast confirm-7 の項目 2）。
    head: String,
    key: String,
    title: Option<String>,
    way: String,
    waited: String,
    same: Option<String>,
    /// 「開く」の行き先（左の一覧のその行と同じ）と、「左の一覧で見る」で送る行の id。
    href: String,
    row: String,
}

/// 頼み `turn`（課題 `task` の）の札。`director` は Director の段が在るか（CEO への確認は Director が受ける）。
fn card_text(
    board: &Board,
    task: &lightboard_core::board::Task,
    turn: &Turn,
    now: i64,
    director: bool,
) -> CardText {
    let page = turns::page_of(board, task, turn);
    let from = super::plan::called(&turn.from).to_owned();
    let way = if turn.answerer == Answerer::Pm && director {
        t_with("board-bead-via", [("from", from.into())])
    } else {
        let to = match turn.answerer {
            Answerer::Pm => t("board-bead-to-pm"),
            Answerer::Review => t("board-bead-to-review"),
            Answerer::Tpm => t("board-bead-to-tpm"),
            Answerer::OtherTpm => t("board-bead-to-other-tpm"),
            Answerer::Director => t("board-bead-to-director"),
        };
        t_with("board-bead-way", [("from", from.into()), ("to", to.into())])
    };
    let waited = t_with(
        "board-bead-waited",
        [
            ("lasted", lasted(now - turn.since).into()),
            ("since", clock::short(turn.since).into()),
        ],
    );
    // 同じ者から同じ答える者への頼みは、弧が重なる。
    let same = turns::all(board)
        .filter(|other| other.from_id == turn.from_id && other.answerer == turn.answerer)
        .count();
    let same = (same > 1).then(|| t_with("board-bead-same", [("count", (same - 1).into())]));
    CardText {
        head: comet(&turn.heading),
        key: task.key.clone(),
        title: page.map(|page| page.title.clone()),
        way,
        waited,
        same,
        href: match page {
            Some(page) => super::lists::page_href(&page.path),
            None => task::href(&task.key, &task.project, Some(&turn.id)),
        },
        row: page.map_or_else(|| turn.id.clone(), |page| page.path.clone()),
    }
}

/// 引き線のまわりで、札を残す幅（片側）。
const LEAD_REACH: f32 = 10.0;

/// カーソル `at` が線の札 `card` の上か、粒から札への引き線 `lead` の近くに居るか（その間は札を残し、図の物を拾わない）。
fn on_card(at: Pos2, card: Option<Rect>, lead: Option<(Pos2, Pos2)>) -> bool {
    let on_lead = lead.is_some_and(|(from, to)| {
        let way = to - from;
        let share = ((at - from).dot(way) / way.length_sq().max(1.0)).clamp(0.0, 1.0);
        (from + way * share).distance(at) <= LEAD_REACH
    });
    card.is_some_and(|card| card.contains(at)) || on_lead
}

/// 線の札の置き場: 粒 `bead` のまわりの 6 か所（名札の置き場と同じ順）から、描く枠 `frame` の内で、板と名札（`avoid`）に
/// 掛からない所。どこも掛かるなら、粒から札の高さ 1 つ分・2 つ分（と間 8）離した 6 か所も同じ順に試す（混んだ所で、名札に重ねない。
/// t-nast brief-178 の (c)）。それでも無ければ、近い 6 か所のうち掛かる数のいちばん少ない所（札はその上に乗る）。
/// 返す 2 つ目は、離した輪から選んだか（その時だけ、粒から引き線を引く）。
fn card_spot(bead: Pos2, size: Vec2, avoid: &[Rect], frame: Rect) -> (Rect, bool) {
    let fit = |rect: Rect| {
        let shift = vec2(
            (frame.left() - rect.left()).max(0.0) + (frame.right() - rect.right()).min(0.0),
            (frame.top() - rect.top()).max(0.0) + (frame.bottom() - rect.bottom()).min(0.0),
        );
        rect.translate(shift)
    };
    let hits = |rect: &Rect| avoid.iter().filter(|other| other.intersects(*rect)).count();
    let rings = [0.0, 1.0, 2.0].map(|far| spots(bead, 10.0 + (size.y + 8.0) * far, size).map(fit));
    let free = rings.iter().enumerate().find_map(|(ring, spots)| {
        let rect = spots.iter().find(|rect| hits(rect) == 0)?;
        Some((*rect, ring > 0))
    });
    free.or_else(|| {
        let rect = rings[0].iter().min_by_key(|rect| hits(rect))?;
        Some((*rect, false))
    })
    .unwrap_or_else(|| (Rect::from_min_size(bead, size), false))
}

/// 飛ぶ光の札 `rect` が、先に置いた札 `placed` のどれとも重ならないか（間を 4px 空ける）。
fn clear_of(rect: Rect, placed: &[Rect]) -> bool {
    !placed
        .iter()
        .any(|other| other.intersects(rect.expand(4.0)))
}

/// ゆっくり出て、ゆっくり着く。
fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// 持ち手の色（図の地は、いつも暗い）。
fn held_by(holder: Holder) -> Color32 {
    match holder {
        Holder::Pm => Role::Human.color(),
        Holder::Tpm => Role::Tpm.color(),
        Holder::Staff => Role::StaffEngineer.color(),
        Holder::Member => MUTE,
    }
}

/// 値を引く時の事実（今の答えから）。
fn facts<'a>(board: &'a Board, turns: &'a [&'a Turn], tints: &'a Tints) -> Facts<'a> {
    Facts {
        turns,
        now: board.now,
        flow: board.messages.ready(),
        tints,
    }
}

fn status<'a>(flow: &'a Flow, island: &Island) -> Option<&'a Status> {
    let key = island.task.as_ref()?;
    let own =
        |task: &&lightboard_core::board::Task| task.key == *key && task.project == island.project;
    flow.tasks.iter().find(own).map(|task| &task.status)
}

/// 名札の下の字: 自分の頼みの答えを待っていれば、それを（いちばん古い物）。控えなら灰の字。ほかは、メンバーが自分で言う待ち。
fn told(turns: &[&Turn], board: &Board, member: &Member, now: i64) -> Option<(String, Color32)> {
    if let Some(turn) = turns::asking(turns.iter().copied(), member) {
        let text = t_with(
            "board-asking",
            [
                ("heading", kind(&turn.heading).into()),
                ("lasted", lasted(now - turn.since).into()),
            ],
        );
        Some((text, turns::color(turn.answerer)))
    } else if turns::is_standby(board, member) {
        Some((t("board-standby-short"), MUTE))
    } else {
        waits::brief(member, now, INK, None)
    }
}

/// 課題の様子の字と色。
fn spoken(status: &Status, now: i64) -> (String, Color32) {
    match status {
        Status::Waiting(waiting) => {
            let since = lasted(now - waiting.since);
            let text = match waiting.holder {
                Holder::Member => t_with("board-working", [("lasted", since.into())]),
                _ => format!("{} {since}", status_name(status)),
            };
            (text, held_by(waiting.holder))
        }
        Status::Idle | Status::Done => (status_name(status), MUTE),
    }
}

/// `id` のメンバー宛ての、まだ届いていない数。
fn late(flow: &Flow, id: &str) -> usize {
    let own = |hop: &&Hop| hop.to_id.as_deref() == Some(id);
    flow.undelivered.iter().filter(own).count()
}

pub(super) fn session_href(id: &str) -> String {
    href(&PageScreen::Network, "session", id)
}

/// メンバーの説明。
pub(super) fn about(member: &Member, flow: Option<&Flow>, now: i64) -> Vec<String> {
    let mut lines = vec![member.name.clone(), describe::role(role(member))];
    let model = member.model.as_deref().map(describe::model);
    let setting: Vec<&str> = model.into_iter().chain(member.effort.as_deref()).collect();
    if !setting.is_empty() {
        lines.push(setting.join("・"));
    }
    let since = clock::short(member.since);
    lines.push(t_with("board-since", [("since", since.into())]));
    // 許し待ちは、印と、頭を外した字を並べる。
    lines.extend(member.wait.as_ref().and_then(waits::permit));
    lines.extend(member.wait.as_ref().map(waits::words));
    lines.push(waits::still(member, now));
    let late = flow.map_or(0, |flow| late(flow, &member.id));
    if late > 0 {
        lines.push(t_with("board-late", [("count", late.into())]));
    }
    lines
}

#[cfg(test)]
mod tests {
    use egui::{pos2, vec2};
    use lightboard_core::board::{Task as BoardTask, Wait, WaitKind};
    use lightboard_core::org::Tier;
    use lightboard_core::tasks::Status;

    use super::super::plan::{plan, size};
    use super::super::rules::{Item, Slot, tint};
    use super::*;

    #[test]
    fn 色を_model_で決めると_飛ぶメッセージと道の色も_立体の色になり_既定では役割の色() {
        let (mut members, board) = scene_board(Vec::new());
        members[1].model = Some("claude-x".to_owned());
        let hop = Hop {
            project: "w-garden".to_owned(),
            id: "m1".to_owned(),
            task: None,
            heading: "done".to_owned(),
            from: "APP-1".to_owned(),
            to: "tpm".to_owned(),
            from_id: Some("swe".to_owned()),
            to_id: None,
            head: String::new(),
            sent_at: NOW,
            waiting: false,
        };
        let route = Route {
            id: "m1".to_owned(),
            project: "w-garden".to_owned(),
            key: None,
            steps: Vec::new(),
            holder: Some(End {
                name: "APP-1".to_owned(),
                project: "w-garden".to_owned(),
                pm: false,
                id: Some("swe".to_owned()),
            }),
            last: NOW,
            old: false,
        };
        let turns = [];
        let facts = facts(&board, &turns, Tints::empty());
        let mut map = Map::default();
        map.renew(&members, Vec::new(), &[]);
        let role = Role::SoftwareEngineer.color();
        assert_eq!(map.sender(&hop, (&members, &facts)), role);
        assert_eq!(map.route_color(&route, (&members, &facts)), role);
        map.rule(Rules::STANDARD.with(Slot::Color, Item::Model), &board);
        assert_eq!(map.sender(&hop, (&members, &facts)), tint("claude-x"));
        assert_eq!(
            map.route_color(&route, (&members, &facts)),
            tint("claude-x")
        );
    }

    #[test]
    fn 飛ぶ光の札は_先に置いた札と重なれば出さず_離れていれば出す() {
        let first = Rect::from_min_size(pos2(100.0, 100.0), vec2(40.0, 16.0));
        let near = first.translate(vec2(20.0, 6.0));
        let touching = first.translate(vec2(42.0, 0.0));
        let far = first.translate(vec2(80.0, 0.0));
        assert!(clear_of(first, &[]));
        assert!(!clear_of(near, &[first]));
        assert!(
            !clear_of(touching, &[first]),
            "4px より近ければ重なりと見る"
        );
        assert!(clear_of(far, &[first]));
        assert!(!clear_of(far, &[first, far.translate(vec2(10.0, 0.0))]));
    }

    #[test]
    fn 名札の置き場は_斜め上の横から試し_立体の円に掛かる所を見分ける() {
        let at = pos2(500.0, 400.0);
        let size = vec2(80.0, 30.0);
        let spots = spots(at, 20.0, size);
        // 1 つ目は右上、2 つ目は左上（どちらも立体より上で、立体の円に掛からない）。
        assert!(spots[0].left() > at.x && spots[0].bottom() < at.y);
        assert!(spots[1].right() < at.x && spots[1].bottom() < at.y);
        for rect in &spots {
            assert!(!touches(*rect, at, 20.0), "{rect:?}");
        }
        // 隣の立体（右上に在る）には掛かる。
        assert!(touches(spots[0], pos2(560.0, 360.0), 20.0));
    }

    #[test]
    fn 名札は立体を避け_避けられなければ芯を隠さない所を濃く_それも無ければ薄く() {
        let a = Rect::from_min_size(pos2(0.0, 0.0), vec2(40.0, 20.0));
        let b = Rect::from_min_size(pos2(100.0, 0.0), vec2(40.0, 20.0));
        // b だけが立体に掛からない。
        assert_eq!(
            pick(&[a, b], &[(pos2(20.0, 30.0), 15.0)], &[]),
            Some((b, false))
        );
        // どちらも縁に掛かるが、b は芯（半径の半分）を隠さない。
        let solids = [(pos2(20.0, 10.0), 20.0), (pos2(120.0, 32.0), 20.0)];
        assert_eq!(pick(&[a, b], &solids, &[]), Some((b, false)));
        // 灯は 2 段目でも円のまま避ける（b の縁の灯で、b は芯の段でも選ばれず、薄い a になる）。
        let lamp = [(pos2(120.0, 26.0), 8.0)];
        assert_eq!(pick(&[a, b], &solids, &lamp), Some((a, true)));
        // どちらも芯を隠すなら、初めの候補を薄く。
        let solids = [(pos2(20.0, 10.0), 20.0), (pos2(120.0, 10.0), 20.0)];
        assert_eq!(pick(&[a, b], &solids, &[]), Some((a, true)));
        assert_eq!(pick(&[], &solids, &[]), None);
    }

    const NOW: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;

    fn member(
        id: &str,
        role: &str,
        project: &str,
        task: Option<&str>,
        wait: Option<WaitKind>,
    ) -> Member {
        let address = match (role, task) {
            ("tpm", _) => "tpm".to_owned(),
            (_, Some(task)) => task.to_owned(),
            _ => id.to_owned(),
        };
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some(role.to_owned()),
            project: Some(project.to_owned()),
            task: task.map(str::to_owned),
            address: Some(address),
            org: None,
            lead: (role != "tpm").then(|| format!("{project}-tpm")),
            tier: None,
            model: None,
            effort: None,
            since: NOW - 60 * MINUTE,
            active: None,
            wait: wait.map(|kind| Wait {
                kind,
                text: None,
                hand: false,
                changed: NOW - 3 * MINUTE,
                skewed: false,
            }),
            still: None,
            pace: Pace::Quiet,
        }
    }

    fn turn(
        id: &str,
        answerer: Answerer,
        from: &str,
        to: Option<&str>,
        to_project: Option<&str>,
    ) -> Turn {
        Turn {
            id: id.to_owned(),
            heading: if answerer == Answerer::OtherTpm {
                "ask-other-tpm"
            } else {
                "ask-tpm"
            }
            .to_owned(),
            answerer,
            since: NOW - 5 * MINUTE,
            from: String::new(),
            to: String::new(),
            from_id: Some(from.to_owned()),
            to_id: to.map(str::to_owned),
            to_project: to_project.map(str::to_owned),
        }
    }

    /// project 2 つ（w-garden・w-orchard）の現況。`turns` は w-garden の課題 APP-1 の番。
    fn scene_board(turns: Vec<Turn>) -> (Vec<Member>, Board) {
        let members = vec![
            member("w-garden-tpm", "tpm", "w-garden", None, None),
            member(
                "swe",
                "software-engineer",
                "w-garden",
                Some("APP-1"),
                Some(WaitKind::Work),
            ),
            member(
                "idle",
                "software-engineer",
                "w-garden",
                Some("APP-2"),
                Some(WaitKind::Tpm),
            ),
            member("w-orchard-tpm", "tpm", "w-orchard", None, None),
        ];
        let task = BoardTask {
            project: "w-garden".to_owned(),
            key: "APP-1".to_owned(),
            status: Status::Idle,
            turns,
        };
        let board = Board {
            now: NOW,
            members: Section::Ready(members.clone()),
            messages: Section::Ready(Flow {
                tasks: vec![task],
                ..Flow::default()
            }),
            pages: Section::Ready(Default::default()),
            ci: None,
            work: Section::Ready(Default::default()),
        };
        (members, board)
    }

    fn drawn(members: &[Member], board: &Board) -> (Map, Scene) {
        let mut map = Map::default();
        let turns: Vec<&Turn> = turns::all(board).collect();
        map.renew(members, Vec::new(), &turns);
        map.settle(members, 0.0, true);
        let scene = map.scene(members, board, 0.0);
        (map, scene)
    }

    /// `at` に置いた光（答える番の光の大きさの物）の数。
    fn glows(scene: &Scene, at: Point) -> usize {
        let marks = scene.marks.iter();
        marks
            .filter(|mark| mark.at == at && mark.radius == 40.0)
            .count()
    }

    /// CEO の点に端を持つ線の数。
    fn to_person(map: &Map, scene: &Scene) -> usize {
        let person = map.plan.person;
        let beams = scene.beams.iter();
        beams.filter(|b| b.from == person || b.to == person).count()
    }

    #[test]
    fn ceo_へ線を引くのは上の居ない者だけ_組織の段では_director_と_auditor() {
        crate::i18n::set(crate::Lang::Ja);
        // 組織の段が無い時: 輪の TPM がみな CEO へ。
        let (members, board) = scene_board(Vec::new());
        let (map, scene) = drawn(&members, &board);
        assert_eq!(to_person(&map, &scene), 2);
        // 組織の段が在る時: Director と Auditor だけが CEO と結ぶ。ほかの TPM は Director へ。
        let mut members = members;
        for tpm in members
            .iter_mut()
            .filter(|m| m.role.as_deref() == Some("tpm"))
        {
            tpm.lead = Some("w-hq-tpm".to_owned());
        }
        let mut boss = member("w-hq-tpm", "tpm", "w-hq", None, None);
        boss.tier = Some(Tier::Director);
        let mut audit = member("audit", "auditor", "w-garden", None, None);
        audit.lead = None;
        audit.tier = Some(Tier::BesideCeo);
        members.extend([boss, audit]);
        let board = Board {
            members: Section::Ready(members.clone()),
            ..board
        };
        let (map, scene) = drawn(&members, &board);
        assert_eq!(to_person(&map, &scene), 2);
        let boss = map.spot("w-hq-tpm").unwrap();
        let garden = map.spot("w-garden-tpm").unwrap();
        let ends = |a: Point, b: Point| {
            scene
                .beams
                .iter()
                .any(|beam| (beam.from, beam.to) == (a, b) || (beam.from, beam.to) == (b, a))
        };
        assert!(ends(boss, map.plan.person));
        assert!(ends(boss, garden));
        assert!(!ends(garden, map.plan.person));
    }

    /// 組織の段の在る絵（Director の輪が真ん中の上に在る）。
    fn org_board() -> (Vec<Member>, Board) {
        let (mut members, board) = scene_board(Vec::new());
        for tpm in members
            .iter_mut()
            .filter(|m| m.role.as_deref() == Some("tpm"))
        {
            tpm.lead = Some("w-hq-tpm".to_owned());
        }
        let mut boss = member("w-hq-tpm", "tpm", "w-hq", None, None);
        boss.tier = Some(Tier::Director);
        members.push(boss);
        let board = Board {
            members: Section::Ready(members.clone()),
            ..board
        };
        (members, board)
    }

    /// 床への垂線の、上と下の端。
    fn drops(scene: &Scene) -> Vec<(Point, Point)> {
        let drops = scene.beams.iter().filter(|beam| beam.dash == DROP);
        drops.map(|beam| (beam.from, beam.to)).collect()
    }

    #[test]
    fn 床は_1_枚で_板と影は低い高さから並び_同じ高さでは影が後() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = org_board();
        let (map, scene) = drawn(&members, &board);
        let grids = scene
            .patches
            .iter()
            .filter(|p| matches!(p.ground(), Ground::Grid(_)));
        assert_eq!(grids.count(), 1);
        assert!(matches!(scene.patches[0].ground(), Ground::Grid(_)));
        let plates = scene.patches.iter().filter(|p| p.ground() == Ground::Plate);
        assert_eq!(plates.count(), map.plan.hubs.len());
        let order: Vec<(f32, bool)> = scene
            .patches
            .iter()
            .map(|p| (p.at[1], matches!(p.ground(), Ground::Shadow(_))))
            .collect();
        for pair in order.windows(2) {
            let ((y0, shade0), (y1, shade1)) = (pair[0], pair[1]);
            assert!(y0 <= y1, "高い板の後に低い板: {order:?}");
            assert!(y0 < y1 || shade1 || !shade0, "影の後に板: {order:?}");
        }
        // 床より上の板（班の TPM の層と Director の段）の影と、CEO の影も在る。
        let shadows = scene
            .patches
            .iter()
            .filter(|p| matches!(p.ground(), Ground::Shadow(_)));
        assert_eq!(shadows.count(), members.len() + map.plan.hubs.len() + 1);
        // 段の板の影は、立体の影と違って遠くでも大きくしない（grow しない）。影は板ごとに、自分の板の半径と高さで決まる:
        // 板の半径 × 0.7 × (1 + 床からの高さ / 300)（高い段ほど広く淡く）。右の手前へ SLANT だけずれる。
        let cast: Vec<&Patch> = scene
            .patches
            .iter()
            .filter(|p| p.ground() == Ground::Shadow(false))
            .collect();
        assert_eq!(cast.len(), map.plan.hubs.len());
        for hub in &map.plan.hubs {
            let ([x, y, z], radius) = map.plate(hub);
            let r = radius * 0.7 * (1.0 + (y - 1.0) / 300.0);
            let found = cast.iter().find(|c| {
                (c.at[0] - (x + r * SLANT)).abs() < 0.01 && (c.at[2] - (z + r * SLANT)).abs() < 0.01
            });
            let found = found.unwrap_or_else(|| panic!("{} の影が無い: {cast:?}", hub.project));
            assert!(
                (found.radius - r).abs() < 0.01,
                "{} {} {r}",
                hub.project,
                found.radius
            );
        }
        // 床は 0。
        assert_eq!(scene.patches[0].at[1], 0.0);
    }

    #[test]
    fn 垂線は_真下に物の無い上の物から床へ引き_真下に物が在れば引かない() {
        crate::i18n::set(crate::Lang::Ja);
        // 組織の段が無く輪が 2 つ: CEO の真下（扇の要）には誰も居ないので、CEO から床へ。班の TPM の輪は、島が真下から
        // 離れて並ぶので、島が居ても引く。
        let (members, board) = scene_board(Vec::new());
        let (map, scene) = drawn(&members, &board);
        let [x, _, z] = map.plan.person;
        let found = drops(&scene);
        assert_eq!(found.len(), 1 + map.plan.hubs.len(), "{found:?}");
        let ceo = found
            .iter()
            .find(|(_, to)| (to[0], to[2]) == (x, z))
            .unwrap();
        assert_eq!(ceo.1[1], 0.0);
        assert!(
            ceo.0[1] < map.plan.person[1],
            "CEO の点から引くと、CEO へ結ぶ線に数えられる"
        );
        for hub in &map.plan.hubs {
            assert!(
                found.iter().any(|(_, to)| *to == hub.base),
                "{}",
                hub.project
            );
        }
        // 組織の段: CEO の真下は Director（線がもう縦に通る）なので、CEO からは引かず、Director の段と班の輪から引く。
        let (members, board) = org_board();
        let (map, scene) = drawn(&members, &board);
        let boss = map.spot("w-hq-tpm").unwrap();
        let found = drops(&scene);
        assert_eq!(found.len(), map.plan.hubs.len(), "{found:?}");
        assert!(
            found
                .iter()
                .any(|(_, to)| (to[0], to[2]) == (boss[0], boss[2]))
        );
        // 輪が 1 つで、TPM の真下に人が居れば引かない（班の輪は CEO の真下でなく手前に在り、CEO の垂線は引く）。
        let alone: Vec<Member> = members
            .iter()
            .filter(|m| m.project.as_deref() == Some("w-garden"))
            .cloned()
            .map(|mut m| {
                m.lead = None;
                m
            })
            .collect();
        let board = Board {
            members: Section::Ready(alone.clone()),
            ..board
        };
        let (map, scene) = drawn(&alone, &board);
        assert_eq!(drops(&scene).len(), 2);
        let mut under = alone.clone();
        let mut swe = member(
            "w-garden-under",
            "software-engineer",
            "w-garden",
            None,
            None,
        );
        swe.address = Some("w-garden-under".to_owned());
        under.push(swe);
        let mut map = map;
        map.renew(&under, Vec::new(), &[]);
        map.settle(&under, 0.0, true);
        let hub = map.plan.hubs[0].clone();
        map.spots.insert("w-garden-under".to_owned(), hub.base);
        let board = Board {
            members: Section::Ready(under.clone()),
            ..board
        };
        let scene = map.scene(&under, &board, 0.0);
        assert!(drops(&scene).iter().all(|(_, to)| *to != hub.base));
    }

    #[test]
    fn ceo_の横の_auditor_の名札も_島の名札と同じく答えを待つ物を出す() {
        crate::i18n::set(crate::Lang::Ja);
        let (mut members, board) = scene_board(vec![turn("q9", Answerer::Pm, "audit", None, None)]);
        let mut audit = member("audit", "auditor", "w-garden", None, None);
        audit.lead = None;
        audit.tier = Some(Tier::BesideCeo);
        members.push(audit);
        let board = Board {
            members: Section::Ready(members.clone()),
            ..board
        };
        let (map, _) = drawn(&members, &board);
        let tags = map.tags(&members, board.messages.ready(), &board, NOW);
        let tag = tags.iter().find(|tag| tag.name == "audit").unwrap();
        assert_eq!(map.spot("audit"), Some(tag.at));
        let under = tag.under.clone().map(|u| u.0);
        assert_eq!(under.as_deref(), Some("答えを待つ: TPM に相談・5 分"));
    }

    #[test]
    fn 答える番の在る者だけが光り_番の無い時は光らない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, quiet) = scene_board(Vec::new());
        let (map, scene) = drawn(&members, &quiet);
        let tpm = map.spot("w-garden-tpm").unwrap();
        assert_eq!(glows(&scene, tpm), 0);
        let asked = vec![turn("q1", Answerer::Tpm, "swe", Some("w-garden-tpm"), None)];
        let (_, busy) = scene_board(asked);
        let (_, scene) = drawn(&members, &busy);
        assert_eq!(glows(&scene, tpm), 1);
        let far = map.spot("w-orchard-tpm").unwrap();
        assert_eq!(glows(&scene, far), 0);
    }

    #[test]
    fn ほかの_project_の_tpm_への問いは_宛先が分かる時だけ破線で結び_分からなければ線を引かない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, known) = scene_board(vec![turn(
            "q1",
            Answerer::OtherTpm,
            "w-garden-tpm",
            Some("w-orchard-tpm"),
            Some("w-orchard"),
        )]);
        let (_, scene) = drawn(&members, &known);
        let dashed = scene.beams.iter().filter(|beam| beam.dash > 0.0).count();
        assert!(dashed > 0);
        let (_, unknown) = scene_board(vec![turn(
            "q1",
            Answerer::OtherTpm,
            "w-garden-tpm",
            None,
            None,
        )]);
        let (_, scene) = drawn(&members, &unknown);
        // 床への垂線（破線の 1 節が DROP）は数えない。
        let dashed = scene
            .beams
            .iter()
            .filter(|beam| beam.dash > 0.0 && beam.dash != DROP);
        assert_eq!(dashed.count(), 0);
    }

    #[test]
    fn メッセージを読み切れていない時は_控えにしない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, mut board) = scene_board(Vec::new());
        let idle = &members[2];
        assert!(turns::is_standby(&board, idle));
        if let Section::Ready(flow) = &mut board.messages {
            flow.partial = true;
        }
        assert!(!turns::is_standby(&board, idle));
        assert!(turns::standby(&board).is_none());
        // 手を動かしている者も、控えにしない。
        let (_, ready) = scene_board(Vec::new());
        let mut busy = idle.clone();
        busy.pace = Pace::Busy;
        assert!(!turns::is_standby(&ready, &busy));
        board.messages = Section::Failed(lightboard_core::text::Text::new("upstream-unreachable"));
        assert!(!turns::is_standby(&board, idle));
        let (map, _) = drawn(&members, &board);
        let tags = map.tags(&members, board.messages.ready(), &board, NOW);
        let tag = tags.iter().find(|tag| tag.name == "APP-2").unwrap();
        assert_ne!(
            tag.under.as_ref().map(|u| u.0.as_str()),
            Some("控え・次の依頼まで")
        );
    }

    #[test]
    fn 粒は線_1_本に_1_つで_目を動かしても_1_枚の間に_60px_毎秒より大きく動かない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = scene_board(vec![
            turn("q1", Answerer::Tpm, "swe", Some("w-garden-tpm"), None),
            turn(
                "q2",
                Answerer::OtherTpm,
                "w-garden-tpm",
                Some("w-orchard-tpm"),
                Some("w-orchard"),
            ),
        ]);
        let (mut map, scene) = drawn(&members, &board);
        assert_eq!(scene.sparks.len(), 2);
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 800.0));
        let camera = map.fitted(rect.aspect_ratio());
        let turn = &board.messages.ready().unwrap().tasks[0].turns[0];
        let [from, to] = map.turn_ends(turn).unwrap();
        let bend = arch(from, to, 0.18);
        let at = |map: &Map, view: &View| {
            let phase = map.beads[&turn.id];
            view.place(curve(from, bend, to, phase)).unwrap()
        };
        let dt = 0.1;
        for step in 0..30 {
            // 目を寄せたり引いたりしながら進める（速さは毎回替わる）。
            let mut moved = camera;
            moved.zoom(1.0 + 0.04 * step as f32);
            let next = moved.view(rect);
            let before = map.beads.get(&turn.id).map(|_| at(&map, &next));
            map.advance(&board, &next, dt);
            if let Some(before) = before {
                let far = at(&map, &next).distance(before);
                // 弧の始めに戻る 1 回は、跳びでなく 1 周の終わり。
                if map.beads[&turn.id] > 0.05 {
                    assert!(far <= BEAD * dt + 0.5, "{step}: {far}");
                }
            }
        }
    }

    #[test]
    fn 動きを減らす時は_粒を進めず_光もふくらませない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = scene_board(vec![turn(
            "q1",
            Answerer::Tpm,
            "swe",
            Some("w-garden-tpm"),
            None,
        )]);
        let (mut map, _) = drawn(&members, &board);
        map.still = true;
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1400.0, 800.0));
        let view = map.fitted(rect.aspect_ratio()).view(rect);
        map.advance(&board, &view, 0.1);
        let at = map.beads["q1"];
        map.advance(&board, &view, 0.5);
        assert_eq!(map.beads["q1"], at);
        assert_eq!(map.halo(0.3), map.halo(1.7));
        map.still = false;
        assert_ne!(map.halo(0.3), map.halo(1.0));
    }

    #[test]
    fn 名札は_待つ者に何を待つか_答える者に番の数_控えに灰の字_tpm_に自分の待ちを出す() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = scene_board(vec![
            turn("q1", Answerer::Tpm, "swe", Some("w-garden-tpm"), None),
            turn(
                "q2",
                Answerer::OtherTpm,
                "w-garden-tpm",
                Some("w-orchard-tpm"),
                Some("w-orchard"),
            ),
        ]);
        let (map, _) = drawn(&members, &board);
        let flow = board.messages.ready();
        let tags = map.tags(&members, flow, &board, NOW);
        let under = |name: &str, at: Option<&str>| {
            let tag = tags
                .iter()
                .find(|tag| tag.name == name && at.is_none_or(|at| map.spot(at) == Some(tag.at)));
            let tag = tag.unwrap_or_else(|| panic!("{name} の名札が無い"));
            (
                tag.under.clone().map(|u| u.0),
                tag.more.clone().map(|m| m.0),
            )
        };
        assert_eq!(
            under("APP-1", None).0.as_deref(),
            Some("答えを待つ: TPM に相談・5 分")
        );
        assert_eq!(
            under("APP-2", None).0.as_deref(),
            Some("控え・次の依頼まで")
        );
        let (tpm, asking) = under("TPM", Some("w-garden-tpm"));
        assert_eq!(tpm.as_deref(), Some("w-garden・依頼 1"));
        assert_eq!(
            asking.as_deref(),
            Some("待つ → TPM w-orchard: ほかの TPM に頼む・5 分")
        );
        // ほかの project の TPM メンバーも、答える番を持つ。
        let far = under("TPM", Some("w-orchard-tpm")).0;
        assert_eq!(far.as_deref(), Some("w-orchard・依頼 1"));
        // 答える番の無い TPM は、project の名だけ。
        let (_, quiet) = scene_board(Vec::new());
        let tags = map.tags(&members, quiet.messages.ready(), &quiet, NOW);
        let tpm = tags.iter().find(|tag| tag.name == "TPM").unwrap();
        assert!(
            matches!(&tpm.under, Some((text, _)) if text.starts_with("w-") && !text.contains("依頼"))
        );
    }

    #[test]
    fn ceo_の名札は_確認の数を出し_無い時は出さない() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = scene_board(vec![turn("q9", Answerer::Pm, "swe", None, None)]);
        let (map, _) = drawn(&members, &board);
        let tags = map.tags(&members, board.messages.ready(), &board, NOW);
        let ceo = tags.iter().find(|tag| tag.name == "HUMAN").unwrap();
        assert_eq!(ceo.under.as_ref().map(|u| u.0.as_str()), Some("確認 1"));
        let (_, quiet) = scene_board(Vec::new());
        let tags = map.tags(&members, quiet.messages.ready(), &quiet, NOW);
        let ceo = tags.iter().find(|tag| tag.name == "HUMAN").unwrap();
        assert!(ceo.under.is_none());
    }

    /// 道 `id`: swe → w-garden-tpm → w-orchard-tpm の 2 段（`age` は分）。
    fn walked(id: &str, age: i64) -> Route {
        let end = |id: &str, project: &str, name: &str| End {
            name: name.to_owned(),
            project: project.to_owned(),
            pm: false,
            id: Some(id.to_owned()),
        };
        let step = |n: usize, from: End, to: End| Step {
            id: format!("{id}-{n}"),
            heading: "ask-tpm".to_owned(),
            from,
            to,
            at: NOW - age * MINUTE,
            held: Some(MINUTE),
            estimated: n == 1,
            dotted: false,
        };
        let swe = end("swe", "w-garden", "APP-1");
        let tpm = end("w-garden-tpm", "w-garden", "tpm");
        let far = end("w-orchard-tpm", "w-orchard", "tpm");
        Route {
            id: id.to_owned(),
            project: "w-garden".to_owned(),
            key: Some("APP-1".to_owned()),
            steps: vec![step(0, swe, tpm.clone()), step(1, tpm, far)],
            holder: None,
            last: NOW - age * MINUTE,
            old: false,
        }
    }

    fn view_of(map: &Map, size: Vec2) -> View {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), size);
        map.fitted(rect.aspect_ratio()).view(rect)
    }

    #[test]
    fn 看板のモデルは_全体の目に入り_札は看板のモデルに重ならない() {
        let (_, board) = scene_board(Vec::new());
        for teams in [1, 2, 3, 8] {
            let members: Vec<Member> = (0..teams)
                .flat_map(|n| {
                    let project = format!("p{n}");
                    let tpm = member(&format!("{project}-tpm"), "tpm", &project, None, None);
                    let tasks = (0..6).map(move |k| {
                        let (id, task) = (format!("p{n}-{k}"), format!("P-{k}"));
                        member(
                            &id,
                            "software-engineer",
                            &format!("p{n}"),
                            Some(&task),
                            None,
                        )
                    });
                    std::iter::once(tpm).chain(tasks)
                })
                .collect();
            let (mut map, _) = drawn(&members, &board);
            // CI の設定が無くても（台座が無くても）、看板のモデルの所を目に収める。
            map.sky = false;
            map.stand = true;
            for size in [vec2(1600.0, 900.0), vec2(800.0, 700.0)] {
                // 最初の目は、全体が入る目を、板の下と看板のモデルの上の余白から引いた物（Map::look と同じ）。
                let rect = Rect::from_min_size(pos2(0.0, 0.0), size);
                let fitted = map.fitted(rect.aspect_ratio());
                let (camera, clear) = map.uncover(fitted, [rect, rect], &[], 6);
                assert!(clear, "{teams}");
                let view = camera.view_in(rect, rect);
                let shown = super::super::prop::screen(&view, &map.plan).unwrap();
                assert!(
                    view.rect.expand(1.0).contains_rect(shown),
                    "{teams}: {shown:?}"
                );
                // 看板のモデル（延ばした大きさ）の上の端は、枠の上の端から離す（上の帯に掛けない）。
                assert!(
                    shown.top() >= rect.top() + SIGN_ROOM - 0.5,
                    "{teams}: {shown:?}"
                );
                // 画面で下限（24 点）を割らない。
                assert!(
                    shown.width() >= super::super::prop::LEAST - 0.01,
                    "{teams}: {shown:?}"
                );
                // 札は、看板のモデルに重ねない。
                let size = vec2(320.0, 40.0);
                let note =
                    super::super::prop::note_rect(&view, &map.plan, size, view.rect, &[], false);
                assert!(!note.intersects(shown), "{teams}: {note:?} {shown:?}");
                // 上に余地の在る枠なら上に出し、看板のモデルの下の端より下（台座の柱の頭・星・塊）へ出さない
                // （review-2 の指摘 2。全体が入る目では看板のモデルが枠の上の端に来るので、その時だけ下へ移る）。
                let roomy = view.rect.with_min_y(view.rect.top() - 200.0);
                let lifted =
                    super::super::prop::note_rect(&view, &map.plan, size, roomy, &[], false);
                assert!(
                    lifted.bottom() <= shown.top(),
                    "{teams}: {lifted:?} {shown:?}"
                );
                // 看板のモデルの真上が名札（モデルと同じ幅）で塞がれば、横に出す（下へは移らない）。
                let tag = Rect::from_min_max(
                    pos2(shown.left(), shown.top() - 60.0),
                    pos2(shown.right(), shown.top() - 1.0),
                );
                let blocked =
                    super::super::prop::note_rect(&view, &map.plan, size, roomy, &[tag], false);
                assert!(
                    !blocked.intersects(tag) && !blocked.intersects(shown),
                    "{teams}: {blocked:?} {shown:?}"
                );
                assert!(
                    blocked.bottom() <= shown.bottom() + 0.5,
                    "{teams}: {blocked:?} {shown:?}"
                );
                // 読めず描かない時は、全体が入る最初の目でも、描かない看板のモデルの所に置き、下の端より下へ出さない
                // （描かないモデルの所は空いているため）。名札が塞げば、今までの順に戻る。
                let one_line = vec2(320.0, 20.0);
                let empty =
                    super::super::prop::note_rect(&view, &map.plan, one_line, view.rect, &[], true);
                assert!(
                    empty.x_range().contains(shown.center().x)
                        && empty.intersects(shown)
                        && empty.bottom() <= shown.bottom() + 0.5,
                    "{teams}: {empty:?} {shown:?}"
                );
                let over = shown.expand(4.0);
                let moved =
                    super::super::prop::note_rect(&view, &map.plan, one_line, roomy, &[over], true);
                assert!(!moved.intersects(over), "{teams}: {moved:?} {shown:?}");
            }
        }
    }

    #[test]
    fn 看板のモデルは_遠い目でも画面で_24_点を割らない() {
        let members = fan_teams(&[1]);
        let mut map = Map::default();
        map.renew(&members, Vec::new(), &[]);
        map.settle(&members, 0.0, true);
        let at = super::super::prop::spot(&map.plan).unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        for distance in [300.0, 3000.0, 30000.0] {
            let camera = crate::scene::Camera {
                target: at,
                yaw: 0.4,
                pitch: 0.35,
                distance,
            };
            let view = camera.view(rect);
            let shown = super::super::prop::screen(&view, &map.plan).unwrap();
            assert!(shown.width() >= 24.0 - 0.01, "{distance}: {shown:?}");
            // 延ばしても、下の端（台座の release の柱の頭と星の上）は動かさず、上へ延ばす（遠い目で柱の頭と星を隠さない）。
            let ([_, y, _], size) = super::super::prop::sized(&view, &map.plan).unwrap();
            let bottom = at[1] - super::super::prop::SIZE / 2.0;
            assert!(
                (y - size / 2.0 - bottom).abs() < 1e-3,
                "{distance}: {y} {size}"
            );
        }
    }

    #[test]
    fn 線の当たりは粒のまわりと線の近くで_両端は_24px_か線の長さの_2_割の短い方を外す() {
        // 長い線（400px）: 両端の 24px を外す。
        let long: Vec<Pos2> = (0..=32)
            .map(|k| pos2(100.0 + 400.0 * k as f32 / 32.0, 100.0))
            .collect();
        let bead = pos2(300.0, 100.0);
        assert_eq!(
            line_reach(pos2(300.0, 110.0), &long, bead),
            Some(10.0),
            "粒のまわり 14px"
        );
        assert_eq!(
            line_reach(pos2(200.0, 106.0), &long, bead),
            Some(6.0),
            "線の 8px の内"
        );
        assert_eq!(
            line_reach(pos2(200.0, 110.0), &long, bead),
            None,
            "線から 10px は外れ"
        );
        assert_eq!(
            line_reach(pos2(120.0, 100.0), &long, bead),
            None,
            "始めの 24px"
        );
        assert_eq!(line_reach(pos2(130.0, 100.0), &long, bead), Some(0.0));
        assert_eq!(
            line_reach(pos2(480.0, 100.0), &long, bead),
            None,
            "終わりの 24px"
        );
        // 短い線（60px）: 24px を両端で外すと 12px しか残らないので、2 割（12px）を外し、真ん中の 6 割が残る。
        let short: Vec<Pos2> = (0..=32)
            .map(|k| pos2(100.0 + 60.0 * k as f32 / 32.0, 100.0))
            .collect();
        let far_bead = pos2(500.0, 500.0);
        assert_eq!(line_reach(pos2(115.0, 100.0), &short, far_bead), Some(0.0));
        assert_eq!(line_reach(pos2(145.0, 100.0), &short, far_bead), Some(0.0));
        assert_eq!(line_reach(pos2(110.0, 100.0), &short, far_bead), None);
        // 粒は、両端の所でも合う。
        assert!(line_reach(pos2(104.0, 100.0), &short, pos2(102.0, 100.0)).is_some());
    }

    #[test]
    fn 線を押すと留め_同じ線か何も無い所を押すと外し_メンバーや跡を押しても留めたまま() {
        let pin = |id: &str| Some(id.to_owned());
        assert_eq!(pinned(None, Some("q1"), false), pin("q1"));
        assert_eq!(pinned(pin("q1"), Some("q1"), false), None);
        assert_eq!(pinned(pin("q1"), Some("q2"), false), pin("q2"));
        assert_eq!(pinned(pin("q1"), None, false), None);
        assert_eq!(pinned(pin("q1"), None, true), pin("q1"));
    }

    #[test]
    fn 合わせた線と留めた線の粒は止まり_ほかの粒は進む() {
        crate::i18n::set(crate::Lang::Ja);
        let (members, board) = scene_board(vec![
            turn("q1", Answerer::Tpm, "swe", Some("w-garden-tpm"), None),
            turn("q2", Answerer::Tpm, "idle", Some("w-garden-tpm"), None),
        ]);
        let (mut map, _) = drawn(&members, &board);
        let view = view_of(&map, vec2(1400.0, 800.0));
        map.advance(&board, &view, 0.0);
        let before = map.beads.clone();
        map.bead_near = Some("q1".to_owned());
        map.advance(&board, &view, 0.2);
        assert_eq!(map.beads["q1"], before["q1"]);
        assert!(map.beads["q2"] > before["q2"]);
        map.bead_near = None;
        map.bead_pin = Some("q2".to_owned());
        let held = map.beads["q2"];
        map.advance(&board, &view, 0.2);
        assert_eq!(map.beads["q2"], held);
        assert!(map.beads["q1"] > before["q1"]);
    }

    #[test]
    fn 線の札は頭が英字で日英とも同じ_誰から誰へ_待った長さ_重なりを出し_行き先は一覧の行と同じ() {
        let ask = |id: &str, answerer: Answerer, heading: &str| {
            let mut ask = turn(id, answerer, "swe", None, None);
            ask.heading = heading.to_owned();
            ask.from = "devops".to_owned();
            ask.since = NOW - 49 * MINUTE;
            ask
        };
        let (_, mut board) = scene_board(vec![
            ask("q1", Answerer::Pm, "ask-ceo"),
            ask("q2", Answerer::Pm, "ask-ceo"),
            ask("q3", Answerer::Review, "ask-review"),
        ]);
        board.pages = Section::Ready(lightboard_core::board::Shelf {
            waiting: vec![lightboard_core::pages::Page {
                project: "w-garden".to_owned(),
                key: "APP-1".to_owned(),
                path: "w-garden/APP-1/confirm-3.html".to_owned(),
                kind: "confirm".to_owned(),
                n: "3".to_owned(),
                title: "確認: 札の字".to_owned(),
                role: String::new(),
                workspace: String::new(),
                created_at: NOW - 49 * MINUTE,
                sender: None,
                reply: None,
                verdict: None,
                targets: Vec::new(),
            }],
            ..Default::default()
        });
        let task = &board.messages.ready().unwrap().tasks[0];
        let [q1, _, q3] = [0, 1, 2].map(|n| &task.turns[n]);
        for lang in [crate::Lang::Ja, crate::Lang::En] {
            crate::i18n::set(lang);
            assert_eq!(card_text(&board, task, q1, NOW, true).head, "Ask");
            assert_eq!(
                card_text(&board, task, q3, NOW, true).head,
                "Ask for review"
            );
        }
        crate::i18n::set(crate::Lang::Ja);
        let card = card_text(&board, task, q1, NOW, true);
        assert_eq!(card.key, "APP-1");
        assert_eq!(card.title.as_deref(), Some("確認: 札の字"));
        assert_eq!(card.way, "DevOps → HUMAN（Director が受ける）");
        assert!(card.waited.starts_with("49 分待ち"), "{}", card.waited);
        assert_eq!(card.same.as_deref(), Some("同じ線に、ほか 1 件"));
        // ページの在る頼みは、そのページの行へ。無ければ課題の画面のその頼みへ。
        assert_eq!(card.row, "w-garden/APP-1/confirm-3.html");
        assert_eq!(
            card.href,
            super::super::lists::page_href("w-garden/APP-1/confirm-3.html")
        );
        let review = card_text(&board, task, q3, NOW, false);
        assert_eq!(review.way, "DevOps → レビュー");
        assert_eq!(review.title, None);
        assert_eq!(review.same, None);
        assert_eq!(review.row, "q3");
        assert_eq!(review.href, task::href("APP-1", "w-garden", Some("q3")));
        // Director の段が無ければ、HUMAN への確認に「Director が受ける」を書かない。
        assert_eq!(
            card_text(&board, task, q1, NOW, false).way,
            "DevOps → HUMAN"
        );
    }

    #[test]
    fn 線の札は板と名札に掛からない所に置き_近くが掛かれば離し_どこも掛かれば掛かる数の少ない所() {
        let frame = Rect::from_min_size(pos2(0.0, 0.0), vec2(1000.0, 800.0));
        let bead = pos2(500.0, 400.0);
        let size = vec2(200.0, 100.0);
        let (free, far) = card_spot(bead, size, &[], frame);
        assert!(!far, "近い札には引き線を引かない");
        assert_eq!(free, spots(bead, 10.0, size)[0], "右上から");
        let (blocked, far) = card_spot(bead, size, &[free], frame);
        assert!(!blocked.intersects(free));
        assert!(!far, "近い 6 か所の別の所も、引き線を引かない（review-89）");
        // 近い 6 か所がみな掛かれば、離した所に（名札に重ねない）。
        let all = spots(bead, 10.0, size);
        let (farther, far) = card_spot(bead, size, &all, frame);
        assert!(far, "離した札には引き線を引く");
        assert!(!all.iter().any(|rect| rect.intersects(farther)), "離した所");
        assert!(frame.contains_rect(farther));
        // 離した所もみな掛かれば、近い 6 か所のうち掛かる数の少ない所。
        let avoid = [frame, all[0]];
        assert_eq!(
            card_spot(bead, size, &avoid, frame),
            (all[1], false),
            "掛かる数の少ない所"
        );
        // 描く枠の外へは出さない。
        let (edge, _) = card_spot(pos2(990.0, 10.0), size, &[], frame);
        assert!(frame.contains_rect(edge));
    }

    #[test]
    fn 離した線の札へは_粒からの引き線の上もホバーのまま札を残す() {
        let card = Rect::from_min_size(pos2(600.0, 100.0), vec2(200.0, 100.0));
        let bead = pos2(500.0, 400.0);
        let lead = (bead, card.clamp(bead));
        let middle = bead + (lead.1 - bead) * 0.5;
        assert!(on_card(middle, Some(card), Some(lead)), "引き線の中ほど");
        assert!(
            on_card(middle + vec2(6.0, 0.0), Some(card), Some(lead)),
            "線の少し横"
        );
        assert!(
            on_card(pos2(700.0, 150.0), Some(card), Some(lead)),
            "札の上"
        );
        assert!(
            !on_card(pos2(300.0, 300.0), Some(card), Some(lead)),
            "離れた所"
        );
        // 近くの札には引き線が無く、札の上だけ。
        assert!(!on_card(middle, Some(card), None));
    }

    #[test]
    fn 選んだ道だけを太い跡で_ほかは灰の細い跡で描き_時刻を代えた段は点線() {
        let (members, board) = scene_board(Vec::new());
        let (mut map, _) = drawn(&members, &board);
        let view = view_of(&map, vec2(1400.0, 800.0));
        let (picked, others) = (walked("a", 1), [walked("b", 2), walked("c", 3)]);
        let shown = Shown {
            picked: Some(&picked),
            others: others.iter().collect(),
        };
        let mut scene = Scene::default();
        map.trails(
            &mut scene,
            &view,
            (&members, &Facts::of(&[])),
            &shown,
            None,
            NOW,
        );
        let wide = scene.beams.iter().filter(|beam| beam.radius == 1.8);
        let thin = scene.beams.iter().filter(|beam| beam.radius == 0.7);
        // 段 2 つ × 弧の 14 切れ。
        assert_eq!((wide.clone().count(), thin.count()), (28, 56));
        assert_eq!(wide.filter(|beam| beam.dash > 0.0).count(), 14);
        // 跡の上を押すと、その道（選んだ道が先）。
        let mid = curve(
            map.spot("swe").unwrap(),
            arch(
                map.spot("swe").unwrap(),
                map.spot("w-garden-tpm").unwrap(),
                0.18,
            ),
            map.spot("w-garden-tpm").unwrap(),
            0.5,
        );
        let at = view.place(mid).unwrap();
        assert_eq!(map.trail_at(at).as_deref(), Some("a"));
        assert_eq!(map.trail_at(at + vec2(0.0, 40.0)), None);
    }

    #[test]
    fn 辿る段は光の頭まで描き_画面で_250px_を越える段は走らせずに灯す() {
        let (members, board) = scene_board(Vec::new());
        let (mut map, _) = drawn(&members, &board);
        let picked = walked("a", 0);
        let shown = Shown {
            picked: Some(&picked),
            others: Vec::new(),
        };
        let run = Run {
            route: "a".to_owned(),
            step: "a-0".to_owned(),
            start: 0.0,
        };
        let heads = |scene: &Scene| {
            scene
                .marks
                .iter()
                .filter(|mark| mark.radius == 18.0)
                .count()
        };
        let [from, to] = [map.spot("swe").unwrap(), map.spot("w-garden-tpm").unwrap()];
        let half = curve(from, arch(from, to, 0.18), to, 0.5);
        for (size, long) in [(vec2(500.0, 300.0), false), (vec2(6000.0, 4000.0), true)] {
            let view = view_of(&map, size);
            let line = [from, arch(from, to, 0.18), to];
            assert_eq!(screen_length(&view, line) > TRAIL_RUN, long, "{size:?}");
            let mut scene = Scene::default();
            map.trails(
                &mut scene,
                &view,
                (&members, &Facts::of(&[])),
                &shown,
                Some((&run, 0.5)),
                NOW,
            );
            let last = scene.beams[13].to;
            if long {
                assert_eq!(heads(&scene), 0);
                assert_eq!(last, to, "跡は終わりまで");
            } else {
                assert_eq!(heads(&scene), 1);
                assert!(
                    (0..3).all(|i| (last[i] - half[i]).abs() < 1e-3),
                    "跡は光の頭まで"
                );
            }
        }
    }

    #[test]
    fn 道を選んでいる間と動きを減らす時は_答える番の粒と光を止める() {
        let mut trails = super::super::routes::Trails::default();
        assert!(!hushed(false, &trails));
        assert!(hushed(true, &trails));
        trails.pick(&walked("a", 1));
        assert!(hushed(false, &trails));
    }

    #[test]
    fn 段の番号は_丸数字で_20_を越えると括弧() {
        assert_eq!(numbered(1), "①");
        assert_eq!(numbered(20), "⑳");
        assert_eq!(numbered(21), "(21)");
    }

    #[test]
    fn 目の枠は_広い枠の大きさのまま_真ん中を左右の板の間の真ん中へずらす() {
        let area = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0));
        let wide = Rect::from_min_max(pos2(0.0, 40.0), pos2(700.0, 600.0));
        let narrow = Rect::from_min_max(pos2(300.0, 40.0), pos2(700.0, 600.0));
        let cover = |narrow| Cover {
            area,
            lens: wide,
            narrow,
            rects: &[],
            drawer: None,
        };
        let lens = choose(&cover(narrow));
        assert_eq!(lens.center().x, narrow.center().x);
        assert_eq!(lens.size(), wide.size());
        assert_eq!(lens.y_range(), wide.y_range());
        // 左の板が無ければ（2 つの枠が同じ）、今までと同じ枠。
        assert_eq!(choose(&cover(wide)), wide);
    }

    #[test]
    fn 描く枠が動いても_収める枠は遅れずに付いてくる() {
        let rect = Rect::from_min_size(pos2(0.0, 40.0), vec2(1200.0, 800.0));
        let lens = Rect::from_min_max(pos2(300.0, 40.0), pos2(900.0, 600.0));
        let (inset, first) = ease_inset(None, rect, lens, 0.1);
        assert_eq!(first, lens);
        // 巻き取りで、描く枠と行き先が一緒に上へ 200 動く。寄せの途中でも、収める枠は同じだけ動く。
        let up = vec2(0.0, -200.0);
        let (_, moved) = ease_inset(Some(inset), rect.translate(up), lens.translate(up), 0.1);
        assert_eq!(moved, lens.translate(up));
        // 行き先だけが替わった（板を開いた）時は、少しずつ寄る。
        let narrow = Rect::from_min_max(pos2(300.0, 40.0), pos2(700.0, 600.0));
        let (_, half) = ease_inset(Some(inset), rect, narrow, 0.5);
        assert_eq!(half.right(), 800.0);
    }

    #[test]
    fn director_は宝石で_tpm_と同じ大きさ() {
        use crate::scene::Form;
        assert_eq!(Role::Director.form(), Form::Gem);
        assert_eq!(Role::Tpm.form(), Form::Cube);
        assert_eq!(size(Role::Director), size(Role::Tpm));
    }

    #[test]
    fn 段が_director_の_tpm_の行は_director_として描く() {
        let mut old = member("boss", "tpm", "engineering", None, None);
        assert_eq!(role(&old), Role::Tpm);
        old.tier = Some(Tier::Director);
        assert_eq!(role(&old), Role::Director);
        let director = member("director", "director", "engineering", None, None);
        assert_eq!(role(&director), Role::Director);
        // 役のラベルが無く、宛先が `tpm` の前の版の行は TPM、段が Director なら Director。
        let mut bare = member("bare", "tpm", "engineering", None, None);
        bare.role = None;
        assert_eq!(role(&bare), Role::Tpm);
        bare.tier = Some(Tier::Director);
        assert_eq!(role(&bare), Role::Director);
    }

    /// Director の輪（engineering）に、Director と共通の DevOps が居る現況。
    fn director_board(turns: Vec<Turn>) -> (Vec<Member>, Board) {
        let (mut members, board) = scene_board(turns);
        let mut director = member("director", "director", "engineering", None, None);
        director.tier = Some(Tier::Director);
        director.lead = None;
        members.push(director);
        let mut devops = member("devops", "devops-engineer", "engineering", None, None);
        devops.lead = Some("director".to_owned());
        members.push(devops);
        let board = Board {
            members: Section::Ready(members.clone()),
            ..board
        };
        (members, board)
    }

    #[test]
    fn director_の段の席の依頼の数は_director_の色() {
        crate::i18n::set(crate::Lang::Ja);
        let asked = vec![turn(
            "q1",
            Answerer::Director,
            "w-garden-tpm",
            Some("director"),
            None,
        )];
        let (members, board) = director_board(asked);
        let (map, _) = drawn(&members, &board);
        let tags = map.tags(&members, board.messages.ready(), &board, NOW);
        let seat = tags.iter().find(|tag| tag.name == "Director").unwrap();
        let ink = seat.under.as_ref().map(|under| under.1);
        assert_eq!(ink, Some(Role::Director.color()));
        let tpm = tags.iter().find(|tag| tag.name == "TPM").unwrap();
        assert_ne!(
            tpm.under.as_ref().map(|under| under.1),
            Some(Role::Director.color())
        );
    }

    #[test]
    fn director_の輪の_devops_は_director_の左に置き_前後に重ねない() {
        let (members, board) = director_board(Vec::new());
        let (map, _) = drawn(&members, &board);
        let director = map.spot("director").unwrap();
        let devops = map.spot("devops").unwrap();
        assert!(devops[0] < director[0] - 100.0, "{devops:?} {director:?}");
        assert!(
            (devops[2] - director[2]).abs() < 1.0,
            "{devops:?} {director:?}"
        );
    }

    #[test]
    fn director_は_tpm_の答えを待っても控えにしない() {
        let (members, board) = scene_board(Vec::new());
        let idle = &members[2];
        assert!(turns::is_standby(&board, idle));
        let mut director = idle.clone();
        director.role = Some("director".to_owned());
        assert!(!turns::is_standby(&board, &director));
        let mut old = idle.clone();
        old.role = Some("tpm".to_owned());
        old.tier = Some(Tier::Director);
        assert!(!turns::is_standby(&board, &old));
    }

    /// 島 1 つ（課題 APP-1）に `n` 人の SWE が居る `project` と、その TPM。
    fn island(project: &str, n: usize) -> Vec<Member> {
        let mut members = vec![member(
            &format!("{project}-tpm"),
            "tpm",
            project,
            None,
            None,
        )];
        members.extend((0..n).map(|k| {
            let id = format!("{project}-swe{k}");
            let mut swe = member(&id, "software-engineer", project, Some("APP-1"), None);
            swe.address = Some(id);
            swe
        }));
        members
    }

    fn rim_board(members: &[Member]) -> Board {
        Board {
            now: NOW,
            members: Section::Ready(members.to_vec()),
            messages: Section::Ready(Flow::default()),
            pages: Section::Ready(Default::default()),
            ci: None,
            work: Section::Ready(Default::default()),
        }
    }

    #[test]
    fn 段の縁は_島の人数に依らず_どのメンバーの物の端にも掛からない() {
        for n in 1..=7 {
            let members = island("w-garden", n);
            let plan = plan(&members, &[]);
            let hub = &plan.hubs[0];
            for (k, member) in members.iter().enumerate().skip(1) {
                let end = across(hub.at, plan.spots[k]) + size(role(member)) * MARK;
                assert!(
                    end + RIM_WIDTH < hub.rim,
                    "{n} 人の島の {k} 人目: 端 {end} が縁 {} に掛かる",
                    hub.rim
                );
            }
        }
    }

    #[test]
    fn 段の縁は_作業中や答えを待って浮いても替わらない() {
        let quiet = island("w-garden", 3);
        let mut moving = quiet.clone();
        moving[1].pace = Pace::Busy;
        moving[2].wait = Some(Wait {
            kind: WaitKind::Tpm,
            text: None,
            hand: false,
            changed: NOW - 3 * MINUTE,
            skewed: false,
        });
        let (a, b) = (plan(&quiet, &[]), plan(&moving, &[]));
        assert!(b.rises[2] > 0.0);
        assert_eq!(a.hubs[0].rim, b.hubs[0].rim);
    }

    #[test]
    fn 島を並べる真ん中は_班の輪では真下の床_director_の輪では輪の真ん中で_床は_0() {
        let director = |project: &str, n: usize| {
            let mut lead = island(project, n);
            lead[0].role = Some("director".to_owned());
            lead[0].tier = Some(Tier::Director);
            lead
        };
        let mut teams = island("w-garden", 2);
        teams.extend(island("w-orchard", 1));
        teams.extend(island("w-pond", 3));
        let mut both = teams.clone();
        both.extend(director("engineering", 2));
        for members in [Vec::new(), director("engineering", 2), teams, both] {
            let plan = plan(&members, &[]);
            for hub in &plan.hubs {
                let below = [hub.at[0], 0.0, hub.at[2]];
                let base = if hub.director { hub.at } else { below };
                assert_eq!(hub.base, base, "{}", hub.project);
            }
            assert_eq!(plan.floor(), (!plan.hubs.is_empty()).then_some(0.0));
        }
    }

    #[test]
    fn 島が3人までなら_人が来ても去っても段の場所は動かず_4人目で右の段がずれる() {
        let at = |n: usize| {
            let mut members = island("w-garden", n);
            members.extend(island("w-orchard", 1));
            plan(&members, &[])
                .hubs
                .iter()
                .map(|hub| hub.at)
                .collect::<Vec<_>>()
        };
        assert_eq!(at(1), at(2));
        assert_eq!(at(1), at(3));
        assert_ne!(at(3)[1], at(4)[1]);
    }

    #[test]
    fn 隣り合う_director_の段の描く縁どうしは_並べの間より離れ_段の並びは_ceo_の真下に揃う() {
        let mut members = island("w-garden", 5);
        members.extend(island("w-orchard", 2));
        members.extend(island("w-pond", 1));
        // Director の段 2 つ（縁の大きさが違う）。
        for (project, n) in [("engineering", 4), ("design", 1)] {
            let mut lead = island(project, n);
            lead[0].role = Some("director".to_owned());
            lead[0].tier = Some(Tier::Director);
            members.extend(lead);
        }
        let plan = plan(&members, &[]);
        {
            let mut hubs: Vec<&Hub> = plan.hubs.iter().filter(|h| h.director).collect();
            hubs.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
            assert!(hubs.len() >= 2);
            for pair in hubs.windows(2) {
                let gap = pair[1].at[0] - pair[0].at[0] - pair[0].rim - pair[1].rim;
                assert!(
                    gap >= 99.9,
                    "{} と {} の間 {gap}",
                    pair[0].project,
                    pair[1].project
                );
            }
        }
        // Director の段の並びは、CEO の真下（班の扇の要）に揃う。
        let (dlow, dhigh) = plan
            .hubs
            .iter()
            .filter(|h| h.director)
            .fold((f32::MAX, f32::MIN), |(l, h), hub| {
                (l.min(hub.at[0] - hub.reach), h.max(hub.at[0] + hub.reach))
            });
        assert!((plan.person[0] - (dlow + dhigh) / 2.0).abs() < 0.01);
    }

    #[test]
    fn 段の縁は_明るい輪の線1本と_下へ伸びる厚みの帯2層と_同じ半径の板で描く() {
        let members = island("w-garden", 3);
        let (map, scene) = drawn(&members, &rim_board(&members));
        let hub = &map.plan.hubs[0];
        let [x, y, z] = hub.at;
        // 班の輪の板は、TPM の層の小さい板（半径 ring）。
        let on_rim =
            |p: Point| (across(hub.at, p) - hub.ring).abs() < 0.01 && (p[1] - y).abs() < 0.01;
        let lines: Vec<&Beam> = scene
            .beams
            .iter()
            .filter(|b| b.radius == RIM_WIDTH)
            .collect();
        assert_eq!(lines.len(), RIM_SIDES);
        assert!(lines.iter().all(|b| on_rim(b.from) && on_rim(b.to)));
        let same = |a: &Ink, b: Ink| bytemuck::bytes_of(a) == bytemuck::bytes_of(&b);
        assert!(lines.iter().all(|b| same(&b.ink, Ink::new(RIM, 1.0, 1.0))));
        let band: Vec<&Beam> = scene
            .beams
            .iter()
            .filter(|b| b.radius == BAND_WIDTH)
            .collect();
        assert_eq!(band.len(), 2 * BAND_SIDES);
        assert!(band.iter().all(|b| on_rim(b.from) && b.to[1] < b.from[1]));
        // 板の地は、濃さと隠し方を替えずに、板の半径で敷く。
        let plate = scene
            .patches
            .iter()
            .find(|p| p.at == [x, y, z] && p.radius == hub.ring)
            .expect("板の半径の板");
        assert!(same(&plate.ink, Ink::new(PLATE, 0.1, 1.0)));
        // 陣の円は、板の縁の 18 外。
        let sigil = scene
            .beams
            .iter()
            .filter(|b| (across(hub.at, b.from) - hub.ring - 18.0).abs() < 0.01)
            .count();
        assert!(sigil > 0);
        // 島の縁は、床の淡い弧（島を並べる真ん中のまわりの、縁の半径の、開きの分だけ）。
        let arc: Vec<&Beam> = scene
            .beams
            .iter()
            .filter(|b| b.radius == RIM_WIDTH * 0.6)
            .collect();
        assert!(!arc.is_empty());
        let on_floor = |p: Point| (across(hub.base, p) - hub.rim).abs() < 0.01 && p[1] == 0.0;
        assert!(arc.iter().all(|b| on_floor(b.from) && on_floor(b.to)));
        assert!(arc.iter().all(|b| b.from[2] >= hub.base[2] - 0.01));
    }

    #[test]
    fn 段の縁は_人が来た時はすぐ広がり_去った時だけ寄って狭まる() {
        let three = island("w-garden", 3);
        let one = island("w-garden", 1);
        let mut map = Map::default();
        map.renew(&one, Vec::new(), &[]);
        map.settle(&one, 0.0, true);
        let small = map.plan.hubs[0].rim;
        map.renew(&three, Vec::new(), &[]);
        map.settle(&three, 0.016, false);
        let wide = map.plan.hubs[0].rim;
        assert!(wide > small);
        assert!((map.edge(&map.plan.hubs[0]).rim - wide).abs() < 1e-3);
        // 班の輪の島を並べる真ん中は、ならした後も輪の真下の床。
        let edge = map.edge(&map.plan.hubs[0]);
        assert_eq!(edge.base, [edge.at[0], 0.0, edge.at[2]]);
        map.renew(&one, Vec::new(), &[]);
        map.settle(&one, 0.016, false);
        let between = map.edge(&map.plan.hubs[0]).rim;
        assert!(
            small < between && between < wide,
            "{small} < {between} < {wide}"
        );
        for _ in 0..600 {
            map.settle(&one, 0.016, false);
        }
        assert!((map.edge(&map.plan.hubs[0]).rim - small).abs() < 0.01);
        // 動きを減らす時は、すぐ。
        map.renew(&three, Vec::new(), &[]);
        map.settle(&three, 0.016, true);
        map.renew(&one, Vec::new(), &[]);
        map.settle(&one, 0.016, true);
        assert_eq!(map.edge(&map.plan.hubs[0]).rim, small);
    }

    #[test]
    fn 段の真ん中が寄る間も_縁はどのメンバーの物の端にも掛からない() {
        let board = |n: usize| {
            let mut members = island("w-garden", n);
            members.extend(island("w-orchard", 3));
            members
        };
        let (before, after) = (board(3), board(4));
        let mut map = Map::default();
        map.renew(&before, Vec::new(), &[]);
        map.settle(&before, 0.0, true);
        // 4 人目で左の段の並べが広がり、右の段の真ん中が寄り始める。
        map.renew(&after, Vec::new(), &[]);
        let target = map.plan.hubs[1].at;
        let mut moved = false;
        for _ in 0..120 {
            map.settle(&after, 0.016, false);
            for hub in &map.plan.hubs {
                let Edge { base: at, rim, .. } = map.edge(hub);
                moved |= hub.project == "w-orchard" && across(at, target) > 1.0;
                for member in after.iter().skip(1) {
                    if !member.id.starts_with(&hub.project) || role(member) == Role::Tpm {
                        continue;
                    }
                    let spot = map.spot(&member.id).unwrap();
                    let end = across(at, spot) + size(role(member)) * MARK;
                    assert!(end < rim, "{}: 端 {end} が縁 {rim} に掛かる", member.id);
                }
            }
        }
        assert!(moved, "右の段の真ん中が寄る途中を見ていない");
    }

    /// 班ごとに TPM 1 人と、`islands[k]` の数の島（SWE 1 人ずつ）。
    fn fan_teams(islands: &[usize]) -> Vec<Member> {
        let mut members = Vec::new();
        for (k, count) in islands.iter().enumerate() {
            let project = format!("f{k:02}");
            members.push(member(
                &format!("{project}-tpm"),
                "tpm",
                &project,
                None,
                None,
            ));
            for j in 0..*count {
                let (id, task) = (format!("{project}-{j}"), format!("F{k}-{j}"));
                members.push(member(
                    &id,
                    "software-engineer",
                    &project,
                    Some(&task),
                    None,
                ));
            }
        }
        members
    }

    #[test]
    fn 班の粒は_tpm_の板の上_30_から_120_までに昇り_板の半径の_0_7_倍の内に撒く() {
        let members = fan_teams(&[2, 3]);
        let mut board = rim_board(&members);
        let tally = |project: &str| lightboard_core::board::Tally {
            project: project.to_owned(),
            kind: "merged".to_owned(),
            hours: vec![2; 24],
        };
        board.work = Section::Ready(lightboard_core::board::Done {
            tally: vec![tally("f00"), tally("f01")],
            ..Default::default()
        });
        let (map, scene) = drawn(&members, &board);
        assert!(!scene.sparks.is_empty());
        for spark in &scene.sparks {
            let hub = map
                .plan
                .hubs
                .iter()
                .min_by(|a, b| across(a.at, spark.from).total_cmp(&across(b.at, spark.from)))
                .unwrap();
            let (at, ring) = map.plate(hub);
            assert!(across(at, spark.from) <= ring * 0.7 + 0.01, "{spark:?}");
            let h = spark.from[1] - at[1];
            assert!((30.0..=30.0 + motes::RISE).contains(&h), "{h}");
            // 上の層（CEO の 350）の 55 下まで（尾の先の 10 を足しても 45 下）。
            assert!(spark.from[1] <= map.plan.person[1] - 55.0, "{spark:?}");
            assert!(spark.to[1] <= map.plan.person[1] - 45.0, "{spark:?}");
        }
    }

    #[test]
    fn 粒の明るさは設定のとおりで_出さない時は粒を描かない() {
        use crate::settings::Motes;
        let members = fan_teams(&[2]);
        let mut board = rim_board(&members);
        board.work = Section::Ready(lightboard_core::board::Done {
            tally: vec![lightboard_core::board::Tally {
                project: "f00".to_owned(),
                kind: "merged".to_owned(),
                hours: vec![1; 24],
            }],
            ..Default::default()
        });
        // 片付いた仕事の粒（昇る速さ 0.05 の粒）の数と、どれもが明るさ `power` の merge の色か。
        let motes = |scene: &Scene, power: f32| {
            let ink = Ink::new(Color32::from_rgb(90, 230, 150), 1.0, power);
            let motes: Vec<_> = scene
                .sparks
                .iter()
                .filter(|spark| spark.speed == 0.05)
                .collect();
            let same = motes
                .iter()
                .all(|spark| bytemuck::bytes_of(&spark.ink) == bytemuck::bytes_of(&ink));
            (motes.len(), same)
        };
        let (mut map, scene) = drawn(&members, &board);
        // 既定は「ふつう」の明るさ。
        assert_eq!(motes(&scene, 0.7), (24, true));
        map.motes = Motes::Bright;
        assert_eq!(motes(&map.scene(&members, &board, 0.0), 2.2), (24, true));
        map.motes = Motes::Off;
        assert_eq!(motes(&map.scene(&members, &board, 0.0), 0.7).0, 0);
    }

    #[test]
    fn 台座と看板のモデルは_director_が居ない_1_班でも_ceo_の奥に浮かぶ() {
        for members in [fan_teams(&[1]), fan_teams(&[3, 1, 5, 2, 1])] {
            let plan = plan(&members, &[]);
            let [_, _, back, _] = plan.extent().unwrap();
            let base = super::super::github::spot(&plan).unwrap();
            assert!(base[2] < plan.person[2], "{base:?}");
            assert!(base[2] < back, "{base:?} {back}");
            // 看板のモデルは台座の所の真上。
            let sign = super::super::prop::spot(&plan).unwrap();
            assert_eq!([sign[0], sign[2]], [base[0], base[2]]);
            assert!(sign[1] > base[1], "{sign:?} {base:?}");
        }
    }

    #[test]
    fn 八班を_2_重にすると_1_重より島の写る最小の大きさが大きい() {
        // 見積もり（AI-137 plan-3）の 8 班の島の数。
        let members = fan_teams(&[1, 5, 2, 1, 1, 2, 1, 3]);
        let least = |arcs: usize, size: Vec2| {
            let mut map = Map::default();
            map.renew(&members, Vec::new(), &[]);
            map.plan = super::super::plan::arranged(&members, &[], Some(arcs));
            map.spots.clear();
            map.settle(&members, 0.0, true);
            let view = view_of(&map, size);
            let islands = map.plan.hubs.iter().flat_map(|hub| &hub.islands);
            islands
                .flat_map(|island| &island.members)
                .map(|n| view.unit(view.depth(map.plan.spots[*n])) * 13.0)
                .fold(f32::MAX, f32::min)
        };
        // 左右の板を開いた 1600×900 の窓の図の枠と、狭い窓の帯。
        for size in [vec2(880.0, 820.0), vec2(900.0, 480.0)] {
            let (one, two) = (least(1, size), least(2, size));
            assert!(two > one, "{size:?}: 1 重 {one} 2 重 {two}");
        }
    }

    #[test]
    fn 島が_3_人までなら_人が来ても去っても_物の範囲と看板のモデルと目は動かない() {
        let at = |n: usize| {
            let mut members = fan_teams(&[2, 1]);
            for k in 1..n {
                let (id, project) = (format!("f00-0-{k}"), "f00");
                let mut swe = member(&id, "software-engineer", project, Some("F0-0"), None);
                swe.address = Some(id);
                members.push(swe);
            }
            let mut map = Map::default();
            map.renew(&members, Vec::new(), &[]);
            map.settle(&members, 0.0, true);
            let camera = map.fitted(16.0 / 9.0);
            (
                map.plan.extent(),
                super::super::prop::spot(&map.plan),
                camera.distance,
            )
        };
        assert_eq!(at(1), at(2));
        assert_eq!(at(1), at(3));
    }
}
