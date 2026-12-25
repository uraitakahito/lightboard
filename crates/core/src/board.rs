//! `GET /api/board`（現況の画面）の答え: 今居るメンバーと、その間のメッセージ・人を待っている物・CI・片付いた物。時刻は UNIX の
//! ミリ秒。
//!
//! - **宛先の名**: メッセージは、送り手と受け手を名で書く（`tpm`・課題の Key・`<課題の Key>.staff`）。同じ名をセッションのラベル
//!   （`tpm.key`。無ければ役割が TPM の物を `tpm`）から作り、project と合わせて、今居るメンバーに結ぶ。同じ名のセッションが
//!   いくつも居れば（交代の途中）、後から来た方。ただし送り手は、記録にセッションの id が在れば、それで結ぶ（交代の前に送った
//!   物を、後のメンバーの物にしない）。
//! - **親子**は、起こした線でなく、今の受け持ちで結ぶ（課題のメンバーは project の TPM に、課題の中のほかのメンバーは、課題の
//!   メンバーに）。起こした側が交代して居なくなっても、つながりが切れない。組織の段の設定が在れば、ほかの project の TPM を
//!   Director に結び、Director と Auditor に CEO から見た段を付ける（[`crate::org`]）。
//! - **待ち**は、メンバーが自分で言う、今していることか待っている物の字（castlist が、セッションごとに最後の 1 つを持つ）。**止まって
//!   いる時間**は、最後に道具を呼んだ時刻と、待ちを替えた時刻の、新しい方から数える（[`still`]）。
//! - **返事待ち**は、課題の一覧と同じ期間・同じ計算（[`crate::tasks::summarize`]）。メンバーの居る課題だけを返す。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::graph::ci::Ci;
use crate::graph::lanes::{Place, Row};
use crate::messages::{Message, WAITING};
use crate::org::{Org, Tier};
use crate::pages::Page;
use crate::routes::Route;
use crate::section::Section;
use crate::tasks::{Answerer, Left, Status, folder_name, line, summarize};

/// 流れに出すメッセージの数と、片付いた物の数。
const FLOW: usize = 80;
const DONE: usize = 60;

/// TPM の宛先の名と、役割の名。
const TPM: &str = "tpm";
/// Auditor の役割の名。
const AUDITOR: &str = "auditor";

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
    /// 課題の Key。課題をまたぐ役割には無い。
    pub task: Option<String>,
    /// メッセージの宛先の名。
    pub address: Option<String>,
    /// 今の受け持ちの上のメンバーの id。
    pub lead: Option<String>,
    /// CEO から見た段（組織の段の設定が在る時の、Director と Auditor だけ）。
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
    /// Product Manager が手を動かすのを待っている。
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
    /// 今居るメンバーに結べた、頼んだ者と答える者の id。Product Manager と、宛先の project の分からない・その project の TPM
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
    /// Product Manager の返事を待つ物（古い順）。
    pub waiting: Vec<Page>,
    /// レビューのメンバーの返事を待つ物（古い順）。
    pub reviews: Vec<Page>,
    /// TPM メンバーの返事を待つ物（レビューの「直すべき」を上げた物。古い順）。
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
}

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
        work: source.work.map(|(work, cut)| done(work, cut)),
    }
}

/// 今居るメンバーの課題の Key。
pub fn tasks_of(here: &[Present]) -> Vec<String> {
    let mut keys: Vec<String> = here.iter().filter_map(|one| task_of(&one.row)).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

fn task_of(row: &Row) -> Option<String> {
    match row.place() {
        Place::Lane(key) => Some(key),
        Place::Axis | Place::Unplaced => None,
    }
}

fn members(here: Vec<Present>, now: i64, org: &Org) -> Vec<Member> {
    // 上に立つ project の folder（ラベルの path のまま比べる。記録の project の名では、段の切れ目が分からない）。
    let folders: Vec<&str> = here
        .iter()
        .filter_map(|one| one.row.labels.get("tpm.project").map(String::as_str))
        .filter(|folder| org.is_director(folder))
        .collect();
    let director = match folders.as_slice() {
        [first, rest @ ..] if rest.iter().all(|folder| folder == first) => Some(folder_name(first)),
        _ => None,
    };
    let mut members: Vec<Member> = here
        .into_iter()
        .filter(|one| one.row.kind != "human")
        .map(|Present { row, wait, active }| {
            let label = |name: &str| row.labels.get(name).filter(|value| !value.is_empty());
            let role = row.role().map(str::to_owned);
            let address = label("tpm.key").cloned();
            Member {
                project: label("tpm.project").map(|folder| folder_name(folder)),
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
    let people = People::new(&members);
    let leads: Vec<Option<String>> = members.iter().map(|member| people.lead(member)).collect();
    for (member, lead) in members.iter_mut().zip(leads) {
        member.lead = lead;
    }
    if org.on() {
        rank(&mut members, director.as_deref());
    }
    members
}

/// 組織の段: 上に立つ project（`project`。記録の project の名。合う project が 1 つに決まらなければ無い）の TPM（来た順で
/// いちばん後の者）を Director にし、ほかの project の TPM の上にする。Auditor は CEO の横に置く。Director の上は無い（自分の
/// project の TPM を自分の下にしない）。
fn rank(members: &mut [Member], project: Option<&str>) {
    let is_tpm = |member: &Member| member.address.as_deref() == Some(TPM);
    let in_director = |member: &Member| project.is_some() && member.project.as_deref() == project;
    let director = members
        .iter()
        .rfind(|member| is_tpm(member) && in_director(member))
        .map(|member| member.id.clone());
    for member in members.iter_mut() {
        if is_tpm(member) && in_director(member) {
            member.tier = Some(Tier::Director);
        } else if is_tpm(member) {
            member.lead.clone_from(&director);
        } else if member.role.as_deref() == Some(AUDITOR) {
            member.tier = Some(Tier::BesideCeo);
            member.lead = None;
        }
    }
}

/// 宛先の名から、今居るメンバーを引く。
struct People(HashMap<(String, String), String>);

impl People {
    /// `members` は、来た順（同じ名なら、後の物が残る）。
    fn new(members: &[Member]) -> Self {
        let named = members.iter().filter_map(|member| {
            let name = (member.project.clone()?, member.address.clone()?);
            Some((name, member.id.clone()))
        });
        Self(named.collect())
    }

    fn find(&self, project: &str, address: &str) -> Option<String> {
        let name = (project.to_owned(), address.to_owned());
        self.0.get(&name).cloned()
    }

    /// 上のメンバー。交代の途中で同じ名のメンバーが 2 人居ても、片方をもう片方の下に置かない。
    fn lead(&self, member: &Member) -> Option<String> {
        let project = member.project.as_deref()?;
        let address = member.address.as_deref();
        if address == Some(TPM) {
            return None;
        }
        let task = member.task.as_deref().filter(|task| address != Some(task));
        let own = task.and_then(|task| self.find(project, task));
        own.or_else(|| self.find(project, TPM))
    }
}

/// 道の端を、今居るメンバー `present` の id に結ぶ（Product Manager と、居ない者は結ばない）。
pub fn tie_routes(routes: &mut [Route], present: &[Member]) {
    let people = People::new(present);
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

fn flow(messages: Messages, since: Option<i64>, left: &Left, present: &[Member], now: i64) -> Flow {
    let people = People::new(present);
    let from = |message: &Message| match &message.sender {
        Some(id) => present.iter().any(|m| m.id == *id).then(|| id.clone()),
        None => people.find(&message.project, &message.from),
    };
    let hop = |message: &Message| Hop {
        project: message.project.clone(),
        id: message.id.clone(),
        task: message.task().map(str::to_owned),
        heading: message.heading.clone(),
        from_id: from(message),
        // ほかの project の TPM メンバーへ送った物は、宛先の project が記録に在る時だけ、その project の TPM メンバーに結ぶ。
        to_id: if message.to_other_tpm() {
            message
                .to_project
                .as_deref()
                .and_then(|p| people.find(p, TPM))
        } else {
            people.find(&message.project, &message.to)
        },
        from: message.from.clone(),
        to: message.to.clone(),
        head: line(message),
        sent_at: message.sent_at,
        waiting: message.state == WAITING,
    };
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
                m.address.as_deref() == Some(TPM)
            } else {
                m.task.as_deref() == Some(key)
            };
            m.project.as_deref() == Some(project) && held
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

/// 番に、今居るメンバーの id を結ぶ。
fn tie(turn: crate::tasks::Turn, project: &str, people: &People) -> Turn {
    let to_id = match turn.answerer {
        Answerer::Pm => None,
        Answerer::Review => people.find(project, &turn.to),
        Answerer::Tpm => people.find(project, TPM),
        Answerer::OtherTpm => turn.to_project.as_deref().and_then(|p| people.find(p, TPM)),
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

fn done(mut work: Vec<Work>, cut: bool) -> Done {
    let count = |kind: &str| work.iter().filter(|row| row.kind == kind).count();
    let (merged, done) = (count("merged"), count("done"));
    let (reviews, incidents) = (count("review"), count("incident"));
    work.retain(|row| row.kind != "incident");
    work.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    work.truncate(DONE);
    Done {
        merged,
        done,
        reviews,
        incidents,
        cut,
        recent: work,
    }
}
