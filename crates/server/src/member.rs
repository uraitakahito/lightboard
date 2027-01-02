//! `GET /api/board/members/{id}`（引数は無い）: 現況のメンバーの板の材料。そのメンバーが送った・受けた直近のメッセージと、置いた
//! 直近のページ（core の [`MemberPanel`]）。名・待ち・課題などは、画面が `/api/board` の答えから出す。
//!
//! - **メッセージ**: castlist の今居るセッションから、`/api/board` と同じ計算でメンバーを作り、その者の宛先の名で message-records に
//!   送り手と受け手を聞く。宛先の名は project ごとに意味が決まる（宛先 `tpm` は全ての班で同じ名）ので、その者の project と、組織の
//!   中の者なら組織の名の、両方の範囲で聞く。端は、流れと同じ決まりで今居るメンバーに結ぶ（[`board::member_hops`]）。
//!   前の版の記録の 2 つの形（ほかの班の TPM へ宛先 `tpm` で送り、宛先の project を `toProject` に書いた物と、Director の
//!   project の中の宛先 `tpm`）は、自分の宛先の名で聞かないので出ない（流れには結ぶ。TPM どうしの直の道を外す前の形で、
//!   板は新しい物だけを出す）。送り手・受け手ごとに [`ASK`] 件聞いてから、端がこの者に結ばない物（交代の前のセッションが
//!   送った物など）を落とし、[`PANEL_MESSAGES`] 件に切る。
//! - **ページ**: artifact-shelf に、送り手のセッションの id で聞く。
//! - **起動時に読んだ物**: artifact-shelf に、送り手のセッションの id で、roster が置いた `reads.json` を聞き、いちばん新しい物の
//!   中身を取る（core の [`Reads`]。置いていなければ `None`。読めない JSON・知らない形式のバージョンは節を「読めない」にする）。
//!
//! 上流ごとに、読めなければその節だけ訳を入れる（200）。castlist が読めて、その id のメンバーが今居なければ 404。
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use futures_util::future::try_join_all;
use http_body_util::{BodyExt, Limited};
use lightboard_core::board::{self, Member, MemberPanel, PANEL_MESSAGES, PANEL_PAGES};
use lightboard_core::clock;
use lightboard_core::reads::{self, Reads};
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use time::OffsetDateTime;

use crate::board::{section, sessions};
use crate::errors::Refusal;
use crate::messages::message;
use crate::pages::page;
use crate::params::Params;
use crate::upstream::{
    Failure, Fetched, TIMEOUT, Upstreams, artifact_shelf, message_records, slow,
};

/// 送り手・受け手ごとに聞く数（この者に結ばない物を落とした後も、[`PANEL_MESSAGES`] 件が残るように多めに）。
const ASK: i32 = 2 * PANEL_MESSAGES as i32;

pub async fn member(
    State(upstreams): State<Arc<Upstreams>>,
    path: Result<Path<String>, PathRejection>,
    uri: Uri,
) -> Result<Json<MemberPanel>, Refusal> {
    Params::read(&uri, &[], &[])?;
    let Ok(Path(id)) = path else {
        return Err(not_found(Text::new("board-member-none")));
    };
    let now = clock::millis(OffsetDateTime::now_utc());
    let (here, pages, reads) = tokio::join!(
        sessions(&upstreams),
        pages(&upstreams, &id),
        read_list(&upstreams, &id)
    );
    let messages = match here {
        Section::Ready(here) => {
            let present = board::present(here, now, &upstreams.org);
            let Some(member) = present.iter().find(|member| member.id == id) else {
                return Err(not_found(Text::new("board-member-gone")));
            };
            messages(&upstreams, member, &present).await
        }
        Section::Failed(why) => Section::Failed(why),
    };
    Ok(Json(MemberPanel {
        messages,
        pages,
        reads,
    }))
}

fn not_found(why: Text) -> Refusal {
    Refusal {
        status: StatusCode::NOT_FOUND,
        kind: "NotFound",
        why,
    }
}

/// 宛先の名の無いメンバー（前の版の行など）は、聞かずに空。
async fn messages(
    upstreams: &Upstreams,
    member: &Member,
    present: &[Member],
) -> Section<Vec<board::Hop>> {
    let Some(address) = member.address.as_deref() else {
        return Section::Ready(Vec::new());
    };
    let message_records = &upstreams.message_records;
    let mut scopes: Vec<&str> = [&member.project, &member.org]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    scopes.dedup();
    let ask = |scope: &str, sent: bool| {
        let (from, to) = if sent {
            (Some(address.to_owned()), None)
        } else {
            (None, Some(address.to_owned()))
        };
        message_records.messages(message_records::Search {
            project: Some(scope.to_owned()),
            from,
            to,
            limit: ASK,
            ..message_records::Search::default()
        })
    };
    let asks = scopes
        .iter()
        .flat_map(|scope| [ask(scope, true), ask(scope, false)]);
    let answer = try_join_all(asks).await;
    section(message_records, answer).map(|answers| {
        let found: Vec<_> = answers
            .into_iter()
            .flat_map(|answer| answer.messages)
            .map(message)
            .collect();
        board::member_hops(member, &found, present)
    })
}

async fn pages(upstreams: &Upstreams, id: &str) -> Section<Vec<lightboard_core::pages::Page>> {
    let shelf = &upstreams.artifact_shelf;
    let answer = shelf
        .pages(artifact_shelf::Search {
            session: Some(id.to_owned()),
            limit: PANEL_PAGES as i32,
            ..artifact_shelf::Search::default()
        })
        .await;
    section(shelf, answer).map(|answer| answer.pages.into_iter().map(page).collect())
}

/// `reads.json` の中身の上限（行は多くて数十なので、十分に大きい）。
const READS_LIMIT: usize = 512 * 1024;

/// roster が置いた、このセッションのいちばん新しい `reads.json`。
async fn read_list(upstreams: &Upstreams, id: &str) -> Section<Option<Reads>> {
    let shelf = &upstreams.artifact_shelf;
    let failed = |why: Text| Section::Failed(Failure::Unavailable(why).refusal(shelf.name).why);
    let read = async {
        let found = match shelf.files_by(id, "reads.json", 10).await {
            Ok(found) => found,
            Err(failure) => return Section::Failed(failure.refusal(shelf.name).why),
        };
        let Some(file) = found
            .files
            .into_iter()
            .find(|file| file.name == "reads" && file.ext == "json")
        else {
            return Section::Ready(None);
        };
        let Fetched { status, body, .. } = match upstreams.fetch(shelf, &file.path).await {
            Ok(fetched) => fetched,
            Err(why) => return failed(why),
        };
        if status != StatusCode::OK {
            return failed(Text::new("upstream-returned").with("status", status.as_u16()));
        }
        let Ok(body) = Limited::new(body, READS_LIMIT).collect().await else {
            return failed(Text::new("upstream-unreadable"));
        };
        match serde_json::from_slice::<Reads>(&body.to_bytes()) {
            Ok(found) if found.version == reads::VERSION => Section::Ready(Some(found)),
            _ => failed(Text::new("upstream-unreadable")),
        }
    };
    tokio::time::timeout(TIMEOUT, read)
        .await
        .unwrap_or_else(|_| failed(slow()))
}
