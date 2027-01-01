//! 図を見る目。`target` のまわりを回り、寄り、動く。
use std::f32::consts::TAU;

use egui::{Pos2, Rect, Vec2, pos2};

use super::Point;

/// 見える角（縦）の半分の tan（50 度）。
const HALF: f32 = 0.466_307_66;
/// これより手前は描かない。
const NEAR: f32 = 4.0;
const FAR: f32 = 20_000.0;
/// いちばん寄った距離。
const FEW: f32 = 40.0;
/// 真上と真下の手前で止める（越えると、上下が返る）。
const STEEP: f32 = 1.5;

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn along(at: Point, by: Point, amount: f32) -> Point {
    std::array::from_fn(|i| at[i] + by[i] * amount)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: Point,
    /// 右回りの角と、見下ろす角（ラジアン）。0 と 0 なら、手前（z の大きい方）から奥を見る。
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Camera {
    fn axes(&self) -> [Point; 3] {
        let ((sy, cy), (sp, cp)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        let back = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [-sy * sp, cp, -cy * sp];
        [right, up, back]
    }

    /// 引いた分（画面の点）だけ回る。
    pub fn turn(&mut self, drag: Vec2) {
        self.yaw -= drag.x * 0.006;
        self.pitch = (self.pitch + drag.y * 0.006).clamp(-STEEP, STEEP);
    }

    /// 引いた分だけ、画面の向きに動く（`target` の所の物が、指に付いてくる）。
    pub fn shift(&mut self, drag: Vec2, rect: Rect) {
        let unit = self.distance * 2.0 * HALF / rect.height().max(1.0);
        let [right, up, _] = self.axes();
        self.target = along(self.target, right, -drag.x * unit);
        self.target = along(self.target, up, drag.y * unit);
    }

    /// `factor` 倍に寄る（1 より大きいと近づく）。
    pub fn zoom(&mut self, factor: f32) {
        self.distance = (self.distance / factor).clamp(FEW, 8_000.0);
    }

    /// 向きと見ている所はそのままで、`points` がみな、幅と高さの比 `aspect` の枠に入る所まで引いた（寄った）目。
    pub fn fit(self, points: impl IntoIterator<Item = Point>, aspect: f32) -> Self {
        let [right, up, back] = self.axes();
        let need = points.into_iter().map(|at| {
            let from = along(at, self.target, -1.0);
            let across = dot(from, right).abs() / aspect.max(0.1);
            dot(from, back) + across.max(dot(from, up).abs()) / HALF
        });
        Self {
            distance: need.fold(FEW, f32::max),
            ..self
        }
    }

    /// `to` へ、`share`（0〜1）だけ近づいた目。何周回した後でも、近い方へ回る。
    pub fn toward(&self, to: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        let turns = ((self.yaw - to.yaw) / TAU).round();
        Self {
            target: std::array::from_fn(|i| mix(self.target[i], to.target[i])),
            yaw: mix(self.yaw, to.yaw + turns * TAU),
            pitch: mix(self.pitch, to.pitch),
            distance: mix(self.distance, to.distance),
        }
    }

    pub fn view(&self, rect: Rect) -> View {
        self.view_in(rect, rect)
    }

    /// 枠 `rect` いっぱいに描くが、真ん中と大きさは `lens` の枠に収めた時と同じ目（`lens` の外にも、続きが写る）。
    pub fn view_in(&self, rect: Rect, lens: Rect) -> View {
        let [right, up, back] = self.axes();
        View {
            eye: along(self.target, back, self.distance),
            right,
            up,
            back,
            rect,
            lens,
        }
    }
}

/// 目を、画面の枠 `rect` に当てた物。GPU と同じ写し方で、点と線の画面の位置を出す。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub(super) eye: Point,
    pub(super) right: Point,
    pub(super) up: Point,
    pub(super) back: Point,
    /// 描く枠。
    pub rect: Rect,
    /// 写しの真ん中と大きさを決める枠（ふつうは `rect` と同じ）。
    pub lens: Rect,
}

impl View {
    pub(super) const NEAR: f32 = NEAR;

    /// 目から `at` までの、奥行きの道のり。
    pub fn depth(&self, at: Point) -> f32 {
        dot(along(self.eye, at, -1.0), self.back)
    }

    /// 図の上から見た、目の方の向き（縦の軸のまわりの角。図の +z が 0、+x が π/2）。真上から見下ろす時は 0。
    pub fn facing(&self) -> f32 {
        let [x, _, z] = self.back;
        if x == 0.0 && z == 0.0 {
            0.0
        } else {
            x.atan2(z)
        }
    }

    /// 奥行き `depth` の所の、長さ 1 の画面の長さ（点）。
    pub fn unit(&self, depth: f32) -> f32 {
        self.lens.height() / (2.0 * HALF * depth.max(NEAR))
    }

    /// 画面の位置。目の後ろなら `None`。
    pub fn place(&self, at: Point) -> Option<Pos2> {
        let depth = self.depth(at);
        (depth >= NEAR).then(|| self.at(at, depth))
    }

    fn at(&self, at: Point, depth: f32) -> Pos2 {
        let from = along(at, self.eye, -1.0);
        let unit = self.unit(depth);
        let center = self.lens.center();
        pos2(
            center.x + dot(from, self.right) * unit,
            center.y - dot(from, self.up) * unit,
        )
    }

    /// 線の、目の前に在る分の、両端の画面の位置と奥行き。
    pub fn line(&self, from: Point, to: Point) -> Option<[(Pos2, f32); 2]> {
        let ends = [(from, self.depth(from)), (to, self.depth(to))];
        if ends.iter().all(|(_, depth)| *depth < NEAR) {
            return None;
        }
        let cut = |(at, depth): (Point, f32), (other, far): (Point, f32)| {
            if depth >= NEAR {
                return (self.at(at, depth), depth);
            }
            let share = (NEAR - depth) / (far - depth);
            let at = std::array::from_fn(|i| at[i] + (other[i] - at[i]) * share);
            (self.at(at, NEAR), NEAR)
        };
        Some([cut(ends[0], ends[1]), cut(ends[1], ends[0])])
    }

    /// GPU に渡す写しの行列（列ごと）。`lens` が `rect` の真ん中に無ければ、その分だけ写しの真ん中をずらす。
    pub(super) fn matrix(&self) -> [[f32; 4]; 4] {
        let (width, height) = (self.rect.width().max(1.0), self.rect.height().max(1.0));
        let tall = self.lens.height();
        let (x, y) = (tall / (HALF * width), tall / (HALF * height));
        // 奥行き（clip の w）に掛けて足す、真ん中のずれ。
        let off = self.lens.center() - self.rect.center();
        let (ox, oy) = (2.0 * off.x / width, -2.0 * off.y / height);
        let z = FAR / (NEAR - FAR);
        let [r, u, b] = [self.right, self.up, self.back];
        let shift = [r, u, b].map(|axis| -dot(axis, self.eye));
        let column = |i: usize| [r[i] * x - b[i] * ox, u[i] * y - b[i] * oy, b[i] * z, -b[i]];
        [
            column(0),
            column(1),
            column(2),
            [
                shift[0] * x - shift[2] * ox,
                shift[1] * y - shift[2] * oy,
                shift[2] * z + NEAR * z,
                -shift[2],
            ],
        ]
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use super::*;

    const RECT: Rect = Rect {
        min: pos2(100.0, 50.0),
        max: pos2(900.0, 650.0),
    };
    const CAMERA: Camera = Camera {
        target: [10.0, 20.0, -30.0],
        yaw: 0.7,
        pitch: 0.4,
        distance: 500.0,
    };

    fn near(a: Pos2, b: Pos2) {
        assert!((a - b).length() < 0.05, "{a:?} と {b:?}");
    }

    #[test]
    fn 見ている所は枠の真ん中_奥行きは距離() {
        let view = CAMERA.view(RECT);
        near(view.place(CAMERA.target).unwrap(), RECT.center());
        assert!((view.depth(CAMERA.target) - 500.0).abs() < 0.01);
        assert_eq!(view.place(view.eye), None, "目の所は写らない");
    }

    #[test]
    fn gpu_の行列は_同じ所に写す() {
        let view = CAMERA.view(RECT);
        let m = view.matrix();
        for at in [
            [0.0, 0.0, 0.0],
            [120.0, -80.0, 60.0],
            [-90.0, 200.0, -400.0],
        ] {
            let p = [at[0], at[1], at[2], 1.0];
            let clip: [f32; 4] = std::array::from_fn(|row| (0..4).map(|c| m[c][row] * p[c]).sum());
            let x = RECT.center().x + clip[0] / clip[3] * RECT.width() / 2.0;
            let y = RECT.center().y - clip[1] / clip[3] * RECT.height() / 2.0;
            near(pos2(x, y), view.place(at).unwrap());
            assert!((0.0..1.0).contains(&(clip[2] / clip[3])));
            assert!((clip[3] - view.depth(at)).abs() < 0.01);
        }
    }

    #[test]
    fn 収める枠が描く枠の真ん中に無くても_gpu_の行列は_同じ所に写す() {
        let lens = Rect::from_min_size(pos2(160.0, 70.0), vec2(420.0, 380.0));
        let view = CAMERA.view_in(RECT, lens);
        near(view.place(CAMERA.target).unwrap(), lens.center());
        let m = view.matrix();
        for at in [
            [0.0, 0.0, 0.0],
            [120.0, -80.0, 60.0],
            [-90.0, 200.0, -400.0],
        ] {
            let p = [at[0], at[1], at[2], 1.0];
            let clip: [f32; 4] = std::array::from_fn(|row| (0..4).map(|c| m[c][row] * p[c]).sum());
            let x = RECT.center().x + clip[0] / clip[3] * RECT.width() / 2.0;
            let y = RECT.center().y - clip[1] / clip[3] * RECT.height() / 2.0;
            near(pos2(x, y), view.place(at).unwrap());
        }
        // 大きさは収める枠の高さで決まる（同じ高さの枠に描いた時と、同じ長さに写る）。
        let alone = CAMERA.view(lens);
        let [a, b] = [[0.0, 0.0, 0.0], [120.0, -80.0, 60.0]];
        let far = |view: &View| view.place(a).unwrap().distance(view.place(b).unwrap());
        assert!((far(&view) - far(&alone)).abs() < 0.05);
    }

    #[test]
    fn 収める枠が真ん中に無くても_引くと_物が指に付いてくる() {
        let lens = Rect::from_min_size(pos2(160.0, 70.0), vec2(420.0, 380.0));
        let mut camera = CAMERA;
        let held = camera.target;
        camera.shift(vec2(40.0, -25.0), lens);
        let moved = camera.view_in(RECT, lens).place(held).unwrap();
        near(moved, lens.center() + vec2(40.0, -25.0));
    }

    #[test]
    fn 引くと_物が指に付いてくる() {
        let mut camera = CAMERA;
        let held = camera.target;
        camera.shift(vec2(40.0, -25.0), RECT);
        let moved = camera.view(RECT).place(held).unwrap();
        near(moved, RECT.center() + vec2(40.0, -25.0));
        // 回しても、見ている所は動かない。真上は越えない。
        camera.turn(vec2(100.0, 9_000.0));
        near(
            camera.view(RECT).place(camera.target).unwrap(),
            RECT.center(),
        );
        assert!(camera.pitch < std::f32::consts::FRAC_PI_2);
    }

    #[test]
    fn みな入る所まで引くと_いちばん外の点が_枠の縁に来る() {
        let points = [
            [300.0, 0.0, 0.0],
            [-300.0, 40.0, -900.0],
            [0.0, 260.0, 200.0],
        ];
        let view = CAMERA.fit(points, RECT.aspect_ratio()).view(RECT);
        let inside = points.map(|at| view.place(at).unwrap());
        assert!(inside.iter().all(|at| RECT.expand(0.1).contains(*at)));
        let edge = |at: &Pos2| RECT.shrink(0.1).contains(*at);
        assert!(!inside.iter().all(edge));
    }

    #[test]
    fn 何周回した後でも_近い方へ回る() {
        let far = Camera {
            yaw: CAMERA.yaw + 3.0 * TAU + 0.2,
            ..CAMERA
        };
        let half = far.toward(&CAMERA, 0.5);
        assert!((half.yaw - (CAMERA.yaw + 3.0 * TAU + 0.1)).abs() < 1e-3);
    }

    #[test]
    fn 目の後ろへ抜ける線は_手前で切る() {
        let camera = Camera {
            yaw: 0.0,
            pitch: 0.0,
            target: [0.0; 3],
            distance: 100.0,
        };
        let view = camera.view(RECT);
        let [(_, far), (_, close)] = view.line([5.0, 0.0, 0.0], [5.0, 0.0, 300.0]).unwrap();
        assert_eq!((far, close), (100.0, NEAR));
        assert_eq!(view.line([0.0, 0.0, 200.0], [0.0, 0.0, 300.0]), None);
    }
}
