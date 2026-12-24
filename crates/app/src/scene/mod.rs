//! 3D の図の部品: 目（[`Camera`]）と、図に置く物（[`Scene`]）と、それを描く GPU の側（[`gpu::Gpu`]）。
//!
//! 何を置くかは画面が決める。ここは、棒・形・札・流れる粒の 4 つを、暗い地に光らせて描くだけ。
mod camera;
pub mod gpu;
mod mesh;
#[cfg(target_arch = "wasm32")]
pub mod paint;

pub use camera::{Camera, View};
pub use mesh::Form;

use bytemuck::{Pod, Zeroable};
use egui::Color32;

pub type Point = [f32; 3];

/// 図に置く物。
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub beams: Vec<Beam>,
    pub solids: Vec<(Form, Solid)>,
    pub marks: Vec<Mark>,
    pub sparks: Vec<Spark>,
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

/// 色と、光の強さ（1 を超えると、まわりに滲む）。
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
