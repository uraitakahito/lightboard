//! `GET /api/tasks?project=…&days=…`（課題の一覧）と `GET /api/tasks/{key}?project=…`（課題 1 つのやりとり）。
//!
//! message-records の記録を読み、core の計算（[`lightboard_core::tasks`]）でまとめて返す。閉じた課題を見分けるのに、castlist のセッションの終わりも
//! 読む（読めなければ、無しでまとめる）。
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use futures_util::future::try_join_all;
use lightboard_core::clock;
use lightboard_core::messages::{
    ASK_DIRECTOR, DIRECTOR_ROW, Message, OTHER_TPM_REPLIES, REPORT_DIRECTOR, is_other_tpm_request,
    task_of,
};
use lightboard_core::period::Window;
use lightboard_core::screen::is_task_key;
use lightboard_core::tasks::{DAY_MS, DAYS, DEFAULT_DAYS, Left, Tasks, Thread, summarize};
use lightboard_core::text::Text;
use message_records_client::Client;
use time::OffsetDateTime;
use tokio::time::{Instant, timeout, timeout_at};

use crate::errors::Refusal;
use crate::messages::message;
use crate::params::{Params, invalid};
use crate::upstream::castlist::Sessions;
use crate::upstream::message_records::Search;
use crate::upstream::{CANDIDATE_TIMEOUT, Failure, Upstream, Upstreams};

/// 1 度に引く数（message-records の上限）。
const PAGE_SIZE: i32 = 1000;

/// 続きを読む長さ（初めの頼みから）。過ぎたら、読めた所までで答える（守りの層の時間切れで、みな失うより良い）。
pub(crate) const READING: Duration = Duration::from_secs(2);

pub async fn tasks(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Tasks>, Refusal> {
    let params = Params::read(&uri, &[], &["project", "days"])?;
    let days = match params.text("days") {
        None => DEFAULT_DAYS,
        Some(days) => {
            let known = days.parse().ok().filter(|days| DAYS.contains(days));
            known.ok_or_else(|| {
                let known = DAYS.map(|days| days.to_string());
                let known = known.each_ref().map(String::as_str);
                invalid(
                    Text::new("params-days")
                        .with("name", "days")
                        .with("known", known),
                )
            })?
        }
    };
    let now = clock::millis(OffsetDateTime::now_utc());
    let from = now - days * DAY_MS;
    let search = Search {
        project: params.text("project"),
        ..Search::default()
    };
    let message_records = &upstreams.message_records;
    let active = Sessions::Active(Window { from, to: now });
    let (found, replies, left) = tokio::join!(
        read(message_records, search, Some(from)),
        other_tpm_replies(message_records, from),
        left(&upstreams.castlist, active)
    );
    let (messages, partial) = found.map_err(|e| e.refusal(message_records.name))?;
    let oldest = messages.last().map(|m| m.sent_at);
    Ok(Json(Tasks {
        from: oldest.filter(|_| partial).unwrap_or(from),
        partial,
        read: messages.len(),
        tasks: summarize(messages, &replies, upstreams.exchanges_since, &left),
    }))
}

/// 課題の Key の形でないか、記録の無い課題（404）。
pub(crate) fn none(key: &str) -> Refusal {
    Refusal {
        status: StatusCode::NOT_FOUND,
        kind: "NotFound",
        why: Text::new("tasks-none").with("key", key),
    }
}

pub async fn thread(
    State(upstreams): State<Arc<Upstreams>>,
    key: Result<Path<String>, PathRejection>,
    uri: Uri,
) -> Result<Json<Thread>, Refusal> {
    let project = Params::read(&uri, &[], &["project"])?.text("project");
    let Ok(Path(key)) = key else {
        // 字に戻せない path。
        let (_, raw) = uri.path().rsplit_once('/').unwrap_or_default();
        return Err(none(raw));
    };
    if !is_task_key(&key) {
        return Err(none(&key));
    }
    let found = find(&upstreams, &key, project.as_deref()).await;
    let found = found.map_err(|e| e.refusal(upstreams.message_records.name))?;
    Ok(Json(found.ok_or_else(|| none(&key))?))
}

/// 課題 1 つのやりとり。記録が無ければ無い。Director の行（[`DIRECTOR_ROW`]）では、班の TPM が送った Key の無い記録
/// （[`team_tpm_routes`]）も足す。
pub(crate) async fn find(
    upstreams: &Upstreams,
    key: &str,
    project: Option<&str>,
) -> Result<Option<Thread>, Failure> {
    let message_records = &upstreams.message_records;
    let (keys, unsure) = keys_of(message_records, key).await;
    let reads = keys.into_iter().map(|key| {
        // project では絞らない（同じ Key の在るほかの project も、答えに挙げる）。
        let search = Search {
            key: Some(key),
            ..Search::default()
        };
        read(message_records, search, None)
    });
    let members = Sessions::Key(key);
    let (found, routes, left) = tokio::join!(
        try_join_all(reads),
        team_tpm_routes(message_records, key),
        left(&upstreams.castlist, members)
    );
    let mut found = found?;
    found.extend(routes?);
    let partial = found.iter().any(|(_, partial)| *partial);
    let messages: Vec<Message> = found
        .into_iter()
        .flat_map(|(messages, _)| messages)
        .collect();
    // ほかの project の TPM メンバーへの頼みが在る時だけ、いちばん古い頼みの後の、ほかの project の返事を読む（Director の行の
    // 班の TPM の答えは、頼みと同じ project に載るので、上の team_tpm_routes が頼みの有る無しに依らず読んである）。
    let asked = messages.iter().filter(|m| is_other_tpm_request(&m.heading));
    let replies = match asked.map(|m| m.sent_at).min() {
        Some(oldest) => other_tpm_replies(message_records, oldest).await,
        None => Vec::new(),
    };
    let since = upstreams.exchanges_since;
    let thread = Thread::new(key, project, messages, &replies, since, &left);
    Ok(thread.map(|thread| Thread {
        partial,
        unsure,
        ..thread
    }))
}

/// Director の行（[`DIRECTOR_ROW`]）の、班の TPM が送った Key の無い記録（[`ASK_DIRECTOR`]・[`REPORT_DIRECTOR`]。置き場は Key に
/// `/` を受けないので、班の TPM の Key `tpm/<班>` で引けない）。見出しで読み、[`Message::task`] が Director の行の物だけを残す。
/// Key で引いた記録（Director の頼み）の有る無しに依らず読むので、Director の頼みがまだ無くても、班の TPM の問いが出る。
/// ほかの Key では読まない。Key の読みと同じく、読めなければ誤り、読み切れなければ `partial`（[`other_tpm_replies`] と違い、
/// 足さずに返すと、答えのある Director の頼みがみな返事待ちに見えるため）。
async fn team_tpm_routes(
    message_records: &Upstream<Client>,
    key: &str,
) -> Result<Vec<(Vec<Message>, bool)>, Failure> {
    if key != DIRECTOR_ROW {
        return Ok(Vec::new());
    }
    let reads = [ASK_DIRECTOR, REPORT_DIRECTOR].map(|heading| {
        let search = Search {
            heading: Some(heading.to_owned()),
            ..Search::default()
        };
        read(message_records, search, None)
    });
    let found = try_join_all(reads).await?;
    let ours = |m: &Message| m.task() == Some(DIRECTOR_ROW);
    let found = found.into_iter().map(|(messages, partial)| {
        let messages = messages.into_iter().filter(ours).collect();
        (messages, partial)
    });
    Ok(found.collect())
}

/// ほかの project の TPM メンバーの返事と知らせ（見出しが [`OTHER_TPM_REPLIES`] の記録。どの project・Key の物も）を、`from` まで
/// 読む。返事は、返した側の project の記録に載るので、頼みの課題の記録と別に読み、core が頼みの課題に足す。足すだけの物なので、
/// 読めない時・読み切れない時も、課題の答えを誤りにも読み切れない物にもしない（読めた分だけを足し、頼みは返事待ちに残る）。
async fn other_tpm_replies(message_records: &Upstream<Client>, from: i64) -> Vec<Message> {
    let each = OTHER_TPM_REPLIES.map(|heading| replies_of(message_records, heading, from));
    futures_util::future::join_all(each).await.concat()
}

/// 見出し 1 つの返事と知らせ（[`other_tpm_replies`]）。
async fn replies_of(message_records: &Upstream<Client>, heading: &str, from: i64) -> Vec<Message> {
    let search = Search {
        heading: Some(heading.to_owned()),
        ..Search::default()
    };
    match read(message_records, search, Some(from)).await {
        Ok((replies, false)) => replies,
        Ok((replies, true)) => {
            tracing::warn!(
                "ほかの project の TPM メンバーの返事を読み切れず、{} 件だけ足す",
                replies.len()
            );
            replies
        }
        Err(e) => {
            tracing::warn!("ほかの project の TPM メンバーの返事を読めない: {e:?}");
            Vec::new()
        }
    }
}

/// メンバーがみな居なくなった課題。セッションを時間内に引き切れなければ、無し（みな居る事にする）。
pub(crate) async fn left(
    castlist: &Upstream<castlist_client::Client>,
    which: Sessions<'_>,
) -> Left {
    let Ok(Ok(sessions)) = timeout(CANDIDATE_TIMEOUT, castlist.sessions(which)).await else {
        tracing::warn!("セッションの終わりを引けない。閉じた課題を見分けずにまとめる");
        return Left::default();
    };
    Left::new(sessions.iter().filter_map(|session| {
        let label = |name| session.labels.get(name).map(String::as_str);
        let exited = session.last_exited_at.filter(|_| !session.present);
        let exited = exited.and_then(|at| at.to_millis().ok());
        Some((label("tpm.project")?, label("tpm.key")?, exited))
    }))
}

/// 課題の記録の Key（課題の Key と、`<課題の Key>.` で始まるメンバーの Key。Director の行（`director`）では、組織の中の班の TPM
/// の `tpm/<班>` も。ただし置き場は Key に `/` を受けないので、今の記録には無い。班の TPM の記録は [`team_tpm_routes`] が読む）と、
/// 漏れが在るかもしれないかの印。
///
/// 候補は新しい 100 個まで。名指した Key がその中に無い時だけ、message-records が後ろに 1 つ足す。その時は古い課題で、メンバーの Key が
/// 候補から漏れているかもしれない（名の決まっている `.staff` は、いつも読む）。
async fn keys_of(message_records: &Upstream<Client>, task: &str) -> (Vec<String>, bool) {
    const CANDIDATES: usize = 100;
    let mut keys = vec![task.to_owned(), format!("{task}.staff")];
    let asked = timeout(
        CANDIDATE_TIMEOUT,
        message_records.message_facets(Some(task)),
    );
    let Ok(Ok(facets)) = asked.await else {
        tracing::warn!("課題 {task} のメンバーの Key の候補を引けない");
        return (keys, true);
    };
    let unsure = facets.keys.len() > CANDIDATES;
    // 課題の Key が同じ Key（`<課題の Key>.` で始まる物と、Director の行に入る班の TPM の `tpm/<班>`。core の `task_of`）。
    let members = facets.keys.into_iter().map(|count| count.value);
    for key in members.filter(|key| task_of(key) == Some(task)) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    (keys, unsure)
}

/// 記録を、新しい順に、`from`（無ければ終わり）まで読む。返すのは、記録と、読み切れなかったかの印。続きが時間の内に読めない・誤る
/// 時は、読めた所まで。
pub(crate) async fn read(
    message_records: &Upstream<Client>,
    search: Search,
    from: Option<i64>,
) -> Result<(Vec<Message>, bool), Failure> {
    let until = Instant::now() + READING;
    let mut out: Vec<Message> = Vec::new();
    let mut at = None;
    loop {
        let search = Search {
            at,
            limit: PAGE_SIZE,
            ..search.clone()
        };
        let page = message_records.messages(search);
        let page = if out.is_empty() {
            page.await?
        } else {
            match timeout_at(until, page).await {
                Ok(Ok(page)) => page,
                Ok(Err(_)) | Err(_) => {
                    let read = out.len();
                    tracing::warn!("メッセージの記録の続きが読めず、{read} 件で止めた");
                    return Ok((out, true));
                }
            }
        };
        let read = out.len();
        out.extend(page.messages.into_iter().map(message));
        if let Some(from) = from
            && let Some(old) = out[read..].iter().position(|m| m.sent_at < from)
        {
            out.truncate(read + old);
            return Ok((out, false));
        }
        at = page.next_token;
        if at.is_none() {
            return Ok((out, false));
        }
    }
}
