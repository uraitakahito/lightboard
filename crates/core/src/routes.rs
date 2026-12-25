//! 通った道: 1 つの問いが、だれを通ったか（pagetray 4.2.0 の道の欄から組む）。
//!
//! - 道は、記録の `routeId` が同じ物の集まり。`causeBy: outside` の記録と、道の欄の無い記録（4.2.0 より前・作り直す前の
//!   roster）は道に入れない。`causeBy: reply` だけで `routeId` の無い行も、道に数えない。
//! - 段は、記録 1 つ（送り手 → 受け手）。ただし `ask-pm`（と、CEO への呼び名替えの後の `ask-ceo`）は、送り手 → TPM の段の後に、TPM ⇄ Product Manager の 1 段を足す。
//!   その長さは `pmInputAt − relayedAt`。どちらかが無ければ、`ask-pm` と `answer` の送った時刻で代え、「見立て」の印を付ける。
//! - 相手の roster がまだ作り直していないと、ほかの project の TPM の返事に道の欄が無い。その時は、道の頼みを返事の先
//!   （`replyTo`）で指す返事を、点線の 1 段として足す（時刻では結ばない）。受け手は頼んだ者。
//! - ほかの project の TPM へ送った物は、宛先の project が記録に無ければ、受け手を結ばない（project の空な端）。
//! - まだ返っていない頼み（返事の先で指す返事が無い）のうち、いちばん新しい物は段にせず、その受け手を今の持ち手にする
//!   （後に道の行が続いてもよい）。
//! - 道を開いた頼み（id が道の id と同じ行）が読んだ記録に無ければ、古い道（始まりが読んだ期間より前）。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::messages::{INSTRUCT, Message, is_ask_pm};

/// 道の端（メンバー 1 人か、Product Manager）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct End {
    /// 記録の名（`tpm`・課題の Key など）と、その project。Product Manager なら名は空。
    pub name: String,
    pub project: String,
    /// Product Manager か。
    pub pm: bool,
    /// 今居るメンバーに結べた id（現況が結ぶ。Product Manager と、居ない者には無い）。
    #[serde(default)]
    pub id: Option<String>,
}

impl End {
    fn of(project: &str, name: &str) -> Self {
        Self {
            name: name.to_owned(),
            project: project.to_owned(),
            pm: false,
            id: None,
        }
    }

    fn pm() -> Self {
        Self {
            name: String::new(),
            project: String::new(),
            pm: true,
            id: None,
        }
    }
}

/// 道の段 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// 段の記録の id（Product Manager の段は、`ask-pm` の id に `#pm` を付けた物）。
    pub id: String,
    pub heading: String,
    pub from: End,
    pub to: End,
    /// 段の始まり（送った時刻。Product Manager の段は伝えた時刻）。
    pub at: i64,
    /// 受け手が持った長さ（次の段の始まりまで。Product Manager の段は答えるまで）。まだ持っていれば無い。
    pub held: Option<i64>,
    /// 時刻を代えて組んだ（Product Manager の段で、伝えた時刻か答えた時刻が無い）。
    pub estimated: bool,
    /// 道の欄の無い返事を、返事の先で足した段（点線で描く）。
    pub dotted: bool,
}

/// 道 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    /// 道の id（道を開いた頼みの id）。
    pub id: String,
    /// 道を開いた頼みの project と課題の Key（古い道では、読めた最初の記録の物）。
    pub project: String,
    pub key: Option<String>,
    /// 段（始まりの順）。
    pub steps: Vec<Step>,
    /// 今の持ち手（まだ返っていない最後の頼みの受け手）。道が閉じていれば無い。
    pub holder: Option<End>,
    /// 最後に動いた時刻（最後の段か、まだ返っていない頼みの送った時刻）。
    pub last: i64,
    /// 道を開いた頼みが、読んだ記録に無い（始まりが読んだ期間より前）。
    pub old: bool,
}

/// 道 1 つを読んだ答え（`GET /api/board/routes/{id}`）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Read {
    /// 道（記録が無ければ無い）。道の欄の無い相手の返事は、道の id で読めないので入らない。
    pub route: Option<Route>,
    /// 記録を読み切れなかった（読めた所までで組んだ）。
    pub partial: bool,
}

/// 頼みの見出しか（[`crate::exchanges`] と同じ決まり）。
fn is_request(heading: &str) -> bool {
    heading == "brief" || heading == "dismiss" || heading.starts_with("ask-") || heading == INSTRUCT
}

/// 記録が道に入るか（道の id が在り、`outside` でない）。
fn on_route(message: &Message) -> Option<&str> {
    let id = message.route_id.as_deref()?;
    (message.cause_by.as_deref() != Some("outside")).then_some(id)
}

/// 受け手。ほかの project の TPM メンバーへ送った物は、記録に宛先の project が在る時だけ、その project の TPM（無ければ、
/// project の空な、結ばない端。現況の飛ぶメッセージと同じ）。
fn receiver(message: &Message) -> End {
    if message.to_other_tpm() {
        End::of(
            message.to_project.as_deref().unwrap_or_default(),
            &message.to,
        )
    } else {
        End::of(&message.project, &message.to)
    }
}

/// 記録（どの順でもよい。project をまたいでよい）から道を組む。最後に動いた時刻の新しい順。
pub fn build(messages: &[Message]) -> Vec<Route> {
    let mut groups: HashMap<&str, Vec<&Message>> = HashMap::new();
    for message in messages {
        if let Some(id) = on_route(message) {
            groups.entry(id).or_default().push(message);
        }
    }
    // 道の欄の無い返事（返事の先で、道の頼みを指す物）。
    let mut bare: HashMap<&str, Vec<&Message>> = HashMap::new();
    for message in messages {
        if message.route_id.is_none()
            && message.cause_by.is_none()
            && let Some(to) = message.reply_to.as_deref()
        {
            bare.entry(to).or_default().push(message);
        }
    }
    let mut routes: Vec<Route> = groups
        .into_iter()
        .map(|(id, mut rows)| {
            rows.sort_by(|a, b| (a.sent_at, &a.id).cmp(&(b.sent_at, &b.id)));
            route(id, &rows, &bare)
        })
        .collect();
    routes.sort_by(|a, b| (b.last, &b.id).cmp(&(a.last, &a.id)));
    routes
}

fn route(id: &str, rows: &[&Message], bare: &HashMap<&str, Vec<&Message>>) -> Route {
    let opener = rows.iter().find(|m| m.id == id).copied();
    let first = opener.unwrap_or(rows[0]);
    // 返事の先で指された頼み（道の中の記録か、道の欄の無い返事）。
    let mut answered: Vec<&str> = rows.iter().filter_map(|m| m.reply_to.as_deref()).collect();
    answered.extend(
        bare.keys()
            .copied()
            .filter(|to| rows.iter().any(|m| m.id == *to)),
    );
    // まだ返っていない頼みのうち、いちばん新しい物（後に道の行が続いてもよい）は、段にせず持ち手にする（Product Manager
    // への問いなら Product Manager）。
    let open = |m: &&Message| is_request(&m.heading) && !answered.contains(&m.id.as_str());
    let waiting = rows.iter().rposition(open);
    let holder = waiting.map(|n| {
        if is_ask_pm(&rows[n].heading) {
            End::pm()
        } else {
            receiver(rows[n])
        }
    });
    let mut steps: Vec<Step> = Vec::new();
    let mut last = first.sent_at;
    for (n, message) in rows.iter().enumerate() {
        last = last.max(message.sent_at);
        if Some(n) == waiting {
            continue;
        }
        let from = End::of(&message.project, &message.from);
        let to = receiver(message);
        steps.push(Step {
            id: message.id.clone(),
            heading: message.heading.clone(),
            from,
            to: to.clone(),
            at: message.sent_at,
            held: None,
            estimated: false,
            dotted: false,
        });
        if is_ask_pm(&message.heading) {
            // TPM ⇄ Product Manager の 1 段。答えは、返事の先でこの頼みを指す answer。
            let answer = rows
                .iter()
                .find(|m| m.reply_to.as_deref() == Some(&message.id) && m.heading == "answer");
            let start = message.relayed_at;
            let end = answer.and_then(|a| a.pm_input_at);
            steps.push(Step {
                id: format!("{}#pm", message.id),
                heading: message.heading.clone(),
                from: to,
                to: End::pm(),
                at: start.unwrap_or(message.sent_at),
                held: end
                    .or(answer.map(|a| a.sent_at))
                    .map(|end| end - start.unwrap_or(message.sent_at)),
                estimated: start.is_none() || end.is_none(),
                dotted: false,
            });
        }
        // 道の欄の無い返事は、頼んだ者へ返る（返事の記録は相手の project に載り、受け手の名だけでは頼んだ者に結べない）。
        for reply in bare.get(message.id.as_str()).into_iter().flatten() {
            last = last.max(reply.sent_at);
            steps.push(Step {
                id: reply.id.clone(),
                heading: reply.heading.clone(),
                from: End::of(&reply.project, &reply.from),
                to: End::of(&message.project, &message.from),
                at: reply.sent_at,
                held: None,
                estimated: false,
                dotted: true,
            });
        }
    }
    steps.sort_by_key(|step| step.at);
    // 持った長さ: 次の段の始まりまで（Product Manager の段は、組んだ長さのまま）。
    for n in 0..steps.len() {
        if steps[n].to.pm {
            continue;
        }
        if let Some(next) = steps.get(n + 1).map(|next| next.at) {
            steps[n].held = Some(next - steps[n].at);
        }
    }
    Route {
        id: id.to_owned(),
        project: first.project.clone(),
        key: first.task().map(str::to_owned),
        steps,
        holder,
        last,
        old: opener.is_none(),
    }
}
