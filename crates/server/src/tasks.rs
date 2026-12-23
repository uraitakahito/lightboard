//! `GET /api/tasks?project=…&days=…`（課題の一覧）と `GET /api/tasks/{key}?project=…`（課題 1 つのやりとり）。
//!
//! pagetray の記録を読み、core の計算（[`lightboard_core::tasks`]）でまとめて返す。
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use futures_util::future::try_join_all;
use lightboard_core::clock;
use lightboard_core::messages::Message;
use lightboard_core::screen::is_task_key;
use lightboard_core::tasks::{DAY_MS, DAYS, DEFAULT_DAYS, Tasks, Thread, summarize};
use lightboard_core::text::Text;
use pagetray_client::Client;
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::errors::Refusal;
use crate::messages::message;
use crate::params::{Params, invalid};
use crate::upstream::pagetray::Search;
use crate::upstream::{CANDIDATE_TIMEOUT, Failure, Upstream, Upstreams};

/// 1 度に引く数（pagetray の上限）。
const PAGE_SIZE: i32 = 1000;

/// 続きを引き始めてよい長さ。過ぎたら、読めた所までで答える（守りの層の時間切れで、みな失うより良い）。
const READING: Duration = Duration::from_secs(2);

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
    let from = clock::millis(OffsetDateTime::now_utc()) - days * DAY_MS;
    let search = Search {
        project: params.text("project"),
        ..Search::default()
    };
    let pagetray = &upstreams.pagetray;
    let (messages, partial) = read(pagetray, search, Some(from))
        .await
        .map_err(|e| e.refusal(pagetray.name))?;
    let oldest = messages.last().map(|m| m.sent_at);
    Ok(Json(Tasks {
        from: oldest.filter(|_| partial).unwrap_or(from),
        partial,
        read: messages.len(),
        tasks: summarize(messages, upstreams.exchanges_since),
    }))
}

pub async fn thread(
    State(upstreams): State<Arc<Upstreams>>,
    Path(key): Path<String>,
    uri: Uri,
) -> Result<Json<Thread>, Refusal> {
    let project = Params::read(&uri, &[], &["project"])?.text("project");
    let none = || Refusal {
        status: StatusCode::NOT_FOUND,
        kind: "NotFound",
        why: Text::new("tasks-none").with("key", key.as_str()),
    };
    if !is_task_key(&key) {
        return Err(none());
    }
    let pagetray = &upstreams.pagetray;
    let (keys, unsure) = keys_of(pagetray, &key).await;
    let reads = keys.into_iter().map(|key| {
        let search = Search {
            project: project.clone(),
            key: Some(key),
            ..Search::default()
        };
        read(pagetray, search, None)
    });
    let found = try_join_all(reads)
        .await
        .map_err(|e| e.refusal(pagetray.name))?;
    let partial = unsure || found.iter().any(|(_, partial)| *partial);
    let messages = found.into_iter().flat_map(|(messages, _)| messages);
    Thread::new(&key, messages.collect(), upstreams.exchanges_since, partial)
        .map(Json)
        .ok_or_else(none)
}

/// 課題の記録の Key（課題の Key と、`<課題の Key>.` で始まるメンバーの Key）と、漏れが在るかもしれないかの印。
///
/// 候補は新しい 100 個まで。名指した Key がその中に無い時だけ、pagetray が後ろに 1 つ足す。その時は古い課題で、メンバーの Key が
/// 候補から漏れているかもしれない（名の決まっている `.staff` は、いつも読む）。
async fn keys_of(pagetray: &Upstream<Client>, task: &str) -> (Vec<String>, bool) {
    const CANDIDATES: usize = 100;
    let mut keys = vec![task.to_owned(), format!("{task}.staff")];
    let asked = tokio::time::timeout(CANDIDATE_TIMEOUT, pagetray.message_facets(Some(task)));
    let Ok(Ok(facets)) = asked.await else {
        tracing::warn!("課題 {task} のメンバーの Key の候補を引けない");
        return (keys, true);
    };
    let unsure = facets.keys.len() > CANDIDATES;
    let prefix = format!("{task}.");
    let members = facets.keys.into_iter().map(|count| count.value);
    for key in members.filter(|key| key.starts_with(&prefix)) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    (keys, unsure)
}

/// 記録を、新しい順に、`from`（無ければ終わり）まで読む。返すのは、記録と、読み切れなかったかの印。
async fn read(
    pagetray: &Upstream<Client>,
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
        let page = pagetray.messages(search).await?;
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
        if Instant::now() >= until {
            tracing::warn!("メッセージの記録が多く、{} 件で読むのを止めた", out.len());
            return Ok((out, true));
        }
    }
}
