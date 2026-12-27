//! 段の飾り: 輪ごとの陣の円と、Director の段の形（天球儀の環・浮かぶ円盤と光の柱。roster の t-nast）。
//!
//! 形は数を載せる: 天球儀の環は、手を動かしている者 1 人につき環の上の金の粒 1 つ（5 人を超えたら 5 人ごとに大きい粒 1 つ）、
//! 浮かぶ円盤は、Director への依頼 1 件につき縁の灯 1 つ（新しい物は青白、古いほど橙）。六芒星・円の外周の目盛りは描かない
//! （CEO）。
use std::f32::consts::{FRAC_PI_2, TAU};

use egui::Color32;
use lightboard_core::board::{Board, Member, Pace};
use lightboard_core::tasks::Answerer;

use super::turns;
use crate::scene::{Beam, Form, Ink, Mark, Point, Scene, Sign, Solid};
use crate::settings::Crown;

/// 段の金。
const GOLD: Color32 = Color32::from_rgb(255, 210, 120);
/// Director でない段の陣の青。
const BLUE: Color32 = Color32::from_rgb(130, 190, 255);
/// 陣の円の、段の縁（[`super::plan::Hub::rim`]）の外への離れ（前は輪の半径の 1.12 倍。R=150 で同じ 18。縁が島の物の外を回る
/// ので、一定の幅にしてメンバーの外に保つ。t-nast plan-20）。
const SIGIL: f32 = 18.0;
/// 灯が橙になりきる古さ（分）。
const OLD: f32 = 60.0;
/// 灯の所の縁の切れ目（角の半分）。
const GAP: f32 = 0.09;
/// 金の粒をまとめる数。
const BUNCH: usize = 5;
/// 金の粒の球の半径の、[`orbs`] の値への比。
const BEAD: f32 = 0.42;
/// 天球儀の環（傾き・回る速さ・半径の比）。
const HOOPS: [(f32, f32, f32); 3] = [(0.35, 0.05, 0.6), (1.1, -0.04, 0.52), (-0.8, 0.03, 0.44)];

/// 形に載せる数。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// Director への依頼の古さ（分。古い順）。
    pub requests: Vec<f32>,
    /// 手を動かしている者の数。
    pub busy: usize,
}

impl Counts {
    pub fn of(board: &Board, members: &[Member]) -> Self {
        let mut requests: Vec<f32> = turns::all(board)
            .filter(|turn| turn.answerer == Answerer::Director)
            .map(|turn| (board.now - turn.since).max(0) as f32 / 60_000.0)
            .collect();
        requests.sort_by(|a, b| b.total_cmp(a));
        let busy = members.iter().filter(|m| m.pace == Pace::Busy).count();
        Self { requests, busy }
    }
}

/// 輪の陣の円 1 本（段の縁を示す。Director の段は金、ほかは青）。`radius` は段の縁で、円はその [`SIGIL`] 外。
pub fn sigil(scene: &mut Scene, [x, y, z]: Point, radius: f32, director: bool) {
    let color = if director { GOLD } else { BLUE };
    circle(
        scene,
        [x, y + 0.5, z],
        radius + SIGIL,
        96,
        0.7,
        Ink::new(color, 0.55, 1.3),
    );
}

/// Director の段の形。`at` は段の真ん中、`floor` は床の高さ、`time` は回りの時刻（秒。動きを止める時は 0）。
pub fn crown(
    scene: &mut Scene,
    shape: Crown,
    at: Point,
    radius: f32,
    floor: f32,
    time: f64,
    counts: &Counts,
) {
    match shape {
        Crown::Rings => rings(scene, at, radius, floor, time, counts.busy),
        Crown::Disc => disc(scene, at, radius, floor, &counts.requests),
    }
}

/// 環の回りの角（`time` 秒に速さ `speed` で。2π で割った余りにしてから f32 にする: 長く開いた画面でも精度を失わず、跳ばない）。
pub fn turn(time: f64, speed: f32) -> f32 {
    (time * f64::from(speed)).rem_euclid(std::f64::consts::TAU) as f32
}

/// 天球儀の環: 傾いた 3 つの環が段の真ん中の上でゆっくり回り、床へは点の垂線。
fn rings(scene: &mut Scene, [x, y, z]: Point, r: f32, floor: f32, time: f64, busy: usize) {
    let c = [x, y + r * 0.22, z];
    let orbs = orbs(busy);
    for (k, (tilt, speed, share)) in HOOPS.into_iter().enumerate() {
        let turn = turn(time, speed) + k as f32;
        let at = |a: f32| {
            let (u, v) = (r * share * a.cos(), r * share * a.sin());
            // 環を x の軸で `tilt` 傾け、y の軸で `turn` 回す。
            let (yy, zz) = (v * tilt.sin(), v * tilt.cos());
            let (xx, zz) = (
                u * turn.cos() - zz * turn.sin(),
                u * turn.sin() + zz * turn.cos(),
            );
            [c[0] + xx, c[1] + yy, c[2] + zz]
        };
        let sides = 120;
        let ink = Ink::new(GOLD, 0.75 - 0.15 * k as f32, 1.5);
        for n in 0..sides {
            let a = |n: usize| n as f32 / sides as f32 * TAU;
            scene
                .beams
                .push(beam(at(a(n)), at(a(n + 1)), 1.1, 0.0, ink));
        }
        // 粒は 3 つの環に順に配り、環ごとに等しく並べる（環と一緒に回る）。光らない金の小さな球にする（光の玉はにじんで
        // 眩しかった。CEO が選んだ proposal-25 の案 2）。
        let own: Vec<f32> = orbs.iter().skip(k).step_by(HOOPS.len()).copied().collect();
        for (n, size) in own.iter().enumerate() {
            let at = at(n as f32 / own.len() as f32 * TAU);
            scene.solids.push((
                Form::Sphere,
                Solid {
                    at,
                    radius: size * BEAD,
                    ink: Ink::new(GOLD, 1.0, 0.95),
                },
            ));
        }
    }
    scene.beams.push(beam(
        [x, y, z],
        [x, floor, z],
        0.8,
        6.0,
        Ink::new(GOLD, 0.6, 1.2),
    ));
    scene
        .marks
        .push(Mark::new(Sign::Glow, c, r * 0.6, Ink::new(GOLD, 0.12, 1.0)));
}

/// 金の粒の大きさの元（手を動かしている者の数から）。5 人を超えたら、5 人ごとに大きい粒 1 つと、端数の小さい粒。
/// 描く球の半径は、この値の [`BEAD`] 倍。
pub fn orbs(busy: usize) -> Vec<f32> {
    let (big, small) = if busy > BUNCH {
        (busy / BUNCH, busy % BUNCH)
    } else {
        (0, busy)
    };
    std::iter::repeat_n(14.0, big)
        .chain(std::iter::repeat_n(9.0, small))
        .collect()
}

/// 浮かぶ円盤と光の柱: 縁を金の細い線に、真ん中から床へ細い柱（眩しくないよう、光は抑える。CEO）。
fn disc(scene: &mut Scene, [x, y, z]: Point, r: f32, floor: f32, requests: &[f32]) {
    // 灯の所は縁を切る（1 件でも、灯が金の縁に紛れないように）。
    let lamps = lamps(requests.len());
    let rim = |scene: &mut Scene, at: Point, rr: f32, width: f32, ink: Ink| {
        let sides = 128;
        let point = |n: usize| {
            let a = n as f32 / sides as f32 * TAU;
            [at[0] + rr * a.cos(), at[1], at[2] + rr * a.sin()]
        };
        for n in (0..sides).filter(|n| !cut(&lamps, (*n as f32 + 0.5) / sides as f32 * TAU)) {
            scene
                .beams
                .push(beam(point(n), point(n + 1), width, 0.0, ink));
        }
    };
    rim(scene, [x, y, z], r, 1.1, Ink::new(GOLD, 0.5, 1.1));
    rim(
        scene,
        [x, y - 6.0, z],
        r * 0.98,
        0.8,
        Ink::new(GOLD, 0.2, 1.0),
    );
    scene.beams.push(beam(
        [x, y - 6.0, z],
        [x, floor, z],
        1.4,
        0.0,
        Ink::new(GOLD, 0.35, 1.2),
    ));
    scene.beams.push(beam(
        [x, y - 6.0, z],
        [x, floor, z],
        4.0,
        0.0,
        Ink::new(GOLD, 0.05, 1.0),
    ));
    scene.marks.push(Mark::new(
        Sign::Glow,
        [x, y - 20.0, z],
        r * 0.9,
        Ink::new(GOLD, 0.06, 1.0),
    ));
    scene.marks.push(Mark::new(
        Sign::Glow,
        [x, floor + 2.0, z],
        40.0,
        Ink::new(GOLD, 0.15, 1.0),
    ));
    // 依頼 1 件につき縁の灯 1 つ。手前から、まわりに等しく。
    for (k, at) in lamps.into_iter().enumerate() {
        let p = [x + r * at.cos(), y + 1.0, z + r * at.sin()];
        let old = (requests[k] / OLD).clamp(0.0, 1.0);
        glow(scene, p, 13.0, lamp(old), 1.4);
        glow(scene, p, 4.5, Color32::WHITE, 1.6);
    }
}

/// 灯の角（手前の真ん中から、まわりに等しく）。
pub fn lamps(n: usize) -> Vec<f32> {
    (0..n)
        .map(|k| FRAC_PI_2 + k as f32 / n as f32 * TAU)
        .collect()
}

/// 縁の角 `a` が、灯の所の切れ目に入るか（灯の前後 [`GAP`]）。
pub fn cut(lamps: &[f32], a: f32) -> bool {
    lamps.iter().any(|lamp| {
        let d = (a - lamp).rem_euclid(TAU);
        d.min(TAU - d) < GAP
    })
}

/// 灯の色: 新しい物は青白（縁の金と分ける）、`old`（0〜1）が増えるほど橙。
pub fn lamp(old: f32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * old).round() as u8;
    Color32::from_rgb(mix(170, 255), mix(215, 140), mix(255, 60))
}

fn glow(scene: &mut Scene, at: Point, radius: f32, color: Color32, power: f32) {
    scene.marks.push(Mark::new(
        Sign::Glow,
        at,
        radius,
        Ink::new(color, 1.0, power),
    ));
}

fn beam(from: Point, to: Point, radius: f32, dash: f32, ink: Ink) -> Beam {
    Beam {
        from,
        radius,
        to,
        dash,
        ink,
    }
}

/// 水平な円。
fn circle(scene: &mut Scene, [x, y, z]: Point, r: f32, sides: usize, width: f32, ink: Ink) {
    let at = |n: usize| {
        let a = n as f32 / sides as f32 * TAU;
        [x + r * a.cos(), y, z + r * a.sin()]
    };
    scene
        .beams
        .extend((0..sides).map(|n| beam(at(n), at(n + 1), width, 0.0, ink)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 玉は_5_人を超えたら_5_人ごとに大きい玉にまとめる() {
        assert!(orbs(0).is_empty());
        assert_eq!(orbs(5), vec![9.0; 5]);
        assert_eq!(orbs(7), vec![14.0, 9.0, 9.0]);
        assert_eq!(orbs(20), vec![14.0; 4]);
    }

    #[test]
    fn 環の上の粒は光らない金の球で_光の玉を積まない() {
        let mut scene = Scene::default();
        rings(&mut scene, [0.0, 100.0, 0.0], 150.0, 0.0, 0.0, 8);
        let beads: Vec<f32> = scene.solids.iter().map(|(_, solid)| solid.radius).collect();
        let (big, small) = (14.0 * BEAD, 9.0 * BEAD);
        assert_eq!(beads.iter().filter(|r| **r == big).count(), 1, "{beads:?}");
        assert_eq!(
            beads.iter().filter(|r| **r == small).count(),
            3,
            "{beads:?}"
        );
        let gold = Ink::new(GOLD, 1.0, 0.95);
        assert!(
            scene
                .solids
                .iter()
                .all(|(form, solid)| *form == Form::Sphere
                    && bytemuck::bytes_of(&solid.ink) == bytemuck::bytes_of(&gold))
        );
        // 光は段の真ん中のうすい 1 つだけ（玉ごとの光と白い芯は無い）。
        assert_eq!(scene.marks.len(), 1);
    }

    #[test]
    fn 環の角は_1_時間の前後でも跳ばない() {
        for speed in [0.05, -0.04, 0.03] {
            let step = |t: f64| {
                let d = (turn(t + 0.1, speed) - turn(t, speed)).rem_euclid(TAU);
                d.min(TAU - d)
            };
            assert!(step(3599.95) < 0.01, "{speed}");
            assert!(step(86_399.95) < 0.01, "{speed}");
        }
    }

    #[test]
    fn 縁は灯の所だけ切る() {
        let one = lamps(1);
        assert!(cut(&one, FRAC_PI_2));
        assert!(cut(&one, FRAC_PI_2 + 0.05));
        assert!(!cut(&one, FRAC_PI_2 + 0.2));
        assert!(!cut(&lamps(0), FRAC_PI_2));
    }

    #[test]
    fn 灯は依頼の数だけ_手前の真ん中から並び_古いほど橙() {
        assert!(lamps(0).is_empty());
        assert_eq!(lamps(1), vec![FRAC_PI_2]);
        assert_eq!(lamps(4).len(), 4);
        assert_eq!(lamp(0.0), Color32::from_rgb(170, 215, 255));
        assert_eq!(lamp(1.0), Color32::from_rgb(255, 140, 60));
    }
}
