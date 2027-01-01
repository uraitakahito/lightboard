//! 3D の図の部品: 目（[`Camera`]）と、図に置く物（[`Scene`]）と、それを描く GPU の側（[`gpu::Gpu`]）。
//!
//! 何を置くかは画面が決める。ここは、床に寝た板・棒・形・札・流れる粒の 5 つと、置物（読んだモデル）1 体を、暗い地に
//! 光らせて描くだけ。
mod camera;
pub mod gpu;
mod mesh;
#[cfg(target_arch = "wasm32")]
pub mod paint;
mod skin;

pub use camera::{Camera, View};
pub use mesh::Form;

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui::Color32;

use crate::model::Model;

pub type Point = [f32; 3];

/// 図に置く物。
#[derive(Clone, Debug, Default)]
pub struct Scene {
    /// 床に寝た板。地の層で、ほかの物より先に、並びの順に重ねて描く（後の板が上）。
    pub patches: Vec<Patch>,
    pub beams: Vec<Beam>,
    pub solids: Vec<(Form, Solid)>,
    pub marks: Vec<Mark>,
    pub sparks: Vec<Spark>,
    /// 置物（読んだモデル）。無ければ描かない。
    pub prop: Option<Prop>,
}

/// 置物: 読んだモデル 1 体を、図の座標に据える。立体（[`Solid`]）と違い、目に合わせて回さず（縦の軸の回しは、描く側が
/// [`Prop::turn`] で決める）、遠くでも大きくしない。光は立体と同じ側（画面の左上の手前）から当たる。
#[derive(Clone, Debug)]
pub struct Prop {
    /// 形。GPU へ送るのは、前に描いた物と別の物の時だけ（[`Arc::ptr_eq`]）。
    pub model: Arc<Model>,
    /// 足もとの真ん中（モデルを囲む箱の底の真ん中）を置く所。
    pub at: Point,
    /// 大きさ（モデルを囲む箱のいちばん長い辺を、この長さにする）。
    pub size: f32,
    /// 材質の無い形の色（立体と同じ式で照らす）。
    pub ink: Ink,
    /// 動きの 1 回りの内の割合（0〜1。0 は始めのコマ）。
    pub phase: f32,
    /// 縦の軸のまわりの回し（ラジアン）。モデルの +z を、図の上から見て `(sin, cos)` の向きへ向ける（0 は回さない）。
    pub turn: f32,
}

impl Prop {
    /// モデルの場の、足もとの真ん中。
    pub fn pivot(&self) -> Point {
        let (low, high) = (self.model.low, self.model.high);
        let middle = |i: usize| low[i] + (high[i] - low[i]) / 2.0;
        [middle(0), low[1], middle(2)]
    }

    /// モデルの長さ 1 の、図の長さ。
    pub fn scale(&self) -> f32 {
        let (low, high) = (self.model.low, self.model.high);
        let longest = (0..3).map(|i| high[i] - low[i]).fold(0.0, f32::max);
        if longest > 0.0 {
            self.size / longest
        } else {
            0.0
        }
    }
}

/// 図の上に浮かべた板。板の所の図を、ぼかして地の色と混ぜ、明るさに限りを付ける（板の上の字を、後ろに何が来ても読めるように）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frost {
    /// 板の枠（画面の点。図の枠と同じ座標）。8 枚まで。
    pub rects: Vec<egui::Rect>,
    /// 角の丸み（点）。
    pub round: f32,
    /// 混ぜる地の色と、その濃さ（0〜1）。
    pub ground: Color32,
    pub opacity: f32,
    /// 地の相対の明るさの限りと、それが下の限りか（`false` なら上の限り）。
    pub limit: f32,
    pub floor: bool,
}

/// 色と、光の強さ（色と強さを掛けた明るさのいちばん高い値が 0.25 を超えた分が、まわりに滲む。`finish.wgsl` の `bright_fs`）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Ink {
    color: [u8; 4],
    power: f32,
}

impl Ink {
    pub fn new(color: Color32, opacity: f32, power: f32) -> Self {
        let [r, g, b, _] = color.to_array();
        let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            color: [r, g, b, a],
            power,
        }
    }
}

/// 床に寝た平らな板（水平な面の、`at` を真ん中に一辺 `2 × radius` の四角）。深さを読まず書かないので、立体と棒・札・粒は
/// いつも板の上に描かれ、板どうしは並びの順に重なる。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Patch {
    pub at: Point,
    pub radius: f32,
    kind: f32,
    /// 板ごとの値（[`Ground`]）。
    value: f32,
    pub ink: Ink,
}

/// 板の絵。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    /// 格子の床。値は格子の間（図の長さ）。縁へ向かって薄れ、うっすら明るい地も付ける（影を見せるため）。
    Grid(f32),
    /// 縁のぼけた円板（半径が `radius`）。下の物を、濃さの半分だけ隠す。
    Plate,
    /// 影（半径が `radius`）。色を足さず、先に描いた板の明るさを、濃さの分だけ減らす。`true` なら、立体の影として、立体と
    /// 同じく遠いほど大きく描く（[`grow`]）。段の板の影のように、大きくならない物の影は `false`。
    Shadow(bool),
}

impl Patch {
    pub fn new(ground: Ground, at: Point, radius: f32, ink: Ink) -> Self {
        let (kind, value) = match ground {
            Ground::Grid(step) => (0.0, step),
            Ground::Plate => (1.0, 0.0),
            Ground::Shadow(grows) => (2.0, if grows { 1.0 } else { 0.0 }),
        };
        Self {
            at,
            radius,
            kind,
            value,
            ink,
        }
    }

    pub fn ground(&self) -> Ground {
        match self.kind as u8 {
            0 => Ground::Grid(self.value),
            1 => Ground::Plate,
            _ => Ground::Shadow(self.value > 0.5),
        }
    }
}

/// `from` から `to` への棒。`dash` が 0 でなければ、その長さごとに切れる破線。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Beam {
    pub from: Point,
    pub radius: f32,
    pub to: Point,
    pub dash: f32,
    pub ink: Ink,
}

/// 立体。遠くでは、形が見分けられるように大きく描く（[`grow`]）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Solid {
    pub at: Point,
    pub radius: f32,
    pub ink: Ink,
}

/// いつも画面を向く札。`shift` は、置き場から画面の右と上へずらす分。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Mark {
    pub at: Point,
    pub radius: f32,
    pub shift: [f32; 2],
    kind: f32,
    /// 札ごとの値（[`Sign`]）。
    value: f32,
    pub ink: Ink,
}

/// 札の絵。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sign {
    /// ぼんやりした光。
    Glow,
    /// 動いている印の輪（広がって消える輪が付く）。値は、動きのずれ。
    Live(f32),
    /// 選んだ印の輪。
    Chosen,
    /// 横に並ぶ点。値は数。
    Dots(u8),
    /// 回る金貨。値は、動きのずれ。
    Coin(f32),
    /// またたく星。値は、動きのずれ。
    Star(f32),
    /// ×。
    Cross,
}

impl Mark {
    pub fn new(sign: Sign, at: Point, radius: f32, ink: Ink) -> Self {
        let (kind, value) = match sign {
            Sign::Glow => (0.0, 0.0),
            Sign::Live(phase) => (1.0, phase),
            Sign::Chosen => (2.0, 0.0),
            Sign::Dots(n) => (3.0, f32::from(n)),
            Sign::Coin(phase) => (4.0, phase),
            Sign::Star(phase) => (5.0, phase),
            Sign::Cross => (6.0, 0.0),
        };
        Self {
            at,
            radius,
            shift: [0.0, 0.0],
            kind,
            value,
            ink,
        }
    }

    pub fn shifted(self, right: f32, up: f32) -> Self {
        Self {
            shift: [right, up],
            ..self
        }
    }
}

/// 曲がった線（[`curve`]）の上を、始めから終わりへ流れる粒。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Spark {
    pub from: Point,
    /// 初めの位置（0〜1）。
    pub phase: f32,
    pub bend: Point,
    pub radius: f32,
    pub to: Point,
    /// 1 秒に進む割合。
    pub speed: f32,
    pub ink: Ink,
}

/// 遠くの物を大きくする倍率（目からの道のりで決まる）。
pub fn grow(depth: f32) -> f32 {
    (depth / 700.0).clamp(1.0, 2.5)
}

/// `from` から `to` への、`bend` に引かれて曲がる線の、`t`（0〜1）の所。
pub fn curve(from: Point, bend: Point, to: Point, t: f32) -> Point {
    let s = 1.0 - t;
    std::array::from_fn(|i| s * s * from[i] + 2.0 * s * t * bend[i] + t * t * to[i])
}
