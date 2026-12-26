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

/// 島と島の間と、いちばん小さい輪の半径と、輪と輪の間。
const APART: f32 = 135.0;
const LEAST: f32 = 150.0;
const BETWEEN: f32 = 150.0;
/// 島の中の、メンバーの間。
const STEP: f32 = 46.0;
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
    pub at: Point,
    pub radius: f32,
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
            Hub {
                project: project.to_owned(),
                at: [0.0; 3],
                radius: around.max(LEAST),
                director: leads.iter().any(|n| tier(*n) == Some(Tier::Director)),
                leads,
                islands,
            }
        })
        .collect();
    // 輪を横に並べる（Director の輪は、後で真ん中の上に置く）。
    let mut left = 0.0;
    for hub in hubs.iter_mut().filter(|hub| !hub.director) {
        hub.at = [left + hub.radius, 0.0, 0.0];
        left += 2.0 * hub.radius + BETWEEN;
    }
    let middle = (left - BETWEEN).max(0.0) / 2.0;
    let directors = hubs.iter().filter(|hub| hub.director).count();
    let mut across = middle - (directors.saturating_sub(1)) as f32 * (LEAST + BETWEEN / 2.0);
    for hub in hubs.iter_mut().filter(|hub| hub.director) {
        hub.at = [across, ABOVE, 0.0];
        across += 2.0 * LEAST + BETWEEN;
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

/// 輪 1 つのメンバーを置く: 真ん中に TPM、まわりに島。
fn place(hub: &Hub, members: &[Member], turns: &[&Turn], spots: &mut [Point], rises: &mut [f32]) {
    let [x, y, z] = hub.at;
    for (n, lead) in hub.leads.iter().rev().enumerate() {
        spots[*lead] = [x, y, z + STEP * n as f32];
    }
    for (n, island) in hub.islands.iter().enumerate() {
        // 1 つ目は手前の左から。真上（奥）には、CEO への線が通る。Director の輪は、左の半分だけに置く（真ん中の奥に
        // 置くと、Director と前後に重なる。右は名札の出る側）。
        let sweep = if hub.director { PI } else { TAU };
        let angle = sweep * (n as f32 + 0.5) / hub.islands.len() as f32;
        let (out, side) = ([-angle.sin(), angle.cos()], [angle.cos(), angle.sin()]);
        for (k, member) in island.members.iter().enumerate() {
            // 2 人目からは、外へ少し、左右に振り分ける。
            let turn = if k % 2 == 1 { 1.0 } else { -1.0 };
            let (far, across) = match k {
                0 => (0.0, 0.0),
                k => (STEP * 0.6, turn * STEP * k.div_ceil(2) as f32),
            };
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

/// 答えを待つ者の浮く段（1〜3）と、輪の面から下ろす糸の色の役。返事の無い頼み `asking`（名札の「答えを待つ」と同じ 1 つ。
/// [`super::turns::asking`]）が在れば、その答える者で決める（CEO 3・TPM と Director 2・レビュー 1。線の色と同じ。CEO の決め、
/// t-nast confirm-8 の A）。無ければ待つ相手の状態で決める: レビュー 1・TPM と Tech Lead 2・CEO 3（CEO の手待ちも 3）。手を
/// 動かしている者は、頼みが在っても浮かない（名札は「答えを待つ」のまま）。作業中・許し待ち・ほかの待ち・待ちの無い者も浮かない
/// （`None`）。止まっている者も種類のとおり浮く（止まりは名札の字で読む）。置き場と糸の描きの両方が、これだけで決める。
pub fn lift(member: &Member, asking: Option<&Turn>) -> Option<(u8, Role)> {
    if member.pace == Pace::Busy {
        return None;
    }
    if let Some(turn) = asking {
        return Some(super::turns::level(turn.answerer));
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
