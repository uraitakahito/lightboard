//! 現況の図のルール: 置き場（高さ・左右・真ん中寄り・大きさ・色・形・明るさ）を、どの項目で変えるか。
//!
//! - 置き場 [`Slot`] ごとに、項目 [`Item`] を 1 つ選ぶ（[`Rules`]）。選べる項目は置き場ごとに決まっていて（[`Slot::items`]）、
//!   ほかの項目は受けない（その置き場だけ既定のまま）。既定 [`Rules::STANDARD`] は、ルールを持つ前の決まりそのもの。
//! - 値をどう段・順・色に直すかは、ここが決める（選ぶ人は「何で変えるか」だけを決める）。直し方は、今居る人の組に依らない:
//!   並びの在る項目は決まった段（[`step`]）、数は固い区切り。だから、ある人の形・段・大きさは、ほかの人が来ても去っても
//!   替わらない。並びの無い項目（model・project・課題）の色だけは、今居る値の組から決める（[`Tints`]。違う値には 8 つまで
//!   必ず違う色を付ける。色は値の字から決まる [`PALETTE`] の 1 つで、字の順で前の値がもう取った色になる時だけ、次の空いた
//!   色へずれる。ずれた色が後の値の色に当たれば、その値も続けてずれるので、人が来た・去った時に、字の順で後の値の色が替わる
//!   ことがある。local-87 の HUMAN の答え）。
//! - 図の形（組織の層・輪は project・島は課題・線と粒）は替えない。
use egui::Color32;
use lightboard_core::board::{Flow, Hop, Member, Pace, Turn};

use super::plan::{lift, role, size};
use super::turns;
use crate::network::stage::Role;
use crate::scene::Form;

/// 置き場。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// 浮く高さ（島の者だけ。0〜3 段）。
    Height,
    /// 班の輪の、扇の中の左右の順。
    Across,
    /// 島の、手前の真ん中への近さ。
    Center,
    /// 立体の大きさ（島の者だけ。3 段）。
    Size,
    /// 立体の色（飛ぶメッセージと道の、その人の色も）。
    Color,
    /// 立体の形。
    Form,
    /// 立体の明るさ（2 段）。
    Glow,
}

/// 項目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Role,
    Project,
    Task,
    Model,
    Effort,
    /// 様子（作業中・ほか・止まり）。
    Pace,
    /// 待つ相手（無し・レビュー・TPM・CEO）。
    Waiting,
    /// 止まっている時間。
    Still,
    /// 居る長さ。
    Age,
    /// 届いていないメッセージの数。
    Undelivered,
    /// 班の人数（輪の項目）。
    TeamSize,
    /// 島の人数（島の項目）。
    IslandSize,
}

impl Slot {
    pub const ALL: [Self; 7] = [
        Self::Height,
        Self::Across,
        Self::Center,
        Self::Size,
        Self::Color,
        Self::Form,
        Self::Glow,
    ];

    /// 覚える名（設定とスキンの file に書く名。替えない）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Height => "height",
            Self::Across => "across",
            Self::Center => "center",
            Self::Size => "size",
            Self::Color => "color",
            Self::Form => "form",
            Self::Glow => "glow",
        }
    }

    /// 置ける項目（初めが既定）。高さ・大きさ・形は、並びの在る項目だけ（値の字から決まる段や形は読めない）。左右と真ん中寄りは、
    /// 輪・島に 1 つ決まる項目だけ。大きさは輪の縁と扇の離れに効くので、よく動く値を置かない。
    pub fn items(self) -> &'static [Item] {
        use Item::{
            Age, Effort, IslandSize, Model, Pace, Project, Role, Still, Task, TeamSize,
            Undelivered, Waiting,
        };
        match self {
            Self::Height => &[Waiting, Still, Age, Undelivered, Pace, Effort],
            Self::Across => &[Project, TeamSize],
            Self::Center => &[Waiting, Task, IslandSize],
            Self::Size => &[Role, Effort],
            Self::Color => &[
                Role,
                Model,
                Effort,
                Project,
                Task,
                Pace,
                Waiting,
                Still,
                Age,
                Undelivered,
            ],
            Self::Form => &[Role, Effort, Pace],
            Self::Glow => &[Pace, Waiting, Still, Undelivered],
        }
    }

    /// 既定の項目。
    pub fn standard(self) -> Item {
        self.items()[0]
    }
}

impl Item {
    /// 覚える名（設定とスキンの file に書く名。替えない）。
    pub fn id(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Project => "project",
            Self::Task => "task",
            Self::Model => "model",
            Self::Effort => "effort",
            Self::Pace => "pace",
            Self::Waiting => "waiting",
            Self::Still => "still",
            Self::Age => "age",
            Self::Undelivered => "undelivered",
            Self::TeamSize => "team-size",
            Self::IslandSize => "island-size",
        }
    }
}

/// ルール: 置き場ごとの項目（[`Slot::ALL`] の順）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules([Item; 7]);

impl Rules {
    /// 既定（ルールを持つ前の決まり）: 高さと真ん中寄りは待つ相手、左右は project の名、大きさ・色・形は役割、明るさは様子。
    pub const STANDARD: Self = Self([
        Item::Waiting,
        Item::Project,
        Item::Waiting,
        Item::Role,
        Item::Role,
        Item::Role,
        Item::Pace,
    ]);

    pub fn get(&self, slot: Slot) -> Item {
        self.0[slot as usize]
    }

    /// 置き場 `slot` を項目 `item` にした物。その置き場に置けない項目なら、替えない。
    #[must_use]
    pub fn with(mut self, slot: Slot, item: Item) -> Self {
        if slot.items().contains(&item) {
            self.0[slot as usize] = item;
        }
        self
    }

    /// 置き場の名 `slot` と項目の名 `item`（[`Slot::id`]・[`Item::id`]）で替えた物。知らない名・置けない組は、替えない。
    #[must_use]
    pub fn named(self, slot: &str, item: &str) -> Self {
        let slot = Slot::ALL.into_iter().find(|known| known.id() == slot);
        let found = slot.and_then(|slot| {
            let item = slot.items().iter().find(|known| known.id() == item)?;
            Some((slot, *item))
        });
        match found {
            Some((slot, item)) => self.with(slot, item),
            None => self,
        }
    }

    /// 既定と違う置き場。
    pub fn changed(&self) -> impl Iterator<Item = Slot> + '_ {
        Slot::ALL
            .into_iter()
            .filter(|slot| self.get(*slot) != slot.standard())
    }
}

impl Default for Rules {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// 値を引く時の、メンバーのほかの事実。
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    /// 今の答える番。
    pub turns: &'a [&'a Turn],
    /// 今の時刻（server の答えの時刻。ミリ秒）。
    pub now: i64,
    /// メッセージの流れ（届いていない数を数える。読めていなければ 0）。
    pub flow: Option<&'a Flow>,
    /// 並びの無い項目の、今居る値の色（[`Tints::of`]）。
    pub tints: &'a Tints,
}

impl Facts<'_> {
    /// 番だけの事実（時刻と流れを使わない既定の置き方と、試験）。
    pub fn of<'a>(turns: &'a [&'a Turn]) -> Facts<'a> {
        Facts {
            turns,
            now: 0,
            flow: None,
            tints: Tints::empty(),
        }
    }
}

/// 止まっている時間と居る長さを段に分ける区切り（分）。
pub const STILL_STEPS: [i64; 3] = [10, 30, 60];
pub const AGE_STEPS: [i64; 3] = [60, 180, 360];
/// 届いていない数を段に分ける区切り。
pub const UNDELIVERED_STEPS: [i64; 3] = [1, 3, 5];
const MINUTE: i64 = 60_000;

/// 並びの無い項目（model・project・課題）の色の組。値の字から 1 つ決まり（[`tint`]）、今居るほかの値と同じになる時はずれる
/// （[`Tints`]）。どれも図の地に対して 4.5:1 を満たし、どの 2 つも色の差が離れる（空の青と青を並べない。試験が CIE76 の差 30 以上を見る）。
pub const PALETTE: [Color32; 8] = [
    Color32::from_rgb(230, 159, 0),
    Color32::from_rgb(86, 180, 233),
    Color32::from_rgb(0, 178, 130),
    Color32::from_rgb(240, 228, 66),
    Color32::from_rgb(175, 140, 250),
    Color32::from_rgb(235, 110, 60),
    Color32::from_rgb(220, 140, 190),
    Color32::from_rgb(200, 205, 215),
];
/// 段（0〜3）の色の並び（冷たい色から暖かい色へ）。
pub const RAMP: [Color32; 4] = [
    Color32::from_rgb(120, 140, 170),
    Color32::from_rgb(90, 200, 190),
    Color32::from_rgb(240, 210, 80),
    Color32::from_rgb(245, 110, 70),
];
/// 段（0〜3）の形。
pub const FORMS: [Form; 4] = [Form::Sphere, Form::Cube, Form::Pyramid, Form::Diamond];
/// 値の無い者（model の無い者など）と、待つ相手で浮いていない者の糸の色。
pub const NONE: Color32 = Color32::from_rgb(138, 147, 163);
/// 明るい・暗い立体の光の強さ。
const BRIGHT: f32 = 1.35;
const DIM: f32 = 0.75;
/// 光の上限のある役（[`Role::brightest`]）の暗い時の強さ。明るい時は上限。
const DIM_CAPPED: f32 = 0.42;
/// 島の者の大きさの 3 段。
const SIZES: [f32; 3] = [11.0, 12.0, 13.0];

fn bucket(value: i64, steps: [i64; 3]) -> u8 {
    steps.iter().filter(|step| value >= **step).count() as u8
}

fn undelivered(member: &Member, facts: &Facts<'_>) -> i64 {
    let own = |hop: &&Hop| hop.to_id.as_deref() == Some(&member.id);
    let count = facts
        .flow
        .map_or(0, |flow| flow.undelivered.iter().filter(own).count());
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// 並びの在る項目 `item` の、メンバーの段（0〜3）。並びの無い項目（役割・model・project・課題）と、輪・島の項目には無い。
pub fn step(item: Item, member: &Member, facts: &Facts<'_>) -> Option<u8> {
    let level = match item {
        Item::Waiting => {
            let asking = turns::asking(facts.turns.iter().copied(), member);
            lift(member, asking).map_or(0, |(level, _)| level)
        }
        // 手を動かしている者は、止まっていない。
        Item::Still => member
            .still
            .filter(|_| member.pace != Pace::Busy)
            .map_or(0, |still| {
                bucket((facts.now - still.since) / MINUTE, STILL_STEPS)
            }),
        Item::Age => bucket((facts.now - member.since) / MINUTE, AGE_STEPS),
        Item::Undelivered => bucket(undelivered(member, facts), UNDELIVERED_STEPS),
        Item::Pace => match member.pace {
            Pace::Busy => 0,
            Pace::Quiet => 1,
            Pace::Stuck => 2,
        },
        Item::Effort => match member.effort.as_deref() {
            Some("medium") => 1,
            Some("high") => 2,
            Some("xhigh" | "max") => 3,
            _ => 0,
        },
        Item::Role
        | Item::Project
        | Item::Task
        | Item::Model
        | Item::TeamSize
        | Item::IslandSize => {
            return None;
        }
    };
    Some(level)
}

/// 並びの無い項目 `item` の、メンバーの値の字（無ければ無い）。
fn class(item: Item, member: &Member) -> Option<&str> {
    match item {
        Item::Model => member.model.as_deref(),
        Item::Project => member.project.as_deref(),
        Item::Task => member.task.as_deref(),
        _ => None,
    }
}

/// 値の字から決まる、色の組の番号（FNV-1a。字が同じなら、いつも同じ番号）。
fn slot(value: &str) -> usize {
    let hash = value.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    hash as usize % PALETTE.len()
}

/// 値の字から決まる色（ほかの値を見ない。今居る値の組の中の色は [`Tints::get`]）。
pub fn tint(value: &str) -> Color32 {
    PALETTE[slot(value)]
}

/// 今居るメンバーの、項目 `item` の値（字の順。同じ値は 1 つ）。並びの無い項目（model・project・課題）のほかは空。
pub fn present(item: Item, members: &[Member]) -> Vec<&str> {
    let mut values: Vec<&str> = members
        .iter()
        .filter_map(|member| class(item, member))
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}

/// 並びの無い項目の、今居る値ごとの色。値を字の順に見て、[`tint`] の色を取る。その色を前の値が取っていれば（前の値がずれて
/// 取った色も）、組の次の空いた色へずれる（8 つまでの値は必ず違う色。組を使い切った後の値は [`tint`] の色のまま）。だから、
/// 人が来た・去った時に色が替わりうるのは、字の順でその値より後の値だけ。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tints(Vec<(String, Color32)>);

/// 値の無い組（[`Tints::empty`]）。
static EMPTY: Tints = Tints(Vec::new());

impl Tints {
    /// 値の無い組（どの値も [`tint`] の色）。
    pub fn empty() -> &'static Tints {
        &EMPTY
    }

    /// 今居るメンバー `members` の、項目 `item` の値の組から決める。
    pub fn of(item: Item, members: &[Member]) -> Tints {
        let mut taken = [false; PALETTE.len()];
        let mut used = 0;
        let mut tints = Vec::new();
        for value in present(item, members) {
            let first = slot(value);
            let slot = if used < PALETTE.len() {
                let free = (0..PALETTE.len()).map(|step| (first + step) % PALETTE.len());
                free.into_iter().find(|slot| !taken[*slot]).unwrap_or(first)
            } else {
                first
            };
            if !taken[slot] {
                taken[slot] = true;
                used += 1;
            }
            tints.push((value.to_owned(), PALETTE[slot]));
        }
        Tints(tints)
    }

    /// 値 `value` の色（組に無い値は [`tint`] の色）。
    pub fn get(&self, value: &str) -> Color32 {
        self.0
            .iter()
            .find(|(own, _)| own == value)
            .map_or_else(|| tint(value), |(_, color)| *color)
    }
}

impl Rules {
    /// 浮く段（0〜3）と、糸の色（高さが待つ相手の時は、待つ相手の役割の色。ほかは [`NONE`]）。浮かない者は 0。
    pub fn lift(&self, member: &Member, facts: &Facts<'_>) -> (u8, Color32) {
        match self.get(Slot::Height) {
            Item::Waiting => {
                let asking = turns::asking(facts.turns.iter().copied(), member);
                lift(member, asking).map_or((0, NONE), |(level, by)| (level, by.color()))
            }
            item => (step(item, member, facts).unwrap_or(0), NONE),
        }
    }

    /// 立体の半径。TPM と Director は、いつも役割の大きさ（輪の板がその大きさで決まる）。
    pub fn radius(&self, member: &Member) -> f32 {
        let role = role(member);
        match self.get(Slot::Size) {
            _ if matches!(role, Role::Tpm | Role::Director) => size(role),
            Item::Effort => {
                let level = step(Item::Effort, member, &Facts::of(&[])).unwrap_or(0);
                SIZES[usize::from(level.min(2))]
            }
            _ => size(role),
        }
    }

    /// 立体の色（飛ぶメッセージと道の、その人の色も）。
    pub fn color(&self, member: &Member, facts: &Facts<'_>) -> Color32 {
        let item = self.get(Slot::Color);
        if item == Item::Role {
            return role(member).color();
        }
        match step(item, member, facts) {
            Some(level) => RAMP[usize::from(level.min(3))],
            None => class(item, member).map_or(NONE, |value| facts.tints.get(value)),
        }
    }

    /// 立体の形。
    pub fn form(&self, member: &Member) -> Form {
        match self.get(Slot::Form) {
            Item::Role => role(member).form(),
            item => {
                let level = step(item, member, &Facts::of(&[])).unwrap_or(0);
                FORMS[usize::from(level.min(3))]
            }
        }
    }

    /// 立体の光の強さ。様子は手を動かしている者が明るく、ほかの項目は値の在る者（段が 1 から）が明るい。光の上限のある役
    /// （Managing Editor）は、明るい時を上限に、暗い時を [`DIM_CAPPED`] に縮める（明るさの違いは残す）。
    pub fn glow(&self, member: &Member, facts: &Facts<'_>) -> f32 {
        let bright = match self.get(Slot::Glow) {
            Item::Pace => member.pace == Pace::Busy,
            item => step(item, member, facts).unwrap_or(0) > 0,
        };
        match (role(member).brightest(), bright) {
            (Some(most), true) => most,
            (Some(_), false) => DIM_CAPPED,
            (None, true) => BRIGHT,
            (None, false) => DIM,
        }
    }
}

#[cfg(test)]
mod tests {
    use lightboard_core::board::{Still, Wait, WaitKind};

    use super::*;
    use crate::network::view::GROUND;

    fn member(id: &str, role: &str) -> Member {
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some(role.to_owned()),
            project: Some("ai".to_owned()),
            task: Some(id.to_owned()),
            address: Some(id.to_owned()),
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

    fn at(now: i64) -> Facts<'static> {
        Facts {
            turns: &[],
            now,
            flow: None,
            tints: Tints::empty(),
        }
    }

    /// WCAG の見分けの比。
    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |color: Color32| {
            let part = |value: u8| {
                let value = f32::from(value) / 255.0;
                if value <= 0.039_28 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn 既定は_ルールを持つ前の決まりで_替えた置き場が無い() {
        let rules = Rules::default();
        assert_eq!(rules, Rules::STANDARD);
        for slot in Slot::ALL {
            assert_eq!(rules.get(slot), slot.standard());
        }
        assert_eq!(rules.changed().count(), 0);
        let swe = member("a", "software-engineer");
        let staff = member("b", "staff-engineer");
        assert_eq!(rules.color(&swe, &at(0)), Role::SoftwareEngineer.color());
        assert_eq!(rules.form(&staff), Role::StaffEngineer.form());
        assert_eq!(rules.radius(&swe), size(Role::SoftwareEngineer));
        assert_eq!(rules.radius(&staff), size(Role::StaffEngineer));
        assert_eq!(rules.glow(&swe, &at(0)), DIM);
        let mut busy = swe.clone();
        busy.pace = Pace::Busy;
        assert_eq!(rules.glow(&busy, &at(0)), BRIGHT);
    }

    #[test]
    fn managing_editor_の光は_動いている時も上限までで_暗い時との違いは残す() {
        let rules = Rules::STANDARD;
        let editor = member("e", "managing-editor");
        assert_eq!(rules.glow(&editor, &at(0)), DIM_CAPPED);
        let mut busy = editor.clone();
        busy.pace = Pace::Busy;
        assert_eq!(rules.glow(&busy, &at(0)), 0.75);
    }

    #[test]
    fn 置けない項目と知らない名は受けず_その置き場は前のまま() {
        let rules = Rules::STANDARD
            .with(Slot::Height, Item::Model)
            .with(Slot::Across, Item::Still)
            .with(Slot::Size, Item::Undelivered)
            .named("height", "nothing")
            .named("nowhere", "still")
            .named("form", "model");
        assert_eq!(rules, Rules::STANDARD);
        let rules = rules.named("height", "still").named("color", "model");
        assert_eq!(rules.get(Slot::Height), Item::Still);
        assert_eq!(rules.get(Slot::Color), Item::Model);
        let changed: Vec<Slot> = rules.changed().collect();
        assert_eq!(changed, [Slot::Height, Slot::Color]);
    }

    #[test]
    fn 置き場と項目の名は重ならず_どの置き場も既定が初めに在る() {
        let mut slots: Vec<&str> = Slot::ALL.map(Slot::id).into();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), Slot::ALL.len());
        for slot in Slot::ALL {
            let mut names: Vec<&str> = slot.items().iter().map(|item| item.id()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), slot.items().len(), "{}", slot.id());
            assert_eq!(Rules::STANDARD.get(slot), slot.items()[0]);
        }
    }

    #[test]
    fn 止まっている時間は_10_分_30_分_60_分で段が上がり_手を動かしている者は_0() {
        let mut stopped = member("a", "software-engineer");
        stopped.still = Some(Still {
            since: 0,
            told: false,
        });
        let minutes = |n: i64| at(n * MINUTE);
        let levels = [0, 9, 10, 29, 30, 59, 60, 600]
            .map(|n| step(Item::Still, &stopped, &minutes(n)).unwrap());
        assert_eq!(levels, [0, 0, 1, 1, 2, 2, 3, 3]);
        stopped.pace = Pace::Busy;
        assert_eq!(step(Item::Still, &stopped, &minutes(600)), Some(0));
        let never = member("b", "software-engineer");
        assert_eq!(step(Item::Still, &never, &minutes(600)), Some(0));
    }

    #[test]
    fn 待つ相手の段は浮く段と同じで_effort_と様子は決まった並び() {
        let wait = |kind| {
            let mut waiting = member("a", "software-engineer");
            waiting.wait = Some(Wait {
                kind,
                text: None,
                hand: false,
                changed: 0,
                skewed: false,
            });
            step(Item::Waiting, &waiting, &at(0)).unwrap()
        };
        assert_eq!(
            [
                WaitKind::Work,
                WaitKind::Review,
                WaitKind::Tpm,
                WaitKind::Pm
            ]
            .map(wait),
            [0, 1, 2, 3]
        );
        let effort = |name: Option<&str>| {
            let mut own = member("a", "software-engineer");
            own.effort = name.map(str::to_owned);
            step(Item::Effort, &own, &at(0)).unwrap()
        };
        let names = [
            None,
            Some("low"),
            Some("medium"),
            Some("high"),
            Some("xhigh"),
            Some("max"),
        ];
        assert_eq!(names.map(effort), [0, 0, 1, 2, 3, 3]);
        assert_eq!(step(Item::Model, &member("a", "tpm"), &at(0)), None);
    }

    #[test]
    fn 組の無い事実では_値の字から決まる色で_役割に依らず_値が無ければ灰() {
        let rules = Rules::STANDARD.with(Slot::Color, Item::Model);
        let mut opus = member("a", "software-engineer");
        opus.model = Some("claude-opus".to_owned());
        let mut other = member("b", "staff-engineer");
        other.model = Some("claude-opus".to_owned());
        let first = rules.color(&opus, &at(0));
        assert_eq!(first, tint("claude-opus"));
        assert_eq!(rules.color(&other, &at(0)), first, "役割に依らない");
        assert!(PALETTE.contains(&first));
        assert_eq!(rules.color(&member("c", "tpm"), &at(0)), NONE);
        // 字が違えば、組の中で散る（8 色に 12 の値で、4 色より多く使う）。
        let mut used: Vec<[u8; 4]> = (0..12)
            .map(|n| tint(&format!("model-{n}")).to_array())
            .collect();
        used.sort_unstable();
        used.dedup();
        assert!(used.len() > 4, "{}", used.len());
    }

    #[test]
    fn 今居る値は_8_つまで必ず違う色で_ぶつからない値は字から決まる色のまま() {
        let with = |models: &[&str]| -> Vec<Member> {
            models
                .iter()
                .enumerate()
                .map(|(n, model)| {
                    let mut own = member(&format!("m{n}"), "software-engineer");
                    own.model = Some((*model).to_owned());
                    own
                })
                .collect()
        };
        // 共有の画面に居た 3 つ: fable-5-2 と opus-5-5 は字から決まる色が同じ。字の順で後の opus-5-5 がずれる。
        let (fable, opus, opus6) = ("claude-fable-5-2", "claude-opus-5-5", "claude-opus-5-6");
        assert_eq!(tint(fable), tint(opus));
        let tints = Tints::of(Item::Model, &with(&[opus, fable, opus6, fable]));
        assert_eq!(tints.get(fable), tint(fable));
        assert_ne!(tints.get(opus), tints.get(fable));
        assert_eq!(
            tints.get(opus6),
            tint(opus6),
            "ずれた色にも当たらない値は替わらない"
        );
        // ぶつかる相手が去れば、字から決まる色に戻る。
        assert_eq!(
            Tints::of(Item::Model, &with(&[opus, opus6])).get(opus),
            tint(opus)
        );
        // 8 つまでは必ず違う色で、9 つ目からは字から決まる色。
        let names: Vec<String> = (0..9).map(|n| format!("model-{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let tints = Tints::of(Item::Model, &with(&names[..8]));
        let mut colors: Vec<[u8; 4]> = names[..8]
            .iter()
            .map(|name| tints.get(name).to_array())
            .collect();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), 8);
        let tints = Tints::of(Item::Model, &with(&names));
        assert_eq!(tints.get(names[8]), tint(names[8]));
        // 組に無い値と、並びの無い項目でない項目は、字から決まる色と空の組。
        assert_eq!(tints.get("other"), tint("other"));
        assert_eq!(&Tints::of(Item::Role, &with(&[opus])), Tints::empty());
        // 立体の色は、事実の組の色。
        let members = with(&[opus, fable]);
        let tints = Tints::of(Item::Model, &members);
        let facts = Facts {
            tints: &tints,
            ..at(0)
        };
        let rules = Rules::STANDARD.with(Slot::Color, Item::Model);
        assert_eq!(rules.color(&members[0], &facts), tints.get(opus));
        assert_ne!(
            rules.color(&members[0], &facts),
            rules.color(&members[1], &facts)
        );
    }

    #[test]
    fn 色の組の_どの_2_つも_cie76_の差が_30_以上() {
        let lab = |color: Color32| {
            let part = |value: u8| {
                let value = f32::from(value) / 255.0;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            let (r, g, b) = (part(color.r()), part(color.g()), part(color.b()));
            let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47;
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83;
            let f = |t: f32| {
                if t > 0.008_856 {
                    t.cbrt()
                } else {
                    7.787 * t + 16.0 / 116.0
                }
            };
            [
                116.0 * f(y) - 16.0,
                500.0 * (f(x) - f(y)),
                200.0 * (f(y) - f(z)),
            ]
        };
        for (n, a) in PALETTE.iter().enumerate() {
            for b in &PALETTE[n + 1..] {
                let ([l1, a1, b1], [l2, a2, b2]) = (lab(*a), lab(*b));
                let apart = ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt();
                assert!(apart >= 30.0, "{a:?} {b:?} {apart}");
            }
        }
    }

    #[test]
    fn 色の組と段の色は_図の地に対して_4_5_対_1_を満たし_役割の既定の色も満たす() {
        for color in PALETTE.into_iter().chain(RAMP).chain([NONE]) {
            assert!(contrast(color, GROUND) >= 4.5, "{color:?}");
        }
        for role in Role::ALL {
            assert!(contrast(role.color(), GROUND) >= 4.5, "{role:?}");
        }
    }

    #[test]
    fn 大きさを_effort_で決めても_島の者は_13_までで_tpm_と_director_は替わらない() {
        let rules = Rules::STANDARD.with(Slot::Size, Item::Effort);
        let sized = |role: &str, effort: Option<&str>| {
            let mut own = member("a", role);
            own.effort = effort.map(str::to_owned);
            rules.radius(&own)
        };
        assert_eq!(sized("software-engineer", None), 11.0);
        assert_eq!(sized("staff-engineer", Some("medium")), 12.0);
        assert_eq!(sized("software-engineer", Some("high")), 13.0);
        assert_eq!(sized("software-engineer", Some("max")), 13.0);
        assert_eq!(sized("tpm", Some("low")), size(Role::Tpm));
        assert_eq!(sized("director", None), size(Role::Director));
    }

    #[test]
    fn 高さを待つ相手のほかで決めると_糸は色を持たず_形と明るさは段で決まる() {
        let mut stopped = member("a", "software-engineer");
        stopped.still = Some(Still {
            since: 0,
            told: false,
        });
        let later = at(45 * MINUTE);
        let rules = Rules::STANDARD
            .with(Slot::Height, Item::Still)
            .with(Slot::Form, Item::Pace)
            .with(Slot::Glow, Item::Still);
        assert_eq!(rules.lift(&stopped, &later), (2, NONE));
        assert_eq!(rules.form(&stopped), FORMS[1], "様子は「ほか」");
        assert_eq!(rules.glow(&stopped, &later), BRIGHT);
        assert_eq!(rules.glow(&stopped, &at(0)), DIM);
        // 既定の高さ（待つ相手）の糸は、待つ相手の役割の色。
        stopped.wait = Some(Wait {
            kind: WaitKind::Pm,
            text: None,
            hand: false,
            changed: 0,
            skewed: false,
        });
        assert_eq!(
            Rules::STANDARD.lift(&stopped, &later),
            (3, Role::Human.color())
        );
    }
}
