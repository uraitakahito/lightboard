//! 現況の図の置き方: 今居るメンバーを、project ごとの輪に、課題ごとの島にして置く。
//!
//! - 層は 4 つ: 床（高さ 0）に島の SWE・レビュアー、その上（[`ABOVE`]）に班の TPM の輪、その上に Director の輪、いちばん上に
//!   CEO。Director が居なければ、TPM の輪の上が CEO（AI-137。CEO が選んだ confirm-2 の案 1「扇」）。
//! - 班の輪（TPM）は、CEO の真下の床の点を要に、手前へ開いた 120° の扇に、名の順で左から並ぶ（[`fan`]）。班が [`DOUBLE`] から
//!   は 2 重にする。島は、輪の真下の床の点（[`Hub::base`]）のまわりの手前に、答える番の近い島ほど真ん中に並ぶ（[`slots`]）。
//! - Director（役 director の者か、前の版の行の設定 [`lightboard_core::org`] の project の TPM）が居れば、Director の project の輪を、
//!   班の輪と HUMAN の間の層に置く。Director の輪は今までどおり、輪の上（左の半分）に島を置く。HUMAN の横に居る者（Auditor と
//!   Managing Editor）は、輪に入れず、HUMAN の横に並べる（Managing Editor は左、Auditor は右）。
//! - 島の中は、課題のメンバーが内、ほか（レビューのメンバーなど）が外。
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use lightboard_core::board::{Member, Pace, Turn, WaitKind, permit_wait};
use lightboard_core::org::Tier;

use super::rules::{Facts, Item, Rules, Slot, step};
use crate::network::stage::Role;
use crate::scene::Point;

/// 島と島の間と、いちばん小さい輪の半径。
const APART: f32 = 135.0;
const LEAST: f32 = 150.0;
/// Director の輪のいちばん小さい半径。Director の輪の島は、同じ高さの Director の左の半円に並び、正面の斜め上の目では縦に
/// 詰まって Director と重なるので、班の輪（[`LEAST`]）より広く取る（HUMAN の決め、local-107）。
const DIRECTOR_LEAST: f32 = 240.0;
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
/// 層の 1 段の高さ: 班の TPM の輪が床からこの高さ、Director の輪がその倍、CEO はその上の 1 段（Director が居なければ、
/// TPM の輪の上の 1 段）。
const ABOVE: f32 = 175.0;
/// 班の輪を並べる扇の開き（手前へ 120°）。
const FAN: f32 = 2.0 * PI / 3.0;
/// 班がこの数から、扇を 2 重にする（境は AI-137 plan-3 の見積もりの 6・7 班の比べで決めた）。
pub const DOUBLE: usize = 7;
/// 島を手前の半円に並べる、いちばん多い島の数。これより多ければ、島 1 つに [`WEDGE`] ずつ開く（360° まで）。
const HALF: usize = 6;
const WEDGE: f32 = PI / 6.0;
/// 島の縁の弧を区切る数（[`Plan::outline`]）。
const ARC_POINTS: usize = 12;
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
    /// 島を並べる真ん中。島の人の置き場と、[`Self::radius`]・[`Self::rim`]・[`Self::reach`] は、ここから測る。班の輪では
    /// 輪の真下の床の点、Director の輪では [`Self::at`] と同じ。
    pub base: Point,
    /// 輪の板の半径。班の輪では TPM の層の小さい板（TPM の立体の端の外。[`lead_ring`]）、Director の輪では [`Self::rim`]。
    pub ring: f32,
    /// 島を並べる角の開き（弧度）。班の輪では手前を真ん中に開いた角（[`spread`]）、Director の輪では左の半分の π。
    pub open: f32,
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
    /// HUMAN の横に居るメンバーの番号（組織の段の設定が在る時の Auditor と Managing Editor。Managing Editor は左、ほかは右）。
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
    arranged(members, turns, None)
}

/// [`plan`] の、ルール `rules` で置く形（[`super::rules`]）。`facts` は、値を引く時の事実（番・時刻・メッセージの流れ）。
pub fn ruled(members: &[Member], facts: &Facts<'_>, rules: &Rules) -> Plan {
    fanned(members, facts, rules, None)
}

/// [`plan`] の、扇の弧の数 `arcs`（1 か 2）を決めて置く形。`None` なら班の数で決める（[`DOUBLE`] から 2）。1 重と 2 重の
/// 写り方を比べる試験が使う。
pub fn arranged(members: &[Member], turns: &[&Turn], arcs: Option<usize>) -> Plan {
    fanned(members, &Facts::of(turns), &Rules::STANDARD, arcs)
}

fn fanned(members: &[Member], facts: &Facts<'_>, rules: &Rules, arcs: Option<usize>) -> Plan {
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
            let director = leads.iter().any(|n| tier(*n) == Some(Tier::Director));
            let (radius, open) = if director {
                ((APART * islands.len() as f32 / TAU).max(DIRECTOR_LEAST), PI)
            } else {
                spread(islands.len())
            };
            let rim = rim(members, radius, &islands, rules);
            Hub {
                project: project.to_owned(),
                at: [0.0; 3],
                base: [0.0; 3],
                radius,
                rim,
                reach: rim.max(reach_floor(radius)),
                ring: if director {
                    rim
                } else {
                    lead_ring(leads.len())
                },
                open,
                director,
                leads,
                islands,
            }
        })
        .collect();
    if rules.get(Slot::Across) == Item::TeamSize {
        // 人数の多い班から左へ（同じ人数は名の順のまま）。
        let count = |hub: &Hub| {
            let islands = hub.islands.iter().map(|island| island.members.len());
            hub.leads.len() + islands.sum::<usize>()
        };
        hubs.sort_by_key(|hub| std::cmp::Reverse(count(hub)));
    }
    // CEO と Director の段の真ん中、扇の要の x。
    let middle = 0.0;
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
        hub.at = [across + hub.reach, 2.0 * ABOVE, 0.0];
        hub.base = hub.at;
        across += 2.0 * hub.reach + BETWEEN;
    }
    // 班の輪を、要 [middle, 0, 0] から手前へ開いた扇に並べる（既定は名の順。BTreeMap の並び）。
    let reaches: Vec<f32> = hubs
        .iter()
        .filter(|hub| !hub.director)
        .map(|hub| hub.reach)
        .collect();
    let arcs = arcs.unwrap_or(if reaches.len() >= DOUBLE { 2 } else { 1 });
    let half = if directors > 0 { wide / 2.0 } else { 0.0 };
    let placed = fan(&reaches, half, arcs);
    for (hub, (angle, far)) in hubs.iter_mut().filter(|hub| !hub.director).zip(placed) {
        let [x, z] = [middle + far * angle.sin(), far * angle.cos()];
        hub.at = [x, ABOVE, z];
        hub.base = [x, 0.0, z];
    }
    let mut spots = vec![[0.0; 3]; members.len()];
    let mut rises = vec![0.0; members.len()];
    for hub in &hubs {
        place(hub, members, facts, rules, &mut spots, &mut rises);
    }
    let height = if directors > 0 {
        3.0 * ABOVE
    } else {
        2.0 * ABOVE
    };
    let person = [middle, height, 0.0];
    // Managing Editor は HUMAN の左、ほか（Auditor）は右に、それぞれ HUMAN から外へ並べる。
    let mut placed = [0_u8; 2];
    for n in &beside {
        let left = role(&members[*n]) == Role::ManagingEditor;
        let k = &mut placed[usize::from(left)];
        let away = BESIDE + f32::from(*k) * STEP;
        spots[*n] = [middle + if left { -away } else { away }, height, 0.0];
        *k = k.saturating_add(1);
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
    /// 床の高さ: 輪が在れば 0（Director の輪だけの時も、床は 0 に敷く）。輪が無ければ無い。
    pub fn floor(&self) -> Option<f32> {
        (!self.hubs.is_empty()).then_some(0.0)
    }

    /// 輪ごとの物の縁の点（縁を `pad` だけ外へ広げる）: 班の輪は、床の島の並べの半径（[`Hub::reach`]。島が 3 人までなら、
    /// 人が来ても去っても替わらないので、目・看板のモデル・床が揺れない）の開きの分の弧と、TPM の層の板（[`Hub::ring`]）の左右と
    /// 手前・奥。Director の輪は、並べの半径の左右と手前・奥。目の寄せ（map の `fitted`・`uncover`）と
    /// [`Self::extent`] が使う。
    pub fn outline(&self, pad: f32) -> Vec<Point> {
        let mut points = Vec::new();
        for hub in &self.hubs {
            let square = |[x, y, z]: Point, r: f32| {
                [[x - r, y, z], [x + r, y, z], [x, y, z - r], [x, y, z + r]]
            };
            if hub.director {
                points.extend(square(hub.at, hub.reach + pad));
                continue;
            }
            points.extend(square(hub.at, hub.ring + pad));
            let [x, y, z] = hub.base;
            let r = hub.reach + pad;
            points.extend((0..=ARC_POINTS).map(|n| {
                let angle = hub.open * (n as f32 / ARC_POINTS as f32 - 0.5);
                [x + r * angle.sin(), y, z + r * angle.cos()]
            }));
            // 弧の端が手前にしか無い（開きが半円まで）時も、島を並べる真ん中までは物の内。
            points.push(hub.base);
        }
        points
    }

    /// 床の上の物の、横（x）と奥行き（z）の範囲 `[左, 右, 奥, 手前]`（[`Self::outline`] の点の箱）。輪が無ければ無い。GitHub の台座
    /// （奥。看板のモデルはその真上）・床の広さが使う。
    pub fn extent(&self) -> Option<[f32; 4]> {
        let points = self.outline(0.0);
        let first = points.first()?;
        let start = [first[0], first[0], first[2], first[2]];
        Some(points.iter().fold(start, |[l, r, b, f], p| {
            [l.min(p[0]), r.max(p[0]), b.min(p[2]), f.max(p[2])]
        }))
    }
}

/// 輪 1 つのメンバーを置く: 真ん中に TPM、島を並べる真ん中のまわりに島。
fn place(
    hub: &Hub,
    members: &[Member],
    facts: &Facts<'_>,
    rules: &Rules,
    spots: &mut [Point],
    rises: &mut [f32],
) {
    let [x, y, z] = hub.at;
    for (n, lead) in hub.leads.iter().rev().enumerate() {
        spots[*lead] = [x, y, z + STEP * n as f32];
    }
    let [x, y, z] = hub.base;
    let level = |n: usize| rules.lift(&members[n], facts).0;
    let angles = if hub.director {
        Vec::new()
    } else {
        seats(&center(hub, members, facts, rules), hub.open)
    };
    for (n, island) in hub.islands.iter().enumerate() {
        let (out, side) = match angles.get(n) {
            // 班の島: 手前を 0 とした角（負が左）。
            Some(angle) => ([angle.sin(), angle.cos()], [angle.cos(), -angle.sin()]),
            None => {
                // Director の輪は、左の半分だけに、手前の左から置く（真ん中の奥に置くと、Director と前後に重なる。右は
                // 名札の出る側。真上（奥）には、CEO への線が通る）。
                let angle = hub.open * (n as f32 + 0.5) / hub.islands.len() as f32;
                ([-angle.sin(), angle.cos()], [angle.cos(), angle.sin()])
            }
        };
        for (k, member) in island.members.iter().enumerate() {
            let (far, across) = offset(k);
            let r = hub.radius + far;
            // 答えを待つ者は、待つ相手で浮かぶ（Director の輪の島は、段の読みを守るため浮かべない）。
            let rise = match level(*member) {
                level if level > 0 && !hub.director => f32::from(level) * RISE,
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

/// 扇に並べる班の輪の、手前を 0 とした角（負が左）と、要からの離れ。`reaches` は名の順の班の並べの半径、`half` は Director
/// の段の幅の半分（居なければ 0）、`arcs` は弧の数（1 か 2）。
///
/// k 番目の角は -60° + 120° × k / (班の数 - 1)（1 班なら真正面）。離れは、同じ弧の隣（2 重なら 1 つおき）の島の並べの縁
/// どうしが [`BETWEEN`] より離れる最小の値と、要から「Director の段の幅の半分 + 並べの半径 + [`BETWEEN`]」の大きい方。2 重
/// なら奇数番目を外の弧（内の離れ + いちばん大きい並べの半径 × 2 + [`BETWEEN`]）に出す。内と外の隣どうしは、離れの差で離れる。
pub fn fan(reaches: &[f32], half: f32, arcs: usize) -> Vec<(f32, f32)> {
    let n = reaches.len();
    let step = if n > 1 { FAN / (n - 1) as f32 } else { 0.0 };
    let arcs = arcs.clamp(1, 2);
    let most = reaches.iter().copied().fold(0.0, f32::max);
    let out = if arcs > 1 { 2.0 * most + BETWEEN } else { 0.0 };
    // k 番目の、内の弧からの足し。
    let outer = |k: usize| if k % arcs == 1 { out } else { 0.0 };
    let mut inner = 0.0_f32;
    for (k, reach) in reaches.iter().enumerate() {
        inner = inner.max(half + reach + BETWEEN - outer(k));
    }
    // 同じ弧の隣どうしの弦: 2R sin(角の差 / 2) >= 2 つの並べの半径 + BETWEEN。
    let chord = 2.0 * (step * arcs as f32 / 2.0).sin();
    for k in 0..n.saturating_sub(arcs) {
        let need = (reaches[k] + reaches[k + arcs] + BETWEEN) / chord;
        inner = inner.max(need - outer(k));
    }
    (0..n)
        .map(|k| {
            let angle = if n > 1 {
                -FAN / 2.0 + step * k as f32
            } else {
                0.0
            };
            (angle, inner + outer(k))
        })
        .collect()
}

/// 班の輪の島の、並べの角の開きと、輪の半径。開きは島 [`HALF`] つまで手前の半円（π）、それより多ければ島 1 つに [`WEDGE`]
/// （2π まで）。半径は、隣の島の間が弧で [`APART`] 以上になる値と [`LEAST`] の大きい方。
fn spread(islands: usize) -> (f32, f32) {
    let open = if islands <= HALF {
        PI
    } else {
        (WEDGE * islands as f32).min(TAU)
    };
    ((APART * islands as f32 / open).max(LEAST), open)
}

/// 班の輪の板の半径: 交代の途中で TPM がいくつも居ても（[`place`] で奥へ [`STEP`] ずつ）、いちばん奥の TPM の立体の端の
/// 外。
fn lead_ring(leads: usize) -> f32 {
    STEP * leads.saturating_sub(1) as f32 + size(Role::Tpm) * MARK + CLEAR
}

/// 島の番の組: CEO の番（浮く段 3）が 2、TPM・Director・Tech Lead・レビューの番（1・2）が 1、ほかは 0。島のメンバーの
/// いちばん高い段で決める。
fn group(level: Option<u8>) -> u8 {
    match level {
        Some(3..) => 2,
        Some(1..=2) => 1,
        _ => 0,
    }
}

/// 班の島の置き場の角（島の来た順の並び）。置き場は、開き `open` を島の数で割った区間の中点（手前を 0、負が左）。島を、番の
/// 組 `groups` の高い順・同じ組は来た順に並べ、置き場を、真正面に近い順・同じ近さなら左が先に並べて、前から組む。中点
/// なので、全円でも真後ろは半目盛り空き、Director への線が通る。
pub fn slots(groups: &[u8], open: f32) -> Vec<f32> {
    let mut islands: Vec<usize> = (0..groups.len()).collect();
    islands.sort_by_key(|n| (std::cmp::Reverse(groups[*n]), *n));
    seats(&islands, open)
}

/// 島を真ん中に近い順に並べた `order`（島の番号）を、置き場の角にする（[`slots`] の後ろ半分）。
fn seats(order: &[usize], open: f32) -> Vec<f32> {
    let s = order.len();
    // 真正面からの離れは |2j + 1 - s|（半目盛りの数）。同じなら j の小さい（左の）方が先。
    let mut places: Vec<usize> = (0..s).collect();
    places.sort_by_key(|j| ((2 * j + 1).abs_diff(s), *j));
    let mut angles = vec![0.0; s];
    for (island, place) in order.iter().zip(places) {
        angles[*island] = open * ((place as f32 + 0.5) / s as f32 - 0.5);
    }
    angles
}

/// 島の k 人目（0 から）の、輪の上からの外への離れと、横への振れ。2 人目からは、外へ少し、左右に振り分ける。
fn offset(k: usize) -> (f32, f32) {
    let turn = if k % 2 == 1 { 1.0 } else { -1.0 };
    match k {
        0 => (0.0, 0.0),
        k => (STEP * 0.6, turn * STEP * k.div_ceil(2) as f32),
    }
}

/// 班の島を、真ん中に近い順に並べた番号。既定（待つ相手）は、島の番の組（[`group`]）の高い順。待つ相手の段は、高さを
/// ほかの項目に替えても、待つ相手で決める。課題は名の順、島の人数は多い島から。同じなら来た順。
fn center(hub: &Hub, members: &[Member], facts: &Facts<'_>, rules: &Rules) -> Vec<usize> {
    let mut order: Vec<usize> = (0..hub.islands.len()).collect();
    match rules.get(Slot::Center) {
        Item::Task => order.sort_by_key(|n| (hub.islands[*n].name.clone(), *n)),
        Item::IslandSize => {
            order.sort_by_key(|n| (std::cmp::Reverse(hub.islands[*n].members.len()), *n));
        }
        _ => {
            let waiting = |n: &usize| step(Item::Waiting, &members[*n], facts);
            let groups: Vec<u8> = hub
                .islands
                .iter()
                .map(|island| group(island.members.iter().filter_map(waiting).max()))
                .collect();
            order.sort_by_key(|n| (std::cmp::Reverse(groups[*n]), *n));
        }
    }
    order
}

/// 輪の真ん中から、島の k 人目への横の離れ（輪の半径 `radius`）。
fn reach_of(radius: f32, k: usize) -> f32 {
    let (far, across) = offset(k);
    (radius + far).hypot(across)
}

/// 描く縁の半径: 島のメンバーの「真ん中からの横の離れ + 物の端（立体の半径 × [`MARK`]）」のいちばん大きい値に、[`CLEAR`] を
/// 足す。島が無ければ輪の半径。浮いても横の離れは替わらないので、縁は顔ぶれ（来た・去った）だけで替わる。
/// 大きさを役割のほかの項目で決める時は、どの者も島のいちばん大きい立体（[`ISLAND_MOST`]）で数える（値が替わっても、縁と
/// 扇の並びを動かさない）。
fn rim(members: &[Member], radius: f32, islands: &[Island], rules: &Rules) -> f32 {
    let end = |n: usize| match rules.get(Slot::Size) {
        Item::Role => size(role(&members[n])),
        _ => ISLAND_MOST,
    };
    let ends = islands.iter().flat_map(|island| {
        island
            .members
            .iter()
            .enumerate()
            .map(|(k, n)| reach_of(radius, k) + end(*n) * MARK + CLEAR)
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

#[cfg(test)]
mod tests {
    use lightboard_core::board::Wait;

    use super::*;

    fn member(id: &str, role: &str, project: &str, task: Option<&str>) -> Member {
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some(role.to_owned()),
            project: Some(project.to_owned()),
            task: task.map(str::to_owned),
            address: Some(task.unwrap_or(id).to_owned()),
            org: None,
            lead: None,
            tier: None,
            model: None,
            effort: None,
            since: 0,
            active: None,
            wait: None,
            still: None,
            pace: Pace::Quiet,
        }
    }

    fn waiting(mut member: Member, kind: WaitKind) -> Member {
        member.wait = Some(Wait {
            kind,
            text: None,
            hand: false,
            changed: 0,
            skewed: false,
        });
        member
    }

    /// 班 `n` つ（名は t00・t01…）。班ごとに TPM 1 人と、`islands[k]` の数の島（SWE 1 人ずつ）。
    fn teams(islands: &[usize]) -> Vec<Member> {
        let mut members = Vec::new();
        for (k, count) in islands.iter().enumerate() {
            let project = format!("t{k:02}");
            members.push(member(&format!("{project}-tpm"), "tpm", &project, None));
            for j in 0..*count {
                let task = format!("{project}-{j}");
                members.push(member(&task, "software-engineer", &project, Some(&task)));
            }
        }
        members
    }

    fn director(members: &mut Vec<Member>, project: &str) {
        let mut boss = member(&format!("{project}-dir"), "director", project, None);
        boss.tier = Some(Tier::Director);
        members.push(boss);
    }

    /// 島を並べる真ん中（床）の横の離れ。
    fn apart(a: &Hub, b: &Hub) -> f32 {
        (a.base[0] - b.base[0]).hypot(a.base[2] - b.base[2])
    }

    #[test]
    fn 層は床_0_tpm_175_director_350_ceo_525で_director_が居なければ_ceo_は_350() {
        let alone = plan(&teams(&[1, 2, 1]), &[]);
        assert_eq!(alone.floor(), Some(0.0));
        assert!(
            alone
                .hubs
                .iter()
                .all(|hub| hub.at[1] == 175.0 && hub.base[1] == 0.0)
        );
        assert_eq!(alone.person[1], 350.0);
        for island in alone.hubs.iter().flat_map(|hub| &hub.islands) {
            assert!(island.members.iter().all(|n| alone.spots[*n][1] == 0.0));
        }

        let mut members = teams(&[1, 2, 1]);
        director(&mut members, "z-org");
        let both = plan(&members, &[]);
        let boss = both.hubs.iter().find(|hub| hub.director).unwrap();
        assert_eq!((boss.at[1], boss.base[1]), (350.0, 350.0));
        assert_eq!(both.person[1], 525.0);
        assert!(
            both.hubs
                .iter()
                .filter(|hub| !hub.director)
                .all(|hub| hub.at[1] == 175.0)
        );

        let mut only = Vec::new();
        director(&mut only, "z-org");
        let only = plan(&only, &[]);
        assert_eq!(only.floor(), Some(0.0));
        assert_eq!(only.hubs[0].at[1], 350.0);
        assert_eq!(plan(&[], &[]).floor(), None);
    }

    #[test]
    fn director_の輪の半径は_240_から_島が多ければ弧の間で伸び_班の輪は_150_から() {
        // 班 1 つと、Director の project に島 `islands` つ。
        let placed = |islands: usize| {
            let mut members = teams(&[1]);
            director(&mut members, "z-org");
            for j in 0..islands {
                let task = format!("z-org-{j}");
                members.push(member(&task, "devops", "z-org", Some(&task)));
            }
            plan(&members, &[])
        };
        let three = placed(3);
        let boss = three.hubs.iter().find(|hub| hub.director).unwrap();
        let team = three.hubs.iter().find(|hub| !hub.director).unwrap();
        assert_eq!(boss.radius, 240.0);
        assert_eq!(team.radius, 150.0);
        // 島の初めの人は、Director の左の半円の、真ん中から 240 の所。
        let [x, _, z] = boss.at;
        for island in &boss.islands {
            let [ix, _, iz] = three.spots[island.members[0]];
            assert!(((ix - x).hypot(iz - z) - 240.0).abs() < 0.01);
            assert!(ix < x);
        }
        // 11 島は弧の間で 236.3 なので 240 のまま。弧の間 135 で 240 を超える数（12 島）からは、弧の間で決まる。
        let eleven = placed(11);
        let boss = eleven.hubs.iter().find(|hub| hub.director).unwrap();
        assert_eq!(boss.radius, 240.0);
        let twelve = placed(12);
        let boss = twelve.hubs.iter().find(|hub| hub.director).unwrap();
        assert!((boss.radius - 135.0 * 12.0 / TAU).abs() < 0.01);
        assert!(boss.radius > 240.0);
    }

    #[test]
    fn 班の輪は名の順に左から右へ扇に並び_みな要より手前で_1_班は真正面() {
        for directors in 0..=2 {
            let mut members = teams(&[1, 5, 2, 1, 1]);
            for d in 0..directors {
                director(&mut members, &format!("z-org{d}"));
            }
            let plan = plan(&members, &[]);
            let pivot = [plan.person[0], 0.0];
            let teams: Vec<&Hub> = plan.hubs.iter().filter(|hub| !hub.director).collect();
            let angles: Vec<f32> = teams
                .iter()
                .map(|hub| (hub.base[0] - pivot[0]).atan2(hub.base[2] - pivot[1]))
                .collect();
            assert!(
                teams
                    .windows(2)
                    .all(|pair| pair[0].project < pair[1].project)
            );
            assert!(
                angles.windows(2).all(|pair| pair[0] < pair[1]),
                "{angles:?}"
            );
            assert!((angles[0] + FAN / 2.0).abs() < 1e-4);
            assert!((angles[4] - FAN / 2.0).abs() < 1e-4);
            assert!(teams.iter().all(|hub| hub.base[2] > 0.0));
            // 要は CEO の真下で、Director の段の真ん中。
            let bosses: Vec<f32> = plan
                .hubs
                .iter()
                .filter(|h| h.director)
                .map(|h| h.at[0])
                .collect();
            if let (Some(low), Some(high)) = (bosses.first(), bosses.last()) {
                assert!(((low + high) / 2.0 - pivot[0]).abs() < 1e-3);
            }
        }
        let one = plan(&teams(&[2]), &[]);
        assert_eq!(one.hubs[0].base[0], one.person[0]);
        assert!(one.hubs[0].base[2] > 0.0);
    }

    #[test]
    fn _6_班までは同じ弧の隣の縁が並べの間より離れ_離れはそれを満たす最小か下限() {
        let shapes: [&[usize]; 7] = [
            &[1],
            &[1, 5],
            &[5, 1, 1],
            &[1, 5, 2, 1],
            &[1, 1, 5, 1, 1],
            &[5, 1, 2, 1, 1, 5],
            &[2, 2, 2, 2, 2, 2],
        ];
        for shape in shapes {
            for with_director in [false, true] {
                let mut members = teams(shape);
                if with_director {
                    director(&mut members, "z-org");
                }
                let plan = plan(&members, &[]);
                let teams: Vec<&Hub> = plan.hubs.iter().filter(|hub| !hub.director).collect();
                for pair in teams.windows(2) {
                    let gap = apart(pair[0], pair[1]) - pair[0].reach - pair[1].reach;
                    assert!(gap >= BETWEEN - 1e-2, "{shape:?} {gap}");
                }
                let reaches: Vec<f32> = teams.iter().map(|hub| hub.reach).collect();
                let half = if with_director {
                    plan.hubs.iter().find(|h| h.director).unwrap().reach
                } else {
                    0.0
                };
                let far = fan(&reaches, half, 1)[0].1;
                // 1 縮めると、隣の縁が並べの間を割るか、要からの下限を割る。
                let floor = reaches
                    .iter()
                    .map(|r| half + r + BETWEEN)
                    .fold(0.0, f32::max);
                let step = if reaches.len() > 1 {
                    FAN / (reaches.len() - 1) as f32
                } else {
                    0.0
                };
                let tight = reaches.windows(2).any(|pair| {
                    2.0 * (far - 1.0) * (step / 2.0).sin() < pair[0] + pair[1] + BETWEEN
                });
                assert!(tight || far - 1.0 < floor, "{shape:?} {far}");
            }
        }
    }

    #[test]
    fn _7_班からは奇数番目が外の弧で_同じ弧の_1_つおきも内外の隣も離れる() {
        let shapes: [&[usize]; 4] = [
            &[1, 5, 2, 1, 1, 2, 1],
            &[1, 5, 2, 1, 1, 2, 1, 3],
            &[5, 1, 1, 1, 1, 1, 1, 5],
            &[1, 5, 2, 1, 1, 2, 1, 3, 1, 2, 4, 1],
        ];
        for shape in shapes {
            let plan = plan(&teams(shape), &[]);
            let pivot = plan.person[0];
            let far = |hub: &Hub| (hub.base[0] - pivot).hypot(hub.base[2]);
            let teams: Vec<&Hub> = plan.hubs.iter().collect();
            let inner = far(teams[0]);
            for (k, hub) in teams.iter().enumerate() {
                assert_eq!(far(hub) > inner + 1.0, k % 2 == 1, "{shape:?} {k}");
            }
            for gap in [1, 2] {
                for k in 0..teams.len() - gap {
                    let (a, b) = (teams[k], teams[k + gap]);
                    let space = apart(a, b) - a.reach - b.reach;
                    assert!(space >= BETWEEN - 1e-2, "{shape:?} {k} {gap} {space}");
                }
            }
        }
    }

    #[test]
    fn 島は手前の半円から_7_つで開き_真後ろに半目盛り空き_置き場は重ならない() {
        for s in 1..=6 {
            let angles = slots(&vec![0; s], spread(s).1);
            assert!(angles.iter().all(|a| a.cos() > 0.0), "{s} {angles:?}");
        }
        for s in [7, 12, 13] {
            let (radius, open) = spread(s);
            assert!(open <= TAU + 1e-6);
            let mut angles = slots(&vec![0; s], open);
            angles.sort_by(f32::total_cmp);
            let wedge = open / s as f32;
            assert!(
                angles.iter().all(|a| a.abs() <= PI - wedge / 2.0 + 1e-4),
                "{s}"
            );
            // 隣の島の初めの人の間は、弧でも弦でも APART を割らない。
            for pair in angles.windows(2) {
                let chord = 2.0 * radius * ((pair[1] - pair[0]) / 2.0).sin();
                assert!(chord >= APART * 0.95, "{s} {chord}");
            }
        }
    }

    #[test]
    fn ceo_の番の島が真ん中で_番の無い島が両端_同じ組は来た順で左が先() {
        // 来た順に 0..5。2 が CEO の番、4 がレビューの番。
        let angles = slots(&[0, 0, 2, 0, 1], PI);
        let order = |k: usize| angles[k];
        assert!(order(2).abs() < 1e-6);
        // 次に真正面に近い 2 つの置き場（左が先）に、レビューの番の 4、来た順の 0。
        assert!(order(4) < 0.0 && order(0) > 0.0 && (order(4) + order(0)).abs() < 1e-5);
        // 両端に 1 と 3（左が先）。
        assert!(order(1) < order(4) && order(3) > order(0));
        // 番が替われば、並びが替わる。
        let later = slots(&[2, 0, 0, 0, 1], PI);
        assert!(later[0].abs() < 1e-6 && later[2].abs() > 1e-3);
        // 入れ替わった後も、行き先は重ならない。
        let mut sorted = later.clone();
        sorted.sort_by(f32::total_cmp);
        assert!(sorted.windows(2).all(|pair| pair[1] - pair[0] > 0.5));
    }

    #[test]
    fn 島の初めの人は輪の真下より手前で_答えを待って浮いても_tpm_の層より下() {
        let mut members = teams(&[5, 1]);
        members[1] = waiting(members[1].clone(), WaitKind::Pm);
        members[3] = waiting(members[3].clone(), WaitKind::Review);
        let plan = plan(&members, &[]);
        for hub in &plan.hubs {
            for island in &hub.islands {
                let first = plan.spots[island.members[0]];
                assert!(first[2] > hub.base[2], "{first:?} {:?}", hub.base);
            }
        }
        assert_eq!(plan.rises[1], 3.0 * RISE);
        assert!(plan.spots[1][1] < ABOVE - 50.0);
        // CEO の番の島は真正面。
        let hub = &plan.hubs[0];
        assert!((plan.spots[1][0] - hub.base[0]).abs() < 1e-3);
    }
    #[test]
    fn 班の人数で左右を決めると_多い班から左へ並び_同じ人数は名の順() {
        let members = teams(&[1, 3, 2, 3]);
        let rules = Rules::STANDARD.with(Slot::Across, Item::TeamSize);
        let sized = ruled(&members, &Facts::of(&[]), &rules);
        let names: Vec<&str> = sized.hubs.iter().map(|hub| &*hub.project).collect();
        assert_eq!(names, ["t01", "t03", "t02", "t00"]);
        let xs: Vec<f32> = sized.hubs.iter().map(|hub| hub.at[0]).collect();
        assert!(xs.windows(2).all(|pair| pair[0] < pair[1]), "{xs:?}");
        // 既定は名の順のまま。
        let standard = ruled(&members, &Facts::of(&[]), &Rules::STANDARD);
        assert_eq!(standard, plan(&members, &[]));
        let names: Vec<&str> = standard.hubs.iter().map(|hub| &*hub.project).collect();
        assert_eq!(names, ["t00", "t01", "t02", "t03"]);
    }

    #[test]
    fn 真ん中寄りを課題か島の人数で決めると_その順に真ん中から埋まる() {
        let mut members = teams(&[3]);
        // 島 t00-0・t00-1・t00-2。t00-2 にレビュアーを足して 2 人の島にする。
        members.push(member(
            "t00-2-staff",
            "staff-engineer",
            "t00",
            Some("t00-2"),
        ));
        // 既定では真ん中に来る CEO 待ちを、端の島に置く。
        members[1] = waiting(members[1].clone(), WaitKind::Pm);
        let angle = |plan: &Plan, n: usize| {
            let hub = &plan.hubs[0];
            (plan.spots[n][0] - hub.base[0]).atan2(plan.spots[n][2] - hub.base[2])
        };
        let near = |plan: &Plan| {
            let mut order = [1, 2, 3];
            order.sort_by(|a, b| angle(plan, *a).abs().total_cmp(&angle(plan, *b).abs()));
            order[0]
        };
        let facts = Facts::of(&[]);
        assert_eq!(near(&ruled(&members, &facts, &Rules::STANDARD)), 1);
        let by_size = Rules::STANDARD.with(Slot::Center, Item::IslandSize);
        assert_eq!(
            near(&ruled(&members, &facts, &by_size)),
            3,
            "2 人の島が真ん中"
        );
        let by_task = Rules::STANDARD.with(Slot::Center, Item::Task);
        let plan = ruled(&members, &facts, &by_task);
        // 名の順（t00-0・t00-1・t00-2）に、真ん中・左・右。
        assert!(angle(&plan, 1).abs() < 1e-4);
        assert!(angle(&plan, 2) < 0.0 && angle(&plan, 3) > 0.0);
    }

    #[test]
    fn 高さを止まっている時間で決めても_真ん中寄りは待つ相手のままで_3_段でも_tpm_の層より下() {
        let mut members = teams(&[3]);
        members[1] = waiting(members[1].clone(), WaitKind::Pm);
        members[3].still = Some(lightboard_core::board::Still {
            since: 0,
            told: false,
        });
        let rules = Rules::STANDARD.with(Slot::Height, Item::Still);
        let facts = Facts {
            turns: &[],
            now: 61 * 60_000,
            flow: None,
            tints: super::super::rules::Tints::empty(),
        };
        let plan = ruled(&members, &facts, &rules);
        assert_eq!(plan.rises[1], 0.0, "待つ相手では浮かない");
        assert_eq!(plan.rises[3], 3.0 * RISE);
        assert!(plan.spots[3][1] < ABOVE - 50.0);
        let standard = ruled(&members, &facts, &Rules::STANDARD);
        // 横の置き場（真ん中寄り）は、既定と同じ。
        for n in 1..=3 {
            assert_eq!(plan.spots[n][0], standard.spots[n][0]);
            assert_eq!(plan.spots[n][2], standard.spots[n][2]);
        }
    }

    #[test]
    fn 大きさを役割のほかで決めると_縁はいちばん大きい立体で数え_effort_が替わっても動かない() {
        let mut members = teams(&[1]);
        for k in 0..4 {
            let id = format!("t00-0-r{k}");
            members.push(member(&id, "staff-engineer", "t00", Some("t00-0")));
        }
        let rules = Rules::STANDARD.with(Slot::Size, Item::Effort);
        let facts = Facts::of(&[]);
        let before = ruled(&members, &facts, &rules);
        for member in &mut members {
            member.effort = Some("max".to_owned());
        }
        let after = ruled(&members, &facts, &rules);
        assert_eq!(before.hubs[0].rim, after.hubs[0].rim);
        assert_eq!(before.hubs[0].reach, after.hubs[0].reach);
        // 既定（レビュアーは 11）の縁より、狭くはならない。
        let standard = ruled(&members, &facts, &Rules::STANDARD);
        assert!(before.hubs[0].rim >= standard.hubs[0].rim);
    }
}
