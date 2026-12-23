//! actions-stopwatch を呼ぶ所（決まりは [`super`]）。
use std::collections::HashSet;
use std::time::Duration;

use actions_stopwatch_client::Client;
use actions_stopwatch_client::operation::get_collector_state::GetCollectorStateOutput;
use actions_stopwatch_client::types::{Repo, RunTimeline};
use aws_smithy_types::DateTime;
use lightboard_core::period::Window;
use tokio::time::{Instant, timeout_at};

use super::{Failure, Upstream, ask, slow};

/// 相関図のために待つ長さ（みなの問いの全部で）。CI が無くても図は読めるので、図を長く待たせない。
pub const DRAW_TIMEOUT: Duration = Duration::from_secs(1);

/// 1 ページの試みの数（actions-stopwatch の上限）と、読む試みの上限。
const PAGE_SIZE: i32 = 1000;
pub const MAX_ATTEMPTS: usize = 10_000;

/// 1 度に聞く期間の長さ。
const DAY: i64 = 86_400_000;

/// 期間の記録。
pub struct Reading {
    pub state: GetCollectorStateOutput,
    pub repos: Vec<Repo>,
    pub attempts: Attempts,
}

/// 期間に掛かる run の試み。
pub struct Attempts {
    pub timelines: Vec<RunTimeline>,
    /// 途中で止めて、新しい方だけが在る。
    pub truncated: bool,
}

impl Upstream<Client> {
    /// 期間の記録を、[`DRAW_TIMEOUT`] の内に読む。
    pub async fn read(&self, window: Window) -> Result<Reading, Failure> {
        let deadline = Instant::now() + DRAW_TIMEOUT;
        let (state, repos, attempts) = tokio::try_join!(
            self.in_time(deadline, self.collector()),
            self.in_time(deadline, self.repos()),
            self.attempts(window, deadline, MAX_ATTEMPTS),
        )?;
        Ok(Reading {
            state,
            repos,
            attempts,
        })
    }

    async fn in_time<T>(
        &self,
        deadline: Instant,
        asked: impl Future<Output = Result<T, Failure>>,
    ) -> Result<T, Failure> {
        timeout_at(deadline, asked).await.unwrap_or_else(|_| {
            self.log("read", "timeout");
            Err(Failure::Unavailable(slow()))
        })
    }

    async fn collector(&self) -> Result<GetCollectorStateOutput, Failure> {
        let asked = self.client.get_collector_state().customize();
        let state = asked.mutate_request(ask()).send().await;
        state.map_err(|e| self.failure(&e))
    }

    async fn repos(&self) -> Result<Vec<Repo>, Failure> {
        let asked = self.client.list_repos().customize();
        let repos = asked.mutate_request(ask()).send().await;
        repos
            .map(|output| output.repos)
            .map_err(|e| self.failure(&e))
    }

    /// 期間に掛かる試み。数（`max`）か時間が尽きたら、読めた所までを返す。
    ///
    /// 答えは古い順なので、期間を 1 日ごとに分けて新しい方から聞く（止めた時に残したいのは、新しい方）。読み終えていない日の
    /// 分は、間が抜けるので捨てる。ただし、いちばん新しい日だけで `max` を越えたら、その日の読めた分を返す。
    pub async fn attempts(
        &self,
        window: Window,
        deadline: Instant,
        max: usize,
    ) -> Result<Attempts, Failure> {
        let mut timelines = Vec::new();
        let mut seen = HashSet::new();
        let mut to = window.to;
        while to > window.from {
            let day = Window {
                from: window.from.max(to - DAY),
                to,
            };
            let room = max.saturating_sub(timelines.len());
            let read = self.in_time(deadline, self.day(day, room)).await;
            let (found, whole) = match read {
                Ok(read) => read,
                Err(_) if to < window.to => (Vec::new(), false),
                Err(e) => return Err(e),
            };
            if whole || timelines.is_empty() {
                // 日の境をまたぐ試みは、両方の日の答えに在る。
                let new = |t: &RunTimeline| seen.insert((t.repo.clone(), t.run_id, t.attempt));
                timelines.extend(found.into_iter().filter(new));
            }
            if !whole {
                return Ok(Attempts {
                    timelines,
                    truncated: true,
                });
            }
            to = day.from;
        }
        Ok(Attempts {
            timelines,
            truncated: false,
        })
    }

    /// 1 日の内の試みを、`room` に届くまで。みな読めたかも返す。
    async fn day(&self, day: Window, room: usize) -> Result<(Vec<RunTimeline>, bool), Failure> {
        let mut timelines = Vec::new();
        let mut token = None;
        while timelines.len() < room {
            let page = self
                .client
                .list_run_timelines()
                .from(DateTime::from_millis(day.from))
                .to(DateTime::from_millis(day.to))
                .max_results(PAGE_SIZE)
                .set_next_token(token)
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| self.failure(&e))?;
            timelines.extend(page.timelines);
            token = page.next_token;
            if token.is_none() {
                return Ok((timelines, true));
            }
        }
        Ok((timelines, false))
    }
}
