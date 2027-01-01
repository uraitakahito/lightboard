//! 片付いた仕事の粒（roster の t-nast。CEO が選んだ proposal-14 の案 2）: 直近 24 時間に片付いた物 1 件につき、その班の輪の
//! 上に光の粒 1 つ。色は種類（merge は緑・成果は青・判定は紫）、高さは古さ（古いほど高い）。
use std::f32::consts::TAU;

use egui::Color32;
use lightboard_core::board::Tally;

use crate::scene::{Ink, Point, Scene, Spark};

/// 1 つの輪に描く粒の数の上限。越えたら、粒 1 つを 2 件（ほか）にする。
pub const MOST: usize = 120;
/// 粒の昇る高さ（24 時間分）。粒は輪の上 30 から 120 まで昇り、上の層（層の間は [`super::plan`] の 175）の 55 下に収まる
/// （尾の先の 10 を足しても 45 下）。
pub const RISE: f32 = 90.0;

/// 輪 1 つの粒の割り: 何件で粒 1 つか。粒は種類と時間の升ごとに切り上げて数えるので、升ごとの粒の和が [`MOST`] 以下になる
/// いちばん小さい割りにする（升は高々 72 なので、回しても軽い）。
pub fn per(tally: &[&Tally]) -> usize {
    let cells: Vec<usize> = tally.iter().flat_map(|t| t.hours.iter().copied()).collect();
    let grains = |per: usize| cells.iter().map(|c| c.div_ceil(per)).sum::<usize>();
    let total: usize = cells.iter().sum();
    let mut per = total.div_ceil(MOST).max(1);
    while grains(per) > MOST {
        per += 1;
    }
    per
}

/// 輪のどれかで粒 1 つが 2 件以上になっていれば、その割りのいちばん大きい物（片付いた物の板の注に出す）。
pub fn widest(tally: &[Tally]) -> Option<usize> {
    let mut projects: Vec<&str> = tally.iter().map(|t| t.project.as_str()).collect();
    projects.dedup();
    let per = |project: &str| {
        per(&tally
            .iter()
            .filter(|t| t.project == project)
            .collect::<Vec<_>>())
    };
    projects.into_iter().map(per).max().filter(|per| *per > 1)
}

/// 種類の色。
fn color(kind: &str) -> Color32 {
    match kind {
        "merged" => Color32::from_rgb(90, 230, 150),
        "done" => Color32::from_rgb(130, 190, 255),
        _ => Color32::from_rgb(190, 150, 255),
    }
}

/// 輪（真ん中・半径）の上に、`tally` の粒を描く。`cut` は読み切れていない時（粒を淡くする）、`power` は粒の明るさ（設定の
/// [`crate::settings::Motes::power`]）。
pub fn draw(
    scene: &mut Scene,
    [x, y, z]: Point,
    radius: f32,
    tally: &[&Tally],
    cut: bool,
    power: f32,
) {
    let per = per(tally);
    let mut k = 0u32;
    for row in tally {
        let ink = Ink::new(color(&row.kind), if cut { 0.45 } else { 1.0 }, power);
        for (hour, count) in row.hours.iter().enumerate() {
            for _ in 0..count.div_ceil(per) {
                k += 1;
                let (a, d) = (rand(k) * TAU, radius * 0.7 * rand(k + 7).sqrt());
                let age = (hour as f32 + rand(k + 11)) / 24.0;
                let h = y + 30.0 + RISE * age;
                let from = [x + d * a.cos(), h, z + d * a.sin()];
                scene.sparks.push(Spark {
                    from,
                    phase: rand(k + 3),
                    bend: [from[0], h + 6.0, from[2]],
                    radius: 3.4,
                    to: [from[0], h + 10.0, from[2]],
                    speed: 0.05,
                    ink,
                });
            }
        }
    }
}

/// 決まった並びの 0〜1（粒の置き場が、描くたびに替わらないように）。
fn rand(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(kind: &str, hours: Vec<usize>) -> Tally {
        Tally {
            project: "p".to_owned(),
            kind: kind.to_owned(),
            hours,
        }
    }

    #[test]
    fn 片付いた物_1_件につき粒_1_つで_上限を越えたら_1_粒を_2_件にする() {
        let mut scene = Scene::default();
        let rows = [tally("merged", vec![3; 24]), tally("done", vec![1; 24])];
        let rows: Vec<&Tally> = rows.iter().collect();
        draw(&mut scene, [0.0; 3], 150.0, &rows, false, 0.7);
        assert_eq!(scene.sparks.len(), 96);

        let mut many = Scene::default();
        let rows = [tally("merged", vec![10; 24])];
        let rows: Vec<&Tally> = rows.iter().collect();
        draw(&mut many, [0.0; 3], 150.0, &rows, false, 0.7);
        assert_eq!(many.sparks.len(), 24 * 5);
    }

    #[test]
    fn 升が等しく分かれていなくても_粒は上限を越えない() {
        // 240 件を、3 種類 × 24 時間の 72 升に、48 升は 3 件・24 升は 4 件で。総数だけで割りを決めると 144 粒になる。
        let three = |kind: &str| tally(kind, vec![3; 24]);
        let rows = [three("merged"), three("done"), tally("review", vec![4; 24])];
        let rows: Vec<&Tally> = rows.iter().collect();
        let per = per(&rows);
        let mut scene = Scene::default();
        draw(&mut scene, [0.0; 3], 150.0, &rows, false, 0.7);
        assert!(scene.sparks.len() <= MOST, "{} {per}", scene.sparks.len());
        assert_eq!(per, 3);
        let mut few = tally("merged", vec![0; 24]);
        few.hours[0] = 120;
        assert_eq!(widest(&[few.clone()]), None);
        few.hours[1] = 1;
        assert_eq!(widest(&[few]), Some(2));
    }

    #[test]
    fn 古い物ほど高く_読み切れていない時は淡い() {
        let mut scene = Scene::default();
        let mut hours = vec![0; 24];
        hours[0] = 1;
        hours[23] = 1;
        let rows = [tally("review", hours)];
        let rows: Vec<&Tally> = rows.iter().collect();
        draw(&mut scene, [0.0; 3], 150.0, &rows, true, 0.7);
        let [new, old] = [&scene.sparks[0], &scene.sparks[1]];
        // 23〜24 時間前と 0〜1 時間前の差は、昇る幅の 22/24 より大きい。
        assert!(old.from[1] > new.from[1] + RISE * 22.0 / 24.0);
        // 淡くするのは濃さで、明るさは設定のまま。
        let faint = Ink::new(color("review"), 0.45, 0.7);
        assert_eq!(bytemuck::bytes_of(&new.ink), bytemuck::bytes_of(&faint));
    }

    #[test]
    fn 粒の明るさは_設定の段の値になる() {
        use crate::settings::Motes;
        let rows = [tally("merged", vec![1; 24])];
        let rows: Vec<&Tally> = rows.iter().collect();
        for (motes, power) in [
            (Motes::Faint, 0.4),
            (Motes::Standard, 0.7),
            (Motes::Bright, 2.2),
        ] {
            assert_eq!(motes.power(), Some(power));
            let mut scene = Scene::default();
            draw(&mut scene, [0.0; 3], 150.0, &rows, false, power);
            let ink = Ink::new(color("merged"), 1.0, power);
            assert!(
                scene
                    .sparks
                    .iter()
                    .all(|spark| bytemuck::bytes_of(&spark.ink) == bytemuck::bytes_of(&ink)),
                "{motes:?}"
            );
        }
        assert_eq!(Motes::Off.power(), None);
        assert_eq!(Motes::default(), Motes::Standard);
    }
}
