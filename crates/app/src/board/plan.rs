//! 現況の図の置き方: 今居るメンバーを、project ごとの輪に、課題ごとの島にして置く。
//!
//! - 輪の真ん中が、その project の TPM（Director の project なら Director）。輪の上に、課題の島と、課題を持たないメンバーの島が、
//!   来た順に並ぶ。
//! - project の輪は横に並び、CEO は、みなの上に居る。
//! - Director（役 director の者か、前の版の行の設定 [`lightboard_core::org`] の project の TPM）が居れば、Director の project の輪を、
//!   ほかの輪と CEO の間の段に上げる。CEO の横に居る者（Auditor）は、輪に入れず、CEO の横に並べる。Director が居なければ、今までどおり。
//! - 島の中は、課題のメンバーが内、ほか（レビューのメンバーなど）が外。
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use lightboard_core::board::{Member, Pace, Turn, WaitKind, permit_wait};
use lightboard_core::org::Tier;

use crate::network::stage::Role;
use crate::scene::Point;

/// 島と島の間と、いちばん小さい輪の半径。
const APART: f32 = 135.0;
const LEAST: f32 = 150.0;
/// 輪と輪の、描く縁どうしの間（[`Hub::reach`] で並べる）。縁が島の物の外を回るので、前の 150（輪の半径で並べ、外の島の物が
/// 縁から 63 まで出て、隣の段の物どうしが 24 まで寄った）より詰めても、物どうしは離れる（t-nast plan-20）。
const BETWEEN: f32 = 100.0;
/// 島の中の、メンバーの間。
const STEP: f32 = 46.0;
/// 段の縁と、島の物の端（作業中の印まで）の隙間。
pub const CLEAR: f32 = 8.0;
/// 物の端の、立体の半径に対する大きさ（作業中の印。map の `Mark` の大きさと同じ）。作業中かどうかで縁が替わらないように、
/// いつもこの大きさで数える。
pub const MARK: f32 = 1.75;
/// 島に入る物の、いちばん大きい立体の半径（TPM と Director は輪の真ん中に分かれ、島に入らない）。
const ISLAND_MOST: f32 = 13.0;
/// 並べの値の、境の誤差の余り（3 人の島の縁と [`reach_floor`] が等しくなり、浮動小数で並べが揺れないように）。
const SPARE: f32 = 2.0;
/// CEO の高さ（組織の段が在れば、これは Director の輪の高さで、CEO はその倍）。
const ABOVE: f32 = 175.0;
/// CEO と、その横に居る者の間。
const BESIDE: f32 = 150.0;
/// 答えを待つ者が浮く 1 段の高さ。3 段（CEO の答え待ち）でも、Director の段（[`ABOVE`]）より下に収まる。
pub const RISE: f32 = 40.0;

/// 課題（か、課題を持たないメンバー）の島。
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    pub project: String,
    /// 課題の Key。
    pub task: Option<String>,
    /// 島の名。
    pub name: String,
    /// メンバーの番号（課題のメンバーが先）。
    pub members: Vec<usize>,
}

/// project の輪。
#[derive(Clone, Debug, PartialEq)]
pub struct Hub {
    pub project: String,
    /// 輪の真ん中（TPM か Director の置き場。段の板の真ん中）。
    pub at: Point,
    /// 島を並べる真ん中。島の人の置き場と、[`Self::radius`]・[`Self::rim`]・[`Self::reach`] は、ここから測る。今は
    /// [`Self::at`] と同じ。
    pub base: Point,
    /// 輪の半径（島を並べる半径。島の初めの人が、この上に乗る）。
    pub radius: f32,
    /// 描く縁の半径（板・輪の線・陣の円・Director の円盤と灯）。島のいちばん外の物の端（作業中の印まで）の外を回る（[`rim`]。
    /// CEO の決め、t-nast confirm-11 の A）。
    pub rim: f32,
    /// 並べの半径: [`Self::rim`] と、島の人数に依らない [`reach_floor`] の大きい方。島が 3 人までなら、人が来ても去っても段の
    /// 場所が動かない。
    pub reach: f32,
    /// TPM の番号（交代の途中なら、いくつも在る。後から来た方が後）。
    pub leads: Vec<usize>,
    pub islands: Vec<Island>,
    /// Director の project の輪（ほかの輪と CEO の間の段に在る）。
    pub director: bool,
}

/// 置き終えた図。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub hubs: Vec<Hub>,
    /// メンバーごとの置き場（答えの並び）。
    pub spots: Vec<Point>,
    /// メンバーごとの、答えを待って浮いた高さ（浮かない者は 0。[`lift`]）。
    pub rises: Vec<f32>,
    pub person: Point,
    /// CEO の横に居るメンバーの番号（組織の段の設定が在る時の Auditor）。
    pub beside: Vec<usize>,
}

/// 役割。段が Director の行（設定 `LIGHTBOARD_DIRECTOR_PROJECT` で上に立つ前の版の行）は、役が `tpm` でも、役の
/// ラベルが無くても Director とする（段は TPM 側の行にしか付かない）。役のラベルが無く、宛先が `tpm` の前の版の行は
/// TPM とする（core の TPM 側の行の見分けと同じ）。
pub fn role(member: &Member) -> Role {
    if member.tier == Some(Tier::Director) {
        return Role::Director;
    }
    match Role::named("ai", member.role.as_deref()) {
        Role::Unknown if member.role.is_none() && member.address.as_deref() == Some("tpm") => {
            Role::Tpm
        }
        role => role,
    }
}

/// `turns` は今の答える番（浮く段を、名札と同じ頼みで決めるため）。
pub fn plan(members: &[Member], turns: &[&Turn]) -> Plan {
    let tier = |n: usize| members[n].tier;
    let beside: Vec<usize> = (0..members.len())
        .filter(|n| tier(*n) == Some(Tier::BesideCeo))
        .collect();
    let mut projects = BTreeMap::<&str, Vec<usize>>::new();
    for (n, member) in members.iter().enumerate() {
        if beside.contains(&n) {
            continue;
        }
        let project = member.project.as_deref().unwrap_or_default();
        projects.entry(project).or_default().push(n);
    }
    let mut hubs: Vec<Hub> = projects
        .into_iter()
        .map(|(project, own)| {
            let (leads, rest): (Vec<usize>, Vec<usize>) = own
                .into_iter()
                .partition(|n| matches!(role(&members[*n]), Role::Tpm | Role::Director));
            let islands = islands(members, project, &rest);
            let around = APART * islands.len() as f32 / TAU;
            let radius = around.max(LEAST);
            let rim = rim(members, radius, &islands);
            Hub {
                project: project.to_owned(),
                at: [0.0; 3],
                base: [0.0; 3],
                radius,
                rim,
                reach: rim.max(reach_floor(radius)),
                director: leads.iter().any(|n| tier(*n) == Some(Tier::Director)),
                leads,
                islands,
            }
        })
        .collect();
    // 輪を横に並べる（Director の輪は、後で真ん中の上に置く）。
    let mut left = 0.0;
    for hub in hubs.iter_mut().filter(|hub| !hub.director) {
        hub.at = [left + hub.reach, 0.0, 0.0];
        hub.base = hub.at;
        left += 2.0 * hub.reach + BETWEEN;
    }
    let middle = (left - BETWEEN).max(0.0) / 2.0;
    let directors = hubs.iter().filter(|hub| hub.director).count();
    // Director の段は、幅を足し合わせてから真ん中に寄せる（段ごとに縁が違っても、真ん中に揃い、重ならない）。
    let wide: f32 = hubs
        .iter()
        .filter(|hub| hub.director)
        .map(|hub| 2.0 * hub.reach)
        .sum::<f32>()
        + directors.saturating_sub(1) as f32 * BETWEEN;
    let mut across = middle - wide / 2.0;
    for hub in hubs.iter_mut().filter(|hub| hub.director) {
        hub.at = [across + hub.reach, ABOVE, 0.0];
        hub.base = hub.at;
        across += 2.0 * hub.reach + BETWEEN;
    }
    let mut spots = vec![[0.0; 3]; members.len()];
    let mut rises = vec![0.0; members.len()];
    for hub in &hubs {
        place(hub, members, turns, &mut spots, &mut rises);
    }
    let height = if directors > 0 { 2.0 * ABOVE } else { ABOVE };
    let person = [middle, height, 0.0];
    for (k, n) in beside.iter().enumerate() {
        spots[*n] = [middle + BESIDE + k as f32 * STEP, height, 0.0];
    }
    Plan {
        hubs,
        spots,
        rises,
        person,
        beside,
    }
}

impl Plan {
    /// 床の高さ: いちばん低い、島を並べる真ん中の高さ。輪が無ければ無い。
    pub fn floor(&self) -> Option<f32> {
        self.hubs.iter().map(|hub| hub.base[1]).reduce(f32::min)
    }
}

/// 輪 1 つのメンバーを置く: 真ん中に TPM、島を並べる真ん中のまわりに島。
fn place(hub: &Hub, members: &[Member], turns: &[&Turn], spots: &mut [Point], rises: &mut [f32]) {
    let [x, y, z] = hub.at;
    for (n, lead) in hub.leads.iter().rev().enumerate() {
        spots[*lead] = [x, y, z + STEP * n as f32];
    }
    let [x, y, z] = hub.base;
    for (n, island) in hub.islands.iter().enumerate() {
        // 1 つ目は手前の左から。真上（奥）には、CEO への線が通る。Director の輪は、左の半分だけに置く（真ん中の奥に
        // 置くと、Director と前後に重なる。右は名札の出る側）。
        let sweep = if hub.director { PI } else { TAU };
        let angle = sweep * (n as f32 + 0.5) / hub.islands.len() as f32;
        let (out, side) = ([-angle.sin(), angle.cos()], [angle.cos(), angle.sin()]);
        for (k, member) in island.members.iter().enumerate() {
            let (far, across) = offset(k);
            let r = hub.radius + far;
            // 答えを待つ者は、待つ相手で浮かぶ（Director の輪の島は、段の読みを守るため浮かべない）。
            let member_at = &members[*member];
            let asking = super::turns::asking(turns.iter().copied(), member_at);
            let rise = match lift(member_at, asking) {
                Some((level, _)) if !hub.director => f32::from(level) * RISE,
                _ => 0.0,
            };
            rises[*member] = rise;
            spots[*member] = [
                x + out[0] * r + side[0] * across,
                y + rise,
                z + out[1] * r + side[1] * across,
            ];
        }
    }
}

/// 島の k 人目（0 から）の、輪の上からの外への離れと、横への振れ。2 人目からは、外へ少し、左右に振り分ける。
fn offset(k: usize) -> (f32, f32) {
    let turn = if k % 2 == 1 { 1.0 } else { -1.0 };
    match k {
        0 => (0.0, 0.0),
        k => (STEP * 0.6, turn * STEP * k.div_ceil(2) as f32),
    }
}

/// 輪の真ん中から、島の k 人目への横の離れ（輪の半径 `radius`）。
fn reach_of(radius: f32, k: usize) -> f32 {
    let (far, across) = offset(k);
    (radius + far).hypot(across)
}

/// 描く縁の半径: 島のメンバーの「真ん中からの横の離れ + 物の端（立体の半径 × [`MARK`]）」のいちばん大きい値に、[`CLEAR`] を
/// 足す。島が無ければ輪の半径。浮いても横の離れは替わらないので、縁は顔ぶれ（来た・去った）だけで替わる。
fn rim(members: &[Member], radius: f32, islands: &[Island]) -> f32 {
    let ends = islands.iter().flat_map(|island| {
        island
            .members
            .iter()
            .enumerate()
            .map(|(k, n)| reach_of(radius, k) + size(role(&members[*n])) * MARK + CLEAR)
    });
    ends.fold(radius, f32::max)
}

/// 島の人数に依らない並べの半径: 3 人の島（2・3 人目がいちばん大きい島の物）がちょうど収まる縁に、[`SPARE`] を足す。
fn reach_floor(radius: f32) -> f32 {
    reach_of(radius, 1) + ISLAND_MOST * MARK + CLEAR + SPARE
}

/// メンバーの立体の半径。
pub fn size(role: Role) -> f32 {
    match role {
        Role::Tpm | Role::Director => 17.0,
        Role::SoftwareEngineer | Role::TechLead => 13.0,
        _ => 11.0,
    }
}

/// 答えを待つ者の浮く段（1〜3）と、輪の面から下ろす糸の色の役。返事の無い頼み `asking`（名札の「答えを待つ」と同じ 1 つ。
/// [`super::turns::asking`]）が在れば、その答える者で決める（CEO 3・TPM と Director 2・レビュー 1。線の色と同じ。CEO の決め、
/// t-nast confirm-8 の A）。頼みが在れば、手を動かしていても浮く（頼みの在る間は高さが動かない。CEO の決め、t-nast
/// confirm-12 の 2 の A）。無ければ待つ相手の状態で決める: レビュー 1・TPM と Tech Lead 2・CEO 3（CEO の手待ちも 3）。手を
/// 動かしている者は、頼みが無ければ浮かない。作業中・許し待ち・ほかの待ち・待ちの無い者も浮かない
/// （`None`）。止まっている者も種類のとおり浮く（止まりは名札の字で読む）。置き場と糸の描きの両方が、これだけで決める。
pub fn lift(member: &Member, asking: Option<&Turn>) -> Option<(u8, Role)> {
    if let Some(turn) = asking {
        return Some(super::turns::level(turn.answerer));
    }
    if member.pace == Pace::Busy {
        return None;
    }
    let wait = member.wait.as_ref()?;
    if wait.text.as_deref().and_then(permit_wait).is_some() {
        return None;
    }
    if wait.hand {
        return Some((3, Role::Human));
    }
    match wait.kind {
        WaitKind::Review => Some((1, Role::StaffEngineer)),
        WaitKind::Tpm => Some((2, Role::Tpm)),
        WaitKind::Lead => Some((2, Role::TechLead)),
        WaitKind::Pm => Some((3, Role::Human)),
        WaitKind::Work | WaitKind::Other => None,
    }
}

/// 宛先の名（名簿の Key）を、画面で呼ぶ名にする。共通の DevOps の Key `devops` は「DevOps」と書く（CEO の決め、t-nast
/// brief-133）。ほかの Key はそのまま。
pub fn called(address: &str) -> &str {
    match address {
        "devops" => "DevOps",
        other => other,
    }
}

/// 課題ごとに分ける。並びは、島のいちばん古いメンバーの来た順（`own` の並び）。
fn islands(members: &[Member], project: &str, own: &[usize]) -> Vec<Island> {
    let mut islands = Vec::<Island>::new();
    for n in own {
        let member = &members[*n];
        let task = member.task.as_ref();
        let same = |island: &&mut Island| task.is_some() && island.task.as_ref() == task;
        if let Some(island) = islands.iter_mut().find(same) {
            island.members.push(*n);
            continue;
        }
        let name = match task {
            Some(task) => task.as_str(),
            None => member.address.as_deref().map_or(&*member.name, called),
        };
        islands.push(Island {
            project: project.to_owned(),
            task: task.cloned(),
            name: name.to_owned(),
            members: vec![*n],
        });
    }
    for island in &mut islands {
        // 課題のメンバー（宛先の名が、課題の Key の物）を先に。
        let own = |n: &usize| members[*n].address != island.task;
        island.members.sort_by_key(own);
    }
    islands
}
