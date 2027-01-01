//! `GET /api/board`（引数は `hours` だけ。GitHub の台座の長さ）: 現況の材料。castlist・message-records・artifact-shelf・actions-stopwatch に同時に聞き、core の計算
//! （[`lightboard_core::board`]）でまとめて返す。
//!
//! どれかが読めなくても、読めた節は出す（上流が読めなくても 200。引数の誤りは 400）。画面は、知らせのたびと、時々に読み直す。
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::Uri;
use castlist_client::types::{SessionRow, Work as Record};
use lightboard_core::board::{
    self, Board, DEFAULT_HOURS, HOURS, Messages, Present, Shelf, Source, Wait, WaitKind, Work,
};
use lightboard_core::graph::ci::{self, Attempt, Ci};
use lightboard_core::messages::WAITING;
use lightboard_core::period::Window;
use lightboard_core::section::Section;
use lightboard_core::tasks::{DAY_MS, DEFAULT_DAYS, folder_name};
use lightboard_core::text::Text;
use lightboard_core::{clock, pages};
use time::OffsetDateTime;
use tokio::time::{Instant, timeout_at};

use crate::errors::Refusal;
use crate::messages::message;
use crate::network;
use crate::pages::page;
use crate::params::{Params, invalid};
use crate::tasks::{READING, left, read};
use crate::upstream::castlist::{Sessions, WorkRows};
use crate::upstream::{Failure, Upstream, Upstreams, by, deadline, message_records, millis};

const HOUR_MS: i64 = 60 * 60 * 1000;

/// 仕事の記録を、1 度に引く長さ。ListWork は古い順に返すので、短く区切って新しい方から引く（読み切れない時に、古い方が落ちる）。
const WORK_MS: i64 = 6 * HOUR_MS;

/// 届いていない物・返事を待つページ・新しいページの、読む数。
const UNDELIVERED: i32 = 100;
const WAITING_PAGES: i32 = 100;
const RECENT_PAGES: i32 = 40;

pub async fn board(
    State(upstreams): State<Arc<Upstreams>>,
    uri: Uri,
) -> Result<Json<Board>, Refusal> {
    let params = Params::read(&uri, &[], &["hours"])?;
    // GitHub の台座の長さ。CI の試みと、切らずに渡す merged の行を、この長さだけ読む。
    let length = hours(&params)? * HOUR_MS;
    let now = clock::millis(OffsetDateTime::now_utc());
    // 返事待ちは、課題の一覧の初めの期間と同じだけ読む（短いと、いちばん長く待っている物が落ちる）。
    let days = since(now, DEFAULT_DAYS * DAY_MS);
    let (sessions, messages, left, pages, ci, work) = tokio::join!(
        sessions(&upstreams),
        messages(&upstreams, days.from),
        left(&upstreams.castlist, Sessions::Active(days)),
        shelf(&upstreams),
        network::ci(&upstreams, since(now, length)),
        work(&upstreams, now),
    );
    let tasks = sessions.ready().map(|rows| board::tasks_of(rows));
    let tasks = tasks.unwrap_or_default();
    let ci = ci.map(|ci| ci.map(|source| checks(&source, since(now, length), now, &tasks)));
    Ok(Json(board::build(Source {
        now,
        sessions,
        messages,
        since: upstreams.exchanges_since,
        left,
        pages,
        ci,
        work,
        merges_since: now - length,
        org: upstreams.org.clone(),
    })))
}

fn since(now: i64, length: i64) -> Window {
    Window {
        from: now - length,
        to: now,
    }
}

/// 引数 `hours`（[`HOURS`] のどれか。無ければ [`DEFAULT_HOURS`]）。
fn hours(params: &Params) -> Result<i64, Refusal> {
    let Some(hours) = params.text("hours") else {
        return Ok(DEFAULT_HOURS);
    };
    let known = hours.parse().ok().filter(|hours| HOURS.contains(hours));
    known.ok_or_else(|| {
        let known = HOURS.map(|hours| hours.to_string());
        let known = known.each_ref().map(String::as_str);
        invalid(
            Text::new("params-hours")
                .with("name", "hours")
                .with("known", known),
        )
    })
}

/// `tasks` は、照らす名と、結ぶ課題の Key の組（[`board::tasks_of`]）。試みの区間（時系列の図の物）は、現況が使わないので
/// 空にして返す（答えを小さくする）。
fn checks(source: &ci::Source, window: Window, now: i64, tasks: &[(String, String)]) -> Ci {
    let tasks = tasks
        .iter()
        .map(|(name, task)| (name.as_str(), task.as_str()));
    let mut ci = ci::build(source, window, now, tasks);
    ci.attempts = drawn(std::mem::take(&mut ci.attempts), now);
    for attempt in &mut ci.attempts {
        attempt.running = Vec::new();
        attempt.waiting = Vec::new();
    }
    ci
}

/// 現況の台座が読む試みだけを残す（並びは変えない。24 時間では 1,800 を越え、答えが 1 MB ほどになるため）。組ごとに、始まりと
/// 終わり（走っている物・終わりの無い物は `now`）の両方で、ほかの試みに負けない物（始まりの遅い順に見て、それまでより終わりの
/// 遅い物）を残す。全ての試みの中からと、数える試み（走っている・時間の上限で切れた・通った・落ちた）の中からの 2 つ。画面は、
/// 終わりが長さの内の試みのうち始まりのいちばん遅い物を読むので、長さがどれでも、その物はここで残る（始まりが早く終わりの遅い、
/// 長く走った試みも落とさない）。組は、塊の色の repo と workflow・弧の課題の Key と repo と workflow（PR の run）・release の柱の
/// repo と tag と workflow（push の run）。workflow ごとに残すのは、1 つの PR で ci.yml と docs.yml が走る repo で、落ちた ci を
/// 見落とさないため。
fn drawn(attempts: Vec<Attempt>, now: i64) -> Vec<Attempt> {
    fn counted(attempt: &Attempt) -> bool {
        attempt.live
            || attempt.hit_time_limit
            || matches!(
                attempt.conclusion.as_deref(),
                Some("success" | "failure" | "timed_out" | "startup_failure")
            )
    }
    let task = |attempt: &Attempt| {
        let lane = attempt.lane.as_deref().map(|lane| {
            let head = lane.split('.').next().unwrap_or(lane);
            head.to_ascii_lowercase()
        });
        lane.or_else(|| attempt.key.clone())
    };
    // 試み 1 つが入る組（名・repo・workflow）。
    let groups = |attempt: &Attempt| {
        let group = |name: String| (name, attempt.repo.clone(), attempt.workflow.clone());
        let mut out = vec![group("repo".to_owned())];
        if attempt.event == "pull_request"
            && let Some(task) = task(attempt)
        {
            out.push(group(format!("pr {task}")));
        }
        if attempt.event == "push"
            && let Some(branch) = attempt.branch.as_deref().filter(|b| b.starts_with('v'))
        {
            out.push(group(format!("tag {branch}")));
        }
        out
    };
    let end = |attempt: &Attempt| {
        let end = attempt.end.filter(|_| !attempt.live);
        end.unwrap_or(now)
    };
    // 組（と、数える物だけか）ごとの試みの番号。
    let mut members: HashMap<(String, String, String, bool), Vec<usize>> = HashMap::new();
    for (n, attempt) in attempts.iter().enumerate() {
        for (name, repo, workflow) in groups(attempt) {
            let key = (name, repo, workflow, false);
            if counted(attempt) {
                let mut key = key.clone();
                key.3 = true;
                members.entry(key).or_default().push(n);
            }
            members.entry(key).or_default().push(n);
        }
    }
    let mut kept: HashSet<usize> = HashSet::new();
    for mut group in members.into_values() {
        let order = |n: &usize| (attempts[*n].start, attempts[*n].attempt);
        group.sort_by_key(|n| std::cmp::Reverse(order(n)));
        let mut latest = None;
        for n in group {
            let end = end(&attempts[n]);
            if latest.is_none_or(|latest| end > latest) {
                kept.insert(n);
                latest = Some(end);
            }
        }
    }
    attempts
        .into_iter()
        .enumerate()
        .filter_map(|(n, attempt)| kept.contains(&n).then_some(attempt))
        .collect()
}

/// 答えを節にする。
pub(crate) fn section<C, T>(upstream: &Upstream<C>, answer: Result<T, Failure>) -> Section<T> {
    let answer: Result<T, Text> = answer.map_err(|e| e.refusal(upstream.name).why);
    answer.into()
}

pub(crate) async fn sessions(upstreams: &Upstreams) -> Section<Vec<Present>> {
    let castlist = &upstreams.castlist;
    let rows = section(castlist, castlist.present().await);
    rows.map(|rows| rows.into_iter().map(present).collect())
}

fn present(mut row: SessionRow) -> Present {
    let wait = row.wait.take().map(|wait| Wait {
        kind: WaitKind::parse(&wait.kind),
        text: wait.text,
        hand: wait.hand,
        changed: millis(wait.changed_at),
        skewed: wait.skewed,
    });
    Present {
        wait,
        active: row.last_active_at.map(millis),
        row: network::row(row),
    }
}

async fn messages(upstreams: &Upstreams, from: i64) -> Section<Messages> {
    let message_records = &upstreams.message_records;
    let undelivered = message_records.messages(message_records::Search {
        state: Some(WAITING.to_owned()),
        limit: UNDELIVERED,
        ..message_records::Search::default()
    });
    let recent = read(
        message_records,
        message_records::Search::default(),
        Some(from),
    );
    let answer = tokio::try_join!(recent, undelivered);
    section(message_records, answer).map(|((recent, partial), undelivered)| {
        let oldest = recent.last().map(|m| m.sent_at);
        Messages {
            from: oldest.filter(|_| partial).unwrap_or(from),
            partial,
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

/// 直近 1 日の仕事の記録と、読み切れなかったかの印。
async fn work(upstreams: &Upstreams, now: i64) -> Section<(Vec<Work>, bool)> {
    let castlist = &upstreams.castlist;
    section(castlist, recent_work(castlist, now).await)
}

/// 新しい方から、区切りごとに引く。初めの区切りが読めなければ誤り、後の区切りなら、読めた所まで。
async fn recent_work(
    castlist: &Upstream<castlist_client::Client>,
    now: i64,
) -> Result<(Vec<Work>, bool), Failure> {
    let (limit, until) = (deadline(), Instant::now() + READING);
    let part = |n: i64| castlist.work(since(now - n * WORK_MS, WORK_MS));
    let mut out = works(by(limit, part(0)).await?);
    for n in 1..DAY_MS / WORK_MS {
        let Ok(Ok(read)) = timeout_at(until, part(n)).await else {
            tracing::warn!("仕事の記録の古い方が読めず、{} 件で止めた", out.len());
            return Ok((out, true));
        };
        out.extend(works(read));
    }
    Ok((out, false))
}

fn works(read: WorkRows) -> Vec<Work> {
    let WorkRows {
        rows,
        names,
        projects,
    } = read;
    let work = |record: Record| Work {
        // 輪の project の名は、メンバーの行と同じく、folder の path から作る。
        project: record
            .session_id
            .as_ref()
            .and_then(|id| projects.get(id))
            .map(|folder| folder_name(folder)),
        by: record.session_id.and_then(|id| names.get(&id).cloned()),
        id: record.id,
        kind: record.kind,
        key: record.key,
        at: millis(record.occurred_at),
        verdict: record.verdict,
        target: record.target,
    };
    rows.into_iter().map(work).collect()
}
