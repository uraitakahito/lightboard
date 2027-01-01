//! `GET /api/messages` の答え: メッセージの記録の一覧（message-records が持つ物。新しい順）。時刻は UNIX のミリ秒。
use serde::{Deserialize, Serialize};

use crate::clock;
use crate::find::hits;
use crate::rows::{Batch, Row};
use crate::screen::is_task_key;
use crate::section::Section;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Messages {
    pub messages: Vec<Message>,
    /// 続きの印（次の問いの `at`）。無ければ、これで終わり。
    pub next: Option<String>,
    /// 絞り込みの候補。続きを聞いた答えには無い（初めの答えの物を使う）。
    pub counts: Option<Section<Counts>>,
}

/// 絞り込みの候補と、その記録の数。数は、絞りに関わらず置き場の全部。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub states: Vec<Count>,
    pub projects: Vec<Count>,
}

impl Counts {
    /// まだ届いていない物の数。
    pub fn waiting(&self) -> i64 {
        let waiting = self.states.iter().find(|c| c.value == WAITING);
        waiting.map_or(0, |c| c.count)
    }
}

/// まだ届いていない事を表す、状態の字。
pub const WAITING: &str = "waiting";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub value: String,
    pub count: i64,
}

/// メッセージ 1 件。`project` と `id` の組で 1 つに決まる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub project: String,
    pub id: String,
    /// Key を書かずに置いた記録には無い。
    pub key: Option<String>,
    pub heading: String,
    pub from: String,
    pub to: String,
    pub text: String,
    /// 送り手が書いた、送った時刻。
    pub sent_at: i64,
    /// `waiting`・`delivered`・`undeliverable`・`expired`・`carried`（message-records の決まり）。
    pub state: String,
    pub delivered_at: Option<i64>,
    /// どの時に渡したか（送り手の道具が書いた名）。
    pub via: Option<String>,
    /// 受け手に渡した回数。
    pub deliveries: Option<i32>,
    /// 返事なら、その相手の id。
    pub reply_to: Option<String>,
    /// 宛先の project の名（ほかの project の TPM メンバーへ送った物だけ。pagetray 4.1.0 から。前の記録と前の版の pagetray には無い）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_project: Option<String>,
    /// 道の欄（pagetray 4.2.0 から。前の記録と前の版の pagetray には無い）: 道の id（道を開いた頼みの id）・元の頼みの id
    /// （名指した・命令が選んだ時だけ）・道への入り方（`opened`・`reply`・`named`・`picked`・`outside`）・TPM が HUMAN
    /// に伝えた時刻（HUMAN への問い `ask-human`・`ask-ceo`・`ask-pm` の行だけ）・HUMAN が答えた時刻の見立て（`answer` の行だけ）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relayed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm_input_at: Option<i64>,
    /// 送ったセッションの id（置き場が、送る時に確かめた物）。確かめずに置いた記録には無い。
    pub sender: Option<String>,
    pub updated_at: i64,
}

/// TPM メンバーが、ほかの project の TPM メンバーへ送る見出し（roster の `roster other-tpm`）。頼みと、返事か知らせ。記録は送った
/// 側の project に載り、送り手も受け手も `tpm` と書かれる（宛先の project は、pagetray 4.1.0 からの記録にだけ `to_project` で載る）。Key は、送る時に課題の Key を付けた
/// 物はその Key、付けなければ `tpm`（その project の TPM メンバーの行にまとまる）。
pub const ASK_OTHER_TPM: &str = "ask-other-tpm";
pub const NOTIFY_OTHER_TPM: &str = "notify-other-tpm";

/// Director（上に立つ project の TPM の席）と、ほかの project の TPM メンバーの間の見出し（roster が other-tpm から分けた物）。
/// どれも、ほかの project の TPM メンバーへ送った物と同じく読む（宛先は `to_project`）。上へ: [`ASK_DIRECTOR`]（頼み。答えは
/// [`DIRECTOR_NOTIFY`]）・[`REPORT_DIRECTOR`]（[`INSTRUCT`] への答えか知らせ）。下へ: [`INSTRUCT`]（指示か問い。答えは
/// [`REPORT_DIRECTOR`]）・[`DIRECTOR_NOTIFY`]（[`ASK_DIRECTOR`] への答えか知らせ）。
pub const ASK_DIRECTOR: &str = "ask-director";
pub const DIRECTOR_NOTIFY: &str = "director-notify";
pub const INSTRUCT: &str = "instruct";
pub const REPORT_DIRECTOR: &str = "report-director";

/// ほかの project の TPM メンバーへの頼み（返事を待つ物: [`ASK_OTHER_TPM`]・[`ASK_DIRECTOR`]・[`INSTRUCT`]）か。
pub fn is_other_tpm_request(heading: &str) -> bool {
    matches!(heading, ASK_OTHER_TPM | ASK_DIRECTOR | INSTRUCT)
}

/// ほかの project の TPM メンバーの返事か知らせ（[`NOTIFY_OTHER_TPM`]・[`DIRECTOR_NOTIFY`]・[`REPORT_DIRECTOR`]）か。
pub fn is_other_tpm_reply(heading: &str) -> bool {
    matches!(
        heading,
        NOTIFY_OTHER_TPM | DIRECTOR_NOTIFY | REPORT_DIRECTOR
    )
}

/// 返事か知らせの見出しのみな（返した側の project の記録に載るので、server が見出しごとに読む）。
pub const OTHER_TPM_REPLIES: [&str; 3] = [NOTIFY_OTHER_TPM, DIRECTOR_NOTIFY, REPORT_DIRECTOR];

/// HUMAN（利用者）への問いの見出し。roster は、利用者の呼び名を HUMAN に替えてから、新しい問いを [`ASK_HUMAN`] で書く。
/// 前の記録には、前の名の見出し [`ASK_CEO`]（前の命令 `roster ask ceo`）と、その前の [`ASK_PM`]（`roster ask pm`）が残るので、
/// どれも同じ問いとして読む（[`is_ask_pm`]）。
pub const ASK_PM: &str = "ask-pm";
pub const ASK_CEO: &str = "ask-ceo";
pub const ASK_HUMAN: &str = "ask-human";

/// HUMAN への問いの見出し（[`ASK_HUMAN`]・[`ASK_CEO`]・[`ASK_PM`]）か。
pub fn is_ask_pm(heading: &str) -> bool {
    heading == ASK_HUMAN || heading == ASK_CEO || heading == ASK_PM
}

/// ほかの project の TPM メンバーへ送る見出し（頼み [`is_other_tpm_request`] か、返事か知らせ [`is_other_tpm_reply`]）か。
pub fn is_to_other_tpm(heading: &str) -> bool {
    is_other_tpm_request(heading) || is_other_tpm_reply(heading)
}

impl Message {
    /// 課題の Key。Key が在れば、その課題の Key（[`task_of`]）。Key の無い記録は、班の TPM が Director との道で送った物
    /// （[`is_team_tpm_route`]）だけを Director の行（[`DIRECTOR_ROW`]）にし、ほかは無い。
    pub fn task(&self) -> Option<&str> {
        match self.key.as_deref() {
            Some(key) => task_of(key),
            None => is_team_tpm_route(self).then_some(DIRECTOR_ROW),
        }
    }

    /// ほかの project の TPM メンバーへ送った物か（[`is_to_other_tpm`]）。
    pub fn to_other_tpm(&self) -> bool {
        is_to_other_tpm(&self.heading)
    }

    /// 渡し直した数。
    pub fn again(&self) -> i32 {
        (self.deliveries.unwrap_or_default() - 1).max(0)
    }
}

impl Row for Message {
    fn name(&self) -> (&str, &str) {
        (&self.project, &self.id)
    }
}

impl Batch for Messages {
    type Row = Message;

    fn rows(&self) -> &[Message] {
        &self.messages
    }

    fn next(&self) -> Option<&str> {
        self.next.as_deref()
    }
}

/// 記録が置かれた・書き足された知らせの中身（message-records の記録そのもの）の、後から替わる欄。
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    project: String,
    id: String,
    state: String,
    delivered_at: Option<String>,
    via: Option<String>,
    deliveries: Option<i32>,
    updated_at: String,
}

impl Change {
    /// 読んである行に写す（その行が無いか、行の方が新しければ、何もしない）。
    pub fn apply(&self, rows: &mut [Message]) {
        let Some(updated_at) = clock::parse(&self.updated_at) else {
            return;
        };
        let row = rows
            .iter_mut()
            .find(|row| row.id == self.id && row.project == self.project);
        if let Some(row) = row.filter(|row| row.updated_at < updated_at) {
            row.state.clone_from(&self.state);
            row.delivered_at = self.delivered_at.as_deref().and_then(clock::parse);
            row.via.clone_from(&self.via);
            row.deliveries = self.deliveries;
            row.updated_at = updated_at;
        }
    }
}

/// 記録の Key（`t-9.staff`）の、課題の Key（点の前の `t-9`）。課題の Key の形でなければ無い。組織の中の班の TPM メンバーの行の
/// Key（`tpm/<班>`）は、Director の行（`director`）にまとめる。ただし、置き場は Key に `/` を受けないので、班の TPM が送った
/// 本物の記録には Key が無い（roster が写す時に外す）。その記録は、送り手で Director の行に組む（[`Message::task`]・
/// [`is_team_tpm_route`]）。Key `tpm/<班>` の道は、Key の載った記録が来た時のために残す。
pub fn task_of(key: &str) -> Option<&str> {
    let task = key.split('.').next()?;
    if is_team_tpm(task) {
        return Some(DIRECTOR_ROW);
    }
    is_task_key(task).then_some(task)
}

/// 班の TPM が Director との道で送った、Key の無い記録か: 見出しが [`ASK_DIRECTOR`]・[`REPORT_DIRECTOR`] で、送り手が班の TPM
/// （[`is_team_tpm`]）。班の TPM は Director との道の物を自分の Key（`tpm/<班>`）で送るが、置き場が Key に `/` を受けないので、
/// 記録には Key が無い。Director の側（Key `director`）の [`INSTRUCT`]・[`DIRECTOR_NOTIFY`] と同じ組に入れて、返事で頼みを閉じる
/// （班のメンバーへの物は、メンバーの課題の Key で送る）。
pub fn is_team_tpm_route(message: &Message) -> bool {
    let route = matches!(message.heading.as_str(), ASK_DIRECTOR | REPORT_DIRECTOR);
    message.key.is_none() && route && is_team_tpm(&message.from)
}

/// 組織の中の Director の名簿の Key で、Director との道の行の Key（[`task_of`]）。
pub const DIRECTOR_ROW: &str = "director";

/// 組織の中の班の TPM メンバーの名簿の Key（`tpm/<班>`。roster の t-wr54）か。
pub fn is_team_tpm(name: &str) -> bool {
    name.strip_prefix("tpm/")
        .is_some_and(|team| !team.is_empty())
}

/// 本文をそのまま出す長さ（字の数と行の数）と、長い本文の頭として見せる字の数。
const TEXT_CHARS: usize = 200;
const TEXT_LINES: usize = 5;
const HEAD_CHARS: usize = 120;

/// 探す字の前に見せる字の数（探す字が、頭より後ろに在る時）。
const BEFORE: usize = 40;

/// そのまま出せる長さか。
pub fn is_short(text: &str) -> bool {
    text.chars().count() <= TEXT_CHARS && text.lines().count() <= TEXT_LINES
}

/// 長い本文の頭（改行は空白にする）。探す字が頭に無くて後ろに在れば、その周り。そのまま出せる長さなら無い。
pub fn head_of(text: &str, needle: &str) -> Option<String> {
    if is_short(text) {
        return None;
    }
    let line = text.lines().collect::<Vec<_>>().join(" ");
    // 探す字の始まりと終わりが、何字目か。
    let hit = hits(&line, needle).next().map(|hit| {
        let from = line[..hit.start].chars().count();
        (from, from + line[hit].chars().count())
    });
    let skip = match hit {
        Some((from, to)) if to > HEAD_CHARS => from.saturating_sub(BEFORE),
        _ => 0,
    };
    let mut rest = line.chars().skip(skip);
    let mut head: String = rest.by_ref().take(HEAD_CHARS).collect();
    if skip > 0 {
        head.insert(0, '…');
    }
    if rest.next().is_some() {
        head.push('…');
    }
    Some(head)
}
