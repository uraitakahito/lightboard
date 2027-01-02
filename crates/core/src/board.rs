//! `GET /api/board`（現況の画面）の答え: 今居るメンバーと、その間のメッセージ・人を待っている物・CI・片付いた物。時刻は UNIX の
//! ミリ秒。
//!
//! - **宛先の名**: メッセージは、送り手と受け手を名で書く（`tpm`・課題の Key・`<課題の Key>.staff`）。同じ名をセッションのラベル
//!   （`tpm.key`。無ければ役割が TPM の物を `tpm`）から作り、project と合わせて、今居るメンバーに結ぶ。同じ名のセッションが
//!   いくつも居れば（交代の途中）、後から来た方。ただし送り手は、記録にセッションの id が在れば、それで結ぶ（交代の前に送った
//!   物を、後のメンバーの物にしない）。
//! - **親子**は、起こした線でなく、今の受け持ちで結ぶ（課題のメンバーは project の TPM に、課題の中のほかのメンバーは、課題の
//!   メンバーに）。起こした側が交代して居なくなっても、つながりが切れない。組織（役 `director` の者か、組織の段の設定）が在れば、
//!   ほかの project の TPM を Director に結び、Director と Auditor・Managing Editor に HUMAN から見た段を付ける（[`crate::org`]・[`rank`]）。
//! - **組織の中の名**: 組織の中のメッセージは、記録の project が組織の名（ラベル `tpm.org`）で、宛先が名簿の Key（`director`・
//!   `tpm/<班>`・課題の Key）。メンバーは、project の名と組織の名の、どちらでも引ける。上の者は、課題の中のメンバーなら課題の
//!   メンバー、ほかはラベル `tpm.boss`（名簿の行の上。roster が付ける）、無ければ同じ班の TPM 側の行（[`People::lead`]）。
//! - **待ち**は、メンバーが自分で言う、今していることか待っている物の字（castlist が、セッションごとに最後の 1 つを持つ）。**止まって
//!   いる時間**は、最後に道具を呼んだ時刻と、待ちを替えた時刻の、新しい方から数える（[`still`]）。
//! - **返事待ち**は、課題の一覧と同じ期間・同じ計算（[`crate::tasks::summarize`]）。メンバーの居る課題だけを返す。
use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::graph::ci::Ci;
use crate::graph::lanes::{Place, Row};
use crate::messages::{INSTRUCT, Message, WAITING};
use crate::org::{Org, Tier};
use crate::pages::Page;
use crate::routes::Route;
use crate::section::Section;
use crate::tasks::{Answerer, Left, Status, folder_name, line, summarize};

/// 流れに出すメッセージの数と、片付いた物の数。
const FLOW: usize = 80;
const DONE: usize = 60;
/// 1 時間（ミリ秒）。
const HOUR_MS: i64 = 60 * 60 * 1000;

/// 現況の GitHub の台座に渡す長さ（時間）の候補（`GET /api/board?hours=` と、設定の画面の「並べる repo」「灰にする」）。
/// 上限は、仕事の記録を読む長さ（1 日）。
pub const HOURS: [i64; 5] = [1, 3, 6, 12, 24];
/// [`HOURS`] の既定。
pub const DEFAULT_HOURS: i64 = 3;

/// TPM の宛先の名と、役割の名。
const TPM: &str = "tpm";
/// Director（組織の上の TPM 側の行）の役割の名。
const DIRECTOR: &str = "director";
/// Auditor の役割の名。
const AUDITOR: &str = "auditor";
/// Managing Editor の役割の名。
const MANAGING_EDITOR: &str = "managing-editor";

/// HUMAN の横に置く役（HUMAN の直下の常駐の役。名簿の上のラベルを見ない）。
fn beside_ceo(role: Option<&str>) -> bool {
    matches!(role, Some(AUDITOR | MANAGING_EDITOR))
}
/// 名簿の行の上の者のラベル（roster が付ける。じかの上の行の Key か [`CEO_BOSS`]）。
const BOSS: &str = "tpm.boss";
/// CEO の直下の行の、[`BOSS`] の値。
const CEO_BOSS: &str = "ceo";
/// 組織の名のラベル（roster の状態の folder の名。組織の中のメッセージの記録の project と同じ）。
const ORG: &str = "tpm.org";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Board {
    pub now: i64,
    /// 今居るメンバー（来た順）。
    pub members: Section<Vec<Member>>,
    pub messages: Section<Flow>,
    pub pages: Section<Shelf>,
    /// CI の記録（直近の数時間）。聞く先の設定が無ければ無い。
    pub ci: Option<Section<Ci>>,
    pub work: Section<Done>,
}

/// 今居るメンバー 1 人。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    /// セッションの id。
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    /// メッセージの記録の project の名。
    pub project: Option<String>,
    /// 組織の名（ラベル `tpm.org`。組織の中のメッセージの記録の project の名）。前の版のセッションには無い。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org: Option<String>,
    /// 課題の Key。課題をまたぐ役割には無い。
    pub task: Option<String>,
    /// メッセージの宛先の名。
    pub address: Option<String>,
    /// 今の受け持ちの上のメンバーの id。
    pub lead: Option<String>,
    /// HUMAN から見た段（組織が在る時の、Director と Auditor・Managing Editor だけ）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// 来た時刻。
    pub since: i64,
    /// 最後に道具を呼んだ時刻。道具の呼びの記録が無いセッション（Claude Code でない物など）には無い。
    pub active: Option<i64>,
    /// 言った待ち。まだ 1 度も言っていなければ無い。
    pub wait: Option<Wait>,
    /// いつから止まっているか。分からなければ無い。
    pub still: Option<Still>,
    pub pace: Pace,
}

/// メンバーの待ち。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Wait {
    pub kind: WaitKind,
    /// 待ちの字。種類だけを言ったなら無い。
    pub text: Option<String>,
    /// CEO が手を動かすのを待っている。
    pub hand: bool,
    /// 替えた時刻（送り手の時計）と、その時計が進んでいる印。
    pub changed: i64,
    pub skewed: bool,
}

/// 待ちの種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WaitKind {
    Work,
    Pm,
    Tpm,
    Review,
    Lead,
    /// ほかの種類と、知らない種類。
    Other,
}

impl WaitKind {
    pub fn parse(kind: &str) -> Self {
        match kind {
            "work" => Self::Work,
            // roster は、利用者の呼び名を CEO に替えると `ceo` を送る。前の待ちの `pm` と同じ物。
            "pm" | "ceo" => Self::Pm,
            "tpm" => Self::Tpm,
            "review" => Self::Review,
            "lead" => Self::Lead,
            _ => Self::Other,
        }
    }
}

/// CPU負荷が高い試しの許し待ちの種類（roster の `cli/src/protocol.ts` の `HEAVY_WAIT`。t-9eh8）。
/// 許すかを判じるのは DevOps Engineer メンバーなので、どれも CEO の手が要らない待ち。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permit {
    /// 頼んで、DevOps Engineer メンバーの答えを待つ（`回答待ち(TPM): 許し待ち（返事待ち）: …`）。
    Asked,
    /// 前の枠と重なり、その後に頼み直す（`許し待ち（順番待ち）: …`）。
    Queue,
    /// load が線の上で、その後に頼み直す（`許し待ち（環境が混んでいる）: …`）。
    Load,
}

/// 許し待ちの頭（roster の字のまま。替える時は roster の `HEAVY_WAIT` と揃える）。
/// roster は「許しの枠」を「CPU の割り当て」に言い替え（roster の local-8）、頭も「割り当て待ち（…）」に替える。
/// 前の版の roster のメンバーと、替える前に出した待ちの字が残るので、新旧の両方を読む。
const PERMIT_HEADS: [(&str, Permit); 6] = [
    ("割り当て待ち（返事待ち）: ", Permit::Asked),
    ("割り当て待ち（順番待ち）: ", Permit::Queue),
    ("割り当て待ち（環境が混んでいる）: ", Permit::Load),
    ("許し待ち（返事待ち）: ", Permit::Asked),
    ("許し待ち（順番待ち）: ", Permit::Queue),
    ("許し待ち（環境が混んでいる）: ", Permit::Load),
];

/// 返事待ちの前に付く、TPM メンバーの答え待ちの頭（roster の `WAIT.tpm`）。
const TPM_HEAD: &str = "回答待ち(TPM): ";

/// 待ちの字が許し待ちなら、その種類と、頭を外した残り（何を・いつまで・CEO の手）。
/// 返事待ちは `回答待ち(TPM): ` の後に、答えの後の待ちは字の頭に付く。どちらの形でも読む。
pub fn permit_wait(text: &str) -> Option<(Permit, &str)> {
    let text = text.trim();
    let text = text.strip_prefix(TPM_HEAD).unwrap_or(text);
    PERMIT_HEADS
        .iter()
        .find_map(|(head, permit)| text.strip_prefix(head).map(|rest| (*permit, rest)))
}

/// 止まっている時間の始め。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Still {
    pub since: i64,
    /// 待ちを替えた時刻しか分からない（その後に道具を呼んだかは、分からない）。
    pub told: bool,
}

/// 時計の少しの違いとして見逃す、今より先の長さ。これより先なら、いつからかは分からない。
const AHEAD: i64 = 60_000;
/// 手を動かしているとみなす、最後の道具の呼びからの長さ。
pub const BUSY: i64 = 2 * 60_000;
/// 「作業中」のメンバーが、これだけ道具を呼ばなければ、長く止まっているとみなす。
pub const STUCK: i64 = 15 * 60_000;

/// いつから止まっているか。待ちを替えた時計が進んでいるか、時刻が今より先か、どちらの時刻も無ければ、分からない。
pub fn still(now: i64, wait: Option<&Wait>, active: Option<i64>) -> Option<Still> {
    if wait.is_some_and(|wait| wait.skewed) {
        return None;
    }
    let since = wait.map(|wait| wait.changed).max(active)?;
    let told = active.is_none();
    (since <= now + AHEAD).then(|| Still {
        since: since.min(now),
        told,
    })
}

/// 進み方。読んだ時に決め、画面の時計では替えない（読み直せない間に、動いている者まで長く止まって見えないように）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pace {
    /// 手を動かしている。
    Busy,
    /// 「作業中」と言ったまま、長く止まっている。
    Stuck,
    /// ほか（待ちの相手が居る時は、止まっていてよい）。
    #[default]
    Quiet,
}

/// 今の進み方。
pub fn pace(now: i64, wait: Option<&Wait>, active: Option<i64>) -> Pace {
    let near = |at: i64| (-AHEAD..BUSY).contains(&(now - at));
    if active.is_some_and(near) {
        return Pace::Busy;
    }
    let working = wait.is_some_and(|wait| wait.kind == WaitKind::Work);
    let long = |still: Still| !still.told && now - still.since >= STUCK;
    if working && still(now, wait, active).is_some_and(long) {
        Pace::Stuck
    } else {
        Pace::Quiet
    }
}

/// メッセージの流れと、返事待ち。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    /// 読んだ期間の始め。これより前に送った頼みは、返事待ちに数えていない。
    pub from: i64,
    /// 期間を読み切れず、`from` が、決めた期間の始めより後に在る。
    pub partial: bool,
    /// 新しい順。
    pub recent: Vec<Hop>,
    /// まだ届いていない物（古い順）と、多くて全部ではない印。
    pub undelivered: Vec<Hop>,
    pub cut: bool,
    /// メンバーの居る課題（最新の記録の新しい順）。メンバーを読めなければ空なので、画面は `members` の訳を見る。
    pub tasks: Vec<Task>,
    /// 通った道のうち、最後に動いたのが [`ROUTES`] の内の物（新しい順）。端は、今居るメンバーの id に結ぶ。
    #[serde(default)]
    pub routes: Vec<Route>,
}

/// 現況に出す道の古さの限り（ミリ秒）。跡は、これで灰まで薄れる。
pub const ROUTES: i64 = 2 * 60 * 60 * 1000;

/// メッセージ 1 通。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hop {
    pub project: String,
    pub id: String,
    /// 課題の Key。
    pub task: Option<String>,
    pub heading: String,
    pub from: String,
    pub to: String,
    /// 今居るメンバーに結べた、送り手と受け手の id。ほかの project の TPM メンバーへ送った物（[`Message::to_other_tpm`]）は、
    /// 記録に宛先の project が在り、その project の TPM メンバーが居る時だけ、受け手に結ぶ（記録の `to` の `tpm` は、送った側の
    /// TPM メンバーと同じ名なので、送った側の project では引かない）。
    pub from_id: Option<String>,
    pub to_id: Option<String>,
    /// 本文の頭。
    pub head: String,
    pub sent_at: i64,
    pub waiting: bool,
}

/// 課題の今の様子。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub project: String,
    pub key: String,
    pub status: Status,
    /// 答える番（頼みの古い順）。
    #[serde(default)]
    pub turns: Vec<Turn>,
}

/// 答える番 1 つ（[`crate::tasks::Turn`] に、今居るメンバーの id を結んだ物）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// 頼みの記録の id。
    pub id: String,
    pub heading: String,
    pub answerer: Answerer,
    /// 頼みを送った時刻。
    pub since: i64,
    /// 頼んだ者と、答える者（記録の名）。
    pub from: String,
    pub to: String,
    /// 今居るメンバーに結べた、頼んだ者と答える者の id。CEO と、宛先の project の分からない・その project の TPM
    /// メンバーが居ない頼みには、答える者の id が無い。
    pub from_id: Option<String>,
    pub to_id: Option<String>,
    /// 宛先の project（ほかの project の TPM メンバーへの頼みで、記録に在る時だけ）。
    pub to_project: Option<String>,
}

/// 置き場のページ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    /// CEO の返事を待つ物（古い順）。
    pub waiting: Vec<Page>,
    /// レビューのメンバーの返事を待つ物（古い順）。
    pub reviews: Vec<Page>,
    /// TPM メンバーの返事を待つ物（レビューの「Needs changes」を上げた物。古い順）。
    pub escalated: Vec<Page>,
    /// 新しく置かれた物（新しい順）。
    pub recent: Vec<Page>,
}

/// 直近 1 日に片付いた物。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Done {
    /// 種類ごとの数。
    pub merged: usize,
    pub done: usize,
    pub reviews: usize,
    pub incidents: usize,
    /// 読み切れていない（古い方が無い）。
    pub cut: bool,
    /// 新しい順。`incident` は入れない（片付いた物ではない）。
    pub recent: Vec<Work>,
    /// project ごと・種類ごとの、1 時間ごとの数（`recent` は 60 件までなので、1 日分の粒はこれで描く）。切る前の全部の行から
    /// 数える。`incident` と、project の分からない行は入れない。
    pub tally: Vec<Tally>,
    /// 台座の長さ（[`Source::merges_since`] から今まで）の `merged` の行（新しい順）。`recent` と違い切らない（台座の絞りと
    /// merge の返りに使う。`recent` の 60 件は、1 時間ほどで種類の混ざった行に埋まる）。前の版の server の答えには無い。
    #[serde(default)]
    pub merges: Vec<Work>,
}

/// 片付いた物の、project と種類ごとの数。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    /// 輪の project の名（メンバーの `project` と同じ形）。
    pub project: String,
    pub kind: String,
    /// 1 時間ごとの数（24 個。0 が今から 1 時間前まで、23 が 23〜24 時間前）。
    pub hours: Vec<usize>,
}

/// 仕事の記録 1 つ。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Work {
    pub id: String,
    /// `merged`（PR を merge した）・`done`（依頼書を終えた）・`review`（レビューを返した）・`incident`（思わぬ出来事）。
    pub kind: String,
    pub key: String,
    /// 送ったセッションの名。
    pub by: Option<String>,
    pub at: i64,
    /// レビューの判定。
    pub verdict: Option<String>,
    /// PR かページの URL。
    pub target: Option<String>,
    /// 送ったセッションの居た project（輪の project の名の形）。前の記録・ラベルの無い行は無い。
    pub project: Option<String>,
}

/// 現況のメンバーの板（`GET /api/board/members/{id}`）の材料: そのメンバーが送った・受けた直近のメッセージと、置いた直近の
/// ページ。名・待ち・課題などは、画面が手元の [`Board::members`] から出す（ここでは返さない）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberPanel {
    /// 新しい順に [`PANEL_MESSAGES`] 件まで（[`member_hops`]）。
    pub messages: Section<Vec<Hop>>,
    /// 新しい順に [`PANEL_PAGES`] 件まで。
    pub pages: Section<Vec<Page>>,
    /// 起動時に読んだ物の照らし（roster が置いたいちばん新しい `reads.json`）。置いていなければ（Codex CLI のメンバー・照らす前の
    /// roster が起こしたメンバー）`None`。
    pub reads: Section<Option<crate::reads::Reads>>,
}

/// メンバーの板に出す、メッセージとページの数。
pub const PANEL_MESSAGES: usize = 5;
pub const PANEL_PAGES: usize = 3;

/// 読んだ物。読めなければ、その訳。
pub struct Source {
    pub now: i64,
    pub sessions: Section<Vec<Present>>,
    /// 記録（新しい順）と、読んだ期間の始め・まだ届いていない物。
    pub messages: Section<Messages>,
    pub since: Option<i64>,
    /// メンバーがみな居なくなった課題。
    pub left: Left,
    pub pages: Section<Shelf>,
    pub ci: Option<Section<Ci>>,
    pub work: Section<(Vec<Work>, bool)>,
    /// この時刻より後の `merged` の行を、切らずに [`Done::merges`] に入れる。
    pub merges_since: i64,
    /// 組織の段の設定。
    pub org: Org,
}

/// 今居るセッション。
pub struct Present {
    pub row: Row,
    pub wait: Option<Wait>,
    /// 最後に道具を呼んだ時刻。
    pub active: Option<i64>,
}

pub struct Messages {
    pub from: i64,
    /// 期間を読み切れなかった（`from` は、読めた所の始め）。
    pub partial: bool,
    pub recent: Vec<Message>,
    pub undelivered: Vec<Message>,
    pub cut: bool,
}

pub fn build(source: Source) -> Board {
    let members = source
        .sessions
        .map(|here| members(here, source.now, &source.org));
    let present = members.ready().map(Vec::as_slice).unwrap_or_default();
    let messages = source
        .messages
        .map(|messages| flow(messages, source.since, &source.left, present, source.now));
    Board {
        now: source.now,
        messages,
        members,
        pages: source.pages,
        ci: source.ci,
        work: source
            .work
            .map(|(work, cut)| done(work, cut, source.now, source.merges_since)),
    }
}

/// CI の run の課題の Key と照らす名と、それで結ぶ今居るメンバーの課題の Key の組（[`crate::graph::ci::build`] に渡す）:
/// 課題の Key 自身を先に、次にメンバーの外へ書く名（[`Row::external_key`]）。同じ外へ書く名のメンバーがいくつも居れば、
/// 先に来たメンバーの課題に結ぶ。
pub fn tasks_of(here: &[Present]) -> Vec<(String, String)> {
    let mut placed: Vec<(&Row, String)> = here
        .iter()
        .filter_map(|one| Some((&one.row, task_of(&one.row)?)))
        .collect();
    placed.sort_by(|(a, _), (b, _)| {
        let since = |row: &Row| row.entered.unwrap_or(row.received);
        (since(a), &a.id).cmp(&(since(b), &b.id))
    });
    let own = placed.iter().map(|(_, task)| (task.clone(), task.clone()));
    let external = placed
        .iter()
        .filter_map(|(row, task)| Some((row.external_key.clone()?, task.clone())));
    own.chain(external).collect()
}

fn task_of(row: &Row) -> Option<String> {
    match row.place() {
        Place::Lane(key) => Some(key),
        Place::Axis | Place::Unplaced => None,
    }
}

fn members(here: Vec<Present>, now: i64, org: &Org) -> Vec<Member> {
    // 上に立つ project の folder（ラベルの path のまま比べる。記録の project の名では、段の切れ目が分からない）。
    let folders = here
        .iter()
        .filter_map(|one| one.row.labels.get("tpm.project").map(String::as_str));
    let director = org.director_folder(folders).map(folder_name);
    let mut bosses: HashMap<String, String> = HashMap::new();
    let mut members: Vec<Member> = here
        .into_iter()
        .filter(|one| one.row.kind != "human")
        .map(|Present { row, wait, active }| {
            let label = |name: &str| row.labels.get(name).filter(|value| !value.is_empty());
            let role = row.role().map(str::to_owned);
            let address = label("tpm.key").cloned();
            if let Some(boss) = label(BOSS) {
                bosses.insert(row.id.clone(), boss.clone());
            }
            Member {
                project: label("tpm.project").map(|folder| folder_name(folder)),
                org: label(ORG).cloned(),
                task: task_of(&row),
                address: address.or_else(|| role.clone().filter(|role| role == TPM)),
                lead: None,
                tier: None,
                since: row.entered.unwrap_or(row.received),
                still: still(now, wait.as_ref(), active),
                pace: pace(now, wait.as_ref(), active),
                active,
                wait,
                role,
                id: row.id,
                name: row.name,
                model: row.model,
                effort: row.effort,
            }
        })
        .collect();
    members.sort_by(|a, b| (a.since, &a.id).cmp(&(b.since, &b.id)));
    let directors = directors(&members, director.as_deref());
    let people = People::new(&members, &directors);
    let leads: Vec<Option<String>> = members
        .iter()
        .map(|member| people.lead(member, bosses.get(&member.id).map(String::as_str)))
        .collect();
    for (member, lead) in members.iter_mut().zip(leads) {
        member.lead = lead;
    }
    if org.on() || !directors.is_empty() {
        rank(&mut members, &directors);
    }
    members
}

/// TPM 側の行か: 役が `tpm` か `director`（組織の TPM の宛先は `tpm/<班>` なので、宛先では見分けない）。役の分からない前の版の
/// 行は、宛先が `tpm` の物。
fn is_tpm(member: &Member) -> bool {
    matches!(member.role.as_deref(), Some(TPM | DIRECTOR)) || member.address.as_deref() == Some(TPM)
}

/// Director の id（来た順）: 役 `director` の者と、組織の段の設定の project（`project`。記録の project の名。合う project が
/// 1 つに決まらなければ無い）に居る TPM 側の行のうち、来た順でいちばん後の者（前の版の、役 `tpm` のまま上に立つ行）。
fn directors(members: &[Member], project: Option<&str>) -> Vec<String> {
    let named = members
        .iter()
        .filter(|member| member.role.as_deref() == Some(DIRECTOR));
    let mut ids: Vec<String> = named.map(|member| member.id.clone()).collect();
    // 前の版の行: 設定の project の TPM 側の行はみな（交代の途中で 2 人居ても、片方をもう片方の下にしない）。
    let in_director = |member: &&Member| project.is_some() && member.project.as_deref() == project;
    for member in members
        .iter()
        .filter(|member| is_tpm(member))
        .filter(in_director)
    {
        if !ids.contains(&member.id) {
            ids.push(member.id.clone());
        }
    }
    ids
}

/// 組織の段: Director（[`directors`]）に段を付け、上を外す（Director の上は HUMAN だけ）。Auditor と Managing Editor は HUMAN の横に
/// 置く（[`beside_ceo`]。名簿の上が `ceo` でも、直下にしない）。ほかの TPM の上は [`People::lead`] が決める。
fn rank(members: &mut [Member], directors: &[String]) {
    for member in members.iter_mut() {
        if directors.contains(&member.id) {
            member.tier = Some(Tier::Director);
            member.lead = None;
        } else if beside_ceo(member.role.as_deref()) {
            member.tier = Some(Tier::BesideCeo);
            member.lead = None;
        }
    }
}

/// 宛先の名から、今居るメンバーを引く。
struct People {
    /// （project の名か組織の名、宛先の名）から id。
    named: HashMap<(String, String), String>,
    /// 班（project の名）ごとの、TPM 側の行（来た順でいちばん後の者）。
    heads: HashMap<String, String>,
    /// Director（[`directors`]）のうち、来た順でいちばん後の者。
    director: Option<String>,
}

impl People {
    /// `members` は、来た順（同じ名なら、後の物が残る）。
    fn new(members: &[Member], directors: &[String]) -> Self {
        let mut named = HashMap::new();
        let mut heads = HashMap::new();
        for member in members {
            let Some(address) = member.address.as_ref() else {
                continue;
            };
            for scope in [&member.project, &member.org].into_iter().flatten() {
                named.insert((scope.clone(), address.clone()), member.id.clone());
            }
        }
        for member in members.iter().filter(|member| is_tpm(member)) {
            if let Some(project) = &member.project {
                heads.insert(project.clone(), member.id.clone());
            }
        }
        // 役 director の者は、宛先が名簿の Key（`director`）。その project に宛先 `tpm` の者が居なければ、前の記録の宛先 `tpm`
        // （宛先の project が Director の project の物）もこの者に結ぶ。
        for member in members
            .iter()
            .filter(|m| m.role.as_deref() == Some(DIRECTOR))
        {
            if let Some(project) = &member.project {
                let name = (project.clone(), TPM.to_owned());
                named.entry(name).or_insert_with(|| member.id.clone());
            }
        }
        let director = members
            .iter()
            .rfind(|member| directors.contains(&member.id))
            .map(|member| member.id.clone());
        Self {
            named,
            heads,
            director,
        }
    }

    fn find(&self, project: &str, address: &str) -> Option<String> {
        let name = (project.to_owned(), address.to_owned());
        self.named.get(&name).cloned()
    }

    /// 組織の名か project の名の中で、宛先の名のメンバー。
    fn find_in(&self, member: &Member, address: &str) -> Option<String> {
        let scopes = [&member.org, &member.project].into_iter().flatten();
        scopes
            .into_iter()
            .find_map(|scope| self.find(scope, address))
    }

    /// 上のメンバー（`boss` は、ラベル `tpm.boss` の値）。交代の途中で同じ名のメンバーが 2 人居ても、片方をもう片方の下に
    /// 置かない。決める順: (1) 課題の中のメンバー（Staff など。宛先が課題の Key でない者）は、課題のメンバーが居ればその下
    /// （名簿の上は送りの上で、画面の上と違う）。(2) ラベルの上（Auditor・Managing Editor は見ない。HUMAN の横に置くか、組織の無い所では今までどおり
    /// 班の TPM の下）。`ceo` は、役 director の者だけ CEO の直下（無い）にする（組織の無い所の TPM・前の版の行の TPM にも
    /// `ceo` が付くので、ほかは推しに回す）。ほかの値は、その名のメンバーが居ればその下。(3) 推し: Director は無い・ほかの TPM
    /// 側の行は Director の下・ほかは同じ班の TPM 側の行の下（前の版の、宛先 `tpm` の TPM も、ここで引く）。
    fn lead(&self, member: &Member, boss: Option<&str>) -> Option<String> {
        let address = member.address.as_deref();
        let task = member.task.as_deref().filter(|task| address != Some(task));
        if let Some(own) = task.and_then(|task| self.find_in(member, task)) {
            return Some(own);
        }
        let role = member.role.as_deref();
        match boss.filter(|_| !beside_ceo(role)) {
            Some(CEO_BOSS) if role == Some(DIRECTOR) => return None,
            Some(CEO_BOSS) | None => {}
            Some(boss) => {
                if let Some(found) = self.find_in(member, boss).filter(|id| *id != member.id) {
                    return Some(found);
                }
            }
        }
        if is_tpm(member) {
            return self.director.clone().filter(|id| *id != member.id);
        }
        let project = member.project.as_deref()?;
        let head = self.heads.get(project).cloned();
        head.or_else(|| self.find(project, TPM))
            .filter(|id| *id != member.id)
    }
}

/// 道の端を、今居るメンバー `present` の id に結ぶ（CEO と、居ない者は結ばない）。
pub fn tie_routes(routes: &mut [Route], present: &[Member]) {
    let people = People::new(present, &[]);
    for route in routes {
        let steps = route.steps.iter_mut();
        let ends = steps.flat_map(|step| [&mut step.from, &mut step.to]);
        for end in ends.chain(route.holder.as_mut()) {
            end.id = (!end.pm)
                .then(|| people.find(&end.project, &end.name))
                .flatten();
        }
    }
}

/// メッセージ 1 通を流れの 1 行にし、端を今居るメンバー `present` に結ぶ。
fn hop(message: &Message, present: &[Member], people: &People) -> Hop {
    let from = match &message.sender {
        Some(id) => present.iter().any(|m| m.id == *id).then(|| id.clone()),
        None => people.find(&message.project, &message.from),
    };
    Hop {
        project: message.project.clone(),
        id: message.id.clone(),
        task: message.task().map(str::to_owned),
        heading: message.heading.clone(),
        from_id: from,
        // ほかの project の TPM メンバーへ送った物は、宛先が名簿の Key（組織の中の `director`・`tpm/<班>`）なら、記録の project
        // （組織の名）の中で引く。宛先が `tpm`（送った側の TPM と同じ名）なら、宛先の project が記録に在る時だけ、その project の
        // TPM メンバーに結ぶ。
        to_id: if message.to_other_tpm() {
            other_tpm(
                people,
                &message.project,
                &message.to,
                message.to_project.as_deref(),
            )
        } else {
            people.find(&message.project, &message.to)
        },
        from: message.from.clone(),
        to: message.to.clone(),
        head: line(message),
        sent_at: message.sent_at,
        waiting: message.state == WAITING,
    }
}

fn flow(messages: Messages, since: Option<i64>, left: &Left, present: &[Member], now: i64) -> Flow {
    let people = People::new(present, &[]);
    let hop = |message: &Message| hop(message, present, &people);
    let recent = messages.recent.iter().take(FLOW).map(hop).collect();
    let mut undelivered: Vec<Hop> = messages.undelivered.iter().map(hop).collect();
    undelivered.sort_by(|a, b| (a.sent_at, &a.id).cmp(&(b.sent_at, &b.id)));
    let mut routes = crate::routes::build(&messages.recent);
    routes.retain(|route| now - route.last < ROUTES);
    tie_routes(&mut routes, present);
    let tasks = summarize(messages.recent, &[], since, left);
    // メンバーの居る課題だけ。TPM メンバーの行（Key `tpm`。課題の Key を付けずに送った頼み）は、その project の TPM メンバーが
    // 居れば残す（TPM メンバー自身の待ちを出すため）。
    let here = |project: &str, key: &str| {
        let own = |m: &Member| {
            let held = if key == TPM {
                // 組織の中の班の TPM（宛先 `tpm/<班>`）と Director も、TPM メンバーの行の持ち手。
                is_tpm(m)
            } else {
                // 組織の中の TPM 側の行の頼み（Key が名簿の Key の `director`・`tpm/<班>`）も、その者が居れば残す。
                m.task.as_deref() == Some(key) || m.address.as_deref() == Some(key)
            };
            let scope = m.project.as_deref() == Some(project) || m.org.as_deref() == Some(project);
            scope && held
        };
        present.iter().any(own)
    };
    Flow {
        from: messages.from,
        partial: messages.partial,
        recent,
        undelivered,
        cut: messages.cut,
        tasks: tasks
            .into_iter()
            .filter(|task| here(&task.project, &task.key))
            .map(|task| Task {
                turns: task
                    .turns
                    .into_iter()
                    .map(|turn| tie(turn, &task.project, &people))
                    .collect(),
                project: task.project,
                key: task.key,
                status: task.status,
            })
            .collect(),
        routes,
    }
}

/// 今居るメンバー（[`Board::members`] と同じ計算。来た順で、上のメンバー `lead` を結んである）。
pub fn present(here: Vec<Present>, now: i64, org: &Org) -> Vec<Member> {
    members(here, now, org)
}

/// メンバーの板のメッセージ: `found`（そのメンバーの宛先の名で、送り手と受け手を聞いた答え。同じ物が重なってよい）のうち、端の
/// どちらかが `member` に結ぶ物を、新しい順に [`PANEL_MESSAGES`] 件。端は、流れと同じ決まりで今居るメンバー `present` に結ぶ
/// （交代の前のセッションが送った物は、記録のセッションの id で前の者に結ぶので、入らない）。
pub fn member_hops(member: &Member, found: &[Message], present: &[Member]) -> Vec<Hop> {
    let people = People::new(present, &[]);
    let own = |hop: &Hop| {
        let id = Some(member.id.as_str());
        hop.from_id.as_deref() == id || hop.to_id.as_deref() == id
    };
    let mut hops: Vec<Hop> = found
        .iter()
        .map(|message| hop(message, present, &people))
        .filter(own)
        .collect();
    hops.sort_by(|a, b| (b.sent_at, &b.project, &b.id).cmp(&(a.sent_at, &a.project, &a.id)));
    hops.dedup_by(|a, b| a.project == b.project && a.id == b.id);
    hops.truncate(PANEL_MESSAGES);
    hops
}

/// 番に、今居るメンバーの id を結ぶ。
fn tie(turn: crate::tasks::Turn, project: &str, people: &People) -> Turn {
    let to_id = match turn.answerer {
        Answerer::Pm => None,
        Answerer::Review => people.find(project, &turn.to),
        // Director との頼み（`ask-director`・`instruct`）は、ほかの project の TPM メンバーへの頼みと同じに引く（前の記録は宛先が
        // `tpm` で、宛先の project が在る）。
        Answerer::Director | Answerer::OtherTpm => {
            other_tpm(people, project, &turn.to, turn.to_project.as_deref())
        }
        Answerer::Tpm if turn.heading == INSTRUCT => {
            other_tpm(people, project, &turn.to, turn.to_project.as_deref())
        }
        // 組織の中では、宛先が名簿の Key（`tpm/<班>`）。前の記録の宛先は `tpm`。
        Answerer::Tpm => people
            .find(project, &turn.to)
            .or_else(|| people.find(project, TPM)),
    };
    Turn {
        from_id: people.find(project, &turn.from),
        to_id,
        id: turn.id,
        heading: turn.heading,
        answerer: turn.answerer,
        since: turn.since,
        from: turn.from,
        to: turn.to,
        to_project: turn.to_project,
    }
}

/// ほかの project の TPM メンバー（Director も）への頼みと返事の受け手。宛先が名簿の Key なら、記録の project（組織の名）の中で
/// 引く。宛先が `tpm` なら、送った側の TPM と同じ名なので記録の project では引かず、宛先の project が在る時だけ、その TPM。
fn other_tpm(people: &People, project: &str, to: &str, to_project: Option<&str>) -> Option<String> {
    if to != TPM
        && let Some(found) = people.find(project, to)
    {
        return Some(found);
    }
    to_project.and_then(|p| people.find(p, TPM))
}

fn done(mut work: Vec<Work>, cut: bool, now: i64, merges_since: i64) -> Done {
    let count = |kind: &str| work.iter().filter(|row| row.kind == kind).count();
    let (merged, done) = (count("merged"), count("done"));
    let (reviews, incidents) = (count("review"), count("incident"));
    work.retain(|row| row.kind != "incident");
    let tally = tally(&work, now);
    work.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    let merges = work
        .iter()
        .filter(|row| row.kind == "merged" && row.at > merges_since)
        .cloned()
        .collect();
    work.truncate(DONE);
    Done {
        merged,
        done,
        reviews,
        incidents,
        cut,
        recent: work,
        tally,
        merges,
    }
}

/// project・種類ごとの、1 時間ごとの数（[`Done::tally`]）。直近 24 時間の外の行は数えない。
fn tally(work: &[Work], now: i64) -> Vec<Tally> {
    let mut out = BTreeMap::<(&str, &str), Vec<usize>>::new();
    for row in work {
        let Some(project) = row.project.as_deref() else {
            continue;
        };
        let hour = (now - row.at).max(0) / HOUR_MS;
        let Ok(hour @ 0..24) = usize::try_from(hour) else {
            continue;
        };
        out.entry((project, &row.kind))
            .or_insert_with(|| vec![0; 24])[hour] += 1;
    }
    let tally = out.into_iter().map(|((project, kind), hours)| Tally {
        project: project.to_owned(),
        kind: kind.to_owned(),
        hours,
    });
    tally.collect()
}
