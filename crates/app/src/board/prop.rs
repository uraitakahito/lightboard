//! 現況の図の置物: server の設定で置いたモデル（`GET /api/model`）を 1 度だけ読み、輪の並びの右の床に 1 体据える。
//!
//! 読めない・一部を読まなかった時は、訳を 1 行の札にして、置物の所に出す（server は中身を見ないので、画面が出す）。
use std::sync::Arc;

use egui::{Align2, Color32, Rect, Vec2, vec2};

use super::plan::Plan;
use crate::i18n::{t, t_with};
use crate::model::{self, Limits, Model, Skipped, Unread};
use crate::remote::{Failure, Fetch};
use crate::scene::{Ink, Point, Prop, View};

/// 置物の大きさ（モデルを囲む箱のいちばん長い辺の、図の長さ。メンバーの立体の 4 倍ほど）。
pub const SIZE: f32 = 110.0;
/// 輪の並びの右の縁から、置物の真ん中までの間（床の格子は縁の外 300 まで続く）。
const AWAY: f32 = 150.0;
/// 形だけを描く時の色（床の板と同じ青みの、明るい灰）。
const CLAY: Color32 = Color32::from_rgb(168, 184, 204);
/// 札と置物の間（点）。
const GAP: f32 = 10.0;

/// 置物の様子。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stand {
    /// 無い（server の設定が無い・server が読まなかった・まだ読んでいない）。
    #[default]
    None,
    Ready(Arc<Model>),
    /// 画面が読めなかった。
    Unread(Unread),
}

/// 置物の読み。起きてから 1 度だけ読み、読み直さない（mark と同じ。モデルは server が起きた時に決まる）。
#[derive(Debug, Default)]
pub struct Loader {
    asked: bool,
    waiting: Option<u64>,
    stand: Stand,
}

impl Loader {
    /// まだ頼んでいない。
    pub fn due(&self) -> bool {
        !self.asked
    }

    pub fn fetch(&mut self, id: u64) -> Fetch {
        self.asked = true;
        self.waiting = Some(id);
        Fetch {
            id,
            url: "/api/model".to_owned(),
        }
    }

    /// 答えを受ける。待っている頼みの番号でなければ、何もしない。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        if self.waiting != Some(id) {
            return;
        }
        self.waiting = None;
        self.stand = match answer {
            // 中身の無い答えは、置物が無い印。server に届かない・前の版の server の時も、置物を描かないだけ（届かない事は、
            // 現況の読みが知らせる）。
            Ok(body) if body.is_empty() => Stand::None,
            Err(_) => Stand::None,
            Ok(body) => match model::read(body) {
                Ok(model) => Stand::Ready(Arc::new(model)),
                Err(why) => Stand::Unread(why),
            },
        };
    }

    pub fn stand(&self) -> &Stand {
        &self.stand
    }

    /// 様子の名（`loading`・`ready`・`unread`・`none`。まだ頼んでいなければ空）。
    pub fn state(&self) -> &'static str {
        match (&self.stand, self.waiting, self.asked) {
            (_, Some(_), _) => "loading",
            (Stand::Ready(_), ..) => "ready",
            (Stand::Unread(_), ..) => "unread",
            (Stand::None, _, true) => "none",
            (Stand::None, _, false) => "",
        }
    }
}

/// 置物の足もとを置く所: 輪の並びの右の、いちばん下の床の上（奥行きは並びの真ん中）。輪が無ければ無い（床も描かない）。
pub fn spot(plan: &Plan) -> Option<Point> {
    let hubs = &plan.hubs;
    let floor = hubs.iter().map(|hub| hub.at[1]).reduce(f32::min)?;
    let right = hubs.iter().map(|hub| hub.at[0] + hub.reach);
    let right = right.reduce(f32::max)?;
    let back = hubs.iter().map(|hub| hub.at[2] - hub.reach);
    let front = hubs.iter().map(|hub| hub.at[2] + hub.reach);
    let (back, front) = (back.reduce(f32::min)?, front.reduce(f32::max)?);
    Some([right + AWAY, floor, (back + front) / 2.0])
}

/// 置物（と札）の端。全体が入る目に、この点も収める。
pub fn ends(plan: &Plan) -> impl Iterator<Item = Point> {
    let half = SIZE / 2.0;
    spot(plan).into_iter().flat_map(move |[x, y, z]| {
        [
            [x - half, y, z],
            [x + half, y, z],
            [x, y + SIZE, z],
            [x, y, z - half],
            [x, y, z + half],
        ]
    })
}

/// 図に据える置物。
pub fn prop(plan: &Plan, stand: &Stand) -> Option<Prop> {
    let Stand::Ready(model) = stand else {
        return None;
    };
    Some(Prop {
        model: model.clone(),
        at: spot(plan)?,
        size: SIZE,
        ink: Ink::new(CLAY, 1.0, 1.0),
    })
}

/// 読まなかった部分 1 つの訳。
fn skipped(part: &Skipped) -> String {
    // 鍵と変数の名は、ここに字で書く（訳の file との突き合わせ `tests/locales.rs` が、ここから拾う）。
    let n = |index: &usize| *index as u64;
    match part {
        Skipped::Buffer(index) => t_with("board-model-skip-buffer", [("n", n(index).into())]),
        Skipped::Picture(index) => t_with("board-model-skip-picture", [("n", n(index).into())]),
        Skipped::Mode(index) => t_with("board-model-skip-mode", [("n", n(index).into())]),
        Skipped::Shape(index) => t_with("board-model-skip-shape", [("n", n(index).into())]),
        Skipped::Triangles(index) => {
            let most = Limits::default().triangles as u64;
            t_with(
                "board-model-skip-triangles",
                [("n", n(index).into()), ("most", most.into())],
            )
        }
        Skipped::Values(index) => t_with("board-model-skip-values", [("n", n(index).into())]),
        Skipped::Depth => t("board-model-skip-depth"),
        Skipped::Again(index) => t_with("board-model-skip-again", [("n", n(index).into())]),
    }
}

/// 札の字（1 行）と、重ねた時に出す細かい訳（行ごと）。読めて、読まなかった部分も無ければ無い。
pub fn note(stand: &Stand) -> Option<(String, Vec<String>)> {
    let unread = |why: String| t_with("board-model-unread", [("why", why.into())]);
    match stand {
        Stand::None => None,
        Stand::Ready(model) if model.skipped.is_empty() => None,
        Stand::Ready(model) => {
            let count = model.skipped.len() as u64;
            Some((
                t_with("board-model-partial", [("count", count.into())]),
                model.skipped.iter().map(skipped).collect(),
            ))
        }
        Stand::Unread(Unread::TooLarge(_)) => {
            let most = (Limits::default().bytes / (1024 * 1024)) as u64;
            let why = t_with("board-model-why-large", [("most", most.into())]);
            Some((unread(why), Vec::new()))
        }
        Stand::Unread(Unread::NotGlb) => Some((unread(t("board-model-why-not-glb")), Vec::new())),
        Stand::Unread(Unread::Broken(detail)) => {
            let detail = vec![detail.clone()];
            Some((unread(t("board-model-why-broken")), detail))
        }
        Stand::Unread(Unread::Empty(parts)) => Some((
            unread(t("board-model-why-empty")),
            parts.iter().map(skipped).collect(),
        )),
    }
}

/// 札の四角（`size` は字の大きさ。余白は呼ぶ側が足した物）: 置物の足もとの下。名札など（`avoid`）に掛かれば置物の頭の上へ
/// 移し、それでも掛かれば初めの所に置く（知らせを黙って消さない）。輪が無い時（置物の所が無い）は、枠の下の真ん中。どれも
/// `bounds` の内へ寄せる。
pub fn note_rect(view: &View, plan: &Plan, size: Vec2, bounds: Rect, avoid: &[Rect]) -> Rect {
    let within = |rect: Rect| {
        let room = bounds.shrink(8.0);
        let shift = vec2(
            (room.left() - rect.left()).max(0.0) - (rect.right() - room.right()).max(0.0),
            (room.top() - rect.top()).max(0.0) - (rect.bottom() - room.bottom()).max(0.0),
        );
        rect.translate(shift)
    };
    let foot = spot(plan);
    let below = foot.and_then(|at| view.place(at));
    let above = foot.and_then(|[x, y, z]| view.place([x, y + SIZE, z]));
    let (Some(below), Some(above)) = (below, above) else {
        let at = bounds.center_bottom() - vec2(0.0, 2.0 * GAP);
        return within(Align2::CENTER_BOTTOM.anchor_size(at, size));
    };
    let first = within(Align2::CENTER_TOP.anchor_size(below + vec2(0.0, GAP), size));
    let second = within(Align2::CENTER_BOTTOM.anchor_size(above - vec2(0.0, GAP), size));
    let clear = |rect: &Rect| !avoid.iter().any(|other| other.intersects(*rect));
    if !clear(&first) && clear(&second) {
        second
    } else {
        first
    }
}
