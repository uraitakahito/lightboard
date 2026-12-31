//! 現況の GitHub の台座と、その上の紋の看板（roster の t-c53r。CEO が選んだ案 D）。
//!
//! 軸の真ん中の、輪の並びの奥の CEO の印より上の空に台を浮かべ（外のクラウドは「インターネットの向こう」に在るので。
//! brief-58・CEO が選んだ案 D）、測る repo（actions-stopwatch の一覧の順）を光の塊で並べる。
//! - **塊の色**: repo の CI の今（走っている = 青・落ちた = 赤と ×・通った = 緑・まだ無い = 灰）。走っている間は縁を白い粒が上る。
//! - **弧**: 課題の Key を受け持つメンバーから、その Key の今の PR の run の repo の塊へ、CI の色で。走っている間は粒が流れる。
//! - **merge の返り**: 仕事の記録の merged（3 時間の内・PR の repo が塊に在る物）で、塊から merge したメンバーへ緑の弧と粒。
//! - **release の柱**: tag の push の run（branch が `v` で始まる）で、塊から白い柱と星。走っている間は伸び縮みする。
//!
//! - **紋の看板**: 台の真上（release の柱の頭より上）に、GitHub の mark を暗い地に白 1 色で描く。mark は server が手元の
//!   file から読んだ輪郭（`GET /api/github-mark`）で、無ければ描かない。指針の「込んだ背に置かない」「地との差」に合わせ、
//!   先例の印（`dest.rs`）と同じ地 `#24292f` に、まわりを mark の大きさの 25% 空けて載せる。押すと GitHub を新しい tab で開く。
//!
//! CI の記録が無い（聞く先の設定が無い・読めない）時は、台座を描かない。読めない・止まった時は、台座の在るはずの所に 1 行の札を
//! 出す（[`note_rect`]。roster の t-kjxc）。設定が在る時は、全体が入る目（`fitted`）に看板の頭を収める
//! （[`sign_top`]。奥の空は、目の収めの外だと最初の目で上に切れる）。台・塊・札は板から離す目（`uncover`）には入れない（目が
//! 引いて名札が詰まらないように）。
use std::collections::HashMap;
use std::f32::consts::TAU;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, Vec2, vec2};
use lightboard_core::board::{Board, Member, Work};
use lightboard_core::graph::ci::Attempt;
use lightboard_core::mark::{Fill, Mark as Outline};
use std::sync::Arc;

use super::plan::{Plan, role};
use crate::i18n::{t, t_with};
use crate::network::stage::Role;
use crate::network::view::GROUND;
use crate::scene::{Beam, Ground, Ink, Mark, Patch, Point, Scene, Sign, Spark, View, curve};

const PASS: Color32 = Color32::from_rgb(80, 220, 140);
const FAIL: Color32 = Color32::from_rgb(255, 92, 92);
const RUN: Color32 = Color32::from_rgb(110, 200, 255);
const IDLE: Color32 = Color32::from_rgb(120, 135, 160);
const SHIP: Color32 = Color32::from_rgb(235, 240, 255);
const INK: Color32 = Color32::from_rgb(196, 212, 232);
/// merge の返りを描く長さ（CI の記録の期間と同じ 3 時間）。
const WINDOW: i64 = 3 * 3_600_000;
/// 台の奥行きの半分・塊の半分・塊の間。
const PLINTH: f32 = 34.0;
const BLOCK: f32 = 11.0;
const BLOCK_GAP: f32 = 46.0;
/// 台の上の面の高さ（台の底から）と、輪の並びの奥の端から台の真ん中までの距離。
const TOP: f32 = 14.0;
const AHEAD: f32 = 80.0;
/// release の柱の高さ（走っている間は低く、伸び縮みする）。
const PILLAR: f32 = 100.0;
const PILLAR_LIVE: f32 = 70.0;
/// 札の段の数（並びの 3 つおきに、台の下へずらす）と、1 段目の真ん中の台の下の手前の角からの深さ・段の間（px）。
const ROWS: usize = 3;
const LABEL_DROP: f32 = 22.0;
const LABEL_STEP: f32 = 18.0;
/// release の柱の頭の星の大きさ。
const STAR: f32 = 11.0;
/// 紋の看板: mark の 3D の大きさ（直径）・画面の大きさの下限と上限（px）。
const SIGN: f32 = 26.0;
/// 看板の真ん中の、台の上の面からの高さ: 柱の根（塊の上の面）から柱の頭・星を越え、地の半分と 4 を空けた所（台の底から
/// およそ 170）。真ん中の塊の柱が看板の後ろを通っても、柱の頭・星・札が mark に重ならない（review-16 の指摘 1）。
const SIGN_LIFT: f32 = 2.0 * BLOCK + PILLAR + STAR + SIGN * (1.0 + 2.0 * CLEAR) / 2.0 + 4.0;
/// mark の画面の直径の下限と上限（px）。遠くて下限を割る時は下限で描く。
const SIGN_MIN: f32 = 24.0;
const SIGN_MAX: f32 = 96.0;
/// 看板の地（先例の印と同じ）と、まわりの空き（mark の大きさに対する割合）。
const PLATE: Color32 = Color32::from_rgb(36, 41, 47);
const CLEAR: f32 = 0.25;
/// 下の板から離す長さ（px）。
const PANEL_GAP: f32 = 12.0;
/// CI の 1 行の札: 字の大きさ・地の中の余白・台座や看板から離す長さ・板の間の枠の縁から離す長さ（px）。
const NOTE_FONT: f32 = 12.0;
pub(super) const NOTE_PAD: Vec2 = vec2(8.0, 4.0);
const NOTE_GAP: f32 = 8.0;
const NOTE_EDGE: f32 = 8.0;

/// repo の CI の今。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    Failed,
    Passed,
}

impl State {
    /// 試み 1 つの今。落ちたは core の決め（`failure`・`timed_out`・`startup_failure` と時間の上限）と同じ。取り消し・飛ばし
    /// などは数えない（None）。
    fn of(attempt: &Attempt) -> Option<Self> {
        if attempt.live {
            return Some(Self::Running);
        }
        match attempt.conclusion.as_deref() {
            _ if attempt.hit_time_limit => Some(Self::Failed),
            Some("success") => Some(Self::Passed),
            Some("failure" | "timed_out" | "startup_failure") => Some(Self::Failed),
            _ => None,
        }
    }

    /// 試みの組の今: workflow ごとに、数える試みのうち始まりのいちばん遅い物を取り、どれかが走っていれば走っている、
    /// どれかが落ちていれば落ちた、みな通れば通った（1 つの PR で ci.yml と docs.yml が走る repo でも、ci の落ちを見落とさない）。
    fn combined<'a>(attempts: impl Iterator<Item = &'a Attempt>) -> Option<Self> {
        let mut latest: HashMap<&str, &Attempt> = HashMap::new();
        for attempt in attempts.filter(|a| Self::of(a).is_some()) {
            let slot = latest.entry(attempt.workflow.as_str()).or_insert(attempt);
            if (attempt.start, attempt.attempt) > (slot.start, slot.attempt) {
                *slot = attempt;
            }
        }
        let states: Vec<Self> = latest.values().filter_map(|a| Self::of(a)).collect();
        [Self::Running, Self::Failed, Self::Passed]
            .into_iter()
            .find(|state| states.contains(state))
    }

    fn color(self) -> Color32 {
        match self {
            Self::Running => RUN,
            Self::Failed => FAIL,
            Self::Passed => PASS,
        }
    }
}

/// 台座の上の塊 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// `owner/repo`。
    pub repo: String,
    /// 塊の真ん中。
    pub at: Point,
    pub state: Option<State>,
    /// 3 時間の内の merge の数。
    pub merged: usize,
}

/// 2 点を結ぶ弧（メンバーから塊へ・塊からメンバーへ）。
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub from: Point,
    pub to: Point,
    pub state: State,
}

/// release の柱。
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub base: Point,
    pub tag: String,
    pub live: bool,
}

/// 1 枚の間に描く台座（data から組み、3D の物と札の両方が使う）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plinth {
    /// 台の上の面の真ん中と、横の幅の半分。
    pub center: Option<(Point, f32)>,
    pub blocks: Vec<Block>,
    /// メンバーから塊への弧（CI の色）。
    pub runs: Vec<Link>,
    /// 塊からメンバーへの merge の返り。
    pub merges: Vec<Link>,
    pub releases: Vec<Release>,
}

/// 課題の Key（小文字。repo のメンバーの `<Key>.<名>` は Key の分）。
fn key_of(task: &str) -> String {
    task.split('.').next().unwrap_or(task).to_ascii_lowercase()
}

/// run を受け持つ課題の Key（小文字）: 今居るメンバーの課題に結べていればその Key（branch の頭が外へ書く名の物も。
/// [`lightboard_core::board::tasks_of`]）、無ければ branch の頭の Key。
fn task_of(attempt: &Attempt) -> Option<String> {
    let lane = attempt.lane.as_deref().map(key_of);
    lane.or_else(|| attempt.key.clone())
}

/// 課題の PR を出す側か（Software Engineer・Sustaining Engineer・Tech Lead と repo のメンバー）。
fn doer(member: &Member) -> bool {
    matches!(
        role(member),
        Role::SoftwareEngineer | Role::SustainingEngineer | Role::TechLead
    )
}

/// 課題の Key を受け持つ者の置き場（同じ Key の者がいくつもあれば、みな）。
fn owners(members: &[Member], spots: &[Option<Point>], key: &str) -> Vec<Point> {
    members
        .iter()
        .zip(spots)
        .filter(|(m, _)| doer(m) && m.task.as_deref().map(key_of).as_deref() == Some(key))
        .filter_map(|(_, at)| *at)
        .collect()
}

/// `https://github.com/<owner>/<repo>/pull/<n>` の `owner/repo`。
fn pull_repo(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://github.com/")?;
    let mut parts = rest.split('/');
    let (owner, repo, pull) = (parts.next()?, parts.next()?, parts.next()?);
    (pull == "pull").then(|| format!("{owner}/{repo}"))
}

/// tag の push の run の tag（`v` の後が `.` で区切った数字の組の物だけ。後ろの `-rc.1`・`+…` は付いてよい。`v1`・`v2.x`
/// の保守の branch や `vendor-…` は入れない）。
fn release_tag(attempt: &Attempt) -> Option<&str> {
    let tag = attempt
        .branch
        .as_deref()
        .filter(|_| attempt.event == "push")?;
    let core = tag.strip_prefix('v')?.split(['-', '+']).next()?;
    let parts: Vec<&str> = core.split('.').collect();
    let numbers = parts
        .iter()
        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    (parts.len() >= 2 && numbers).then_some(tag)
}

/// release の柱の今の高さ（走っている間は低く、伸び縮みする）。
fn pillar(live: bool, time: f32) -> f32 {
    if live {
        PILLAR_LIVE * (0.6 + 0.4 * (0.5 + 0.5 * (time * 0.4 * TAU).sin()))
    } else {
        PILLAR
    }
}

impl Plinth {
    /// `spots` はメンバーごとの今の置き場（`members` と同じ並び）。
    pub fn of(plan: &Plan, members: &[Member], spots: &[Option<Point>], board: &Board) -> Self {
        let Some(ci) = board.ci.as_ref().and_then(|ci| ci.ready()) else {
            return Self::default();
        };
        let Some(center) = spot(plan) else {
            return Self::default();
        };
        let count = ci.repos.len();
        let half = count.max(1) as f32 * BLOCK_GAP / 2.0 + 14.0;
        let first = center[0] - count.saturating_sub(1) as f32 * BLOCK_GAP / 2.0;
        let latest = |repo: &str| State::combined(ci.attempts.iter().filter(|a| a.repo == repo));
        let now = board.now;
        let merged: Vec<&Work> = board
            .work
            .ready()
            .map(|done| &done.recent[..])
            .unwrap_or_default()
            .iter()
            .filter(|w| w.kind == "merged" && now - w.at < WINDOW)
            .filter(|w| {
                let repo = w.target.as_deref().and_then(pull_repo);
                repo.is_some_and(|repo| ci.repos.iter().any(|r| r.name == repo))
            })
            .collect();
        let merged_repo = |w: &Work| w.target.as_deref().and_then(pull_repo);
        let blocks: Vec<Block> = ci
            .repos
            .iter()
            .enumerate()
            .map(|(k, repo)| Block {
                repo: repo.name.clone(),
                at: [first + k as f32 * BLOCK_GAP, center[1] + BLOCK, center[2]],
                state: latest(&repo.name),
                merged: merged
                    .iter()
                    .filter(|w| merged_repo(w).as_deref() == Some(&repo.name))
                    .count(),
            })
            .collect();
        let block = |repo: &str| blocks.iter().find(|b| b.repo == repo).map(|b| b.at);
        let owners = |key: &str| owners(members, spots, key);
        let mut runs = Vec::new();
        let pulls: Vec<(&Attempt, String)> = ci
            .attempts
            .iter()
            .filter(|a| a.event == "pull_request")
            .filter_map(|a| Some((a, task_of(a)?)))
            .collect();
        let mut keys: Vec<&str> = pulls.iter().map(|(_, key)| key.as_str()).collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            // Key の PR の run のうち、いちばん新しい物の repo の、workflow ごとの最新をまとめた今。
            let of_key = pulls.iter().filter(|(_, k)| k == key).map(|(a, _)| *a);
            let Some(newest) = of_key.clone().max_by_key(|a| a.start) else {
                continue;
            };
            let same = of_key.filter(|a| a.repo == newest.repo);
            let (Some(to), Some(state)) = (block(&newest.repo), State::combined(same)) else {
                continue;
            };
            let top = [to[0], to[1] + BLOCK, to[2]];
            runs.extend(owners(key).into_iter().map(|from| Link {
                from,
                to: top,
                state,
            }));
        }
        let mut merges = Vec::new();
        for work in &merged {
            let Some(at) = merged_repo(work).and_then(|repo| block(&repo)) else {
                continue;
            };
            let from = [at[0], at[1] + BLOCK, at[2]];
            // merge したセッション（記録の送り手）へ。今居なければ、Key を受け持つ者へ。
            let by = work.by.as_deref().and_then(|by| {
                let n = members.iter().position(|m| m.name == by)?;
                spots.get(n).copied().flatten()
            });
            let to = by.map_or_else(|| owners(&work.key.to_ascii_lowercase()), |at| vec![at]);
            merges.extend(to.into_iter().map(|to| Link {
                from,
                to,
                state: State::Passed,
            }));
        }
        // (repo, tag) ごとに 1 本（tag の push で release.yml と docs.yml が走っても、流し直しても重ねない）。落ちた release は
        // 柱を立てない（「Released」と読めないように）。
        let mut tags: Vec<(&str, &str)> = ci
            .attempts
            .iter()
            .filter_map(|a| Some((a.repo.as_str(), release_tag(a)?)))
            .collect();
        tags.sort_unstable();
        tags.dedup();
        let releases = tags
            .into_iter()
            .filter_map(|(repo, tag)| {
                let runs = ci.attempts.iter();
                let runs = runs.filter(|a| a.repo == repo && release_tag(a) == Some(tag));
                let state = State::combined(runs)?;
                let at = block(repo)?;
                (state != State::Failed).then(|| Release {
                    base: [at[0], at[1] + BLOCK, at[2]],
                    tag: tag.to_owned(),
                    live: state == State::Running,
                })
            })
            .collect();
        Self {
            center: Some((center, half)),
            blocks,
            runs,
            merges,
            releases,
        }
    }

    /// 3D の物。`time` は動きの時刻（動きを減らす時は 0）。
    pub fn scene(&self, scene: &mut Scene, time: f32) {
        let Some(([x, y, z], half)) = self.center else {
            return;
        };
        // 3 段の台（四角の縁）と、上の面の格子。
        let floor = y - TOP;
        for (h, w, o) in [
            (1.0, half + 16.0, 0.4),
            (7.0, half + 8.0, 0.55),
            (TOP, half, 0.7),
        ] {
            let ink = Ink::new(INK, o, 1.1);
            outline(scene, [x, floor + h, z], [w, PLINTH], ink, 0.9);
        }
        let cells = (half / PLINTH).ceil().max(1.0) as i32;
        for k in -cells + 1..cells {
            scene.patches.push(Patch::new(
                Ground::Grid(8.0),
                [x + k as f32 * PLINTH, y, z],
                PLINTH,
                Ink::new(INK, 0.25, 1.0),
            ));
        }
        for block in &self.blocks {
            let at = block.at;
            let color = block.state.map_or(IDLE, State::color);
            let ink = Ink::new(color, 0.95, 1.7);
            let low = outline(
                scene,
                [at[0], at[1] - BLOCK, at[2]],
                [BLOCK, BLOCK],
                ink,
                1.2,
            );
            let high = outline(
                scene,
                [at[0], at[1] + BLOCK, at[2]],
                [BLOCK, BLOCK],
                ink,
                1.2,
            );
            for k in 0..4 {
                scene.beams.push(beam(low[k], high[k], 1.2, ink));
            }
            scene
                .marks
                .push(Mark::new(Sign::Glow, at, 12.0, Ink::new(color, 0.55, 1.4)));
            match block.state {
                Some(State::Running) => scene.sparks.push(Spark {
                    from: low[3],
                    phase: 0.0,
                    bend: [
                        (low[3][0] + high[3][0]) / 2.0,
                        low[3][1],
                        (low[3][2] + high[3][2]) / 2.0,
                    ],
                    radius: 3.0,
                    to: high[3],
                    speed: 0.35,
                    ink: Ink::new(Color32::WHITE, 1.0, 2.4),
                }),
                Some(State::Failed) => scene.marks.push(Mark::new(
                    Sign::Cross,
                    [at[0], at[1] + BLOCK + 10.0, at[2]],
                    8.0,
                    Ink::new(FAIL, 1.0, 1.8),
                )),
                _ => {}
            }
        }
        for link in &self.runs {
            let ink = Ink::new(link.state.color(), 0.5, 1.1);
            let dash = if link.state == State::Passed {
                6.0
            } else {
                0.0
            };
            let bend = arc(scene, link.from, link.to, 40.0, ink, dash);
            if link.state == State::Running {
                for k in 0..3 {
                    scene.sparks.push(Spark {
                        from: link.from,
                        phase: k as f32 / 3.0,
                        bend,
                        radius: 2.8,
                        to: link.to,
                        speed: 0.3,
                        ink: Ink::new(RUN, 1.0, 2.2),
                    });
                }
            }
        }
        for link in &self.merges {
            let bend = arc(
                scene,
                link.from,
                link.to,
                70.0,
                Ink::new(PASS, 0.65, 1.4),
                0.0,
            );
            scene.sparks.push(Spark {
                from: link.from,
                phase: 0.0,
                bend,
                radius: 3.0,
                to: link.to,
                speed: 0.25,
                ink: Ink::new(PASS, 1.0, 2.4),
            });
        }
        for release in &self.releases {
            let base = release.base;
            let top = [base[0], base[1] + pillar(release.live, time), base[2]];
            scene
                .beams
                .push(beam(base, top, 2.0, Ink::new(SHIP, 0.8, 2.0)));
            scene.marks.push(Mark::new(
                Sign::Star(0.3),
                top,
                STAR,
                Ink::new(SHIP, 1.0, 2.2),
            ));
        }
    }

    /// 塊の札と release の札。板（`rects`）・名札と段の名（`avoid`）・置いた札に重なる札は出さない（[`free`]）。出なかった
    /// 塊の札は、カーソルを合わせた（`hover`）時だけ出す。`time` は柱の高さを決める動きの時刻（[`Self::scene`] と同じ）。
    pub fn labels(
        &self,
        painter: &Painter,
        view: &View,
        [rects, avoid]: [&[Rect]; 2],
        hover: Option<Pos2>,
        time: f32,
    ) {
        let mut placed: Vec<Rect> = Vec::new();
        let font = FontId::proportional(11.5);
        let mut put = |at: Pos2, text: String, color: Color32, force: bool| {
            let galley = painter.layout_no_wrap(text, font.clone(), INK);
            let rect = Align2::LEFT_CENTER.anchor_size(at, galley.size());
            if !force && !free(rect, rects, avoid, &placed) {
                return false;
            }
            placed.push(rect);
            painter.rect_filled(
                rect.expand2(vec2(5.0, 2.0)),
                4.0,
                GROUND.gamma_multiply(0.82),
            );
            painter.vline(rect.left() - 5.0, rect.y_range(), Stroke::new(2.0, color));
            painter.galley(rect.min, galley, INK);
            true
        };
        let mut hidden = Vec::new();
        for (k, block) in self.blocks.iter().enumerate() {
            let at = block.at;
            let Some(on) = view.place([at[0] - BLOCK, at[1] - BLOCK, at[2] + PLINTH]) else {
                continue;
            };
            let dy = LABEL_DROP + (k % ROWS) as f32 * LABEL_STEP;
            let color = block.state.map_or(IDLE, State::color);
            if !put(on + vec2(0.0, dy), block_text(block), color, false) {
                hidden.push((block, on + vec2(0.0, dy), color));
            }
        }
        for release in &self.releases {
            let height = pillar(release.live, time);
            let top = [release.base[0], release.base[1] + height, release.base[2]];
            let Some(on) = view.place(top) else { continue };
            let tag = release.tag.as_str();
            let text = if release.live {
                t_with("github-releasing", [("tag", tag.into())])
            } else {
                t_with("github-released", [("tag", tag.into())])
            };
            put(on + vec2(10.0, 0.0), text, SHIP, false);
        }
        // カーソルの下の塊の札は、重なっても出す（板の上は除く）。
        if let Some(at) = hover.filter(|at| !rects.iter().any(|r| r.contains(*at))) {
            for (block, label, color) in hidden {
                if block_rect(view, block.at).is_some_and(|r| r.expand(4.0).contains(at)) {
                    put(label, block_text(block), color, true);
                }
            }
        }
    }
}

/// 台の上の面の真ん中: 床の上の物と CEO の奥の、CEO の印より上の空（奥の床では Director の段の輪に、CEO と同じ高さでは
/// CEO の印に重なって写る。t-c53r の confirm-6）。輪が無ければ無い。
pub fn spot(plan: &Plan) -> Option<Point> {
    // 奥は床の上の物の範囲（[`Plan::extent`]）の奥の端で測る。班の扇は CEO の真下の要より手前に在るので、Director が居ない
    // 時も CEO の奥に置くよう、CEO の奥行きとの小さい方を取る（AI-137 review-12）。
    let [_, _, back, _] = plan.extent()?;
    let back = back.min(plan.person[2]);
    Some([plan.person[0], plan.person[1] + RAISE + TOP, back - AHEAD])
}

/// 看板の頭。CI の設定が在る時（読めない時の 1 行も台座の所に出す）、全体が入る目に、この点も収める（map.rs の `fitted`）。
pub fn sign_top(plan: &Plan) -> Option<Point> {
    let [x, y, z] = spot(plan)?;
    Some([x, y + SIGN_LIFT + SIGN, z])
}

/// CEO の印より上へ浮かす高さ。
const RAISE: f32 = 110.0;

impl Plinth {
    /// 紋の看板の地の四角（画面）。台座が無い・板を避けられない時は無い（[`plate_spot`]）。
    pub fn sign_plate(&self, view: &View, rects: &[Rect]) -> Option<Rect> {
        let ([x, y, z], _) = self.center?;
        let at = [x, y + SIGN_LIFT, z];
        let center = view.place(at)?;
        // 平らな絵なので、大きさは目の向きでなく奥行きで決める（目を回しても縮まない。review-16 の指摘 2）。
        plate_spot(center, view.unit(view.depth(at)) * SIGN, rects)
    }

    /// 看板を押して開く所: 測る repo の owner の GitHub のページ（owner が 2 つ以上なら、塊の多い owner。同じ数なら並びの先）。
    pub fn owner_href(&self) -> Option<String> {
        let owners: Vec<&str> = self
            .blocks
            .iter()
            .filter_map(|b| b.repo.split_once('/').map(|(owner, _)| owner))
            .collect();
        let count = |owner: &&str| owners.iter().filter(|o| *o == owner).count();
        let best = owners
            .iter()
            .max_by(|a, b| count(a).cmp(&count(b)).then(std::cmp::Ordering::Greater))?;
        Some(format!("https://github.com/{best}"))
    }
}

/// 看板の地の四角: mark の画面の直径 `d` に、まわり 25% の空きを足す。`d` は下限と上限で止める（下限は潰れた mark を
/// 出さない大きさ。遠くても描く）。下の板（`rects`）に掛かれば、板の上の端から 12px 上へずらす。ずらす長さが地の 2 つ分を越える・
/// ずらしても板に掛かる時は描かない。
pub fn plate_spot(center: Pos2, d: f32, rects: &[Rect]) -> Option<Rect> {
    // NaN は描かない。
    if d.is_nan() {
        return None;
    }
    // 遠くて下限を割る時も、下限に揃えて描く（台座が遠い最初の目の位置でも看板が見える。t-c53r の brief-55・CEO の承認）。
    let side = d.clamp(SIGN_MIN, SIGN_MAX) * (1.0 + 2.0 * CLEAR);
    let mut plate = Rect::from_center_size(center, vec2(side, side));
    let hit = rects
        .iter()
        .filter(|r| r.intersects(plate))
        .map(|r| r.top());
    if let Some(top) = hit.reduce(f32::min) {
        let shift = plate.bottom() - (top - PANEL_GAP);
        if shift > side * 2.0 {
            return None;
        }
        plate = plate.translate(vec2(0.0, -shift));
        if rects.iter().any(|r| r.intersects(plate)) {
            return None;
        }
    }
    Some(plate)
}

/// CI の 1 行の札の字（1 行。札が `bounds_width`（板の間の枠の幅）の縁から [`NOTE_EDGE`] の内に収まる幅を越える字は「…」で
/// 切る）。
pub fn note_galley(
    painter: &Painter,
    text: &str,
    color: Color32,
    bounds_width: f32,
) -> Arc<Galley> {
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat::simple(FontId::proportional(NOTE_FONT), color),
    );
    job.wrap = TextWrapping {
        max_width: (bounds_width - 2.0 * NOTE_EDGE - 2.0 * NOTE_PAD.x).max(NOTE_FONT),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    painter.layout_job(job)
}

/// CI を読めない・止まった時の 1 行の札の四角（roster の t-kjxc。CEO が選んだ (a)）。台座の在るはずの所（[`spot`]）を基に置く:
/// 台座を描く時（`plinth` に塊が在る）は塊の札の 3 段の下へ（塊の札を消さない。review-6 の指摘 1）、描かない時は spot に
/// 札の真ん中。名札・段の名・看板（`avoid`）に
/// 掛かれば、台座の上（看板 `sign` が在れば看板の上）へ移し、それでも掛かれば初めの所に置く（知らせを黙って消さない）。どの所も
/// `bounds`（板の間の枠）の内へ寄せる（板の下の札の数は多くないので、`plate_spot` のように板に掛かって消すことはしない）。
/// 輪が無い時と、目の後ろの時は無い。
pub fn note_rect(
    view: &View,
    plan: &Plan,
    plinth: &Plinth,
    size: Vec2,
    bounds: Rect,
    sign: Option<Rect>,
    avoid: &[Rect],
) -> Option<Rect> {
    let [x, y, z] = spot(plan)?;
    let size = size + 2.0 * NOTE_PAD;
    let first = if plinth.blocks.is_empty() {
        Rect::from_center_size(view.place([x, y, z])?, size)
    } else {
        // 塊の札は、塊の下の手前の角（[`Plinth::labels`] と同じ点）から LABEL_DROP + 段 × LABEL_STEP 下に真ん中を置く。いちばん
        // 下の角の 3 段目の下の端より下に置く（目を回すと、塊ごとに角の高さが替わる）。
        let corners = plinth.blocks.iter().filter_map(|block| {
            let at = block.at;
            view.place([at[0] - BLOCK, at[1] - BLOCK, at[2] + PLINTH])
        });
        let low = corners.map(|corner| corner.y).reduce(f32::max)?;
        let below = low + LABEL_DROP + (ROWS - 1) as f32 * LABEL_STEP + NOTE_FONT / 2.0 + NOTE_GAP;
        let center = view.place([x, y, z])?;
        Align2::CENTER_TOP.anchor_size(egui::pos2(center.x, below), size)
    };
    let top = match sign {
        Some(sign) => sign.top(),
        // 看板が無い時（mark の設定が無い・板に掛かる）も、看板の在るはずの所の上の端（release の柱と星より上。review-6 の
        // 指摘 4）。
        None => {
            view.place([x, y + SIGN_LIFT + SIGN * (1.0 + 2.0 * CLEAR) / 2.0, z])?
                .y
        }
    };
    let above =
        Align2::CENTER_BOTTOM.anchor_size(egui::pos2(first.center().x, top - NOTE_GAP), size);
    let inside = |rect: Rect| {
        let room = bounds.shrink(NOTE_EDGE);
        let dx = (room.left() - rect.left()).max(0.0) + (room.right() - rect.right()).min(0.0);
        let dy = (room.top() - rect.top()).max(0.0) + (room.bottom() - rect.bottom()).min(0.0);
        rect.translate(vec2(dx, dy))
    };
    let clear = |rect: &Rect| !avoid.iter().any(|r| r.intersects(rect.expand(2.0)));
    let first = inside(first);
    Some(
        [first, inside(above)]
            .into_iter()
            .find(clear)
            .unwrap_or(first),
    )
}

/// CI の 1 行の札を描く: 看板と同じ暗い地に、注意の色の字。
pub fn paint_note(painter: &Painter, rect: Rect, galley: Arc<Galley>, color: Color32) {
    painter.rect_filled(rect, 6.0, PLATE);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, color.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + NOTE_PAD, galley, color);
}

/// 看板の塗る行（[`rows`]）。
pub type Rows = Vec<(f32, Vec<(f32, f32)>)>;

/// 地の四角の中の mark の直径（まわりの空きを除いた分）。
pub fn mark_size(plate: Rect) -> f32 {
    plate.width() / (1.0 + 2.0 * CLEAR)
}

/// 直径 `d` px の mark を塗る行: 上から 1px ごとの、真ん中からの y と、mark の塗りの規則（偶奇か巻き数）で塗る x の区間
/// （真ん中からの差）。
pub fn rows(mark: &Outline, d: f32) -> Rows {
    let r = d / 2.0;
    let count = d.ceil().max(0.0) as usize;
    (0..count)
        .map(|i| {
            let dy = -r + i as f32 + 0.5;
            // mark の y は上が正。
            let y = -dy / r;
            // 輪郭が行をまたぐ所と、またぐ向き（上へ +1・下へ -1）。
            let mut xs: Vec<(f32, i32)> = Vec::new();
            for line in &mark.outlines {
                for (k, a) in line.iter().enumerate() {
                    let b = line[(k + 1) % line.len()];
                    if (a[1] > y) != (b[1] > y) {
                        let x = a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                        xs.push((x * r, if b[1] > a[1] { 1 } else { -1 }));
                    }
                }
            }
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            // 左から足していき、塗る所に入った x から出た x までを 1 つの区間にする。
            let inside = |w: i32| match mark.fill {
                Fill::EvenOdd => w % 2 != 0,
                Fill::NonZero => w != 0,
            };
            let (mut spans, mut w, mut from) = (Vec::new(), 0, 0.0);
            for (x, dir) in xs {
                let was = inside(w);
                w += match mark.fill {
                    Fill::EvenOdd => 1,
                    Fill::NonZero => dir,
                };
                match (was, inside(w)) {
                    (false, true) => from = x,
                    (true, false) => spans.push((from, x)),
                    _ => {}
                }
            }
            (dy, spans)
        })
        .collect()
}

/// 看板を描く: 暗い地（角の丸い四角）と、白 1 色の mark（影も光も足さない）。`rows` は画素（`ppp` は 1 点の画素の数）で作った
/// 物で、行を画素の真ん中に揃えて 1 画素の太さで引く（Retina でも縁が 2 画素の段にならない。review-16 の提案 3）。
pub fn paint_sign(painter: &Painter, plate: Rect, rows: &Rows, ppp: f32) {
    painter.rect_filled(plate, plate.width() * 0.12, PLATE);
    let c = plate.center();
    let top = (c.y * ppp - rows.len() as f32 / 2.0).round();
    let stroke = Stroke::new(1.0 / ppp, Color32::WHITE);
    for (i, (_, spans)) in rows.iter().enumerate() {
        let y = (top + i as f32 + 0.5) / ppp;
        for (from, to) in spans {
            painter.hline(c.x + from / ppp..=c.x + to / ppp, y, stroke);
        }
    }
}

/// 札の四角が空いた所か: 板から 4px・名札と段の名と置いた札から 2px 離れている。
fn free(rect: Rect, rects: &[Rect], avoid: &[Rect], placed: &[Rect]) -> bool {
    !rects.iter().any(|r| r.intersects(rect.expand(4.0)))
        && !avoid
            .iter()
            .chain(placed)
            .any(|r| r.intersects(rect.expand(2.0)))
}

/// 塊の札の字（`lightboard · CI running · 2 merged`。日英とも英字）。
fn block_text(block: &Block) -> String {
    let name = block.repo.rsplit('/').next().unwrap_or(&block.repo);
    let mut parts = vec![name.to_owned()];
    match block.state {
        Some(State::Running) => parts.push(t("github-ci-running")),
        Some(State::Failed) => parts.push(t("github-ci-failed")),
        _ => {}
    }
    if block.merged > 0 {
        parts.push(t_with("github-merged", [("count", block.merged.into())]));
    }
    parts.join(" · ")
}

/// 塊が画面で占める四角（上と下の角を映した物）。
fn block_rect(view: &View, [x, y, z]: Point) -> Option<Rect> {
    let corners = [-1.0, 1.0].into_iter().flat_map(|sx| {
        [-1.0, 1.0].into_iter().flat_map(move |sy| {
            [-1.0, 1.0].map(|sz| [x + sx * BLOCK, y + sy * BLOCK, z + sz * BLOCK])
        })
    });
    let points: Vec<Pos2> = corners.filter_map(|p| view.place(p)).collect();
    (!points.is_empty()).then(|| Rect::from_points(&points))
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

/// 平らな四角の縁（横の半分・奥の半分）。角を返す。
fn outline(
    scene: &mut Scene,
    [x, y, z]: Point,
    [w, d]: [f32; 2],
    ink: Ink,
    radius: f32,
) -> [Point; 4] {
    let c = [
        [x - w, y, z - d],
        [x + w, y, z - d],
        [x + w, y, z + d],
        [x - w, y, z + d],
    ];
    for k in 0..4 {
        scene.beams.push(beam(c[k], c[(k + 1) % 4], radius, ink));
    }
    c
}

/// `from` から `to` へ、`high` だけ持ち上げた弧（16 本の線）。曲げの点を返す。
fn arc(scene: &mut Scene, from: Point, to: Point, high: f32, ink: Ink, dash: f32) -> Point {
    let bend = [
        (from[0] + to[0]) / 2.0,
        from[1].max(to[1]) + high,
        (from[2] + to[2]) / 2.0,
    ];
    let mut last = from;
    for k in 1..=16 {
        let at = curve(from, bend, to, k as f32 / 16.0);
        scene.beams.push(Beam {
            from: last,
            radius: 0.9,
            to: at,
            dash,
            ink,
        });
        last = at;
    }
    bend
}

#[cfg(test)]
mod tests {
    use lightboard_core::board::{Done, Flow, Pace, Work};
    use lightboard_core::graph::ci::{Ci, Repo, State as Collecting};
    use lightboard_core::section::Section;

    use super::super::plan::plan;
    use super::*;

    const NOW: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;
    const OWNER: &str = "acme";

    fn member(id: &str, role: &str, task: Option<&str>) -> Member {
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some(role.to_owned()),
            project: Some("w-garden".to_owned()),
            org: None,
            task: task.map(str::to_owned),
            address: Some(task.unwrap_or(id).to_owned()),
            lead: (role != "tpm").then(|| "tpm".to_owned()),
            tier: None,
            model: None,
            effort: None,
            since: NOW - 60 * MINUTE,
            active: None,
            wait: None,
            still: None,
            pace: Pace::Quiet,
        }
    }

    fn members() -> Vec<Member> {
        vec![
            member("tpm", "tpm", None),
            member("swe", "software-engineer", Some("APP-1")),
            member("lead", "tech-lead", Some("APP-2")),
            member("part", "software-engineer", Some("APP-2.web")),
            member("ops", "devops-engineer", Some("APP-3")),
        ]
    }

    fn repo(name: &str) -> String {
        format!("{OWNER}/{name}")
    }

    /// `repo` の run の試み。`end` が無ければ走っている。
    fn attempt(
        name: &str,
        event: &str,
        branch: &str,
        key: Option<&str>,
        start: i64,
        end: Option<i64>,
        ok: bool,
    ) -> Attempt {
        Attempt {
            repo: repo(name),
            run: start / 1000,
            attempt: 1,
            workflow: ".github/workflows/ci.yml".to_owned(),
            event: event.to_owned(),
            branch: Some(branch.to_owned()),
            title: None,
            key: key.map(str::to_owned),
            lane: None,
            status: if end.is_some() {
                "completed"
            } else {
                "in_progress"
            }
            .to_owned(),
            conclusion: end.map(|_| if ok { "success" } else { "failure" }.to_owned()),
            hit_time_limit: false,
            url: String::new(),
            start,
            end,
            live: end.is_none(),
            failed_at: None,
            running: Vec::new(),
            waiting: Vec::new(),
        }
    }

    fn merged(key: &str, name: &str, ago: i64) -> Work {
        Work {
            id: format!("{key}-{name}-{ago}"),
            kind: "merged".to_owned(),
            key: key.to_owned(),
            by: None,
            at: NOW - ago,
            verdict: None,
            target: Some(format!("https://github.com/{OWNER}/{name}/pull/7")),
            project: None,
        }
    }

    const NAMES: [&str; 7] = ["web", "api", "cli", "docs", "infra", "site", "tools"];

    /// 7 repo の CI（web: APP-1 の PR が走る・api: APP-2 の PR が落ちた・cli: 通った・docs: release が走る・ほかは run が無い）と
    /// merge の記録。
    fn board(members: &[Member]) -> Board {
        let attempts = vec![
            attempt(
                "web",
                "pull_request",
                "app-1/impl",
                Some("app-1"),
                NOW - 50 * MINUTE,
                Some(NOW - 40 * MINUTE),
                false,
            ),
            attempt(
                "web",
                "pull_request",
                "app-1/impl",
                Some("app-1"),
                NOW - 5 * MINUTE,
                None,
                true,
            ),
            attempt(
                "api",
                "pull_request",
                "app-2/impl",
                Some("app-2"),
                NOW - 30 * MINUTE,
                Some(NOW - 20 * MINUTE),
                false,
            ),
            attempt(
                "cli",
                "push",
                "main",
                None,
                NOW - 30 * MINUTE,
                Some(NOW - 25 * MINUTE),
                true,
            ),
            attempt("docs", "push", "v1.2.0", None, NOW - 3 * MINUTE, None, true),
            // 受け持つ者の居ない Key と、DevOps の Key。
            attempt(
                "cli",
                "pull_request",
                "app-9/impl",
                Some("app-9"),
                NOW - 9 * MINUTE,
                Some(NOW - 8 * MINUTE),
                true,
            ),
            attempt(
                "cli",
                "pull_request",
                "app-3/impl",
                Some("app-3"),
                NOW - 9 * MINUTE,
                Some(NOW - 8 * MINUTE),
                true,
            ),
        ];
        let ci = Ci {
            state: Collecting::Running,
            state_since: None,
            resumes: None,
            until: Some(NOW),
            since: None,
            repos: NAMES
                .iter()
                .map(|name| Repo {
                    name: repo(name),
                    until: Some(NOW),
                    since: None,
                    failures: 0,
                })
                .collect(),
            attempts,
            truncated: false,
        };
        let work = Done {
            recent: vec![
                merged("APP-1", "web", 20 * MINUTE),
                merged("APP-1", "web", 40 * MINUTE),
                // 3 時間より前と、測っていない repo。
                merged("APP-1", "web", 200 * MINUTE),
                merged("APP-1", "elsewhere", 10 * MINUTE),
            ],
            ..Done::default()
        };
        Board {
            now: NOW,
            members: Section::Ready(members.to_vec()),
            messages: Section::Ready(Flow::default()),
            pages: Section::Ready(Default::default()),
            ci: Some(Section::Ready(ci)),
            work: Section::Ready(work),
        }
    }

    fn built(members: &[Member], board: &Board) -> Plinth {
        let plan = plan(members, &[]);
        let spots: Vec<Option<Point>> = plan.spots.iter().copied().map(Some).collect();
        Plinth::of(&plan, members, &spots, board)
    }

    #[test]
    fn ci_の記録が無ければ_何も描かない() {
        let members = members();
        let mut board = board(&members);
        board.ci = None;
        let plinth = built(&members, &board);
        assert_eq!(plinth, Plinth::default());
        let mut scene = Scene::default();
        plinth.scene(&mut scene, 0.0);
        assert!(scene.beams.is_empty() && scene.marks.is_empty() && scene.sparks.is_empty());
    }

    #[test]
    fn 測る_repo_を一覧の順に並べ_色は_ci_の今() {
        let members = members();
        let plinth = built(&members, &board(&members));
        let names: Vec<&str> = plinth.blocks.iter().map(|b| b.repo.as_str()).collect();
        assert_eq!(
            names,
            NAMES
                .map(|n| format!("{OWNER}/{n}"))
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        let states: Vec<Option<State>> = plinth.blocks.iter().map(|b| b.state).collect();
        assert_eq!(
            states,
            [
                Some(State::Running),
                Some(State::Failed),
                Some(State::Passed),
                Some(State::Running),
                None,
                None,
                None
            ]
        );
        // 左から右へ、同じ間で、台の真ん中に揃う。
        let xs: Vec<f32> = plinth.blocks.iter().map(|b| b.at[0]).collect();
        assert!(
            xs.windows(2)
                .all(|w| (w[1] - w[0] - BLOCK_GAP).abs() < 1e-3),
            "{xs:?}"
        );
        let (center, _) = plinth.center.unwrap();
        assert!((xs[3] - center[0]).abs() < 1e-3);
        // 台は床の上の物と CEO の奥（目から遠い側）の、CEO の印より上の空に浮かべる。
        let plan = plan(&members, &[]);
        let back = plan.extent().unwrap()[2].min(plan.person[2]);
        assert_eq!(
            center,
            [plan.person[0], plan.person[1] + RAISE + TOP, back - AHEAD]
        );
        assert!(
            plinth
                .blocks
                .iter()
                .all(|b| b.at[2] < back && b.at[1] > plan.person[1] + RAISE)
        );
    }

    #[test]
    fn 弧は_key_を受け持つ者から今の_pr_の_repo_へ_受け持ちの居ない_key_には描かない() {
        let members = members();
        let board = board(&members);
        let plan = plan(&members, &[]);
        let plinth = built(&members, &board);
        let top = |name: &str| {
            let at = plinth
                .blocks
                .iter()
                .find(|b| b.repo == repo(name))
                .unwrap()
                .at;
            [at[0], at[1] + BLOCK, at[2]]
        };
        let links: Vec<(Point, Point, State)> = plinth
            .runs
            .iter()
            .map(|l| (l.from, l.to, l.state))
            .collect();
        assert_eq!(
            links,
            [
                // APP-1: 今の PR（走っている）の web へ。前の落ちた回は見ない。
                (plan.spots[1], top("web"), State::Running),
                // APP-2: Tech Lead と repo のメンバーの両方から。
                (plan.spots[2], top("api"), State::Failed),
                (plan.spots[3], top("api"), State::Failed),
            ]
        );
    }

    #[test]
    fn 弧は_外へ書く名で結んだ_run_も_受け持つ者から引く() {
        let members = vec![
            member("tpm", "tpm", None),
            member("swe", "software-engineer", Some("local-1")),
        ];
        // branch の頭は外へ書く名（EXAMPLE-1）で、server が名簿の Key（local-1）に結んだ物。
        let bound = Attempt {
            lane: Some("local-1".to_owned()),
            ..attempt(
                "web",
                "pull_request",
                "example-1/impl",
                Some("example-1"),
                NOW - 5 * MINUTE,
                None,
                true,
            )
        };
        let board = web_board(&members, vec![bound]);
        let plan = plan(&members, &[]);
        let plinth = built(&members, &board);
        let at = plinth.blocks[0].at;
        let links: Vec<(Point, Point, State)> = plinth
            .runs
            .iter()
            .map(|l| (l.from, l.to, l.state))
            .collect();
        assert_eq!(
            links,
            [(plan.spots[1], [at[0], at[1] + BLOCK, at[2]], State::Running)]
        );
    }

    #[test]
    fn merge_の返りは_3_時間の内で測る_repo_の物だけ() {
        let members = members();
        let plan = plan(&members, &[]);
        let plinth = built(&members, &board(&members));
        assert_eq!(plinth.merges.len(), 2);
        assert!(plinth.merges.iter().all(|l| l.to == plan.spots[1]));
        let web = plinth
            .blocks
            .iter()
            .find(|b| b.repo == repo("web"))
            .unwrap();
        assert_eq!(web.merged, 2);
        assert!(
            plinth
                .blocks
                .iter()
                .filter(|b| b.repo != repo("web"))
                .all(|b| b.merged == 0)
        );
    }

    #[test]
    fn release_は_v_で始まる_branch_の_push_で_柱と星を立てる() {
        let members = members();
        let plinth = built(&members, &board(&members));
        assert_eq!(plinth.releases.len(), 1);
        let release = &plinth.releases[0];
        assert_eq!(release.tag, "v1.2.0");
        assert!(release.live);
        let mut scene = Scene::default();
        plinth.scene(&mut scene, 0.0);
        // 星は柱の頭に 1 つ（大きさ 11）、× は落ちた塊にだけ 1 つ（大きさ 8）。
        let sized = |radius: f32| scene.marks.iter().filter(|m| m.radius == radius).count();
        assert_eq!(sized(11.0), 1);
        assert_eq!(sized(8.0), 1);
    }

    #[test]
    fn 札の字は_repo_の名と_ci_と_merge_の数() {
        let block = Block {
            repo: repo("web"),
            at: [0.0; 3],
            state: Some(State::Running),
            merged: 2,
        };
        assert_eq!(block_text(&block), "web · CI running · 2 merged");
        let quiet = Block {
            state: Some(State::Passed),
            merged: 0,
            ..block
        };
        assert_eq!(block_text(&quiet), "web");
    }

    fn with(mut attempt: Attempt, workflow: &str, conclusion: Option<&str>) -> Attempt {
        attempt.workflow = format!(".github/workflows/{workflow}");
        if attempt.end.is_some() {
            attempt.conclusion = conclusion.map(str::to_owned);
        }
        attempt
    }

    /// web だけを測り、試みを `attempts` にした現況。
    fn web_board(members: &[Member], attempts: Vec<Attempt>) -> Board {
        let mut board = board(members);
        if let Some(Section::Ready(ci)) = board.ci.as_mut() {
            ci.repos.truncate(1);
            ci.attempts = attempts;
        }
        board
    }

    #[test]
    fn 弧と塊の色は_workflow_ごとの最新をまとめ_どれかが落ちていれば落ちた() {
        let members = members();
        let pr = |start: i64, workflow: &str, conclusion: &str| {
            let run = attempt(
                "web",
                "pull_request",
                "app-1/impl",
                Some("app-1"),
                NOW - start * MINUTE,
                Some(NOW - (start - 2) * MINUTE),
                true,
            );
            with(run, workflow, Some(conclusion))
        };
        // ci.yml が落ち、後から始まった docs.yml が通った。
        let board = web_board(
            &members,
            vec![pr(20, "ci.yml", "failure"), pr(10, "docs.yml", "success")],
        );
        let plinth = built(&members, &board);
        assert_eq!(plinth.blocks[0].state, Some(State::Failed));
        assert_eq!(plinth.runs[0].state, State::Failed);
        // ci.yml を流し直して通れば、通った。
        let board = web_board(
            &members,
            vec![
                pr(20, "ci.yml", "failure"),
                pr(10, "docs.yml", "success"),
                pr(5, "ci.yml", "success"),
            ],
        );
        let plinth = built(&members, &board);
        assert_eq!(plinth.blocks[0].state, Some(State::Passed));
        assert_eq!(plinth.runs[0].state, State::Passed);
    }

    #[test]
    fn 取り消しと飛ばしは数えず_一つ前の終わった試みを見る() {
        let members = members();
        let pr = |start: i64, conclusion: &str| {
            let run = attempt(
                "web",
                "pull_request",
                "app-1/impl",
                Some("app-1"),
                NOW - start * MINUTE,
                Some(NOW - (start - 2) * MINUTE),
                true,
            );
            with(run, "ci.yml", Some(conclusion))
        };
        let board = web_board(
            &members,
            vec![pr(30, "success"), pr(10, "cancelled"), pr(5, "skipped")],
        );
        assert_eq!(built(&members, &board).blocks[0].state, Some(State::Passed));
        // 取り消しだけなら、run が無いのと同じ（灰で、弧は引かない）。
        let board = web_board(&members, vec![pr(10, "cancelled")]);
        let plinth = built(&members, &board);
        assert_eq!(plinth.blocks[0].state, None);
        assert!(plinth.runs.is_empty());
    }

    #[test]
    fn merge_の返りは_merge_したセッションへ_居なければ受け持つ者へ() {
        let members = members();
        let plan = plan(&members, &[]);
        let mut board = board(&members);
        if let Section::Ready(work) = &mut board.work {
            work.recent = vec![Work {
                by: Some("lead.1".to_owned()),
                ..merged("APP-1", "web", 5 * MINUTE)
            }];
        }
        let plinth = built(&members, &board);
        let to: Vec<Point> = plinth.merges.iter().map(|l| l.to).collect();
        assert_eq!(to, [plan.spots[2]]);
        if let Section::Ready(work) = &mut board.work {
            work.recent[0].by = Some("gone.1".to_owned());
        }
        let plinth = super::Plinth::of(
            &plan,
            &members,
            &plan.spots.iter().copied().map(Some).collect::<Vec<_>>(),
            &board,
        );
        let to: Vec<Point> = plinth.merges.iter().map(|l| l.to).collect();
        assert_eq!(to, [plan.spots[1]]);
    }

    #[test]
    fn release_は_repo_と_tag_ごとに_1_本で_落ちた物と_v_の後が数字でない_branch_は立てない() {
        let members = members();
        let push = |branch: &str, workflow: &str, end: Option<i64>, conclusion: &str| {
            let run = attempt("web", "push", branch, None, NOW - 9 * MINUTE, end, true);
            with(run, workflow, Some(conclusion))
        };
        let done = Some(NOW - 2 * MINUTE);
        let board = web_board(
            &members,
            vec![
                push("v1.3.0", "release.yml", done, "success"),
                push("v1.3.0", "docs.yml", None, "success"),
                push("v1.2.9", "release.yml", done, "failure"),
                push("v1", "ci.yml", done, "success"),
                push("vendor-x", "ci.yml", done, "success"),
                push("v2.x", "ci.yml", done, "success"),
            ],
        );
        let plinth = built(&members, &board);
        let releases: Vec<(&str, bool)> = plinth
            .releases
            .iter()
            .map(|r| (r.tag.as_str(), r.live))
            .collect();
        assert_eq!(releases, [("v1.3.0", true)]);
    }

    #[test]
    fn 札は板と名札と段の名と置いた札に重なる所に置かない() {
        let at = |x: f32, y: f32| Rect::from_min_size(egui::pos2(x, y), egui::vec2(60.0, 14.0));
        let label = at(100.0, 100.0);
        assert!(free(label, &[], &[], &[]));
        // 板からは 4px、名札・段の名・置いた札からは 2px 離す。
        assert!(!free(label, &[at(163.0, 100.0)], &[], &[]));
        assert!(free(label, &[at(165.0, 100.0)], &[], &[]));
        assert!(!free(label, &[], &[at(161.0, 100.0)], &[]));
        assert!(free(label, &[], &[at(163.0, 100.0)], &[]));
        assert!(!free(label, &[], &[], &[at(140.0, 108.0)]));
    }

    #[test]
    fn 看板は下限と上限で止め_まわりを_25_空ける() {
        let at = egui::pos2(400.0, 300.0);
        // 下限を割っても描かずに済ませず、下限（24）に揃える。
        assert_eq!(mark_size(plate_spot(at, 23.0, &[]).unwrap()), 24.0);
        assert_eq!(mark_size(plate_spot(at, 3.0, &[]).unwrap()), 24.0);
        assert_eq!(plate_spot(at, f32::NAN, &[]), None);
        let plate = plate_spot(at, 40.0, &[]).unwrap();
        assert_eq!(plate.width(), 60.0);
        assert_eq!(plate.center(), at);
        assert_eq!(mark_size(plate), 40.0);
        assert_eq!(plate_spot(at, 300.0, &[]).unwrap().width(), 144.0);
    }

    #[test]
    fn 看板は下の板に掛かれば_板の上の端から_12px_上へずらし_ずらしきれなければ描かない() {
        let at = egui::pos2(400.0, 300.0);
        let card = |top: f32| Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(800.0, 600.0));
        // 地は 270〜330。板の上が 320 なら、下の端を 308 へ。
        let plate = plate_spot(at, 40.0, &[card(320.0)]).unwrap();
        assert_eq!(plate.bottom(), 308.0);
        // ずらす長さが地の 2 つ分（120）を越えれば、描かない。
        assert_eq!(plate_spot(at, 40.0, &[card(190.0)]), None);
        // ずらした先に別の板が在れば、描かない。
        let above = Rect::from_min_max(egui::pos2(0.0, 240.0), egui::pos2(800.0, 262.0));
        assert_eq!(plate_spot(at, 40.0, &[card(320.0), above]), None);
    }

    #[test]
    fn 塗る行は偶奇の規則で_穴を塗らない() {
        // 外の四角（-1..1）と、中の四角（-0.5..0.5）の穴。
        let square = |r: f32| vec![[-r, -r], [r, -r], [r, r], [-r, r]];
        let mark = Outline {
            outlines: vec![square(1.0), square(0.5)],
            fill: Fill::EvenOdd,
        };
        let rows = rows(&mark, 40.0);
        assert_eq!(rows.len(), 40);
        // 真ん中の行は、穴の両側の 2 つの区間。
        let (dy, spans) = &rows[20];
        assert_eq!(*dy, 0.5);
        assert_eq!(spans, &[(-20.0, -10.0), (10.0, 20.0)]);
        // 上の端の行は、穴の外なので 1 つ。
        assert_eq!(rows[0].1, [(-20.0, 20.0)]);
    }

    #[test]
    fn 巻き数の規則では_逆向きの内の輪郭が穴で_同じ向きなら塗る() {
        let square = |r: f32| vec![[-r, -r], [r, -r], [r, r], [-r, r]];
        let back = |r: f32| vec![[-r, -r], [-r, r], [r, r], [r, -r]];
        let hole = Outline {
            outlines: vec![square(1.0), back(0.5)],
            fill: Fill::NonZero,
        };
        assert_eq!(rows(&hole, 40.0)[20].1, [(-20.0, -10.0), (10.0, 20.0)]);
        let filled = Outline {
            outlines: vec![square(1.0), square(0.5)],
            fill: Fill::NonZero,
        };
        assert_eq!(rows(&filled, 40.0)[20].1, [(-20.0, 20.0)]);
        // 重なる同じ向きの 2 つは、合わせて 1 つの区間（偶奇なら重なりが抜ける）。
        let shifted = |dx: f32| {
            vec![
                [dx - 0.5, -0.5],
                [dx + 0.5, -0.5],
                [dx + 0.5, 0.5],
                [dx - 0.5, 0.5],
            ]
        };
        let pair = Outline {
            outlines: vec![shifted(-0.25), shifted(0.25)],
            fill: Fill::NonZero,
        };
        assert_eq!(rows(&pair, 40.0)[20].1, [(-15.0, 15.0)]);
        let odd = Outline {
            fill: Fill::EvenOdd,
            ..pair
        };
        assert_eq!(rows(&odd, 40.0)[20].1, [(-15.0, -5.0), (5.0, 15.0)]);
    }

    #[test]
    fn 看板を押して開くのは_測る_repo_の_owner() {
        let members = members();
        let plinth = built(&members, &board(&members));
        assert_eq!(
            plinth.owner_href().as_deref(),
            Some(format!("https://github.com/{OWNER}").as_str())
        );
        let mixed = Plinth {
            blocks: ["b/x", "a/y", "b/z", "a/w"]
                .iter()
                .map(|repo| Block {
                    repo: (*repo).to_owned(),
                    at: [0.0; 3],
                    state: None,
                    merged: 0,
                })
                .collect(),
            ..Plinth::default()
        };
        // 数が同じなら、並びの先の owner。
        assert_eq!(mixed.owner_href().as_deref(), Some("https://github.com/b"));
        assert_eq!(Plinth::default().owner_href(), None);
    }

    /// 台座の真ん中を、`yaw` だけ回った目で見た図（800×600）。
    fn seen(plinth: &Plinth, yaw: f32) -> View {
        let ([x, y, z], _) = plinth.center.unwrap();
        let camera = crate::scene::Camera {
            target: [x, y + 80.0, z],
            yaw,
            pitch: 0.35,
            distance: 420.0,
        };
        camera.view(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(800.0, 600.0),
        ))
    }

    #[test]
    fn 看板は柱の頭と星より上で_真ん中の塊の_release_の柱と札に重ならない() {
        // 世界の高さ: 地の下の端が、柱の頭と星より上。
        let bottom = SIGN_LIFT - SIGN * (1.0 + 2.0 * CLEAR) / 2.0;
        assert!(bottom > 2.0 * BLOCK + PILLAR + STAR, "{bottom}");
        // 画面: repo 1 つ（看板の真後ろに柱が立つ）の release の柱の頭と星が、地の四角に入らない。
        let members = members();
        let push = attempt(
            "web",
            "push",
            "v1.3.0",
            None,
            NOW - 9 * MINUTE,
            Some(NOW - 2 * MINUTE),
            true,
        );
        let board = web_board(&members, vec![with(push, "release.yml", Some("success"))]);
        let plinth = built(&members, &board);
        let release = &plinth.releases[0];
        let view = seen(&plinth, 0.0);
        let plate = plinth.sign_plate(&view, &[]).unwrap();
        let top = [release.base[0], release.base[1] + PILLAR, release.base[2]];
        let star = view.place(top).unwrap();
        let reach = view.unit(view.depth(top)) * STAR;
        assert!(star.y - reach > plate.bottom(), "{star:?} {plate:?}");
    }

    #[test]
    fn 看板の大きさは目を回しても変わらない() {
        let members = members();
        let plinth = built(&members, &board(&members));
        let width = |yaw: f32| {
            plinth
                .sign_plate(&seen(&plinth, yaw), &[])
                .map(|r| r.width())
        };
        let front = width(0.0).unwrap();
        for yaw in [0.6, 1.4, 1.57, -1.2] {
            let w = width(yaw).unwrap();
            assert!((w - front).abs() < 0.01, "yaw {yaw}: {w} != {front}");
        }
    }

    #[test]
    fn 台座を描く時の_ci_の_1_行は_台の下に出て_塊と看板に重ならず_名札に掛かれば看板の上へ移る() {
        // roster の t-kjxc（plan-2 の review-4 の指摘 1）: 止まった時は台座も描くので、spot の真ん中に置くと塊に被る。
        let members = members();
        let plan = plan(&members, &[]);
        let plinth = built(&members, &board(&members));
        let view = seen(&plinth, 0.0);
        let sign = plinth.sign_plate(&view, &[]);
        let bounds = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let size = vec2(180.0, 16.0);
        let note = note_rect(&view, &plan, &plinth, size, bounds, sign, &[]).unwrap();
        for block in &plinth.blocks {
            let block = block_rect(&view, block.at).unwrap();
            assert!(!block.intersects(note), "{note:?} {block:?}");
            assert!(note.top() > block.bottom(), "{note:?} {block:?}");
        }
        assert!(
            sign.is_none_or(|sign| !sign.intersects(note)),
            "{note:?} {sign:?}"
        );
        // 塊の札（3 段）より下に置き、塊の札を消さない（review-6 の指摘 1）。札の字の高さの半分は 11.5 / 2。
        for (k, block) in plinth.blocks.iter().enumerate() {
            let at = block.at;
            let corner = view
                .place([at[0] - BLOCK, at[1] - BLOCK, at[2] + PLINTH])
                .unwrap();
            let label = corner.y + LABEL_DROP + (k % ROWS) as f32 * LABEL_STEP + 11.5 / 2.0;
            assert!(note.top() > label, "{k}: {note:?} {label}");
        }
        // 下の所に名札が在れば、看板の上（看板が無ければ看板の在るはずの所の上）へ移す。
        let tag = note.expand(3.0);
        let moved = note_rect(&view, &plan, &plinth, size, bounds, sign, &[tag]).unwrap();
        assert!(!moved.intersects(tag), "{moved:?} {tag:?}");
        let top = sign.map_or(note.top(), |sign| sign.top());
        assert!(moved.bottom() <= top, "{moved:?} {top}");
        // 上も塞がれば、初めの所に置く（知らせを消さない）。
        let both = [tag, moved.expand(3.0)];
        let kept = note_rect(&view, &plan, &plinth, size, bounds, sign, &both).unwrap();
        assert_eq!(kept, note);
    }

    #[test]
    fn 台座を描かない時の_ci_の_1_行は_台座の在るはずの所に真ん中を置き_枠の内へ寄せる() {
        let members = members();
        let plan = plan(&members, &[]);
        let at = spot(&plan).unwrap();
        let camera = crate::scene::Camera {
            target: [at[0], at[1] + 80.0, at[2]],
            yaw: 0.0,
            pitch: 0.35,
            distance: 420.0,
        };
        let bounds = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let view = camera.view(bounds);
        let size = vec2(180.0, 16.0);
        let empty = Plinth::default();
        let note = note_rect(&view, &plan, &empty, size, bounds, None, &[]).unwrap();
        let center = view.place(at).unwrap();
        assert!(
            (note.center() - center).length() < 0.5,
            "{note:?} {center:?}"
        );
        // 枠の端に掛かる時は、枠の内（縁から 8px）へ寄せる。
        let narrow = Rect::from_min_max(egui::pos2(center.x + 20.0, 0.0), egui::pos2(800.0, 600.0));
        let note = note_rect(&view, &plan, &empty, size, narrow, None, &[]).unwrap();
        assert!(
            narrow.shrink(NOTE_EDGE).contains_rect(note),
            "{note:?} {narrow:?}"
        );
        // 字の幅の上限いっぱいの札も、spot が枠の端寄りの時に反対の縁を越えない（review-6 の指摘 2）。
        let narrow = Rect::from_min_max(
            egui::pos2(center.x - 40.0, 0.0),
            egui::pos2(center.x + 360.0, 600.0),
        );
        let widest = vec2(narrow.width() - 2.0 * NOTE_EDGE - 2.0 * NOTE_PAD.x, 16.0);
        let note = note_rect(&view, &plan, &empty, widest, narrow, None, &[]).unwrap();
        assert!(
            narrow.shrink(NOTE_EDGE).contains_rect(note),
            "{note:?} {narrow:?}"
        );
    }
}
