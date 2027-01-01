//! 時系列の置き方: 答え（[`Graph`]）を、時のトンネルの中の物と、字と、指の当たる所にする。
//!
//! - 奥行き（z）が時刻。0 が期間の終わり、-[`DEPTH`] が始め。
//! - 課題の筋は、まわりに等しく並ぶ。課題をまたぐ役割と人は、真ん中の軸。
//! - セッションは、筋の上の最初の登場の所の立体と、居た間の管。管の太さは、その 1 時間の額。
//! - CI は、筋の内側の細い線。課題に結べない物は、筒の下の外。
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::TAU;
use std::sync::Arc;

use egui::Color32;
use lightboard_core::graph::Graph;
use lightboard_core::graph::ci::{Attempt, Ci};
use lightboard_core::graph::lanes::{Session, Span, Spend, fold};
use lightboard_core::period::Window;
use lightboard_core::section::Section;

use crate::scene::{
    Beam, Camera, Form, Ink, Mark, Point, Scene, Sign, Solid, Spark, View, curve, grow,
};

pub const DEPTH: f32 = 1400.0;
const RADIUS: f32 = 360.0;
/// 目盛りの輪の半径。
pub const RING: f32 = 420.0;
/// 役割の位置の間と、同じ位置に重なるセッションをずらす段。
const APART: f32 = 34.0;
const STEP: f32 = 8.0;
/// 軸の上で同じ役の者を横へずらす幅と、ずらす奥行きの近さ（立体の大きさの内）。
const ASIDE: f32 = 45.0;
const NEAR: f32 = 30.0;
/// 管の半径（額の無い間と、いちばん太い時）と、いちばん太くなる 1 時間の額。期間に依らないので、別の期間の図と比べられる。
const BAND: [f32; 2] = [1.8, 4.0];
const BAND_FULL: i64 = 20_000_000;
/// 軸のセッションは管を持たないので、期間の額で立体を大きくする。
const AXIS_GROW: f32 = 5.0;
const AXIS_FULL: i64 = 100_000_000;
/// CI の線の、筋から内への離れと、重なる試みをずらす段。
const CI_IN: f32 = 56.0;
const CI_STEP: f32 = 9.0;
const CI_RAILS: usize = 4;
const CI_BELOW: f32 = RADIUS + 100.0;
const CI_DASH: f32 = 9.0;
/// これより短い線は、見えるように伸ばす。
const SHORT: f32 = 2.0;
/// 選んだ物に関わらない物の、明るさの割合。
const DIM: f32 = 0.22;
/// 起こした線を分ける数と、流れる粒の数と、尾の長さ。
const PIECES: usize = 12;
const SPARKS: usize = 4;
const TAIL: usize = 6;

pub const LIVE: Color32 = Color32::from_rgb(111, 211, 160);
const LANE: Color32 = Color32::from_rgb(42, 79, 117);
const TICK: Color32 = Color32::from_rgb(27, 53, 80);
pub const CONTINUED: Color32 = Color32::from_rgb(184, 194, 210);
const SPARK: Color32 = Color32::from_rgb(214, 255, 233);
const EFFORT: Color32 = Color32::from_rgb(154, 167, 186);
pub const CI_RUN: Color32 = Color32::from_rgb(124, 147, 173);
pub const CI_WAIT: Color32 = Color32::from_rgb(244, 241, 222);
pub const CI_LIVE: Color32 = Color32::from_rgb(143, 224, 176);
pub const CI_FAILED: Color32 = Color32::from_rgb(255, 84, 104);
const COIN: Color32 = Color32::from_rgb(255, 207, 58);
/// 図の上の字の色（ふつう・動いている物・選んだ物・目盛り）。図の地は、明るい画面でも暗い。
const TEXT: Color32 = Color32::from_rgb(143, 179, 214);
const TEXT_LIVE: Color32 = Color32::from_rgb(210, 245, 227);
const TEXT_TICK: Color32 = Color32::from_rgb(111, 156, 200);

/// 役割。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    Tpm,
    /// 組織の段で上に立つ project の TPM の席（設定が在る時だけ。セッションの印で見分ける）。
    Director,
    SoftwareEngineer,
    StaffEngineer,
    TechLead,
    DevopsEngineer,
    SustainingEngineer,
    Auditor,
    /// 文言の確認をする常駐の役（HUMAN の直下）。
    ManagingEditor,
    Human,
    Unknown,
}

impl Role {
    pub const ALL: [Self; 11] = [
        Self::Human,
        Self::Director,
        Self::Tpm,
        Self::SoftwareEngineer,
        Self::StaffEngineer,
        Self::TechLead,
        Self::DevopsEngineer,
        Self::SustainingEngineer,
        Self::Auditor,
        Self::ManagingEditor,
        Self::Unknown,
    ];

    pub fn of(session: &Session) -> Self {
        match Self::named(&session.kind, session.role.as_deref()) {
            Self::Tpm if session.director => Self::Director,
            role => role,
        }
    }

    /// 種類（`ai` か `human`）と、ラベルの役割の名から。
    pub fn named(kind: &str, role: Option<&str>) -> Self {
        if kind == "human" {
            return Self::Human;
        }
        match role {
            Some("tpm") => Self::Tpm,
            // 組織の上の TPM 側の行（roster の役 `director`）。
            Some("director") => Self::Director,
            Some("software-engineer") => Self::SoftwareEngineer,
            Some("staff-engineer") => Self::StaffEngineer,
            Some("tech-lead") => Self::TechLead,
            Some("devops-engineer") => Self::DevopsEngineer,
            Some("sustaining-engineer") => Self::SustainingEngineer,
            Some("auditor") => Self::Auditor,
            Some("managing-editor") => Self::ManagingEditor,
            _ => Self::Unknown,
        }
    }

    /// 形（今の見た目の表 [`crate::skin`] から）。
    pub fn form(self) -> Form {
        crate::skin::current().form(self)
    }

    /// 色（今の見た目の表 [`crate::skin`] から）。
    pub fn color(self) -> Color32 {
        crate::skin::current().color(self)
    }

    /// 光の強さの上限（Managing Editor だけ。動いている時も眩しくしない）。
    pub fn brightest(self) -> Option<f32> {
        (self == Self::ManagingEditor).then_some(0.75)
    }

    /// 筋からのずれ（レビューのメンバーは外、課題のメンバーは筋の上、ほかは内）。
    fn apart(self) -> f32 {
        match self {
            Self::StaffEngineer => APART,
            Self::SoftwareEngineer | Self::Unknown => 0.0,
            _ => -APART,
        }
    }

    /// 軸の上の高さ（役ごとの差を、立体と名札が重ならない幅に取る。roster の t-nast。proposal-20 の案 1）。
    fn height(self) -> f32 {
        match self {
            Self::Human => 150.0,
            // Director は、人と TPM の間。
            Self::Director => 80.0,
            Self::DevopsEngineer => -90.0,
            Self::Auditor => 240.0,
            // Managing Editor は、Auditor の上（HUMAN の直下の役）。
            Self::ManagingEditor => 310.0,
            _ => 0.0,
        }
    }
}

/// 動いているセッションの立体の光の強さ。
const LIVE_GLOW: f32 = 1.1;

/// セッションの立体の光の強さ（`z` は奥行き）。止まったセッションは、古いほど暗い。光の上限のある役（[`Role::brightest`]）
/// は、上限で切り捨てず、全体に同じ比を掛けて縮める（動いている時が上限で、止まった者はそれより暗く、古いほど暗いまま）。
fn glow(role: Role, live: bool, z: f32) -> f32 {
    let power = if live {
        LIVE_GLOW
    } else {
        0.85 + 0.4 * z / DEPTH
    };
    role.brightest()
        .map_or(power, |most| (power * most / LIVE_GLOW).min(most))
}

/// 選んだ物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// セッションの id。
    Session(String),
    /// 課題の Key。
    Task(String),
}

impl Pick {
    /// 図 `graph` の中での選び。URL の課題の Key は、大小が違っていてもよいので、筋の Key にそろえる。
    pub fn settled(&self, graph: &Graph) -> Self {
        let Self::Task(key) = self else {
            return self.clone();
        };
        let lane = graph.lanes.iter().find(|l| fold(&l.key) == fold(key));
        Self::Task(lane.map_or(key, |lane| &lane.key).clone())
    }
}

/// 図の中での絞り（読み直さない）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// 隠す役割。
    pub hidden: BTreeSet<Role>,
    /// model と effort（空の字は「記録なし」）。
    pub model: Option<String>,
    pub effort: Option<String>,
    pub ci: bool,
    /// 課題の Key かセッションの名に含まれる字（大文字と小文字は分けない）。
    pub find: String,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            hidden: BTreeSet::new(),
            model: None,
            effort: None,
            ci: true,
            find: String::new(),
        }
    }
}

impl Look {
    fn shows(&self, session: &Session, needle: &str) -> bool {
        let same = |want: &Option<String>, value: &Option<String>| {
            let value = value.as_deref().unwrap_or_default();
            want.as_deref().is_none_or(|want| want == value)
        };
        let named = || {
            let lane = session.lane.as_deref().unwrap_or_default();
            [&session.name, lane]
                .iter()
                .any(|text| text.to_lowercase().contains(needle))
        };
        !self.hidden.contains(&Role::of(session))
            && same(&self.model, &session.model)
            && same(&self.effort, &session.effort)
            && (needle.is_empty() || named())
    }
}

/// 図の上の字。
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub at: Point,
    /// 置き場から、画面の下へずらす分（点）。
    pub drop: f32,
    pub text: Label,
    pub color: Color32,
    /// 押すと選ぶ物。
    pub pick: Option<Pick>,
    /// 重なる時は、小さい方を残す。
    rank: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    /// そのまま出す字（課題の Key・セッションの名）。
    Name(String),
    /// 目盛りの時刻（番号）。
    Tick(usize),
    /// 「課題に結べない CI」。
    Loose,
}

/// 指の下の物。値は、答えの中の番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Session(usize),
    /// セッションの居た間と、その所の 1 時間の額。
    Span {
        session: usize,
        span: usize,
        cost: i64,
    },
    Attempt(usize),
}

/// 指の当たる所。
#[derive(Clone, Copy, Debug)]
struct Target {
    from: Point,
    to: Point,
    radius: f32,
    what: What,
}

/// 見えている数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub lanes: usize,
    pub sessions: usize,
    pub edges: usize,
}

/// 置き終えた図。
#[derive(Clone, Debug)]
pub struct Stage {
    pub scene: Arc<Scene>,
    /// 残す順。
    pub tags: Vec<Tag>,
    pub shown: Counts,
    /// 期間を [`BUSY`] に分けた間ごとの、見えている稼働中のセッションの数。
    pub busy: Vec<u32>,
    targets: Vec<Target>,
}

/// 時間の帯の、分ける数。
pub const BUSY: usize = 120;

fn busy(graph: &Graph, shown: &[bool]) -> Vec<u32> {
    let mut busy = vec![0; BUSY];
    let bin = |at: i64| {
        let share = 1.0 + depth(graph.window, at) / DEPTH;
        ((share * BUSY as f32) as usize).min(BUSY - 1)
    };
    for (session, _) in graph
        .sessions
        .iter()
        .zip(shown)
        .filter(|(_, shown)| **shown)
    {
        // 1 つのセッションは、同じ間に 2 度数えない。
        let bins = session
            .spans
            .iter()
            .flat_map(|span| bin(span.start)..=bin(span.end));
        for n in bins.collect::<BTreeSet<_>>() {
            busy[n] += 1;
        }
    }
    busy
}

/// 時刻の奥行き。
pub fn depth(window: Window, at: i64) -> f32 {
    let span = (window.to - window.from).max(1) as f32;
    -DEPTH * (window.to - at.clamp(window.from, window.to)) as f32 / span
}

/// 奥行きの時刻。
pub fn moment(window: Window, z: f32) -> i64 {
    let share = (-z / DEPTH).clamp(0.0, 1.0);
    window.to - ((window.to - window.from) as f32 * share) as i64
}

/// 額 `micro` を、`full` で 1 になる割合にする（伸びは根で抑える）。
fn share(micro: i64, full: i64) -> f32 {
    (micro.clamp(0, full) as f32 / full.max(1) as f32).sqrt()
}

/// セッションごとの置き場（答えの並び）と、筋の向き。
struct Spots {
    sessions: Vec<Point>,
    lanes: HashMap<String, [f32; 2]>,
}

fn spots(graph: &Graph) -> Spots {
    let count = graph.lanes.len().max(1) as f32;
    let angle = |i: usize| TAU * (i as f32 / count - 0.25);
    let lanes: HashMap<String, [f32; 2]> = graph
        .lanes
        .iter()
        .enumerate()
        .map(|(i, lane)| (lane.key.clone(), [angle(i).cos(), angle(i).sin()]))
        .collect();
    let mut seen = HashMap::<(&str, i32), usize>::new();
    let mut axis: Vec<(Role, f32)> = Vec::new();
    let sessions = graph
        .sessions
        .iter()
        .map(|session| {
            let (role, z) = (Role::of(session), depth(graph.window, session.start));
            let lane = session.lane.as_deref();
            let Some((key, [x, y])) = lane.and_then(|key| Some((key, lanes.get(key)?))) else {
                return [aside(&mut axis, role, z), role.height(), z];
            };
            // 同じ所に重なるセッションは、4 段まで外へずらし、内へ折り返す（筋が壁にならないように）。
            let n = seen.entry((key, role.apart() as i32)).or_default();
            let step = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0][*n % 6];
            *n += 1;
            let r = RADIUS + role.apart() + step * STEP;
            [r * x, r * y, z]
        })
        .collect();
    Spots { sessions, lanes }
}

/// 軸の上の横のずれ: 同じ役で奥行きの近い（立体の大きさの内の）者が前に `n` 人居れば、0・+45・−45・+90・−90 … の
/// n 番目。`axis` は前に置いた者の役と奥行き（置いた者を足す）。
fn aside(axis: &mut Vec<(Role, f32)>, role: Role, z: f32) -> f32 {
    let near = axis
        .iter()
        .filter(|(other, at)| *other == role && (at - z).abs() < NEAR);
    let n = near.count();
    axis.push((role, z));
    let step = n.div_ceil(2) as f32 * ASIDE;
    if n % 2 == 1 { step } else { -step }
}

/// 居た間を、額の在る時の境で切る。額の無い間は、1 つにまとめる。
fn pieces(span: &Span, spend: &[Spend]) -> Vec<Piece> {
    const HOUR: i64 = 3_600_000;
    let mut out = Vec::new();
    let mut at = span.start;
    let piece = |start, end, cost| Piece { start, end, cost };
    for hour in spend {
        let (start, end) = (hour.at.max(at), (hour.at + HOUR).min(span.end));
        if hour.cost <= 0 || end <= start {
            continue;
        }
        if start > at {
            out.push(piece(at, start, 0));
        }
        out.push(piece(start, end, hour.cost));
        at = end;
    }
    if at < span.end || out.is_empty() {
        out.push(piece(at, span.end, 0));
    }
    out
}

/// 居た間の中の、額が同じ所。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    start: i64,
    end: i64,
    cost: i64,
}

/// 選んだ物に関わるセッションの id（何も選んでいないか、選んだ物が図に無ければ、無い）。
fn related<'a>(graph: &'a Graph, pick: Option<&'a Pick>) -> Option<HashSet<&'a str>> {
    let chosen: HashSet<&str> = match pick? {
        Pick::Session(id) => graph
            .sessions
            .iter()
            .filter(|session| session.id == *id)
            .map(|session| session.id.as_str())
            .collect(),
        Pick::Task(key) => graph
            .sessions
            .iter()
            .filter(|session| session.lane.as_ref() == Some(key))
            .map(|session| session.id.as_str())
            .collect(),
    };
    if chosen.is_empty() {
        return None;
    }
    let mut all = chosen.clone();
    for edge in &graph.edges {
        let (from, to) = (edge.from.as_str(), edge.to.as_str());
        if chosen.contains(from) || chosen.contains(to) {
            all.extend([from, to]);
        }
    }
    Some(all)
}

struct Builder<'a> {
    graph: &'a Graph,
    spots: Spots,
    /// セッションごとの、見えているか・明るさの割合。
    shown: Vec<bool>,
    light: Vec<f32>,
    pick: Option<&'a Pick>,
    scene: Scene,
    tags: Vec<Tag>,
    targets: Vec<Target>,
}

/// 図を組む。
pub fn build(graph: &Graph, look: &Look, pick: Option<&Pick>) -> Stage {
    let needle = look.find.trim().to_lowercase();
    let related = related(graph, pick);
    let shown: Vec<bool> = graph
        .sessions
        .iter()
        .map(|session| look.shows(session, &needle))
        .collect();
    let light = graph
        .sessions
        .iter()
        .map(|session| match &related {
            Some(ids) if !ids.contains(session.id.as_str()) => DIM,
            _ => 1.0,
        })
        .collect();
    let mut builder = Builder {
        graph,
        spots: spots(graph),
        shown,
        light,
        pick,
        scene: Scene::default(),
        tags: Vec::new(),
        targets: Vec::new(),
    };
    builder.ticks();
    let lanes = builder.lanes(related.is_some());
    for n in 0..graph.sessions.len() {
        if builder.shown[n] {
            builder.session(n);
        }
    }
    let edges = builder.edges();
    if look.ci
        && let Some(Section::Ready(ci)) = &graph.ci
    {
        builder.ci(ci, &lanes, related.is_some());
    }
    let shown = Counts {
        lanes: lanes.len(),
        sessions: builder.shown.iter().filter(|shown| **shown).count(),
        edges,
    };
    let busy = busy(graph, &builder.shown);
    let mut tags = builder.tags;
    tags.sort_by_key(|tag| tag.rank);
    Stage {
        scene: Arc::new(builder.scene),
        tags,
        shown,
        busy,
        targets: builder.targets,
    }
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

/// 奥行きの向きの線（短すぎる物は伸ばす）。
fn along([x, y]: [f32; 2], z0: f32, z1: f32, radius: f32, ink: Ink) -> Beam {
    beam([x, y, z0], [x, y, z1.max(z0 + SHORT)], radius, ink)
}

impl Builder<'_> {
    fn ticks(&mut self) {
        const SIDES: usize = 96;
        for (n, at) in self.graph.ticks.iter().enumerate() {
            let z = depth(self.graph.window, *at);
            let point = |k: usize| {
                let (sin, cos) = (k as f32 / SIDES as f32 * TAU).sin_cos();
                [RING * cos, RING * sin, z]
            };
            let ink = Ink::new(TICK, 1.0, 1.0);
            let ring = (0..SIDES).map(|k| beam(point(k), point(k + 1), 0.8, ink));
            self.scene.beams.extend(ring);
            self.tags.push(Tag {
                at: [0.0, RING, z],
                drop: -14.0,
                text: Label::Tick(n),
                color: TEXT_TICK,
                pick: None,
                rank: 1,
            });
        }
    }

    /// 筋の案内の線と、課題の名と、額の金貨。返すのは、見えている筋。
    fn lanes(&mut self, focused: bool) -> HashSet<String> {
        let graph = self.graph;
        let live: HashSet<&str> = graph
            .sessions
            .iter()
            .zip(&self.shown)
            .filter(|(_, shown)| **shown)
            .filter_map(|(session, _)| session.lane.as_deref())
            .collect();
        let bright: HashSet<&str> = graph
            .sessions
            .iter()
            .zip(&self.light)
            .filter(|(_, light)| **light >= 1.0)
            .filter_map(|(session, _)| session.lane.as_deref())
            .collect();
        let most = graph.lanes.iter().map(|lane| lane.cost).max().unwrap_or(0);
        for (n, lane) in graph.lanes.iter().enumerate() {
            let key = lane.key.as_str();
            if !live.contains(key) {
                continue;
            }
            let chosen = matches!(self.pick, Some(Pick::Task(task)) if task == key);
            let light = if focused && !bright.contains(key) {
                DIM
            } else {
                1.0
            };
            let [x, y] = self.spots.lanes[key];
            let (z0, z1) = (
                depth(graph.window, lane.start),
                depth(graph.window, lane.end),
            );
            let (color, opacity) = match (chosen, lane.live) {
                (true, _) => (Color32::WHITE, 0.7),
                (_, true) => (LIVE, 0.45),
                _ => (LANE, 0.3),
            };
            let ink = Ink::new(color, opacity * light, 1.0);
            let line = along([RADIUS * x, RADIUS * y], z0, z1, 1.0, ink);
            self.scene.beams.push(line);

            let at = [RADIUS * 1.14 * x, RADIUS * 1.14 * y, z1 + 14.0];
            let color = match (chosen, lane.live) {
                (true, _) => Color32::WHITE,
                (_, true) => TEXT_LIVE,
                _ => TEXT,
            };
            self.tags.push(Tag {
                at,
                drop: 0.0,
                text: Label::Name(lane.key.clone()),
                color: color.gamma_multiply(light.max(0.4)),
                pick: Some(Pick::Task(lane.key.clone())),
                rank: match (chosen, lane.live) {
                    (true, _) => 0,
                    (_, true) => 2,
                    _ if light < 1.0 => 6,
                    _ => 4,
                },
            });
            if lane.cost > 0 {
                self.coin(at, share(lane.cost, most), n as f32 * 2.4, light);
            }
        }
        live.into_iter().map(str::to_owned).collect()
    }

    /// 課題の額の金貨と星。`share` は、いちばん額の大きい課題を 1 とした割合（根）。
    fn coin(&mut self, at: Point, share: f32, phase: f32, light: f32) {
        let size = 3.0 + 9.0 * share;
        let up = 18.0 + size;
        let marks = &mut self.scene.marks;
        let glow = Ink::new(Color32::from_rgb(255, 180, 60), 0.35 * light, 1.0);
        marks.push(Mark::new(Sign::Glow, at, size * 1.8, glow).shifted(0.0, up));
        let face = Ink::new(COIN, light, 0.9 * light);
        marks.push(Mark::new(Sign::Coin(phase), at, size, face).shifted(0.0, up));
        let stars = (8.0 * share).round().max(1.0) as usize;
        for n in 0..stars {
            let (sin, cos) = (n as f32 / stars as f32 * TAU + 0.4).sin_cos();
            let ink = Ink::new(Color32::from_rgb(255, 255, 220), light, 1.5 * light);
            let star = Mark::new(
                Sign::Star(phase + n as f32 * 2.1),
                at,
                2.0 + size * 0.45,
                ink,
            );
            marks.push(star.shifted(cos * size * 1.6, up + sin * size * 1.6));
        }
    }

    fn session(&mut self, n: usize) {
        let (graph, at, light) = (self.graph, self.spots.sessions[n], self.light[n]);
        let session = &graph.sessions[n];
        let role = Role::of(session);
        let chosen = matches!(self.pick, Some(Pick::Session(id)) if *id == session.id);
        for (index, span) in session.spans.iter().enumerate() {
            self.span(n, index, span, light);
        }
        let base = match (session.live || role == Role::Human, session.on_axis()) {
            (true, _) => 8.0,
            (_, true) => 6.0,
            _ => 4.5,
        };
        let axis = if session.on_axis() {
            AXIS_GROW * share(session.cost, AXIS_FULL)
        } else {
            0.0
        };
        let radius = base + axis;
        let power = glow(role, session.live, at[2]);
        let ink = Ink::new(role.color(), 1.0, power * light);
        self.scene
            .solids
            .push((role.form(), Solid { at, radius, ink }));
        let marks = &mut self.scene.marks;
        if session.live {
            let ink = Ink::new(LIVE, light, 1.3 * light);
            let phase = (n as f32 * 0.37).fract();
            marks.push(Mark::new(Sign::Live(phase), at, radius * 2.0, ink));
        }
        if chosen {
            let ink = Ink::new(Color32::WHITE, 1.0, 1.4);
            marks.push(Mark::new(Sign::Chosen, at, radius * 2.8, ink));
        }
        let efforts = ["low", "medium", "high", "xhigh", "max"];
        let effort = session.effort.as_deref();
        let dots = efforts.iter().position(|name| Some(*name) == effort);
        if let Some(dots) = dots.filter(|_| role != Role::Human) {
            let up = radius * if session.live { 2.2 } else { 1.5 } + 3.0;
            let ink = Ink::new(EFFORT, light, 0.7 * light);
            let dots = Sign::Dots(dots as u8 + 1);
            marks.push(Mark::new(dots, at, 5.0, ink).shifted(0.0, up));
        }
        if session.live || chosen {
            self.tags.push(Tag {
                at,
                drop: 20.0,
                text: Label::Name(session.name.clone()),
                color: if chosen {
                    Color32::WHITE
                } else {
                    TEXT_LIVE.gamma_multiply(light.max(0.4))
                },
                pick: Some(Pick::Session(session.id.clone())),
                rank: match (chosen, light < 1.0) {
                    (true, _) => 0,
                    (_, true) => 7,
                    _ => 3,
                },
            });
        }
        self.targets.push(Target {
            from: at,
            to: at,
            radius: radius * 1.4,
            what: What::Session(n),
        });
    }

    fn span(&mut self, n: usize, index: usize, span: &Span, light: f32) {
        let session = &self.graph.sessions[n];
        let [x, y, _] = self.spots.sessions[n];
        let live = span.open && session.live;
        let color = if live {
            LIVE
        } else {
            Role::of(session).color()
        };
        let opacity = match (span.inferred, live) {
            (true, _) => 0.3,
            (_, true) => 0.95,
            _ => 0.75,
        };
        for piece in pieces(span, &session.spend) {
            let fat = share(piece.cost, BAND_FULL);
            let radius = BAND[0] + (BAND[1] - BAND[0]) * fat;
            // 太い管ほど薄くして、近くの物が光で潰れないようにする。
            let opacity = opacity * (1.0 - 0.45 * fat) * light;
            let ink = Ink::new(color, opacity, if live { 1.3 } else { 0.6 });
            let window = self.graph.window;
            let (z0, z1) = (depth(window, piece.start), depth(window, piece.end));
            let band = along([x, y], z0, z1, radius, ink);
            self.targets.push(Target {
                from: band.from,
                to: band.to,
                radius,
                what: What::Span {
                    session: n,
                    span: index,
                    cost: piece.cost,
                },
            });
            self.scene.beams.push(band);
        }
    }

    /// セッションの間の線。返すのは、見えている数。
    fn edges(&mut self) -> usize {
        let graph = self.graph;
        let index: HashMap<&str, usize> = graph
            .sessions
            .iter()
            .enumerate()
            .map(|(n, session)| (session.id.as_str(), n))
            .collect();
        let mut shown = 0;
        for edge in &graph.edges {
            let ends = [&edge.from, &edge.to].map(|id| index.get(id.as_str()).copied());
            let [Some(a), Some(b)] = ends else { continue };
            if !(self.shown[a] && self.shown[b]) {
                continue;
            }
            shown += 1;
            let light = self.light[a].min(self.light[b]);
            let (from, to) = (self.spots.sessions[a], self.spots.sessions[b]);
            let bend = bend(from, to);
            let continued = edge.kind == "continued";
            let live = graph.sessions[b].live && !continued;
            let color = if continued {
                CONTINUED
            } else {
                Role::of(&graph.sessions[a]).color()
            };
            let (radius, opacity, power) = if live {
                (0.9, 0.8, 1.0)
            } else {
                (0.5, 0.3, 0.5)
            };
            let ink = Ink::new(color, opacity * light, power);
            let at = |k: usize| curve(from, bend, to, k as f32 / PIECES as f32);
            // 後を継いだ線は、切れ切れにして、起こした線と分ける。
            let every = if continued { 2 } else { 1 };
            let line = (0..PIECES).step_by(every);
            let line = line.map(|k| beam(at(k), at(k + 1), radius, ink));
            self.scene.beams.extend(line);
            if live && light >= 1.0 {
                self.sparks(from, bend, to);
            }
        }
        shown
    }

    /// 動いているセッションへの線の上を流れる粒（尾を引く）。
    fn sparks(&mut self, from: Point, bend: Point, to: Point) {
        for n in 0..SPARKS {
            for tail in 0..TAIL {
                let late = tail as f32;
                self.scene.sparks.push(Spark {
                    from,
                    phase: n as f32 / SPARKS as f32 - late * 0.008,
                    bend,
                    radius: 3.0 - late * 0.4,
                    to,
                    speed: 0.22,
                    ink: Ink::new(SPARK, 1.0 - late * 0.15, 2.0),
                });
            }
        }
    }

    fn ci(&mut self, ci: &Ci, lanes: &HashSet<String>, focused: bool) {
        let window = self.graph.window;
        // 筋ごとの、段の終わり。
        let mut rails = HashMap::<Option<&str>, Vec<f32>>::new();
        let mut loose: Option<f32> = None;
        for (n, attempt) in ci.attempts.iter().enumerate() {
            let Some((start, end)) = reach(attempt) else {
                continue;
            };
            let z0 = depth(window, start);
            let z1 = depth(window, end).max(z0 + SHORT);
            let lane = attempt.lane.as_deref();
            let lane = lane.filter(|key| self.spots.lanes.contains_key(*key));
            let ends = rails.entry(lane).or_default();
            let rail = rail(ends, z0, z1);
            let r = RADIUS - CI_IN - CI_STEP * rail as f32;
            let (at, light) = match lane {
                Some(key) if !lanes.contains(key) => continue,
                Some(key) => {
                    let [x, y] = self.spots.lanes[key];
                    let chosen = matches!(self.pick, Some(Pick::Task(task)) if task == key);
                    ([r * x, r * y], chosen || !focused)
                }
                None => {
                    loose = Some(loose.map_or(z0, |first| first.min(z0)));
                    ([0.0, -CI_BELOW - CI_STEP * rail as f32], !focused)
                }
            };
            let light = if light { 1.0 } else { DIM };
            self.attempt(attempt, at, light);
            self.targets.push(Target {
                from: [at[0], at[1], z0 - 2.0],
                to: [at[0], at[1], z1 + 4.0],
                radius: CI_STEP / 2.0,
                what: What::Attempt(n),
            });
        }
        if let Some(z) = loose {
            self.tags.push(Tag {
                at: [0.0, -CI_BELOW - 62.0, z],
                drop: 0.0,
                text: Label::Loose,
                color: TEXT_TICK,
                pick: None,
                rank: 5,
            });
        }
    }

    fn attempt(&mut self, attempt: &Attempt, at: [f32; 2], light: f32) {
        let window = self.graph.window;
        let live = attempt.live;
        for span in &attempt.running {
            let (color, power) = if live { (CI_LIVE, 1.3) } else { (CI_RUN, 0.7) };
            let ink = Ink::new(color, 0.85 * light, power);
            let (z0, z1) = (depth(window, span.start), depth(window, span.end));
            self.scene.beams.push(along(at, z0, z1, 1.5, ink));
        }
        for span in &attempt.waiting {
            let ink = Ink::new(CI_WAIT, 0.85 * light, if live { 1.2 } else { 0.8 });
            let (z0, z1) = (depth(window, span.start), depth(window, span.end));
            self.scene.beams.push(Beam {
                dash: CI_DASH,
                ..along(at, z0, z1, 1.8, ink)
            });
        }
        if let Some(failed) = attempt.failed_at {
            let ink = Ink::new(CI_FAILED, light, 1.3 * light);
            let at = [at[0], at[1], depth(window, failed)];
            self.scene.marks.push(Mark::new(Sign::Cross, at, 5.0, ink));
        }
    }
}

/// 起こした線を引く点: 弦の真ん中から、横へ（奥行きの向きの線は、軸の方へ）ずらす。
fn bend(from: Point, to: Point) -> Point {
    let middle: Point = std::array::from_fn(|i| (from[i] + to[i]) / 2.0);
    let chord: Point = std::array::from_fn(|i| to[i] - from[i]);
    let length = chord.iter().map(|c| c * c).sum::<f32>().sqrt();
    let across = chord[0].hypot(chord[1]);
    let (x, y) = if across > length * 0.2 {
        (chord[1] / across, -chord[0] / across)
    } else {
        let r = middle[0].hypot(middle[1]).max(1.0);
        (-middle[0] / r, -middle[1] / r)
    };
    let by = length * 0.25;
    [middle[0] + x * by, middle[1] + y * by, middle[2]]
}

/// 試みの描く物の、始まりと終わり。
fn reach(attempt: &Attempt) -> Option<(i64, i64)> {
    let spans = attempt.running.iter().chain(&attempt.waiting);
    let ends = spans.map(|span| (span.start, span.end));
    let failed = attempt.failed_at.map(|at| (at, at));
    ends.chain(failed)
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// 空いている段（みな塞がっていれば、いちばん早く空く段）。`ends` は、段ごとの終わり。
fn rail(ends: &mut Vec<f32>, z0: f32, z1: f32) -> usize {
    let free = ends.iter().position(|end| *end <= z0);
    let rail = free.unwrap_or_else(|| {
        if ends.len() < CI_RAILS {
            ends.push(z1);
            return ends.len() - 1;
        }
        let first = ends.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1));
        first.map_or(0, |(n, _)| n)
    });
    ends[rail] = ends[rail].max(z1);
    rail
}

/// 点から線分までの道のり（画面の点）と、いちばん近い所の、線分の中の割合。
fn away(at: egui::Pos2, from: egui::Pos2, to: egui::Pos2) -> (f32, f32) {
    let chord = to - from;
    let length = chord.length_sq();
    let t = if length < 1e-6 {
        0.0
    } else {
        ((at - from).dot(chord) / length).clamp(0.0, 1.0)
    };
    ((from + chord * t).distance(at), t)
}

impl Stage {
    /// 画面の点 `at` の下の物。立体・管・CI の順に先で、同じ種類なら、手前の物（CI は、近い物）。
    pub fn hit(&self, view: &View, at: egui::Pos2) -> Option<What> {
        /// 細い物にも当たるように足す分（点）。
        const SLACK: f32 = 3.0;
        let mut best: Option<((u8, f32), What)> = None;
        for target in &self.targets {
            let Some([(from, near), (to, far)]) = view.line(target.from, target.to) else {
                continue;
            };
            let (distance, t) = away(at, from, to);
            let depth = near + (far - near) * t;
            let (class, grown) = match target.what {
                What::Session(_) => (0, grow(depth)),
                What::Span { .. } => (1, 1.0),
                What::Attempt(_) => (2, 1.0),
            };
            if distance > target.radius * grown * view.unit(depth) + SLACK {
                continue;
            }
            // CI の線は細く、込み合うので、手前の物より、指に近い物。
            let rank = (class, if class == 2 { distance } else { depth });
            if best.is_none_or(|(found, _)| rank < found) {
                best = Some((rank, target.what));
            }
        }
        best.map(|(_, what)| what)
    }
}

impl Stage {
    /// 縁取る線（端から端）。立体は、端が同じ所。
    pub fn outline(&self, what: What) -> impl Iterator<Item = (Point, Point)> {
        let same = move |target: &&Target| target.what == what;
        self.targets
            .iter()
            .filter(same)
            .map(|target| (target.from, target.to))
    }
}

/// 図の全部が入る目。時間の帯と同じに、左が過去で、右が今。
pub fn whole(aspect: f32) -> Camera {
    /// 目盛りの輪の外に出る字の分。
    const EDGE: f32 = RING * 1.12;
    const SIDES: usize = 24;
    let ends = [0.0, -DEPTH];
    let points = ends.into_iter().flat_map(|z| {
        (0..SIDES).map(move |k| {
            let (sin, cos) = (k as f32 / SIDES as f32 * TAU).sin_cos();
            [EDGE * cos, EDGE * sin, z]
        })
    });
    Camera {
        target: [0.0, 0.0, -DEPTH * 0.45],
        yaw: -1.2,
        pitch: 0.25,
        distance: 0.0,
    }
    .fit(points, aspect)
}

/// 選んだ物に寄った目（図に無ければ、無い）。筋を横に見る。どの筋でも左が過去になるように、いつも同じ側から見る。
pub fn close(graph: &Graph, pick: &Pick, now: &Camera, aspect: f32) -> Option<Camera> {
    /// セッションを見る距離と、筋の両端のまわりに空ける割合。
    const NEAR: f32 = 330.0;
    const AIR: f32 = 1.25;
    /// 筋の外から横へ振る角と、手前へ寄せる割合。
    const ASIDE: f32 = 0.45;
    const AHEAD: f32 = 0.4;
    let spots = spots(graph);
    let (target, ends) = match pick {
        Pick::Session(id) => {
            let n = graph.sessions.iter().position(|s| s.id == *id)?;
            (spots.sessions[n], Vec::new())
        }
        Pick::Task(key) => {
            let lane = graph.lanes.iter().find(|lane| lane.key == *key)?;
            let [x, y] = spots.lanes[key];
            let ends = [lane.start, lane.end].map(|at| depth(graph.window, at));
            let at = |z| [RADIUS * x, RADIUS * y, z];
            (at((ends[0] + ends[1]) / 2.0), ends.map(at).to_vec())
        }
    };
    let r = target[0].hypot(target[1]);
    let (yaw, pitch) = if r < RADIUS / 2.0 {
        (now.yaw, now.pitch)
    } else {
        // 筋の外から少し横へ振って見る（真外からだと、筋の内側の CI の線が、管の裏に隠れる）。奥行きも、少し手前から。
        let out = target[1].atan2(-target[0].abs());
        let (sin, cos) = (out + ASIDE.copysign(out)).sin_cos();
        let length = (1.0 + AHEAD * AHEAD).sqrt();
        (cos.atan2(AHEAD), (sin / length).asin())
    };
    let eye = Camera {
        target,
        yaw,
        pitch,
        distance: 0.0,
    }
    .fit(ends, aspect);
    Some(Camera {
        distance: (eye.distance * AIR).max(NEAR),
        ..eye
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 軸の上の同じ役で奥行きの近い者は_左右へ交互にずらす() {
        let mut axis = Vec::new();
        let at = |axis: &mut Vec<_>, role, z| aside(axis, role, z);
        assert_eq!(at(&mut axis, Role::Tpm, -100.0), 0.0);
        assert_eq!(at(&mut axis, Role::Tpm, -110.0), ASIDE);
        assert_eq!(at(&mut axis, Role::Tpm, -95.0), -ASIDE);
        assert_eq!(at(&mut axis, Role::Tpm, -105.0), 2.0 * ASIDE);
        // 役が違う・奥行きが離れている者は、ずらさない。
        assert_eq!(at(&mut axis, Role::DevopsEngineer, -100.0), 0.0);
        assert_eq!(at(&mut axis, Role::Tpm, -400.0), 0.0);
    }

    #[test]
    fn 時系列の光は_上限のある役だけ縮め_動いている時が上限で_古いほど暗いまま() {
        let editor = Role::ManagingEditor;
        assert!((glow(editor, true, 0.0) - 0.75).abs() < 1e-6);
        let (new, old) = (glow(editor, false, 0.0), glow(editor, false, -DEPTH));
        assert!(old < new && new < 0.75, "{old} {new}");
        // ほかの役は今までどおり。
        assert_eq!(glow(Role::Tpm, true, 0.0), LIVE_GLOW);
        assert_eq!(glow(Role::Tpm, false, 0.0), 0.85);
    }

    #[test]
    fn 軸の上の役の高さは_立体と名札が重ならない幅で_順は今のまま() {
        let order = [
            Role::DevopsEngineer,
            Role::Tpm,
            Role::Director,
            Role::Human,
            Role::Auditor,
            Role::ManagingEditor,
        ];
        for pair in order.windows(2) {
            assert!(pair[1].height() - pair[0].height() >= 70.0, "{pair:?}");
        }
    }
}
