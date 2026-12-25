//! `GET /api/messages?project=…&key=…&to=…&from=…&state=…&q=…&at=…`: メッセージの一覧。message-records の記録を、そのまま渡す。
//!
//! 値の形は message-records が確かめる（断られたら、その訳を添えて 400）。続きは、答えの `next` を `at` に入れて聞く。
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use lightboard_core::messages::{Count, Counts, Message, Messages};
use lightboard_core::section::Section;
use message_records_client::types::{FacetCount, Message as Record};

use crate::errors::Refusal;
use crate::params::Params;
use crate::upstream::message_records::Search;
use crate::upstream::{CANDIDATE_TIMEOUT, Failure, Upstreams, millis, slow};

/// 1 度に返す数。
const PAGE_SIZE: i32 = 200;

pub async fn messages(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Messages>, Refusal> {
    let known = ["project", "key", "to", "from", "state", "q", "at"];
    let params = Params::read(&uri, &[], &known)?;
    let search = Search {
        project: params.text("project"),
        key: params.text("key"),
        to: params.text("to"),
        from: params.text("from"),
        state: params.text("state"),
        heading: None,
        q: params.text("q"),
        at: params.text("at"),
        limit: PAGE_SIZE,
        route_id: None,
    };
    let message_records = &upstreams.message_records;
    let facets = async {
        match search.at {
            Some(_) => None,
            None => {
                let asked =
                    tokio::time::timeout(CANDIDATE_TIMEOUT, message_records.message_facets(None));
                Some(asked.await.unwrap_or_else(|_| {
                    tracing::warn!("メッセージの絞り込みの候補を、時間内に引けない");
                    Err(Failure::Unavailable(slow()))
                }))
            }
        }
    };
    let (found, facets) = tokio::join!(message_records.messages(search.clone()), facets);
    let found = found.map_err(|e| e.refusal(message_records.name))?;
    let counts = facets.map(|facets| {
        let facets = Section::from(facets.map_err(|e| e.refusal(message_records.name).why));
        facets.map(|facets| Counts {
            states: counts(facets.states),
            projects: counts(facets.projects),
        })
    });
    Ok(Json(Messages {
        messages: found.messages.into_iter().map(message).collect(),
        next: found.next_token,
        counts,
    }))
}

fn counts(counts: Vec<FacetCount>) -> Vec<Count> {
    let count = |c: FacetCount| Count {
        value: c.value,
        count: c.count,
    };
    counts.into_iter().map(count).collect()
}

pub fn message(record: Record) -> Message {
    Message {
        project: record.project,
        id: record.id,
        key: record.key,
        heading: record.heading,
        from: record.from,
        to: record.to,
        text: record.text,
        sent_at: millis(record.sent_at),
        state: record.state,
        delivered_at: record.delivered_at.map(millis),
        via: record.via,
        deliveries: record.deliveries,
        reply_to: record.reply_to,
        to_project: record.to_project,
        route_id: record.route_id,
        cause_id: record.cause_id,
        cause_by: record.cause_by,
        relayed_at: record.relayed_at.map(millis),
        // 答えた時刻は、message-records 5.1.0 から `ceoInputAt`（前の名 `pmInputAt` にも同じ値を載せる）。5.0.x は前の名だけを
        // 載せるので、新しい名を先に読み、無ければ前の名を読む。
        pm_input_at: record.ceo_input_at.or(record.pm_input_at).map(millis),
        sender: record.sender.and_then(|by| Some(by.session?.id)),
        updated_at: millis(record.updated_at),
    }
}
