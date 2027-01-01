//! 現況の GitHub の台座と、その上の看板のモデルの所（roster の t-c53r。CEO が選んだ案 D。看板のモデルは local-73 で GitHub の mark から替えた）。
//!
//! 軸の真ん中の、輪の並びの奥の CEO の印より上の空に台を浮かべ（外のクラウドは「インターネットの向こう」に在るので。
//! brief-58・CEO が選んだ案 D）、測る repo（actions-stopwatch の一覧の順）のうち、設定の「並べる repo」の長さの内に動いた物
//! （数える試みか merge が在る。local-101）を光の塊で並べる。色・弧・柱・返りは、設定の「灰にする」の長さの内の物で決める
//! （[`crate::settings::Plinth`]。試みは終わり、走っている物は今まで、で長さに入るかを見る）。
//! - **塊の色**: repo の CI の今（走っている = 青・落ちた = 赤と ×・通った = 緑・灰にする長さの内に無い = 灰）。走っている間は
//!   縁を白い粒が上る。
//! - **弧**: 課題の Key を受け持つメンバーから、その Key の今の PR の run の repo の塊へ、CI の色で。走っている間は粒が流れる。
//! - **merge の返り**: 仕事の記録の merged（灰にする長さの内・PR の repo が塊に在る物）で、塊から merge したメンバーへ緑の弧と粒。
//! - **release の柱**: tag の push の run（branch が `v` で始まる）で、塊から白い柱と星。走っている間は伸び縮みする。
//!
//! 並べる repo が 1 つも無ければ、台の下に薄い字で 1 行（[`Plinth::empty`]）。
//!
//! - **看板のモデルの所**: 台の真上（release の柱の頭より上）の空。描くのは `prop.rs`（台座の有無に依らず描く。前の版の
//!   「紋の看板」（GitHub の mark）の所）。ここは所（[`sign_center`]）と、札がそれを避ける事だけを持つ。
//!
//! CI の記録が無い（聞く先の設定が無い・読めない）時は、台座を描かない。読めない・止まった時は、台座の在るはずの所に 1 行の札を
//! 出す（[`note_rect`]。roster の t-kjxc）。台・塊・札は板から離す目（`uncover`）には入れない（目が
//! 引いて名札が詰まらないように）。
use std::collections::HashMap;
use std::f32::consts::TAU;

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, Stroke, Vec2, vec2};
use lightboard_core::board::{Board, Member, Work};
use lightboard_core::graph::ci::Attempt;
use std::sync::Arc;

use super::plan::{Plan, role};
use crate::i18n::{t, t_with};
use crate::network::stage::Role;
use crate::network::view::GROUND;
use crate::scene::{Beam, Ground, Ink, Mark, Patch, Point, Scene, Sign, Spark, View, curve};
use crate::settings::Plinth as Span;

const PASS: Color32 = Color32::from_rgb(80, 220, 140);
const FAIL: Color32 = Color32::from_rgb(255, 92, 92);
const RUN: Color32 = Color32::from_rgb(110, 200, 255);
const IDLE: Color32 = Color32::from_rgb(120, 135, 160);
const SHIP: Color32 = Color32::from_rgb(235, 240, 255);
const INK: Color32 = Color32::from_rgb(196, 212, 232);
/// 1 時間（ミリ秒）。
const HOUR: i64 = 3_600_000;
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
/// 看板のモデルの大きさ（長辺）。
const SIGN: f32 = super::prop::SIZE;
/// 看板のモデルの真ん中の、台の上の面からの高さ: 柱の根（塊の上の面）から柱の頭・星を越え、モデルの半分と 4 を空けた所
/// （前の版の紋の看板と同じ考え。review-16 の指摘 1）。真ん中の塊の柱が後ろを通っても、柱の頭・星・札がモデルに重ならない。
const SIGN_LIFT: f32 = 2.0 * BLOCK + PILLAR + STAR + SIGN / 2.0 + 4.0;
/// 札の地（一覧の行の印と同じ暗い地）。
const PLATE: Color32 = Color32::from_rgb(36, 41, 47);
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
    /// 灰にする長さの内の merge の数。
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
    /// 並べる repo が 1 つも無い（0 の時の 1 行を出す。CI か仕事の記録を読み切れていない時は立てない）。
    pub empty: Option<i64>,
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
    /// `span` は設定の台座の長さ。
    pub fn of(
        plan: &Plan,
        members: &[Member],
        spots: &[Option<Point>],
        board: &Board,
        span: Span,
    ) -> Self {
        let Some(ci) = board.ci.as_ref().and_then(|ci| ci.ready()) else {
            return Self::default();
        };
        let Some(center) = spot(plan) else {
            return Self::default();
        };
        let now = board.now;
        // 試みが長さの内か: 終わり（走っている物・終わりの無い物は今）が、長さの始めより後。
        let within = |hours: i64| {
            move |a: &&Attempt| a.end.filter(|_| !a.live).unwrap_or(now) > now - hours * HOUR
        };
        let (shown, gray) = (within(span.shown()), within(span.gray()));
        let done = board.work.ready();
        let merged_repo = |w: &Work| w.target.as_deref().and_then(pull_repo);
        let merges_within = |hours: i64| {
            let rows = done.map(|done| &done.merges[..]).unwrap_or_default();
            rows.iter()
                .filter(move |w| w.kind == "merged" && now - w.at < hours * HOUR)
        };
        let moved = |repo: &str| {
            let ran = ci
                .attempts
                .iter()
                .filter(shown)
                .any(|a| a.repo == repo && State::of(a).is_some());
            ran || merges_within(span.shown()).any(|w| merged_repo(w).as_deref() == Some(repo))
        };
        let names: Vec<&str> = ci
            .repos
            .iter()
            .map(|r| r.name.as_str())
            .filter(|r| moved(r))
            .collect();
        // 0 の時の 1 行は、登録が在り、CI の試みと仕事の記録を読み切れた時だけ（読み切れていなければ、並べる物が無いとは言えない）。
        let whole = !ci.truncated && done.is_some_and(|done| !done.cut);
        let empty = (names.is_empty() && !ci.repos.is_empty() && whole).then_some(span.shown());
        let count = names.len();
        let half = count.max(1) as f32 * BLOCK_GAP / 2.0 + 14.0;
        let first = center[0] - count.saturating_sub(1) as f32 * BLOCK_GAP / 2.0;
        let latest = |repo: &str| {
            State::combined(ci.attempts.iter().filter(gray).filter(|a| a.repo == repo))
        };
        let merged: Vec<&Work> = merges_within(span.gray())
            .filter(|w| merged_repo(w).is_some_and(|repo| names.contains(&repo.as_str())))
            .collect();
        let blocks: Vec<Block> = names
            .iter()
            .enumerate()
            .map(|(k, repo)| Block {
                repo: (*repo).to_owned(),
                at: [first + k as f32 * BLOCK_GAP, center[1] + BLOCK, center[2]],
                state: latest(repo),
                merged: merged
                    .iter()
                    .filter(|w| merged_repo(w).as_deref() == Some(*repo))
                    .count(),
            })
            .collect();
        let block = |repo: &str| blocks.iter().find(|b| b.repo == repo).map(|b| b.at);
        let owners = |key: &str| owners(members, spots, key);
        let mut runs = Vec::new();
        let pulls: Vec<(&Attempt, String)> = ci
            .attempts
            .iter()
            .filter(gray)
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
            .filter(gray)
            .filter_map(|a| Some((a.repo.as_str(), release_tag(a)?)))
            .collect();
        tags.sort_unstable();
        tags.dedup();
        let releases = tags
            .into_iter()
            .filter_map(|(repo, tag)| {
                let runs = ci.attempts.iter().filter(gray);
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
            empty,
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

/// 看板のモデルの真ん中（`prop.rs` が浮かべる所）。
pub fn sign_center(plan: &Plan) -> Option<Point> {
    let [x, y, z] = spot(plan)?;
    Some([x, y + SIGN_LIFT, z])
}

/// 台座の所の空の頭（看板のモデルの頭）。CI の設定が在る時（読めない時の 1 行も台座の所に出す）、全体が入る目に、この点も
/// 収める（map.rs の `fitted`。奥の空は、目の収めの外だと最初の目で上に切れる）。
pub fn sky_top(plan: &Plan) -> Option<Point> {
    let [x, y, z] = sign_center(plan)?;
    Some([x, y + SIGN / 2.0, z])
}

/// CEO の印より上へ浮かす高さ。
const RAISE: f32 = 110.0;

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
/// 台座を描く時は、塊が在れば塊の札の 3 段の下へ（塊の札を消さない。review-6 の指摘 1）、塊が無ければ台の下の手前の縁の下へ
/// （台に重ねない。local-101）、描かない時は spot に札の真ん中。名札・段の名・看板のモデル（`avoid`）に
/// 掛かれば、台座の上（看板のモデル `sign` が在ればその上）へ移し、それでも掛かれば初めの所に置く（知らせを黙って消さない）。どの所も
/// `bounds`（板の間の枠）の内へ寄せる（板の下の札の数は多くないので、板に掛かって消すことはしない）。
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
    let first = if plinth.center.is_none() {
        Rect::from_center_size(view.place([x, y, z])?, size)
    } else if plinth.blocks.is_empty() {
        // 台を描くが塊が無い（並べる長さの内に動いた repo が無い）: 台の下（0 の時の 1 行と同じ所。2 つは同時に出ない）。
        under(view, plan, size)?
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
        // 看板のモデルが無い時（設定が無い）も、看板のモデルの在るはずの所の上の端（release の柱と星より上。review-6 の
        // 指摘 4）。
        None => view.place([x, y + SIGN_LIFT + SIGN / 2.0, z])?.y,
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

/// 並べる repo が無い時の 1 行の字（[`Plinth::empty`]）。
pub fn empty_text(hours: i64) -> String {
    t_with("github-empty", [("hours", hours.into())])
}

/// 並べる repo が無い時の 1 行の四角: 台の下の手前の縁の下に、字の真ん中を揃える。`bounds`（板の間の枠）の内へ寄せる。輪が
/// 無い時と、目の後ろの時は無い。
pub fn empty_rect(view: &View, plan: &Plan, size: Vec2, bounds: Rect) -> Option<Rect> {
    let rect = under(view, plan, size)?;
    let room = bounds.shrink(NOTE_EDGE);
    let dx = (room.left() - rect.left()).max(0.0) + (room.right() - rect.right()).min(0.0);
    let dy = (room.top() - rect.top()).max(0.0) + (room.bottom() - rect.bottom()).min(0.0);
    Some(rect.translate(vec2(dx, dy)))
}

/// 台の下の手前の縁の下に、真ん中を揃えた `size` の四角（塊の無い台の下の 1 行の所）。
fn under(view: &View, plan: &Plan, size: Vec2) -> Option<Rect> {
    let [x, y, z] = spot(plan)?;
    let edge = view.place([x, y - TOP, z + PLINTH])?;
    Some(Align2::CENTER_TOP.anchor_size(edge + vec2(0.0, NOTE_GAP), size))
}

/// 並べる repo が無い時の 1 行を描く: 地を敷かず、灰の薄い字で（知らせでなく、今の様子なので）。
pub fn paint_empty(painter: &Painter, rect: Rect, galley: Arc<Galley>) {
    painter.galley(rect.min, galley, IDLE);
}

/// CI の 1 行の札を描く: 暗い地に、注意の色の字。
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
    /// merge の記録（[`Done::merges`]。server が台座の長さで切らずに渡す物）。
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
            merges: vec![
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
        Plinth::of(&plan, members, &spots, board, Span::default())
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
    fn 動いた_repo_を一覧の順に並べ_色は_ci_の今() {
        let members = members();
        let plinth = built(&members, &board(&members));
        // run も merge も無い infra・site・tools は並べない。
        let names: Vec<&str> = plinth.blocks.iter().map(|b| b.repo.as_str()).collect();
        let want: Vec<String> = NAMES[..4].iter().map(|name| repo(name)).collect();
        assert_eq!(names, want.iter().map(String::as_str).collect::<Vec<_>>());
        let states: Vec<Option<State>> = plinth.blocks.iter().map(|b| b.state).collect();
        assert_eq!(
            states,
            [
                Some(State::Running),
                Some(State::Failed),
                Some(State::Passed),
                Some(State::Running),
            ]
        );
        assert_eq!(plinth.empty, None);
        // 左から右へ、同じ間で、台の真ん中に揃う。
        let xs: Vec<f32> = plinth.blocks.iter().map(|b| b.at[0]).collect();
        assert!(
            xs.windows(2)
                .all(|w| (w[1] - w[0] - BLOCK_GAP).abs() < 1e-3),
            "{xs:?}"
        );
        let (center, _) = plinth.center.unwrap();
        let middle = xs.iter().sum::<f32>() / xs.len() as f32;
        assert!((middle - center[0]).abs() < 1e-3);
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
    fn merge_の返りは_灰にする長さの内で測る_repo_の物だけ() {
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

    fn spanned(members: &[Member], board: &Board, shown: i64, gray: i64) -> Plinth {
        let plan = plan(members, &[]);
        let spots: Vec<Option<Point>> = plan.spots.iter().copied().map(Some).collect();
        let span = Span::default().with_shown(shown).with_gray(gray);
        assert_eq!((span.shown(), span.gray()), (shown, gray));
        Plinth::of(&plan, members, &spots, board, span)
    }

    fn names(plinth: &Plinth) -> Vec<&str> {
        let names = plinth
            .blocks
            .iter()
            .map(|b| b.repo.rsplit('/').next().unwrap());
        names.collect()
    }

    #[test]
    fn 並べる長さで_repo_を選び_灰にする長さで色と弧と柱と返りを決める() {
        let members = members();
        let mut board = board(&members);
        if let Some(Section::Ready(ci)) = board.ci.as_mut() {
            // infra は 5 時間前に落ちた run だけ、site は取り消しだけ（数えない）。
            let mut old = attempt(
                "infra",
                "push",
                "main",
                None,
                NOW - 310 * MINUTE,
                Some(NOW - 300 * MINUTE),
                false,
            );
            old.workflow = ".github/workflows/ci.yml".to_owned();
            let mut cancelled = attempt(
                "site",
                "push",
                "main",
                None,
                NOW - 20 * MINUTE,
                Some(NOW - 15 * MINUTE),
                true,
            );
            cancelled.conclusion = Some("cancelled".to_owned());
            ci.attempts.extend([old, cancelled]);
        }
        if let Section::Ready(work) = &mut board.work {
            // tools は 4 時間前の merge だけ。
            work.merges.push(merged("APP-1", "tools", 240 * MINUTE));
        }
        // 3 時間: 動いた 4 つだけ。
        let three = spanned(&members, &board, 3, 3);
        assert_eq!(names(&three), ["web", "api", "cli", "docs"]);
        // 6 時間で並べ、3 時間で灰: infra と tools も並ぶが灰で、tools の merge は返らない。
        let six = spanned(&members, &board, 6, 3);
        assert_eq!(names(&six), ["web", "api", "cli", "docs", "infra", "tools"]);
        let state = |plinth: &Plinth, name: &str| {
            plinth
                .blocks
                .iter()
                .find(|b| b.repo == repo(name))
                .unwrap()
                .state
        };
        assert_eq!((state(&six, "infra"), state(&six, "tools")), (None, None));
        assert_eq!(six.merges.len(), 2);
        // 灰も 6 時間: infra は落ちた色、200 分前の web と tools の merge も返る。
        let both = spanned(&members, &board, 6, 6);
        assert_eq!(state(&both, "infra"), Some(State::Failed));
        assert_eq!(both.merges.len(), 4);
        // 1 時間で灰: 走っている web と docs の release は残り、20 分前に終わった api の PR は灰で、その弧も引かない。
        let one = spanned(&members, &board, 3, 1);
        assert_eq!(state(&one, "web"), Some(State::Running));
        assert_eq!(state(&one, "api"), Some(State::Failed));
        let hour = spanned(&members, &board, 1, 1);
        assert_eq!(names(&hour), ["web", "api", "cli", "docs"]);
        let gray = |minutes: i64| {
            let mut board = board.clone();
            board.now += minutes * MINUTE;
            spanned(&members, &board, 3, 1)
        };
        // 50 分後: api の PR（20 分前に終わった）は 70 分前になり、灰。弧も無い。
        let later = gray(50);
        assert_eq!(state(&later, "api"), None);
        assert!(later.runs.iter().all(|l| l.state != State::Failed));
        assert_eq!(later.releases.len(), 1);
    }

    #[test]
    fn 並べる_repo_が無い時だけ_0_の_1_行を立て_読み切れていない時と登録の無い時は立てない() {
        let members = members();
        // 走っている物も終わらせ、30 時間後に見る（走っている物は今まで長さに入るので）。
        let quiet = |mut board: Board| {
            if let Some(Section::Ready(ci)) = board.ci.as_mut() {
                for attempt in ci.attempts.iter_mut().filter(|a| a.live) {
                    attempt.live = false;
                    attempt.end = Some(attempt.start + MINUTE);
                    attempt.conclusion = Some("success".to_owned());
                }
            }
            board.now += 30 * 60 * MINUTE;
            board
        };
        let board = quiet(board(&members));
        let plinth = spanned(&members, &board, 3, 3);
        assert!(plinth.blocks.is_empty());
        assert_eq!(plinth.empty, Some(3));
        assert_eq!(spanned(&members, &board, 12, 1).empty, Some(12));
        assert_eq!(spanned(&members, &board, 24, 24).empty, Some(24));
        let mut cut = board.clone();
        if let Some(Section::Ready(ci)) = cut.ci.as_mut() {
            ci.truncated = true;
        }
        assert_eq!(spanned(&members, &cut, 3, 3).empty, None);
        let mut cut = board.clone();
        if let Section::Ready(work) = &mut cut.work {
            work.cut = true;
        }
        assert_eq!(spanned(&members, &cut, 3, 3).empty, None);
        let mut failed = board.clone();
        failed.work = Section::Failed(lightboard_core::text::Text::new("upstream-slow"));
        assert_eq!(spanned(&members, &failed, 3, 3).empty, None);
        let mut none = board.clone();
        if let Some(Section::Ready(ci)) = none.ci.as_mut() {
            ci.repos.clear();
        }
        assert_eq!(spanned(&members, &none, 3, 3).empty, None);
    }

    #[test]
    fn 台座の長さは_灰にする長さが並べる長さを越えない() {
        let span = Span::default();
        assert_eq!((span.shown(), span.gray()), (3, 3));
        let span = span.with_shown(24).with_gray(12);
        assert_eq!((span.shown(), span.gray()), (24, 12));
        // 並べる長さを下げれば、灰も下がる。越える灰と候補に無い値は替えない。
        let low = span.with_shown(6);
        assert_eq!((low.shown(), low.gray()), (6, 6));
        assert_eq!(low.with_gray(12), low);
        assert_eq!(low.with_shown(5), low);
        assert_eq!(low.with_gray(2), low);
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
            work.merges = vec![Work {
                by: Some("lead.1".to_owned()),
                ..merged("APP-1", "web", 5 * MINUTE)
            }];
        }
        let plinth = built(&members, &board);
        let to: Vec<Point> = plinth.merges.iter().map(|l| l.to).collect();
        assert_eq!(to, [plan.spots[2]]);
        if let Section::Ready(work) = &mut board.work {
            work.merges[0].by = Some("gone.1".to_owned());
        }
        let plinth = super::Plinth::of(
            &plan,
            &members,
            &plan.spots.iter().copied().map(Some).collect::<Vec<_>>(),
            &board,
            Span::default(),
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
    fn 看板のモデルは柱の頭と星より上で_真ん中の塊の_release_の柱と札に重ならない() {
        // 世界の高さ: モデルの下の端が、柱の頭と星より上。
        let bottom = SIGN_LIFT - SIGN / 2.0;
        assert!(bottom > 2.0 * BLOCK + PILLAR + STAR, "{bottom}");
        // 画面: repo 1 つ（看板のモデルの真後ろに柱が立つ）の release の柱の頭と星が、モデルの四角に入らない。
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
        let plan = plan(&members, &[]);
        let release = &plinth.releases[0];
        let view = seen(&plinth, 0.0);
        let shown = crate::board::prop::screen(&view, &plan).unwrap();
        let top = [release.base[0], release.base[1] + PILLAR, release.base[2]];
        let star = view.place(top).unwrap();
        let reach = view.unit(view.depth(top)) * STAR;
        assert!(star.y - reach > shown.bottom(), "{star:?} {shown:?}");
    }

    #[test]
    fn 看板のモデルの大きさは目を回しても変わらない() {
        let members = members();
        let plinth = built(&members, &board(&members));
        let plan = plan(&members, &[]);
        let width =
            |yaw: f32| crate::board::prop::screen(&seen(&plinth, yaw), &plan).map(|r| r.width());
        let front = width(0.0).unwrap();
        for yaw in [0.6, 1.4, 1.57, -1.2] {
            let w = width(yaw).unwrap();
            assert!((w - front).abs() < 0.01, "yaw {yaw}: {w} != {front}");
        }
    }

    #[test]
    fn 台座を描く時の_ci_の_1_行は_台の下に出て_塊と看板のモデルに重ならず_名札に掛かれば看板のモデルの上へ移る()
     {
        // roster の t-kjxc（plan-2 の review-4 の指摘 1）: 止まった時は台座も描くので、spot の真ん中に置くと塊に被る。
        let members = members();
        let plan = plan(&members, &[]);
        let plinth = built(&members, &board(&members));
        let view = seen(&plinth, 0.0);
        let sign = crate::board::prop::screen(&view, &plan);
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
        // 下の所に名札が在れば、看板のモデルの上へ移す。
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
    fn 台座を描いて塊が無い時の_ci_の_1_行は_台に重ねず台の下に出る() {
        let members = members();
        // 収集が止まり、並べる長さの内に run が無い（30 時間後に見る）。
        let mut board = board(&members);
        if let Some(Section::Ready(ci)) = board.ci.as_mut() {
            ci.state = Collecting::Stopped;
            for attempt in ci.attempts.iter_mut().filter(|a| a.live) {
                attempt.live = false;
                attempt.end = Some(attempt.start + MINUTE);
            }
        }
        board.now += 30 * 60 * MINUTE;
        let plinth = built(&members, &board);
        assert!(plinth.center.is_some() && plinth.blocks.is_empty());
        let plan = plan(&members, &[]);
        let view = seen(&plinth, 0.0);
        let bounds = Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let size = vec2(180.0, 16.0);
        let note = note_rect(&view, &plan, &plinth, size, bounds, None, &[]).unwrap();
        // 台（3 段の縁の手前の角）より下に、台の真ん中に揃えて出る。
        let ([x, y, z], _) = plinth.center.unwrap();
        let base = view.place([x, y - TOP, z + PLINTH]).unwrap();
        let top = view.place([x, y, z - PLINTH]).unwrap();
        assert!(
            note.top() > base.y && note.top() > top.y,
            "{note:?} {base:?}"
        );
        assert!((note.center().x - base.x).abs() < 0.5, "{note:?} {base:?}");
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
