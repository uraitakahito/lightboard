//! 筋に添える CI（GitHub Actions の run の試み）。
//!
//! - **課題**は、branch の名（`<Key>/<段>`）から読む。push の run は、merge の commit の 1 行目の branch からも読む。
//!   読んだ Key は、筋の Key のほか、筋のセッションの外へ書く名（[`super::lanes::Row::external_key`]。共有の課題の対の課題を
//!   受け持つメンバーは、名簿の Key が `local-12`、branch の頭が Jira の Key（`abc-12`）になる）とも照らす（[`build`]）。
//! - **待ち**は、どの job も動かずに runner を待った間のうち、[`LONG_WAIT`] より長い物だけ。長さは、期間で切る前の物で見る。
//! - **終わっていない試み**は、最後に見た時刻で切る（収集が止まっている間に、終わったかもしれない）。
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::lanes::fold;
use crate::period::Window;

const MINUTE: i64 = 60_000;

const LONG_WAIT: i64 = 3 * MINUTE;

/// 終わっていない試みを、今も走っていると言える、最後に見てからの長さ（一覧を取る間は、既定で 2 分）。
const FRESH: i64 = 10 * MINUTE;

/// どの課題の物でもない run の起こされ方。
const UNBOUND: [&str; 2] = ["schedule", "workflow_dispatch"];

/// CI の記録。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ci {
    pub state: State,
    /// 今の様子になった時刻。
    pub state_since: Option<i64>,
    /// 待ちから再開する時刻（待っていて、まだ来ていない時だけ）。
    pub resumes: Option<i64>,
    /// どの repo の一覧も、ここまでは取り終えている。1 度も取れていない repo が在れば無い。
    pub until: Option<i64>,
    /// 期間の始めより後に記録の始まった repo が在れば、その（いちばん遅い）始まり。
    pub since: Option<i64>,
    pub repos: Vec<Repo>,
    /// 期間に描く物の在る試み（始まりの順）。
    pub attempts: Vec<Attempt>,
    /// 試みを読み切れず、新しい方だけが在る。
    pub truncated: bool,
}

/// 収集の様子。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Running,
    /// 要求の上限などで待っている。
    Waiting,
    Stopped,
}

/// 測っている repo。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    pub name: String,
    /// 一覧を最後に取り終えた時刻。
    pub until: Option<i64>,
    /// 記録の始まり。
    pub since: Option<i64>,
    /// 一覧を続けて取り損ねた数。
    pub failures: i32,
}

/// run の試み 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub repo: String,
    pub run: i64,
    pub attempt: i32,
    /// workflow の file の path。
    pub workflow: String,
    pub event: String,
    pub branch: Option<String>,
    /// commit の 1 行目。
    pub title: Option<String>,
    /// 課題の Key（小文字）と、その筋が図に在れば、筋の Key（[`super::lanes::Lane::key`]。外へ書く名で結んだ物も）。
    pub key: Option<String>,
    pub lane: Option<String>,
    /// GitHub の語（`in_progress`・`completed` など）と、終わった試みの結び（`success`・`failure` など）。
    pub status: String,
    pub conclusion: Option<String>,
    /// 時間の上限で切れた job が在る。
    pub hit_time_limit: bool,
    /// GitHub の画面。
    pub url: String,
    /// 始まりと終わり（期間で切らない）。
    pub start: i64,
    pub end: Option<i64>,
    /// 今走っている。
    pub live: bool,
    /// 落ちて終わった時刻（期間の中の物だけ）。
    pub failed_at: Option<i64>,
    /// どれかの job が動いていた間と、runner を長く待った間（期間で切った物）。
    pub running: Vec<Span>,
    pub waiting: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

/// actions-stopwatch から読んだ物。
#[derive(Clone, Debug)]
pub struct Source {
    pub state: State,
    pub state_since: Option<i64>,
    pub resumes: Option<i64>,
    pub repos: Vec<Repo>,
    pub runs: Vec<Run>,
    pub truncated: bool,
}

/// 始まりと終わり（続いていれば、終わりは無い）。
pub type Open = (i64, Option<i64>);

/// 読んだ試み 1 つ。
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub repo: String,
    pub run: i64,
    pub attempt: i32,
    pub workflow: String,
    pub event: String,
    pub branch: Option<String>,
    pub title: Option<String>,
    pub status: String,
    pub conclusion: Option<String>,
    pub hit_time_limit: bool,
    pub url: String,
    pub started: i64,
    pub ended: Option<i64>,
    /// job の中身を読めているか（読めていない間は、下の区間が空か、前の物）。
    pub jobs_known: bool,
    /// 最後に見た時刻。
    pub seen: i64,
    pub waiting: Vec<Open>,
    pub running: Vec<Open>,
}

/// branch の名（`<Key>/<段>`）の、課題の Key（`t-abcd`・`ea-1`・`local-12` の形）。
pub fn key_of_branch(branch: &str) -> Option<&str> {
    let (key, stage) = branch.split_once('/')?;
    let (space, number) = key.split_once('-')?;
    let alphanumeric = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric());
    let local = space.eq_ignore_ascii_case("t") && number.len() == 4 && alphanumeric(number);
    let tracked = space.len() >= 2
        && space.starts_with(|c: char| c.is_ascii_alphabetic())
        && alphanumeric(space)
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit());
    (!stage.is_empty() && (local || tracked)).then_some(key)
}

/// merge の commit の 1 行目（GitHub が作る `Merge pull request #12 from <owner>/<branch>`）の branch。
fn merged_branch(title: &str) -> Option<&str> {
    let (_, from) = title
        .strip_prefix("Merge pull request #")?
        .split_once(" from ")?;
    Some(from.split_once('/')?.1)
}

impl Run {
    fn key(&self) -> Option<&str> {
        if UNBOUND.contains(&self.event.as_str()) {
            return None;
        }
        let branch = self.branch.as_deref().and_then(key_of_branch);
        // push でない run の題は、その時の main の頭の物で、この run の課題とは限らない。
        let title = self.title.as_deref().filter(|_| self.event == "push");
        branch.or_else(|| key_of_branch(merged_branch(title?)?))
    }

    /// 動いていた間と、長く待った間（期間で切る前）。
    fn spans(&self) -> (Vec<Span>, Vec<Span>) {
        let whole = [(self.started, Some(self.ended.unwrap_or(self.seen)))];
        let known = self.jobs_known || !self.running.is_empty() || !self.waiting.is_empty();
        let (running, waiting): (&[Open], &[Open]) = match self.status.as_str() {
            _ if known => (&self.running, &self.waiting),
            // job の中身がまだ無い: 試みの状態から 1 本にする。
            _ if self.ended.is_some() => (&whole, &[]),
            "in_progress" => (&whole, &[]),
            "queued" | "requested" => (&[], &whole),
            // 承認や並びの待ち。runner の待ちではない。
            _ => (&[], &[]),
        };
        let running = join(running, self.seen);
        let mut waiting = without(&join(waiting, self.seen), &running);
        waiting.retain(|span| span.end - span.start > LONG_WAIT);
        (running, waiting)
    }

    /// 落ちて終わった時刻（時間の上限で切れた物も。ほかの取り消しは入れない）。
    fn failed_at(&self) -> Option<i64> {
        let failures = ["failure", "timed_out", "startup_failure"];
        let failed = self
            .conclusion
            .as_deref()
            .is_some_and(|c| failures.contains(&c));
        self.ended.filter(|_| failed || self.hit_time_limit)
    }
}

/// 続いている物を `seen` で閉じ、始めの順に並べ、重なる物と続く物を 1 つにする。
fn join(spans: &[Open], seen: i64) -> Vec<Span> {
    let mut closed: Vec<Span> = spans
        .iter()
        .map(|&(start, end)| Span {
            start,
            end: end.unwrap_or(seen),
        })
        .filter(|span| span.end > span.start)
        .collect();
    closed.sort_unstable_by_key(|span| (span.start, span.end));
    let mut out: Vec<Span> = Vec::new();
    for span in closed {
        match out.last_mut() {
            Some(last) if span.start <= last.end => last.end = last.end.max(span.end),
            _ => out.push(span),
        }
    }
    out
}

/// `spans` から `cut` と重なる間を除く（どちらも [`join`] した物）。
fn without(spans: &[Span], cut: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    for span in spans {
        let mut start = span.start;
        for cut in cut
            .iter()
            .filter(|c| c.end > span.start && c.start < span.end)
        {
            out.push(Span {
                start,
                end: cut.start,
            });
            start = cut.end;
        }
        out.push(Span {
            start,
            end: span.end,
        });
    }
    out.retain(|span| span.end > span.start);
    out
}

/// 期間の外を切る。
fn clip(spans: Vec<Span>, window: Window) -> Vec<Span> {
    spans
        .into_iter()
        .map(|span| Span {
            start: span.start.max(window.from),
            end: span.end.min(window.to),
        })
        .filter(|span| span.end > span.start)
        .collect()
}

/// 読んだ物を、期間と、図に在る筋に合わせる。`lanes` は、run の課題の Key と照らす名と、それで結ぶ筋の Key の組（筋の Key は
/// 自身と、外へ書く名と）。大小を見ずに照らし、同じ名が何度も来れば、先の物で結ぶ（筋の Key を先に渡す）。
pub fn build<'a>(
    source: &Source,
    window: Window,
    now: i64,
    lanes: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Ci {
    let mut bound: HashMap<String, &str> = HashMap::new();
    for (name, lane) in lanes {
        bound.entry(fold(name)).or_insert(lane);
    }
    // 今走っていると言えるのは、期間が今まで届き、収集が止まっておらず、近ごろ見た試みだけ。
    let watched = window.to >= now && source.state != State::Stopped;
    let attempt = |run: &Run| {
        let (running, waiting) = run.spans();
        let (running, waiting) = (clip(running, window), clip(waiting, window));
        let inside = |at: &i64| (window.from..=window.to).contains(at);
        let failed_at = run.failed_at().filter(inside);
        if running.is_empty() && waiting.is_empty() && failed_at.is_none() {
            return None;
        }
        let key = run.key().map(fold);
        Some(Attempt {
            repo: run.repo.clone(),
            run: run.run,
            attempt: run.attempt,
            workflow: run.workflow.clone(),
            event: run.event.clone(),
            branch: run.branch.clone(),
            title: run.title.clone(),
            lane: key
                .as_ref()
                .and_then(|key| bound.get(key))
                .map(|&key| key.to_owned()),
            key,
            status: run.status.clone(),
            conclusion: run.conclusion.clone(),
            hit_time_limit: run.hit_time_limit,
            url: run.url.clone(),
            start: run.started,
            end: run.ended,
            live: watched && run.ended.is_none() && run.seen >= now - FRESH,
            failed_at,
            running,
            waiting,
        })
    };
    let mut attempts: Vec<Attempt> = source.runs.iter().filter_map(attempt).collect();
    attempts.sort_by(|a, b| {
        (a.start, &a.repo, a.run, a.attempt).cmp(&(b.start, &b.repo, b.run, b.attempt))
    });
    let until: Option<Vec<i64>> = source.repos.iter().map(|repo| repo.until).collect();
    let since = source.repos.iter().filter_map(|repo| repo.since).max();
    let waits = |at: &i64| source.state == State::Waiting && *at > now;
    Ci {
        state: source.state,
        state_since: source.state_since,
        resumes: source.resumes.filter(waits),
        until: until.and_then(|all| all.into_iter().min()),
        since: since.filter(|since| *since > window.from),
        repos: source.repos.clone(),
        attempts,
        truncated: source.truncated,
    }
}
