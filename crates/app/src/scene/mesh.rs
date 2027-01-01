//! 役割の形。縦の線を軸のまわりに回して作る（輪だけは、管の円を輪のまわりに並べて作る）。
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use super::Point;

/// 形。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    Sphere,
    Cube,
    Pyramid,
    /// 下を向いた四角錐。
    Down,
    Disc,
    Pillar,
    Capsule,
    Diamond,
    /// 宝石（冠の高い、下のとがった形。Director）。
    Gem,
    /// 寝かせた輪（Managing Editor）。
    Torus,
}

impl Form {
    pub const ALL: [Self; 10] = [
        Self::Sphere,
        Self::Cube,
        Self::Pyramid,
        Self::Down,
        Self::Disc,
        Self::Pillar,
        Self::Capsule,
        Self::Diamond,
        Self::Gem,
        Self::Torus,
    ];

    /// 三角の頂点の並び（位置と、面の向き）。大きさは、半径 1 の球とほぼ同じ。
    pub(super) fn triangles(self) -> Vec<[Point; 2]> {
        match self {
            Self::Sphere => lathe(&arc(1.0, 0.0), 20, true),
            Self::Cube => {
                let r = 0.9 / FRAC_1_SQRT_2;
                lathe(&[(0.0, -0.9), (r, -0.9), (r, 0.9), (0.0, 0.9)], 4, false)
            }
            Self::Pyramid => lathe(&[(0.0, -1.1), (1.4, -1.1), (0.0, 1.5)], 3, false),
            Self::Down => lathe(&[(0.0, -1.4), (1.35, 1.0), (0.0, 1.0)], 4, false),
            Self::Disc => lathe(
                &[(0.0, -0.35), (1.4, -0.35), (1.4, 0.35), (0.0, 0.35)],
                6,
                false,
            ),
            Self::Pillar => lathe(
                &[(0.0, -1.4), (0.6, -1.4), (0.6, 1.4), (0.0, 1.4)],
                8,
                false,
            ),
            Self::Capsule => lathe(&arc(0.6, 0.9), 16, true)
                .into_iter()
                .map(|vertex| vertex.map(|[x, y, z]| [y, -x, z]))
                .collect(),
            Self::Diamond => lathe(&[(0.0, -1.4), (1.1, 0.0), (0.0, 1.4)], 4, false),
            // 冠を高く、横に短い帯を付け、下のとがりを短くする（Auditor の下向きの四角錐と分ける）。
            Self::Gem => lathe(
                &[
                    (0.0, -1.0),
                    (1.3, 0.1),
                    (1.3, 0.35),
                    (0.75, 1.05),
                    (0.0, 1.05),
                ],
                10,
                false,
            ),
            Self::Torus => torus(1.0, 0.38, 24, 12),
        }
        .into_iter()
        .map(|vertex| vertex.map(|point| tilt(point, self.pitch())))
        .collect()
    }

    /// 見下ろす角（rad）。輪は、ほかの形と同じ角では穴が潰れて円盤に見えるので、深く見下ろして穴を見せる。
    fn pitch(self) -> f32 {
        match self {
            Self::Torus => 1.0,
            _ => 0.42,
        }
    }
}

/// 少し見下ろす向き（面が 2 つ以上見えて、立体だと分かる）。`pitch` は見下ろす角。
fn tilt([x, y, z]: Point, pitch: f32) -> Point {
    let ((sy, cy), (sp, cp)) = (0.45_f32.sin_cos(), pitch.sin_cos());
    let (x, z) = (x * cy + z * sy, z * cy - x * sy);
    [x, y * cp - z * sp, y * sp + z * cp]
}

/// 半径 `r` の半円の縦の線。真ん中に、長さ `straight` の 2 倍のまっすぐな所を挟む。
fn arc(r: f32, straight: f32) -> Vec<(f32, f32)> {
    let quarter = |from: f32, shift: f32| {
        (0..=6).map(move |i| {
            let (s, c) = (FRAC_PI_2 * (i as f32 / 6.0 + from)).sin_cos();
            (r * c, r * s + shift)
        })
    };
    quarter(-1.0, -straight)
        .chain(quarter(0.0, straight))
        .collect()
}

/// 縦の線（軸からの距離と高さ。下から上へ）を、`sides` 角に回した立体。`smooth` なら、面の境を滑らかに見せる。
fn lathe(line: &[(f32, f32)], sides: u32, smooth: bool) -> Vec<[Point; 2]> {
    let spot = |(r, y): (f32, f32), side: u32| {
        let (s, c) = ((side as f32 + 0.5) / sides as f32 * TAU).sin_cos();
        [r * s, y, r * c]
    };
    let mut out = Vec::new();
    for pair in line.windows(2) {
        for side in 0..sides {
            let [a, b] = [spot(pair[0], side), spot(pair[0], side + 1)];
            let [c, d] = [spot(pair[1], side), spot(pair[1], side + 1)];
            for triangle in [[a, b, d], [a, d, c]] {
                let Some(flat) = normal(triangle) else {
                    continue;
                };
                for at in triangle {
                    let round = if smooth { rounded(at, line) } else { flat };
                    out.push([at, round]);
                }
            }
        }
    }
    out
}

/// 寝かせた輪（輪の半径 `ring`・管の半径 `tube`。回りを `around`、管を `across` に分ける）。面の向きは管の真ん中から。
fn torus(ring: f32, tube: f32, around: u32, across: u32) -> Vec<[Point; 2]> {
    let spot = |i: u32, j: u32| {
        let (su, cu) = (i as f32 / around as f32 * TAU).sin_cos();
        let (sv, cv) = (j as f32 / across as f32 * TAU).sin_cos();
        let reach = ring + tube * cv;
        [[reach * su, tube * sv, reach * cu], [cv * su, sv, cv * cu]]
    };
    let mut out = Vec::new();
    for i in 0..around {
        for j in 0..across {
            let [a, b] = [spot(i, j), spot(i + 1, j)];
            let [c, d] = [spot(i, j + 1), spot(i + 1, j + 1)];
            out.extend([a, b, d, a, d, c]);
        }
    }
    out
}

/// 面の向き。つぶれた三角なら `None`。
fn normal([a, b, c]: [Point; 3]) -> Option<Point> {
    let [u, v]: [Point; 2] = [b, c].map(|p| std::array::from_fn(|i| p[i] - a[i]));
    unit([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ])
}

fn unit(v: Point) -> Option<Point> {
    let length = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    (length > 1e-6).then(|| v.map(|x| x / length))
}

/// 球とカプセルの、丸い面の向き。
fn rounded(at: Point, line: &[(f32, f32)]) -> Point {
    let r = line.iter().map(|(r, _)| *r).fold(0.0, f32::max);
    let straight = line.last().map_or(0.0, |(_, top)| top - r);
    let y = at[1] - at[1].clamp(-straight, straight);
    unit([at[0], y, at[2]]).unwrap_or([0.0, 1.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 点を比べる鍵（作りの丸めの差を吸う）。
    fn key(point: Point) -> [i32; 3] {
        point.map(|x| (x * 1e4).round() as i32)
    }

    #[test]
    fn どの形も_閉じた三角で_面は外を向く() {
        for form in Form::ALL {
            let triangles = form.triangles();
            assert!(triangles.len() >= 12 && triangles.len().is_multiple_of(3));
            // 閉じている: 辺ごとに、向きの逆の辺がちょうど同じ数だけ在る。
            let mut edges = std::collections::BTreeMap::<([i32; 3], [i32; 3]), i32>::new();
            // 外を向く: 三角の向きで測った体積が正。
            let mut volume = 0.0;
            for triangle in triangles.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|n| triangle[n][0]);
                for (from, to) in [(a, b), (b, c), (c, a)] {
                    *edges.entry((key(from), key(to))).or_default() += 1;
                    *edges.entry((key(to), key(from))).or_default() -= 1;
                }
                volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
                // 頂点の面の向きは、三角の向きと同じ側。
                let flat = normal([a, b, c]).expect("つぶれた三角");
                for [_, round] in triangle {
                    let along: f32 = (0..3).map(|i| round[i] * flat[i]).sum();
                    assert!(along > 0.0, "{form:?}: 面の向きが三角と逆");
                }
            }
            assert!(edges.values().all(|n| *n == 0), "{form:?}: 閉じていない");
            assert!(volume > 0.0, "{form:?}: 面が内を向く");
            for [at, _] in &triangles {
                let reach = at.iter().map(|x| x * x).sum::<f32>().sqrt();
                assert!(reach < 1.9, "{form:?}: {reach}");
            }
        }
    }
}
