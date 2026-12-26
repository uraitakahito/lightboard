//! `GET /api/pages?project=…&key=…&…`: ページの一覧。artifact-shelf の記録に、見たレビュー・絞り込みの候補・Key の file を添える。
//!
//! 値の形は artifact-shelf が確かめる（断られたら、その訳を添えて 400）。続きは、答えの `next` を `at` に入れて聞く。一覧の
//! ほかは、読めなくても・遅くても、そこに訳を入れて一覧を返す。
use std::sync::Arc;
use std::time::Duration;

use artifact_shelf_client::Client;
use artifact_shelf_client::operation::get_shrink_status::GetShrinkStatusOutput;
use artifact_shelf_client::types::{
    FacetCount, File as FileRecord, Page as Record, Sender as Placed,
};
use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use lightboard_core::clock;
use lightboard_core::pages::{
    Choice, Counts, File, FileType, Files, Page, Pages, Party, Reply, Review, Sender, Session,
    Shrink, ShrinkRun, ShrinkState, takes_files,
};
use lightboard_core::section::Section;
use time::OffsetDateTime;
use tokio::time::Instant;

use crate::REQUEST_TIMEOUT;
use crate::errors::Refusal;
use crate::params::Params;
use crate::upstream::artifact_shelf::Search;
use crate::upstream::{CANDIDATE_TIMEOUT, Failure, Upstream, Upstreams, millis, slow};

/// 1 度に返すページの数と、file の数。
const PAGE_SIZE: i32 = 200;

/// 守りの層の時間切れ（[`REQUEST_TIMEOUT`]）より、これだけ先に答えを組み始める（一覧が遅かった時も、レビューの印を待って、
/// 一覧ごと落とさない）。
const ANSWER_MARGIN: Duration = Duration::from_millis(500);

pub async fn pages(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Pages>, Refusal> {
    let known = [
        "project",
        "key",
        "kind",
        "role",
        "workspace",
        "q",
        "reply",
        "on",
        "verdict",
        "session",
        "at",
    ];
    let params = Params::read(&uri, &[], &known)?;
    let search = Search {
        project: params.text("project"),
        key: params.text("key"),
        kind: params.text("kind"),
        role: params.text("role"),
        workspace: params.text("workspace"),
        q: params.text("q"),
        reply: params.text("reply"),
        on: params.text("on"),
        verdict: params.text("verdict"),
        session: params.text("session"),
        // いつも新しい順（artifact-shelf の既定）。
        sort: None,
        at: params.text("at"),
        limit: PAGE_SIZE,
    };
    let shelf = &upstreams.artifact_shelf;
    let first = search.at.is_none();
    let folder = match (&search.project, &search.key) {
        (Some(project), Some(key)) if first && takes_files(project, key) => {
            Some((project.clone(), key.clone()))
        }
        _ => None,
    };
    let deadline = Instant::now() + REQUEST_TIMEOUT - ANSWER_MARGIN;
    let found = async {
        let found = shelf.pages(search).await?;
        let paths: Vec<_> = found.pages.iter().map(|page| page.path.clone()).collect();
        let reviews = match paths.is_empty() {
            true => Section::Ready(Vec::new()),
            false => extra(shelf, "レビュー", deadline, shelf.reviews(paths)).await,
        };
        Ok::<_, Failure>((found, reviews))
    };
    let counted = async {
        match first {
            true => Some(extra(shelf, "絞り込みの候補", deadline, shelf.page_facets()).await),
            false => None,
        }
    };
    let filed = async {
        let (project, key) = folder?;
        let both =
            async { tokio::try_join!(shelf.files(&project, &key, PAGE_SIZE), shelf.file_rules()) };
        Some(extra(shelf, "file", deadline, both).await)
    };
    let shrunk = async {
        match first {
            true => Some(extra(shelf, "縮め", deadline, shelf.shrink()).await),
            false => None,
        }
    };
    let (found, counts, files, shrink) = tokio::join!(found, counted, filed, shrunk);
    let (found, reviews) = found.map_err(|e| e.refusal(shelf.name))?;
    let review = |review: artifact_shelf_client::types::ReviewOf| Review {
        target: review.target,
        path: review.path,
        verdict: review.verdict,
    };
    Ok(Json(Pages {
        pages: found.pages.into_iter().map(page).collect(),
        next: found.next_token,
        reviews: reviews.map(|reviews| reviews.into_iter().map(review).collect()),
        counts: counts.map(|counts| {
            counts.map(|facets| Counts {
                waiting: facets.waiting,
                answered: facets.answered,
                review_waiting: facets.review_waiting,
                escalated: facets.escalated,
                verdicts: choices(facets.verdicts),
                senders: choices(facets.senders),
                roles: choices(facets.roles),
                workspaces: choices(facets.workspaces),
                kinds: choices(facets.kinds),
                keys: choices(facets.keys),
                projects: choices(facets.projects),
            })
        }),
        files: files.map(|files| {
            files.map(|(found, rules)| Files {
                files: found.files.into_iter().map(file).collect(),
                cut: found.next_token.is_some(),
                types: rules
                    .types
                    .into_iter()
                    .map(|kind| FileType {
                        ext: kind.ext,
                        media: kind.r#type,
                    })
                    .collect(),
                max_bytes: rules.max_bytes,
            })
        }),
        shrink: shrink.map(|shrink| {
            let now = clock::millis(OffsetDateTime::now_utc());
            shrink.map(|status| shrink_of(status, now))
        }),
    }))
}

/// 縮めの今を、画面の形にして見立てる。
fn shrink_of(status: GetShrinkStatusOutput, now: i64) -> Shrink {
    let run = |run: artifact_shelf_client::types::ShrinkRun| ShrinkRun {
        finished_at: millis(run.finished_at),
        shrunk: run.shrunk.into(),
        skipped: run.skipped.into(),
        failed: run.failed.into(),
        stopped: run.stopped,
    };
    let mut shrink = Shrink {
        enabled: status.enabled,
        running: status.running,
        threshold_bytes: status.threshold_bytes,
        pending_count: status.pending_count,
        pending_bytes: status.pending_bytes,
        shrunk_count: status.shrunk_count,
        saved_bytes: status.saved_bytes,
        last_shrunk_at: status.last_shrunk_at.map(millis),
        last_run: status.last_run.map(run),
        state: ShrinkState::Fine,
    };
    shrink.state = ShrinkState::judge(&shrink, now);
    shrink
}

/// 一覧に添える物を、[`CANDIDATE_TIMEOUT`] と `deadline` の、早い方までに引く。`what` は、記録に書く名。
async fn extra<T>(
    shelf: &Upstream<Client>,
    what: &str,
    deadline: Instant,
    asked: impl Future<Output = Result<T, Failure>>,
) -> Section<T> {
    let until = deadline.min(Instant::now() + CANDIDATE_TIMEOUT);
    let answer = tokio::time::timeout_at(until, asked).await;
    let answer = answer.unwrap_or_else(|_| {
        tracing::warn!(what, "ページの一覧に添える物を、時間内に引けない");
        Err(Failure::Unavailable(slow()))
    });
    answer.map_err(|e| e.refusal(shelf.name).why).into()
}

/// 候補。空の値（書かずに置いたページ）は、画面の URL に書けないので出さない。
fn choices(counts: Vec<FacetCount>) -> Vec<Choice> {
    let choice = |c: FacetCount| Choice {
        value: c.value,
        count: c.count,
        note: c.note,
    };
    let named = counts.into_iter().filter(|c| !c.value.is_empty());
    named.map(choice).collect()
}

pub(crate) fn page(record: Record) -> Page {
    let answered = record.answered_at.is_some();
    let asked = answered || record.asked_at.is_some();
    Page {
        path: record.path,
        project: record.project,
        key: record.key,
        kind: record.kind,
        n: record.n,
        title: record.title,
        role: record.role,
        workspace: record.workspace,
        created_at: millis(record.created_at),
        sender: record.sender.map(sender),
        reply: asked.then(|| Reply {
            answered,
            on: Party::read(record.waits_on.as_deref()),
        }),
        verdict: record.verdict,
        targets: record.targets.unwrap_or_default(),
    }
}

/// 送り手。生成した client は、答えに無い欄を空の字で埋めるので、id か名の空のセッションは、確かめられなかった物とする。
pub(crate) fn sender(placed: Placed) -> Sender {
    let session = placed.session.map(|session| Session {
        id: session.id,
        name: session.name,
    });
    Sender {
        reference: placed.r#ref,
        session: session.filter(|session| !session.id.is_empty() && !session.name.is_empty()),
    }
}

fn file(record: FileRecord) -> File {
    File {
        name: format!("{}-{}.{}", record.name, record.n, record.ext),
        path: record.path,
        media: record.r#type,
        size: record.size,
        role: record.role,
        created_at: millis(record.created_at),
        sender: record.sender.map(sender),
    }
}
