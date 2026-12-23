//! 盤面の図の置き方: 今居るメンバーを、project ごとの輪に、課題ごとの島にして置く。
//!
//! - 輪の真ん中が、その project の TPM。輪の上に、課題の島と、課題を持たないメンバーの島が、来た順に並ぶ。
//! - project の輪は横に並び、Product Manager は、みなの上に居る。
//! - 島の中は、課題のメンバーが内、ほか（レビューのメンバーなど）が外。
use std::collections::BTreeMap;
use std::f32::consts::TAU;

use lightboard_core::board::Member;

use crate::network::stage::Role;
use crate::scene::Point;

/// 島と島の間と、いちばん小さい輪の半径と、輪と輪の間。
const APART: f32 = 135.0;
const LEAST: f32 = 150.0;
const BETWEEN: f32 = 150.0;
/// 島の中の、メンバーの間。
const STEP: f32 = 46.0;
/// Product Manager の高さ。
const ABOVE: f32 = 175.0;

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
}

/// 置き終えた盤面。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub hubs: Vec<Hub>,
    /// メンバーごとの置き場（答えの並び）。
    pub spots: Vec<Point>,
    pub person: Point,
}

pub fn role(member: &Member) -> Role {
    Role::named("ai", member.role.as_deref())
}

pub fn plan(members: &[Member]) -> Plan {
    let mut projects = BTreeMap::<&str, Vec<usize>>::new();
    for (n, member) in members.iter().enumerate() {
        let project = member.project.as_deref().unwrap_or_default();
        projects.entry(project).or_default().push(n);
    }
    let mut spots = vec![[0.0; 3]; members.len()];
    let mut hubs = Vec::new();
    let mut left = 0.0;
    for (project, own) in projects {
        let (leads, rest): (Vec<usize>, Vec<usize>) = own
            .into_iter()
            .partition(|n| role(&members[*n]) == Role::Tpm);
        let islands = islands(members, project, &rest);
        let around = APART * islands.len() as f32 / TAU;
        let radius = around.max(LEAST);
        let at = [left + radius, 0.0, 0.0];
        left += 2.0 * radius + BETWEEN;
        for (n, lead) in leads.iter().rev().enumerate() {
            spots[*lead] = [at[0], 0.0, at[2] + STEP * n as f32];
        }
        for (n, island) in islands.iter().enumerate() {
            // 1 つ目は手前の左から。真上（奥）には、Product Manager への線が通る。
            let angle = TAU * (n as f32 + 0.5) / islands.len() as f32;
            let (out, side) = ([-angle.sin(), angle.cos()], [angle.cos(), angle.sin()]);
            for (k, member) in island.members.iter().enumerate() {
                // 2 人目からは、外へ少し、左右に振り分ける。
                let turn = if k % 2 == 1 { 1.0 } else { -1.0 };
                let (far, across) = match k {
                    0 => (0.0, 0.0),
                    k => (STEP * 0.6, turn * STEP * k.div_ceil(2) as f32),
                };
                let r = radius + far;
                spots[*member] = [
                    at[0] + out[0] * r + side[0] * across,
                    0.0,
                    at[2] + out[1] * r + side[1] * across,
                ];
            }
        }
        hubs.push(Hub {
            project: project.to_owned(),
            at,
            radius,
            leads,
            islands,
        });
    }
    let middle = (left - BETWEEN).max(0.0) / 2.0;
    Plan {
        hubs,
        spots,
        person: [middle, ABOVE, 0.0],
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
        let name = task.or(member.address.as_ref()).unwrap_or(&member.name);
        islands.push(Island {
            project: project.to_owned(),
            task: task.cloned(),
            name: name.clone(),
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
