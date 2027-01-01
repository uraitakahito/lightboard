//! `GET /api/tasks`（課題の一覧）と `GET /api/tasks/{key}`（課題 1 つ）の答え。時刻は UNIX のミリ秒。
//!
//! 課題は、project と、記録の Key の点の前の字（[`Message::task`]）の組。Key の無い記録は、班の TPM が Director との道で送った物
//! だけを、送り手で Director の行に組む（[`Message::task`]）。同じ Key でも、project が違えば別の課題（返事の先の id は、project の中の
//! 物）。ほかの project の TPM メンバーの返事（[`is_other_tpm_reply`]）が、頼みと違う project の記録に載る時は、返事の先の頼み
//! （[`is_other_tpm_request`]）の課題にも足す（同じ project の返事は、初めから同じ組に在る）。
use std::collections::HashMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::exchanges::{Close, Exchange, Exchanges, Holder, Span, ball, build};
use crate::messages::{
    ASK_DIRECTOR, INSTRUCT, Message, is_other_tpm_reply, is_other_tpm_request, is_short,
};
use crate::rows::Row as _;

/// 一覧の期間（日）の候補と、初めの物。
pub const DAYS: [i64; 5] = [3, 7, 14, 30, 90];
pub const DEFAULT_DAYS: i64 = 7;

pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tasks {
    /// 読んだ期間の始め。これより前に送った頼みは、数えていない。
    pub from: i64,
    /// 記録が多くて、期間の始めまで読めなかった（`from` は、読めた所）。
    pub partial: bool,
    /// 読んだ記録の数。
    pub read: usize,
    /// 課題（最新の記録の新しい順）。
    pub tasks: Vec<Task>,
}

/// 課題 1 つのまとめ（読んだ期間の中だけ）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub project: String,
    pub key: String,
    pub count: usize,
    pub first: i64,
    pub last: i64,
    /// 最新の記録の見出しと、本文の頭。
    pub heading: String,
    pub head: String,
    pub status: Status,
    /// 球の持ち手の帯。
    pub ball: Vec<Span>,
    /// 答える番（まだ返事の無い頼みのうち、課題のメンバーでない者が答える物。頼みの古い順）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<Turn>,
}

/// 答える番 1 つ: まだ返事の無い頼みの、だれが・だれに・何を待つか。課題のメンバーが受けた頼み（依頼書を受けて仕事をしている）は
/// 番にしない（ふだんの姿で、急ぐ待ちではない）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    /// 頼みの記録の id。
    pub id: String,
    pub heading: String,
    /// 頼んだ者と、受けた者（記録の名）。
    pub from: String,
    pub to: String,
    pub answerer: Answerer,
    /// 頼みを送った時刻。
    pub since: i64,
    /// 宛先の project（ほかの project の TPM メンバーへの頼みで、記録に在る時だけ）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_project: Option<String>,
}

/// 答える者。課題の一覧の持ち手（[`Holder`]）と違い、ほかの project の TPM メンバーを、自分の TPM メンバーと分ける。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answerer {
    /// HUMAN（`ask-human`・前の名 `ask-ceo`・`ask-pm`）。
    Pm,
    /// Staff Engineer メンバー（レビュー）。
    Review,
    /// この project の TPM メンバー。
    Tpm,
    /// ほかの project の TPM メンバー（[`is_other_tpm_request`] のうち、Director への頼みと Director からの指示を除いた物）。
    OtherTpm,
    /// Director（部下の TPM メンバーからの頼み `ask-director`）。Director からの指示（`instruct`）は、受けた TPM メンバーが答える
    /// ので [`Answerer::Tpm`]。
    Director,
}

/// 往復のうち、まだ返事の無い頼みの、答える番（[`Turn`]）。
fn turns(messages: &[Message], built: &Exchanges) -> Vec<Turn> {
    let turn = |exchange: &Exchange| {
        let request = &messages[exchange.request];
        let answerer = if request.heading == ASK_DIRECTOR {
            Answerer::Director
        } else if request.heading == INSTRUCT {
            Answerer::Tpm
        } else if is_other_tpm_request(&request.heading) {
            Answerer::OtherTpm
        } else {
            match exchange.holder {
                Holder::Pm => Answerer::Pm,
                Holder::Staff => Answerer::Review,
                Holder::Tpm => Answerer::Tpm,
                Holder::Member => return None,
            }
        };
        Some(Turn {
            id: request.id.clone(),
            heading: request.heading.clone(),
            from: request.from.clone(),
            to: request.to.clone(),
            answerer,
            since: request.sent_at,
            to_project: request.to_project.clone(),
        })
    };
    built.waiting().filter_map(turn).collect()
}

/// メッセージの記録の project の名。送る側が、folder の path から、こう作る。
pub fn folder_name(folder: &str) -> String {
    folder.replace(|c: char| !c.is_ascii_alphanumeric(), "-")
}

/// 課題のメンバーがみな居なくなった時刻（ミリ秒）。project と、課題の Key ごと。
///
/// 送る側は、いつも片付けの終わり（`end`）を送って閉じるとは限らない。セッションの記録（castlist）と照らして、もう誰も居ない
/// 課題を、返事待ちから外すのに使う。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Left(HashMap<(String, String), i64>);

impl Left {
    /// `sessions` は、セッションごとの、project の folder・メンバーの Key・終わった時刻（終わったと言えなければ無い）。
    pub fn new<'a>(sessions: impl IntoIterator<Item = (&'a str, &'a str, Option<i64>)>) -> Self {
        // 1 人でも居れば、その Key は `None`。
        let mut last: HashMap<(String, String), Option<i64>> = HashMap::new();
        for (folder, key, left) in sessions {
            let name = (folder_name(folder), key.to_owned());
            let last = last.entry(name).or_insert(left);
            *last = last.zip(left).map(|(a, b)| a.max(b));
        }
        let gone = last.into_iter();
        Self(gone.filter_map(|(name, at)| Some((name, at?))).collect())
    }

    fn at(&self, project: &str, key: &str) -> Option<i64> {
        self.0.get(&(project.to_owned(), key.to_owned())).copied()
    }
}

/// 課題の今の様子。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// 返事待ち。
    Waiting(Waiting),
    /// 片付けの終わり（`end`）が在るか、メンバーが居なくなって頼みが終わり、返事待ちが無い。
    Done,
    /// 次の依頼待ち。
    Idle,
}

/// 返事待ち。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// 球の持ち手（いくつも在れば、[`Holder`] の並びの前の者）。
    pub holder: Holder,
    /// その者への、いちばん古い返事待ちの頼みの時刻。
    pub since: i64,
    /// 返事待ちの頼みの数（どの持ち手の分も）。
    pub count: usize,
}

impl Status {
    /// 記録と、その往復から決める。
    pub fn of(messages: &[Message], built: &Exchanges) -> Self {
        let Some(holder) = built.waiting().map(|e| e.holder).min() else {
            let left = |e: &Exchange| matches!(e.close, Close::Left(_));
            let ended = messages.iter().any(|m| m.heading == "end");
            return if ended || built.exchanges.iter().any(left) {
                Self::Done
            } else {
                Self::Idle
            };
        };
        let own = built.waiting().filter(|e| e.holder == holder);
        Self::Waiting(Waiting {
            holder,
            since: own
                .map(|e| messages[e.request].sent_at)
                .min()
                .unwrap_or_default(),
            count: built.waiting().count(),
        })
    }

    /// 返事待ちの、球の持ち手。
    pub fn holder(&self) -> Option<Holder> {
        match self {
            Self::Waiting(waiting) => Some(waiting.holder),
            Self::Done | Self::Idle => None,
        }
    }
}

/// 記録（どの順でもよい）を、課題ごとにまとめる（最新の記録の新しい順）。課題の Key の形でない記録は数えない。`replies` は、
/// `messages` の外の、ほかの project の TPM メンバーの返事（頼みの課題に足すだけで、それだけでは課題にしない）。`since` は、送る側が
/// 返事の先を付け始めた時刻。
pub fn summarize(
    messages: Vec<Message>,
    replies: &[Message],
    since: Option<i64>,
    left: &Left,
) -> Vec<Task> {
    let replies = other_tpm_replies(messages.iter().chain(replies));
    let mut groups: HashMap<(String, String), Vec<Message>> = HashMap::new();
    for message in messages {
        if let Some(task) = message.task() {
            let name = (message.project.clone(), task.to_owned());
            groups.entry(name).or_default().push(message);
        }
    }
    let mut tasks: Vec<Task> = groups
        .into_iter()
        .filter_map(|((project, key), mut messages)| {
            add_other_tpm_replies(&mut messages, &replies);
            order(&mut messages);
            let built = build(&messages, since, left.at(&project, &key));
            let (first, last) = (messages.first()?, messages.last()?);
            Some(Task {
                count: messages.len(),
                first: first.sent_at,
                last: last.sent_at,
                heading: last.heading.clone(),
                head: line(last),
                status: Status::of(&messages, &built),
                ball: ball(&messages, &built.exchanges),
                turns: turns(&messages, &built),
                project,
                key,
            })
        })
        .collect();
    tasks.sort_by(|a, b| {
        let newer = b.last.cmp(&a.last);
        newer.then_with(|| (&a.key, &a.project).cmp(&(&b.key, &b.project)))
    });
    tasks
}

/// 記録のうち、ほかの project の TPM メンバーの返事（返事の先の付いた [`is_other_tpm_reply`] の物）。
fn other_tpm_replies<'a>(messages: impl Iterator<Item = &'a Message>) -> Vec<Message> {
    let reply = |m: &&Message| is_other_tpm_reply(&m.heading) && m.reply_to.is_some();
    messages.filter(reply).cloned().collect()
}

/// 返事（[`other_tpm_replies`]）のうち、`messages` の中の、ほかの project の TPM メンバーへの頼み（[`is_other_tpm_request`]）への物を、
/// `messages` に足す。返事の先の id は、頼みの project の中の物なので、頼みと違う project の返事だけを見る（同じ project の返事は、
/// 初めから同じ記録に在る）。
fn add_other_tpm_replies(messages: &mut Vec<Message>, replies: &[Message]) {
    let asked = |reply: &&Message| {
        let to = reply.reply_to.as_deref();
        let ask = |m: &Message| is_other_tpm_request(&m.heading) && Some(m.id.as_str()) == to;
        messages
            .iter()
            .any(|m| ask(m) && m.project != reply.project)
    };
    let found: Vec<Message> = replies.iter().filter(asked).cloned().collect();
    messages.extend(found);
}

/// 送った時刻の順（同じ時刻は id の順）に並べ、同じ記録は 1 つにする。
fn order(messages: &mut Vec<Message>) {
    let place = |m: &Message| (m.sent_at, m.id.clone(), m.project.clone());
    messages.sort_by_cached_key(place);
    messages.dedup_by(|a, b| a.name() == b.name());
}

/// 課題 1 つのやりとり。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thread {
    pub key: String,
    /// この答えの project。
    pub project: String,
    /// この Key の記録の在る project（この答えの物も）。
    pub projects: Vec<String>,
    /// 記録（送った時刻の順）。[`Exchanges`] の番は、この並びの番。ほかの project の TPM メンバーの返事も入る（`project` は、返した
    /// 側の物）。
    pub messages: Vec<Message>,
    #[serde(flatten)]
    pub built: Exchanges,
    pub status: Status,
    pub ball: Vec<Span>,
    /// 記録を読み切れていない（多い・続きが読めない）。古い方が無い。
    pub partial: bool,
    /// メンバーの Key を引き切れていない（候補に入らない古い課題）。メンバーの記録が漏れているかもしれない。
    pub unsure: bool,
}

impl Thread {
    /// 記録（1 つの Key の物。どの順でもよい）から、読み切れた物として組む。いくつもの project の記録が在る時は、名指した
    /// `project`（無ければ、最新の記録の在る project）を出す。出す記録が無ければ無い。`replies` は、ほかの project の TPM メンバーの
    /// 返事（出す project を決めた後に、頼みへの物だけを足す）。
    pub fn new(
        key: &str,
        project: Option<&str>,
        mut messages: Vec<Message>,
        replies: &[Message],
        since: Option<i64>,
        left: &Left,
    ) -> Option<Self> {
        let replies = other_tpm_replies(messages.iter().chain(replies));
        order(&mut messages);
        let wanted = |m: &&Message| project.is_none_or(|project| m.project == project);
        let project = messages.iter().rfind(wanted)?.project.clone();
        let mut projects: Vec<String> = messages.iter().map(|m| m.project.clone()).collect();
        projects.sort_unstable();
        projects.dedup();
        messages.retain(|m| m.project == project);
        add_other_tpm_replies(&mut messages, &replies);
        order(&mut messages);
        let built = build(&messages, since, left.at(&project, key));
        Some(Self {
            key: key.to_owned(),
            project,
            projects,
            status: Status::of(&messages, &built),
            ball: ball(&messages, &built.exchanges),
            built,
            messages,
            partial: false,
            unsure: false,
        })
    }
}

/// project の名に共通の頭（`-` の所まで）。`-` で始まる名は、folder の path から作った物で、頭がみな同じで長い。
pub fn shared_head<'a>(names: &[&'a str]) -> &'a str {
    let mut names = names.iter().filter(|name| name.starts_with('-'));
    let (Some(first), Some(_)) = (names.next(), names.clone().next()) else {
        return "";
    };
    let ends = first.match_indices('-').map(|(at, _)| at + 1);
    let mut heads = ends.map(|end| &first[..end]).rev();
    let fits = |head: &&str| {
        names
            .clone()
            .all(|name| name.starts_with(head) && name != head)
    };
    heads.find(fits).unwrap_or_default()
}

/// 1 行にした本文の、字の数。
const LINE_CHARS: usize = 120;

/// 本文から、頭の見出しの【…】を外した物。
pub fn body(message: &Message) -> &str {
    let marked = format!("【{}】", message.heading);
    let body = message.text.strip_prefix(&marked);
    body.unwrap_or(&message.text).trim()
}

/// 行に出す本文: 中の link（`limit` 個まで）と、1 行にした頭。頭に在る link の名は、2 度書かない。
pub fn gist(message: &Message, limit: usize) -> (Vec<Chip>, String) {
    parted(message, limit, line(message))
}

/// [`gist`] と同じ。ただし短い本文は、改行のまま、みな出す。
pub fn brief(message: &Message, limit: usize) -> (Vec<Chip>, String) {
    let text = shortened(body(message));
    let text = if is_short(&text) { text } else { line(message) };
    parted(message, limit, text)
}

fn parted(message: &Message, limit: usize, text: String) -> (Vec<Chip>, String) {
    let mut chips = chips(&message.text);
    chips.truncate(limit);
    let mut rest = text.as_str();
    for chip in &chips {
        let after = rest.strip_prefix(&chip.label);
        // `repo#4` は、`repo#40` の頭ではない。
        let after = after.filter(|after| !after.starts_with(|c: char| c.is_ascii_alphanumeric()));
        rest = after.map_or(rest, str::trim_start);
    }
    let rest = rest.to_owned();
    (chips, rest)
}

/// 本文を 1 行にした頭（見出しの【…】を外す。URL は長いので、[`chips`] の短い名か、無ければ host の名に替える）。
pub fn line(message: &Message) -> String {
    let short = shortened(body(message));
    let body = short.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = body.chars();
    let mut line: String = chars.by_ref().take(LINE_CHARS).collect();
    if chars.next().is_some() {
        line.push('…');
    }
    line
}

/// 中の URL を、短い名に替えた字。
fn shortened(text: &str) -> String {
    let mut short = String::new();
    let mut from = 0;
    for url in urls(text) {
        short.push_str(&text[from..url.start]);
        from = url.end;
        let url = &text[url];
        short.push_str(&chip_label(url).unwrap_or_else(|| host_label(url)));
    }
    short.push_str(&text[from..]);
    short
}

/// 本文の中の、短い名にした link。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub label: String,
    pub href: String,
}

/// 本文の中の URL のうち、置き場のページ（`…/<種類>-<番号>.html` → `<種類>-<番号>`）と PR（`…/<repo>/pull/<番号>` → `<repo>#<番号>`）を、
/// 出た順に拾う。同じ名は 1 度だけ。
pub fn chips(text: &str) -> Vec<Chip> {
    let mut out: Vec<Chip> = Vec::new();
    for url in urls(text) {
        let url = &text[url];
        if let Some(label) = chip_label(url)
            && out.iter().all(|chip| chip.label != label)
        {
            out.push(Chip {
                label,
                href: url.to_owned(),
            });
        }
    }
    out
}

/// 本文の中の URL の範囲。日本語は URL の後に空白を置かないことが多いので、ASCII でない字の前で切る。後ろに続く ASCII の記号
/// （括弧・句読点・引用符）も、URL に入れない。
fn urls(text: &str) -> impl Iterator<Item = Range<usize>> {
    let ends = |c: char| c.is_whitespace() || !c.is_ascii() || "<>\"`".contains(c);
    let starts = text.match_indices("http").map(|(at, _)| at);
    let mut done = 0;
    starts.filter_map(move |start| {
        let tail = &text[start..];
        let url = &tail[..tail.find(ends).unwrap_or(tail.len())];
        let url = url.trim_end_matches([')', ']', ',', '.', ';', ':', '\'']);
        let host = url
            .strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"))?;
        // URL の中の URL（引数など）は、外の物の一部。
        if start < done || host.is_empty() {
            return None;
        }
        done = start + url.len();
        Some(start..done)
    })
}

/// 名の無い URL の、短い名（`example.com/…`）。
fn host_label(url: &str) -> String {
    let (_, rest) = url.split_once("://").unwrap_or(("", url));
    match rest.find(['/', '?', '#']) {
        Some(end) if end + 1 < rest.len() => format!("{}/…", &rest[..end]),
        end => rest[..end.unwrap_or(rest.len())].to_owned(),
    }
}

/// 置き場のページか PR の URL の、短い名。
pub(crate) fn chip_label(url: &str) -> Option<String> {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let path = url.split(['?', '#']).next()?;
    let last = path.rsplit('/').next()?;
    if let Some(name) = last.strip_suffix(".html") {
        let (kind, n) = name.rsplit_once('-')?;
        let named = !kind.is_empty() && kind.bytes().all(|b| b.is_ascii_lowercase());
        return (named && digits(n)).then(|| name.to_owned());
    }
    // PR の中の画面（`/pull/4/files` など）も、その PR の名にする。
    let (repo, rest) = path.split_once("/pull/")?;
    let n = rest.split('/').next().filter(|n| digits(n))?;
    let repo = repo.rsplit('/').next()?;
    Some(format!("{repo}#{n}"))
}
