//! 往復を作る（課題の一覧と、課題 1 つの画面の元。callboard の計算を写した物）。
//!
//! メッセージの記録を、頼みから返事までの往復と、片道の知らせに分ける。
//!
//! - **頼み**は、見出しが `brief`・`dismiss` か、`ask-` で始まる物。ほかの見出しは片道の知らせ（知らない見出しも片道。送る側が
//!   見出しを足しても、ここは壊れない）。
//! - **返事**は、記録の返事の先（`replyTo`）でつながる。頼みを閉じるのは、次の 3 つと、下の「返事の先の無い返し」「居なくなったメンバー」:
//!   1. 返事の先がその頼みを指す、いちばん早い記録（見出しは問わない。前の依頼書を取り消す `brief` のように、頼みが頼みを閉じる
//!      こともある）。
//!   2. `dismiss`: そのセッションへの、まだ返事の無い `brief` をみな（取り消した）。
//!   3. `end`: そのセッションが送った・受けた、まだ返事の無い頼みをみな（返事なしで終わった）。
//! - **返事の先の無い返し**: 送る側は、返事の先を付けずに応えることがある。そのまま数えると、済んだ頼みがいつまでも返事待ちに残るので、
//!   残った頼みのうち、次の 2 つは済んだと見る。後から返事の先の付いた返事が来れば、それが返事になる。
//!   1. 相談（`ask-tpm`・`ask-devops`・`ask-lead`）: 受け手から返事の先の無い記録が来て、頼んだ側が、その [`QUIET`] より後も記録を
//!      送っている（待たずに進んでいる。[`Close::MovedOn`]）。返事でない知らせも同じ形で残り、記録からは見分けられないので、
//!      その記録だけでは済んだと見ず、返事だとも言わない。`ask-human`（前の名 `ask-ceo`・`ask-pm`）と `ask-review` は、返事の先が必ず付くので推さない。
//!   2. `brief`: 同じ受け手への後の `brief` に、`done` が返っている（[`Close::Settled`]）。
//! - **居なくなったメンバー**: 課題のメンバーのセッションがみな終わっていれば、その前の頼みは、もう誰も待っていない
//!   （[`Close::Left`]）。HUMAN への問い（`ask-human`・前の名 `ask-ceo`・`ask-pm`）だけは、残す（環境が落ちただけの時に、答えを待つ問いを隠さない）。
//! - **古い記録**: 送る側が返事の先を付け始めた時刻（設定 `LIGHTBOARD_EXCHANGES_SINCE`）より前に送った頼みは、返事の先でつながった
//!   時だけ往復にし、ほかは片道として出す。見出しで往復を推すことはしない（うその待ち・うその往復を出さない）。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::messages::{INSTRUCT, Message, is_ask_pm, is_team_tpm};

/// 返事の先の無い返しの後、頼んだ側がこれより長く続けていれば、相談は済んだと見る（ミリ秒）。短いと、「回した」だけの返しや、
/// 関わりの無い知らせで済んだと見て、まだ待っている問いを隠してしまう。
const QUIET: i64 = 60 * 60 * 1000;

/// 往復の間、球を持つ者（頼みの受け手）。並びは、重なった時にどれを出すかの順。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Holder {
    /// HUMAN（`ask-human`・前の名 `ask-ceo`・`ask-pm`。受け手は TPM メンバーでも、答えるのは HUMAN）。
    Pm,
    /// Staff Engineer メンバー（受け手の名が `.staff` で終わる）。
    Staff,
    /// TPM メンバー（受け手の名が `tpm`。組織の中では、班の TPM の `tpm/<班>` と Director の `director` も）。
    Tpm,
    /// 課題のメンバー（そのほか）。
    Member,
}

impl Holder {
    pub const ALL: [Self; 4] = [Self::Pm, Self::Staff, Self::Tpm, Self::Member];

    fn of(request: &Message) -> Self {
        if is_ask_pm(&request.heading) {
            Self::Pm
        } else if request.to == "tpm" || request.to == "director" || is_team_tpm(&request.to) {
            Self::Tpm
        } else if request.to.ends_with(".staff") {
            Self::Staff
        } else {
            Self::Member
        }
    }
}

/// 往復の閉じ方（数は、閉じた記録の、渡した並びの中の番）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Close {
    /// 返事が来た。
    Replied(usize),
    /// `dismiss` が取り消した。
    Cancelled(usize),
    /// `end` で、返事なしで終わった。
    Ended(usize),
    /// 返事の先は無いが、この記録（後の依頼書の成果）で済んだと見る。
    Settled(usize),
    /// 頼んだ側が、返事を待たずに進んでいる。どれが返事だったかは分からない（値は、受け手から次の記録が来た時刻。ミリ秒）。
    MovedOn(i64),
    /// 課題のメンバーが居なくなって、返事なしで終わった（値は、その時刻。ミリ秒）。
    Left(i64),
    /// まだ返事が無い。
    Waiting,
}

/// 往復 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchange {
    /// 頼みの番。
    pub request: usize,
    pub close: Close,
    pub holder: Holder,
}

impl Exchange {
    /// 閉じた記録の番（まだ返事が無いか、記録の無いまま終わったなら無い）。
    pub fn closed_by(&self) -> Option<usize> {
        match self.close {
            Close::Replied(n) | Close::Cancelled(n) | Close::Ended(n) | Close::Settled(n) => {
                Some(n)
            }
            Close::MovedOn(_) | Close::Left(_) | Close::Waiting => None,
        }
    }

    /// 閉じた時刻（まだ返事が無ければ無い）。`messages` は、往復を作った並び。
    pub fn closed_at(&self, messages: &[Message]) -> Option<i64> {
        match self.close {
            Close::MovedOn(at) | Close::Left(at) => Some(at),
            _ => self.closed_by().map(|n| messages[n].sent_at),
        }
    }
}

/// 記録を、往復と片道に分けた物。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exchanges {
    /// 往復（頼みの送った時刻の順）。
    pub exchanges: Vec<Exchange>,
    /// 片道の知らせの番（送った時刻の順）。返事として往復に入った記録は入らない。
    pub singles: Vec<usize>,
    /// 返事の見出しなのに、どの頼みにもつながらなかった記録の数（古い記録）。
    pub unlinked: usize,
}

impl Exchanges {
    /// 返事待ちの往復。
    pub fn waiting(&self) -> impl Iterator<Item = &Exchange> {
        self.exchanges.iter().filter(|e| e.close == Close::Waiting)
    }
}

/// 頼みの見出しか。
fn is_request(heading: &str) -> bool {
    heading == "brief" || heading == "dismiss" || heading.starts_with("ask-") || heading == INSTRUCT
}

/// 返事の見出しか（送る側が、返事の先を必ず付ける見出し）。
fn is_reply(heading: &str) -> bool {
    matches!(heading, "done" | "end" | "review" | "answer")
}

/// 記録（送った時刻の順に並べた、1 つの課題の物。ほかの project の TPM メンバーの返事も入る）を、往復と片道に分ける。返事の先は
/// id だけで引く（記録の id は、roster が UUID で振るので、project をまたいでも重ならない）。`since` は、送る側が返事の先を付け始めた
/// 時刻、`left` は、課題のメンバーがみな居なくなった時刻（ミリ秒）。
pub fn build(messages: &[Message], since: Option<i64>, left: Option<i64>) -> Exchanges {
    let places: HashMap<&str, usize> = messages
        .iter()
        .enumerate()
        .map(|(n, message)| (message.id.as_str(), n))
        .collect();
    // 頼みごとの、いちばん早い返事。
    let mut close = vec![Close::Waiting; messages.len()];
    // 返事として、頼みの往復に入った記録（頼みでもある記録は、自分の往復も持つので、片道からだけ外す）。
    let mut answered = vec![false; messages.len()];
    for (n, message) in messages.iter().enumerate() {
        let parent = message.reply_to.as_deref().and_then(|id| places.get(id));
        if let Some(&parent) = parent
            && parent != n
            && is_request(&messages[parent].heading)
        {
            answered[n] = true;
            if close[parent] == Close::Waiting {
                close[parent] = Close::Replied(n);
            }
        }
    }
    // dismiss と end は、返事の無いまま残った頼みを閉じる（時刻の順に見るので、先に来た方が閉じる）。
    for (n, message) in messages.iter().enumerate() {
        let closes: fn(&Message, &Message) -> bool = match message.heading.as_str() {
            "dismiss" => |end, asked| asked.heading == "brief" && asked.to == end.to,
            "end" => |end, asked| asked.from == end.from || asked.to == end.from,
            _ => continue,
        };
        for (asked, close) in messages[..n].iter().zip(&mut close) {
            if *close == Close::Waiting && is_request(&asked.heading) && closes(message, asked) {
                *close = if message.heading == "dismiss" {
                    Close::Cancelled(n)
                } else {
                    Close::Ended(n)
                };
            }
        }
    }
    for n in 0..messages.len() {
        if close[n] == Close::Waiting {
            close[n] = settled(messages, &close, n)
                .or_else(|| {
                    let left = left.filter(|left| messages[n].sent_at <= *left)?;
                    (!is_ask_pm(&messages[n].heading)).then_some(Close::Left(left))
                })
                .unwrap_or(Close::Waiting);
        }
    }
    let mut out = Exchanges::default();
    for (n, message) in messages.iter().enumerate() {
        let old = since.is_some_and(|since| message.sent_at < since);
        // 付け始めた時刻より前の頼みは、返事の先でつながった時だけ往復にする。前の版の依頼書には、返事の先の無い done が返って
        // いるので、dismiss・end が閉じた時も「取り消した」と出すと、うその往復になる。
        if is_request(&message.heading) && !(old && !matches!(close[n], Close::Replied(_))) {
            out.exchanges.push(Exchange {
                request: n,
                close: close[n],
                holder: Holder::of(message),
            });
        } else if !answered[n] {
            out.singles.push(n);
        }
        if is_reply(&message.heading) && !answered[n] {
            out.unlinked += 1;
        }
    }
    out
}

/// 返事の無い頼み `n` が、返事の先の無い返しで済んだと見えるか（決まりは、頭の説明）。
fn settled(messages: &[Message], close: &[Close], n: usize) -> Option<Close> {
    let asked = &messages[n];
    let later = || messages.iter().enumerate().skip(n + 1);
    match asked.heading.as_str() {
        "ask-tpm" | "ask-devops" | "ask-lead" => {
            let back = |m: &Message| {
                m.from == asked.to && m.to == asked.from && m.reply_to.as_deref().is_none()
            };
            let (_, back) = later().find(|(_, m)| back(m))?;
            let went_on = |m: &Message| m.from == asked.from && m.sent_at >= back.sent_at + QUIET;
            later()
                .any(|(_, m)| went_on(m))
                .then_some(Close::MovedOn(back.sent_at))
        }
        "brief" => {
            let briefs = later().filter(|(_, m)| m.heading == "brief" && m.to == asked.to);
            let done = briefs.filter_map(|(brief, _)| match close[brief] {
                Close::Replied(reply) if messages[reply].heading == "done" => Some(reply),
                _ => None,
            });
            done.min().map(Close::Settled)
        }
        _ => None,
    }
}

/// 球を持っていた区間 1 つ（ミリ秒）。`to` が無ければ、今も持っている。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub from: i64,
    pub to: Option<i64>,
    pub holder: Holder,
}

/// 球の持ち手の帯: 時間ごとの、開いている往復の持ち手（重なる時は [`Holder`] の並びの前の者）。隣り合う同じ持ち手はまとめる。
/// 誰も持っていない間は、区間が無い。
pub fn ball(messages: &[Message], exchanges: &[Exchange]) -> Vec<Span> {
    let from = |e: &Exchange| messages[e.request].sent_at;
    let to = |e: &Exchange| e.closed_at(messages).unwrap_or(i64::MAX);
    let mut edges: Vec<i64> = exchanges.iter().flat_map(|e| [from(e), to(e)]).collect();
    edges.sort_unstable();
    edges.dedup();
    let mut out: Vec<Span> = Vec::new();
    for pair in edges.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let open = exchanges
            .iter()
            .filter(|e| from(e) <= start && to(e) >= end);
        let Some(holder) = open.map(|e| e.holder).min() else {
            continue;
        };
        let end = Some(end).filter(|end| *end != i64::MAX);
        match out.last_mut() {
            Some(last) if last.holder == holder && last.to == Some(start) => last.to = end,
            _ => out.push(Span {
                from: start,
                to: end,
                holder,
            }),
        }
    }
    out
}

/// `from` から `to` までのうち、誰も球を持っていなかった長さ（ミリ秒）。
pub fn idle(spans: &[Span], from: i64, to: i64) -> i64 {
    // 帯は重ならない（時刻ごとの持ち手は 1 人）。
    let held: i64 = held(spans, to).iter().sum();
    (to - from - held).max(0)
}

/// 持ち手（[`Holder::ALL`] の並び）ごとの、球を持っていた長さ（ミリ秒）。
pub fn held(spans: &[Span], now: i64) -> [i64; Holder::ALL.len()] {
    Holder::ALL.map(|holder| {
        let own = spans.iter().filter(|span| span.holder == holder);
        own.map(|span| (span.to.unwrap_or(now) - span.from).max(0))
            .sum()
    })
}
