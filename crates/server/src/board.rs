//! `GET /api/board`（引数は無い）: 生きた盤面の材料。castlist・pagetray・artifact-shelf・actions-stopwatch に同時に聞き、core の計算
//! （[`lightboard_core::board`]）でまとめて返す。
//!
//! どれかが読めなくても、読めた節は出す（答えはいつも 200）。画面は、知らせのたびと、時々に読み直す。
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use castlist_client::types::Work as Record;
use lightboard_core::board::{self, Board, Messages, Shelf, Source, Work};
use lightboard_core::graph::ci::{self, Ci};
use lightboard_core::graph::lanes::Row;
use lightboard_core::messages::WAITING;
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::tasks::DAY_MS;
use lightboard_core::text::Text;
use lightboard_core::{clock, pages};
use time::OffsetDateTime;

use crate::errors::Refusal;
use crate::messages::message;
use crate::network;
use crate::pages::page;
use crate::params::Params;
use crate::tasks::read;
use crate::upstream::{Failure, Upstream, Upstreams, millis, pagetray};

const HOUR_MS: i64 = 60 * 60 * 1000;

/// CI を見る長さ。
const CI_MS: i64 = 6 * HOUR_MS;

/// 届いていない物・返事を待つページ・新しいページの、読む数。
const UNDELIVERED: i32 = 100;
const WAITING_PAGES: i32 = 100;
const RECENT_PAGES: i32 = 40;

pub async fn board(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Board>, Refusal> {
    Params::read(&uri, &[], &[])?;
    let now = clock::millis(OffsetDateTime::now_utc());
    let (sessions, calls, messages, pages, ci, work) = tokio::join!(
        sessions(&upstreams),
        calls(&upstreams, now),
        messages(&upstreams, now),
        shelf(&upstreams),
        network::ci(&upstreams, since(now, CI_MS)),
        work(&upstreams, now),
    );
    let tasks = sessions.ready().map(|rows| board::tasks_of(rows));
    let tasks = tasks.unwrap_or_default();
    let ci = ci.map(|ci| ci.map(|source| checks(&source, now, &tasks)));
    Ok(Json(board::build(Source {
        now,
        sessions,
        calls,
        messages,
        since: upstreams.exchanges_since,
        pages,
        ci,
        work,
    })))
}

fn since(now: i64, length: i64) -> Window {
    Window {
        from: now - length,
        to: now,
    }
}

fn checks(source: &ci::Source, now: i64, tasks: &[String]) -> Ci {
    let tasks = tasks.iter().map(String::as_str);
    ci::build(source, since(now, CI_MS), now, tasks)
}

/// 答えを節にする。
fn section<C, T>(upstream: &Upstream<C>, answer: Result<T, Failure>) -> Section<T> {
    let answer: Result<T, Text> = answer.map_err(|e| e.refusal(upstream.name).why);
    answer.into()
}

async fn sessions(upstreams: &Upstreams) -> Section<Vec<Row>> {
    let castlist = &upstreams.castlist;
    let rows = section(castlist, castlist.present().await);
    rows.map(|rows| rows.into_iter().map(network::row).collect())
}

/// 道具の呼びの数。手を動かしているかの印にだけ使うので、読めなければ無しで進む。
async fn calls(upstreams: &Upstreams, now: i64) -> Option<std::collections::HashMap<String, i64>> {
    // 前の時から数える（時の境でも、少し前の呼びが残る）。
    let from = now - now.rem_euclid(HOUR_MS) - HOUR_MS;
    let window = Window { from, to: now };
    upstreams.castlist.tool_calls(window).await.ok()
}

async fn messages(upstreams: &Upstreams, now: i64) -> Section<Messages> {
    let pagetray = &upstreams.pagetray;
    let from = now - DAY_MS;
    let undelivered = pagetray.messages(pagetray::Search {
        state: Some(WAITING.to_owned()),
        limit: UNDELIVERED,
        ..pagetray::Search::default()
    });
    let recent = read(pagetray, pagetray::Search::default(), Some(from));
    let answer = tokio::try_join!(recent, undelivered);
    section(pagetray, answer).map(|((recent, partial), undelivered)| {
        let oldest = recent.last().map(|m| m.sent_at);
        Messages {
            from: oldest.filter(|_| partial).unwrap_or(from),
            recent,
            cut: undelivered.next_token.is_some(),
            undelivered: undelivered.messages.into_iter().map(message).collect(),
        }
    })
}

async fn shelf(upstreams: &Upstreams) -> Section<Shelf> {
    use crate::upstream::artifact_shelf::Search;
    let shelf = &upstreams.artifact_shelf;
    let waiting = |on: Option<&str>| Search {
        reply: Some("waiting".to_owned()),
        on: on.map(str::to_owned),
        sort: Some("createdAt".to_owned()),
        limit: WAITING_PAGES,
        ..Search::default()
    };
    let party = |party: pages::Party| shelf.pages(waiting(party.param()));
    let recent = shelf.pages(Search {
        limit: RECENT_PAGES,
        ..Search::default()
    });
    let answer = tokio::try_join!(
        party(pages::Party::ProductManager),
        party(pages::Party::Review),
        party(pages::Party::Tpm),
        recent,
    );
    section(shelf, answer).map(|(waiting, reviews, escalated, recent)| {
        let [waiting, reviews, escalated, recent] = [waiting, reviews, escalated, recent]
            .map(|answer| answer.pages.into_iter().map(page).collect());
        Shelf {
            waiting,
            reviews,
            escalated,
            recent,
        }
    })
}

async fn work(upstreams: &Upstreams, now: i64) -> Section<(Vec<Work>, bool)> {
    let castlist = &upstreams.castlist;
    let work = castlist.work(since(now, DAY_MS)).await;
    section(castlist, work).map(|read| {
        let record = |record: Record| Work {
            by: record
                .session_id
                .and_then(|id| read.names.get(&id).cloned()),
            id: record.id,
            kind: record.kind,
            key: record.key,
            at: millis(record.occurred_at),
            verdict: record.verdict,
            target: record.target,
        };
        let work = read.rows.into_iter().map(record).collect();
        (work, read.truncated)
    })
}
