//! 現況の図の看板のモデル: server の設定で置いたモデル（`GET /api/sign-model`）を 1 度だけ読み、GitHub の台座の真上の空
//! （前の版の「紋の看板」の所）に 1 体浮かべる。台座（CI の記録）の有無に依らず描く。
//!
//! 看板のモデルは押し出した平たい印を見込むので、縦の軸のまわりで、いつも目の方へ正面（モデルの +z）を向ける。宙に浮くので
//! 床に影を落とさない。遠い目でも、画面で [`LEAST`] を割らない大きさで描く（前の紋の看板と同じ下限。t-c53r）。
//!
//! 読めない・一部を読まなかった時は、訳を 1 行の札にして、看板のモデルの所に出す（server は中身を見ないので、画面が出す）。
use std::sync::Arc;

use egui::{Align2, Color32, Rect, Vec2, vec2};

use super::plan::Plan;
use crate::i18n::{t, t_with};
use crate::model::{self, Limits, Model, Pixels, Skipped, Unread};
use crate::remote::{Failure, Fetch};
use crate::scene::{Ink, Point, Prop, View};

/// 看板のモデルの大きさ（モデルを囲む箱のいちばん長い辺の、図の長さ）。前の紋の看板（直径 26 の mark に、まわり 25% の地）と
/// 同じほど。
pub const SIZE: f32 = 40.0;
/// 画面の大きさの下限（点）。遠くて割る時は、図の長さを延ばしてこの大きさで描く。
pub const LEAST: f32 = 24.0;
/// まわりの映り込みの絵。
const SURROUND: &str = "/static/surround.bin";
/// 材質の無い形の色（床の板と同じ青みの、明るい灰）。
const CLAY: Color32 = Color32::from_rgb(168, 184, 204);
/// 札と看板のモデルの間（点）。
const GAP: f32 = 10.0;

/// 看板のモデルの様子。
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stand {
    /// 無い（server の設定が無い・server が読まなかった・まだ読んでいない）。
    #[default]
    None,
    Ready(Arc<Model>),
    /// 画面が読めなかった。
    Unread(Unread),
}

/// 看板のモデルを読む先。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// server の設定のモデル（`GET /api/sign-model`）。
    #[default]
    Server,
    /// スキンの folder のモデル（`GET /api/skins/<名>/sign`）。
    Skin(String),
    /// 出さない（スキンが、看板のモデルを出さないと書いた）。
    Off,
}

/// 看板のモデルの読み。読む先（[`Source`]）ごとに 1 度だけ読み、読み直さない（モデルは server が起きた時に決まる）。
#[derive(Debug, Default)]
pub struct Loader {
    source: Source,
    asked: bool,
    waiting: Option<u64>,
    /// 読んだモデルと、まだそろっていない物（解く絵と、まわりの映り込みの絵）の数。全てそろったら、描ける物にする。
    gathering: Option<(Model, usize)>,
    /// まわりの映り込みの絵を、まだ頼んでいない。
    surround_due: bool,
    surround_waiting: Option<u64>,
    /// 今のモデルを読んだ頼みの番号（絵を解く頼みに添える。読む先を替えた後に届く、前のモデルの絵を見分ける）。
    read: Option<u64>,
    stand: Stand,
}

/// 解いてもらう絵。解いた画素は、モデルの番号と絵の番号を添えて [`Loader::decoded`] に渡す。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decode {
    /// そのモデルを読んだ頼みの番号。
    pub model: u64,
    pub index: usize,
    /// 形の名（`image/png` など）。
    pub media: &'static str,
    pub body: Arc<Vec<u8>>,
}

impl Loader {
    /// まだ頼んでいない。
    pub fn due(&self) -> bool {
        !self.asked
    }

    /// 読む先を替える。替わったら、前のモデルを手放して読み直す（出さない先なら、読まずに無いまま）。
    pub fn aim(&mut self, source: Source) {
        if source == self.source {
            return;
        }
        *self = Self {
            asked: source == Source::Off,
            source,
            ..Self::default()
        };
    }

    /// 待っているモデルの読みを取り下げ、その頼みの番号を返す（読む先が決まるまで待つ時。答えが来ても使わない）。
    pub fn hold(&mut self) -> Option<u64> {
        let id = self.waiting?;
        *self = Self {
            source: std::mem::take(&mut self.source),
            ..Self::default()
        };
        Some(id)
    }

    pub fn fetch(&mut self, id: u64) -> Fetch {
        self.asked = true;
        self.waiting = Some(id);
        let url = match &self.source {
            Source::Skin(name) => lightboard_core::skins::sign_path(name),
            Source::Server | Source::Off => "/api/sign-model".to_owned(),
        };
        Fetch { id, url }
    }

    /// まわりの映り込みの絵の頼み（モデルの材質が使う時に、1 度だけ）。
    pub fn surround(&mut self, id: u64) -> Option<Fetch> {
        std::mem::take(&mut self.surround_due).then(|| {
            self.surround_waiting = Some(id);
            Fetch {
                id,
                url: SURROUND.to_owned(),
            }
        })
    }

    /// 答えを受け、解いてもらう絵を返す。待っている頼みの番号でなければ、何もしない。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> Vec<Decode> {
        if self.surround_waiting == Some(id) {
            self.surround_waiting = None;
            // 読めない時は、映り込みの無いまま置く。
            let body = answer.as_ref().ok().cloned();
            self.gathered(|model| model.surrounded(body));
        }
        if self.waiting != Some(id) {
            return Vec::new();
        }
        let mut wanted = Vec::new();
        self.waiting = None;
        self.read = Some(id);
        self.stand = match answer {
            // 中身の無い答えは、看板のモデルが無い印。server に届かない・前の版の server の時も、描かないだけ（届かない事は、
            // 現況の読みが知らせる）。
            Ok(body) if body.is_empty() => Stand::None,
            Err(_) => Stand::None,
            Ok(body) => match model::read(body) {
                Ok(model) if !model.reflects() => Stand::Ready(Arc::new(model)),
                // 絵がみなそろってから置く（GPU へ送るのを 1 度で済ませ、色の無い姿を見せない）。
                Ok(model) => {
                    let pictures = model.pictures.iter().enumerate();
                    wanted = pictures
                        .map(|(index, picture)| Decode {
                            model: id,
                            index,
                            media: picture.media,
                            body: picture.bytes.clone(),
                        })
                        .collect();
                    self.surround_due = true;
                    self.gathering = Some((model, wanted.len() + 1));
                    Stand::None
                }
                Err(why) => Stand::Unread(why),
            },
        };
        wanted
    }

    /// 解いた絵を受ける（解けなければ無い）。`read` は、その絵のモデルを読んだ頼みの番号（[`Decode::model`]）。今のモデルの
    /// 物でなければ、何もしない（読む先を替える前のモデルの絵を、新しいモデルに付けない）。
    pub fn decoded(&mut self, read: u64, index: usize, pixels: Option<Pixels>) {
        if self.read == Some(read) {
            self.gathered(|model| model.decoded(index, pixels));
        }
    }

    /// そろった物 1 つを、モデルに足す。
    fn gathered(&mut self, add: impl FnOnce(&mut Model)) {
        let Some((mut model, left)) = self.gathering.take() else {
            return;
        };
        add(&mut model);
        if left > 1 {
            self.gathering = Some((model, left - 1));
        } else {
            self.stand = Stand::Ready(Arc::new(model));
        }
    }

    pub fn stand(&self) -> &Stand {
        &self.stand
    }

    /// 様子の名（`loading`・`ready`・`partial`（一部を読まなかった）・`unread`・`none`。まだ頼んでいなければ空）。
    pub fn state(&self) -> &'static str {
        if self.waiting.is_some() || self.gathering.is_some() {
            return "loading";
        }
        match (&self.stand, self.asked) {
            (Stand::Ready(model), _) if !model.skipped.is_empty() => "partial",
            (Stand::Ready(_), _) => "ready",
            (Stand::Unread(_), _) => "unread",
            (Stand::None, true) => "none",
            (Stand::None, false) => "",
        }
    }
}

/// 看板のモデルの真ん中（図の点）: GitHub の台座の所（[`super::github::spot`]）の真上の空。輪が無ければ無い。
pub fn spot(plan: &Plan) -> Option<Point> {
    super::github::sign_center(plan)
}

/// 看板のモデルの端（長辺 [`SIZE`] の箱）。全体が入る目に、この点も収める。
pub fn ends(plan: &Plan) -> impl Iterator<Item = Point> {
    let half = SIZE / 2.0;
    spot(plan).into_iter().flat_map(move |[x, y, z]| {
        [
            [x - half, y, z],
            [x + half, y, z],
            [x, y - half, z],
            [x, y + half, z],
            [x, y, z - half],
            [x, y, z + half],
        ]
    })
}

/// 看板のモデルの真ん中と、描く長辺の図の長さ（画面で [`LEAST`] を割らないように延ばした物）。輪が無い・目の後ろなら無い。
/// 延ばす時は、下の端（[`spot`] から [`SIZE`] の半分下）を動かさずに上へ延ばす（真ん中のまわりに延ばすと、遠い目で下の端が
/// GitHub の台座の release の柱の頭と星に届き、隠す）。
pub(super) fn sized(view: &View, plan: &Plan) -> Option<(Point, f32)> {
    let [x, y, z] = spot(plan)?;
    view.place([x, y, z])?;
    let unit = view.unit(view.depth([x, y, z]));
    let size = SIZE.max(LEAST / unit);
    Some(([x, y + (size - SIZE) / 2.0, z], size))
}

/// 看板のモデルの画面の四角（長辺の大きさの正方形。札や名札が避ける）。
pub fn screen(view: &View, plan: &Plan) -> Option<Rect> {
    let (at, size) = sized(view, plan)?;
    let side = size * view.unit(view.depth(at));
    Some(Rect::from_center_size(view.place(at)?, Vec2::splat(side)))
}

/// 図に浮かべる看板のモデル。`time` は動きの時刻（秒。止める時は 0）。
pub fn prop(plan: &Plan, view: &View, stand: &Stand, time: f64) -> Option<Prop> {
    let Stand::Ready(model) = stand else {
        return None;
    };
    let length = f64::from(model.motion.length);
    let phase = if length > 0.0 {
        (time / length).fract() as f32
    } else {
        0.0
    };
    let ([x, y, z], size) = sized(view, plan)?;
    let mut prop = Prop {
        phase,
        model: model.clone(),
        at: [x, y, z],
        size,
        ink: Ink::new(CLAY, 1.0, 1.0),
        turn: view.facing(),
    };
    // `at` は足もとの真ん中なので、箱の高さの半分だけ下げ、真ん中を台座の真上に合わせる。
    let (low, high) = (model.low, model.high);
    prop.at[1] -= (high[1] - low[1]) * prop.scale() / 2.0;
    Some(prop)
}

/// 読まなかった部分 1 つの訳。
fn skipped(part: &Skipped) -> String {
    // 鍵と変数の名は、ここに字で書く（訳の file との突き合わせ `tests/locales.rs` が、ここから拾う）。
    let n = |index: &usize| *index as u64;
    match part {
        Skipped::Buffer(index) => t_with("board-model-skip-buffer", [("n", n(index).into())]),
        Skipped::Picture(index) => t_with("board-model-skip-picture", [("n", n(index).into())]),
        Skipped::Undecoded(index) => t_with("board-model-skip-undecoded", [("n", n(index).into())]),
        Skipped::Coordinates(index) => {
            t_with("board-model-skip-coordinates", [("n", n(index).into())])
        }
        Skipped::Spread(index) => t_with("board-model-skip-spread", [("n", n(index).into())]),
        Skipped::Pictures(index) => {
            let most = Limits::default().pictures as u64;
            t_with(
                "board-model-skip-pictures",
                [("n", n(index).into()), ("most", most.into())],
            )
        }
        Skipped::Blend(index) => t_with("board-model-skip-blend", [("n", n(index).into())]),
        Skipped::Extension(name) => t_with(
            "board-model-skip-extension",
            [("name", name.clone().into())],
        ),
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
        Skipped::Parts(index) => {
            let most = Limits::default().parts as u64;
            t_with(
                "board-model-skip-parts",
                [("n", n(index).into()), ("most", most.into())],
            )
        }
        Skipped::Rig(index) => {
            let most = Limits::default().bones as u64;
            t_with(
                "board-model-skip-rig",
                [("n", n(index).into()), ("most", most.into())],
            )
        }
        Skipped::Motion => t("board-model-skip-motion"),
        Skipped::Motions(count) => t_with("board-model-skip-motions", [("n", n(count).into())]),
        Skipped::Long => {
            let most = u64::from(Limits::default().seconds);
            t_with("board-model-skip-long", [("most", most.into())])
        }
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

/// 札の四角（`size` は字の大きさ。余白は呼ぶ側が足した物）: 看板のモデルを読めず描かない時（`empty`）は、まず描かない看板の
/// モデルの所の真ん中（空いているので、名札など（`avoid`）に掛からなければそこに置く）。次に、看板のモデルの上・右・左・下の順に、
/// 名札などに掛からず、看板のモデルに重ならない所。上と横は、看板のモデルの下の端より下へ出さない（下は GitHub の台座の release の柱の頭・星と塊で、
/// 札が隠しうる。review-2 の指摘 2）。全体が入る目では看板のモデルが枠の上の端に来るので、上に入らなければ横に出す。どこも
/// 掛かれば下に置く（知らせを黙って消さない）。輪が無い時（看板のモデルの所が無い）は、枠の下の真ん中。どれも `bounds` の内へ寄せる。
pub fn note_rect(
    view: &View,
    plan: &Plan,
    size: Vec2,
    bounds: Rect,
    avoid: &[Rect],
    empty: bool,
) -> Rect {
    let within = |rect: Rect| {
        let room = bounds.shrink(8.0);
        let shift = vec2(
            (room.left() - rect.left()).max(0.0) - (rect.right() - room.right()).max(0.0),
            (room.top() - rect.top()).max(0.0) - (rect.bottom() - room.bottom()).max(0.0),
        );
        rect.translate(shift)
    };
    let Some(shown) = screen(view, plan) else {
        let at = bounds.center_bottom() - vec2(0.0, 2.0 * GAP);
        return within(Align2::CENTER_BOTTOM.anchor_size(at, size));
    };
    let above =
        within(Align2::CENTER_BOTTOM.anchor_size(shown.center_top() - vec2(0.0, GAP), size));
    let right =
        within(Align2::LEFT_BOTTOM.anchor_size(shown.right_bottom() + vec2(GAP, 0.0), size));
    let left = within(Align2::RIGHT_BOTTOM.anchor_size(shown.left_bottom() - vec2(GAP, 0.0), size));
    let below =
        within(Align2::CENTER_TOP.anchor_size(shown.center_bottom() + vec2(0.0, GAP), size));
    let clear = |rect: &Rect| !avoid.iter().any(|other| other.intersects(*rect));
    // 描かない看板のモデルの所は、看板のモデルの下の端より下へ出なければ使う（全体が入る最初の目でも、下へ移らない）。枠の上の
    // 端に押されて下の端を越える時（目が枠の上の端から看板のモデルを離しきれなかった時）は、使わずに今までの順に落とす。
    let inside = Rect::from_center_size(shown.center(), size);
    let inside = within(inside.translate(vec2(0.0, (shown.bottom() - inside.bottom()).min(0.0))));
    if empty && inside.bottom() <= shown.bottom() + 0.5 && clear(&inside) {
        return inside;
    }
    let high = |rect: &Rect| !rect.intersects(shown) && rect.bottom() <= shown.bottom() + 0.5;
    [above, right, left]
        .into_iter()
        .find(|rect| high(rect) && clear(rect))
        .unwrap_or(below)
}
