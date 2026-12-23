//! castlist を呼ぶ所（決まりは [`super`]）。
use std::collections::{HashMap, HashSet};
use std::time::Duration;

use aws_smithy_types::{DateTime, Document};
use castlist_client::Client;
use castlist_client::operation::get_session::GetSessionOutput;
use castlist_client::operation::get_session_lineage::GetSessionLineageOutput;
use castlist_client::operation::list_sessions::ListSessionsOutput;
use castlist_client::operation::list_usage::ListUsageOutput;
use castlist_client::types::{
    GraphNode, Link, SessionRow, TimelineEvent, Usage, UsageSession, Work,
};
use lightboard_core::period::Window;
use lightboard_core::text::Text;
use lightboard_core::usage::Cut;
use tokio::time::{Instant, timeout_at};

use super::{Failure, TIMEOUT, Upstream, ask, slow};

/// ページをみな引く期限を、問い 1 つの時間切れ（[`TIMEOUT`]）より前に置く幅。同じ時刻だと、2 ページ目より後の問いの時間切れが
/// 先に来て、読めた行を捨てる。
const DEADLINE_MARGIN: Duration = Duration::from_millis(250);

/// ListUsage の 1 ページの行の数（castlist の上限）と、引くページの上限。
const USAGE_PAGE_SIZE: i32 = 1000;
const USAGE_MAX_PAGES: usize = 50;

/// ListSessions の 1 ページの行の数（castlist の上限）。
const SESSIONS_PAGE_SIZE: i32 = 1000;

/// ListWork の 1 ページの行の数（castlist の上限）と、引くページの上限。
const WORK_PAGE_SIZE: i32 = 1000;
const WORK_MAX_PAGES: usize = 5;

/// 相関図のセッションを引くページの上限。
const LANES_MAX_PAGES: usize = 10;

/// みな引くセッション。
#[derive(Clone, Copy, Debug)]
pub enum Sessions<'a> {
    /// 期間に稼働した物。
    Active(Window),
    /// この Key のメンバーの物。
    Key(&'a str),
}

/// 期間の内の、使用量の行（ListUsage のページを、みな引いた物）。
pub struct UsageRows {
    /// castlist が、初めのページを読み始めた時刻。
    pub as_of: DateTime,
    /// セッションの id と、その行。
    pub rows: Vec<(String, Usage)>,
    /// 行に出てきたセッション（ページをまたいで、id で 1 つにした物）。
    pub sessions: Vec<UsageSession>,
    /// 途中で止めた訳（`rows` は、そこまでの分）。
    pub cut: Option<Cut>,
}

/// 期間に稼働したセッション（最初の登場の順）。
pub struct Active {
    /// castlist が、初めのページを読み始めた時刻。
    pub as_of: DateTime,
    pub rows: Vec<SessionRow>,
    /// 多すぎて、途中で止めた。
    pub truncated: bool,
}

/// 期間の仕事の記録（受けた順）。
pub struct WorkRows {
    pub rows: Vec<Work>,
    /// 行に出てきたセッションの id と、その名。
    pub names: HashMap<String, String>,
    /// 多すぎて、途中で止めた。
    pub truncated: bool,
}

/// 期間に登録されたセッションの、線と出来事（GetTimeline）。
pub struct Timeline {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<Link>,
    /// セッションの id と、その出来事（受けた順。`nodes` のセッションの物は、期間の外の物も、みな在る）。
    pub events: Vec<(String, TimelineEvent)>,
}

impl Upstream<Client> {
    /// 期間の内の、使用量の行。次のページの印をたどって、みな引く（[`USAGE_MAX_PAGES`] ページまで）。
    ///
    /// 待つのは、全部のページで [`TIMEOUT`] まで。初めのページが間に合わなければ誤り、2 ページ目より後なら、読めた分を返す。
    pub async fn usage(&self, window: Window, labels: &[String]) -> Result<UsageRows, Failure> {
        self.usage_of(window, labels, None).await
    }

    /// [`Upstream::usage`] を、セッション `id` の行だけにした物。
    pub async fn session_usage(&self, window: Window, id: &str) -> Result<UsageRows, Failure> {
        self.usage_of(window, &[], Some(id)).await
    }

    async fn usage_of(
        &self,
        window: Window,
        labels: &[String],
        session: Option<&str>,
    ) -> Result<UsageRows, Failure> {
        let deadline = Instant::now() + TIMEOUT - DEADLINE_MARGIN;
        let Ok(first) = timeout_at(deadline, self.usage_page(window, labels, session, None)).await
        else {
            self.log("ListUsage", "timeout");
            return Err(Failure::Unavailable(slow()));
        };
        let mut page = first?;
        let mut out = UsageRows {
            as_of: page.as_of,
            rows: Vec::new(),
            sessions: Vec::new(),
            cut: None,
        };
        let mut seen = HashSet::new();
        for asked in 1.. {
            // 生成した client は、答えに無い欄を空の並びと空の字で埋める。行が在るのにセッションが空・id が空なら、
            // 読めない答えとする。
            let sessions = page.sessions.unwrap_or_default();
            if sessions.is_empty() && !page.usage.is_empty() {
                return Err(Failure::Unavailable(self.unreadable("ListUsage")));
            }
            for mut row in page.usage {
                match row.session_id.take().filter(|id| !id.is_empty()) {
                    Some(id) => out.rows.push((id, row)),
                    None => return Err(Failure::Unavailable(self.unreadable("ListUsage"))),
                }
            }
            out.sessions
                .extend(sessions.into_iter().filter(|s| seen.insert(s.id.clone())));
            let Some(token) = page.next_token else { break };
            if asked == USAGE_MAX_PAGES {
                out.cut = Some(Cut::Rows);
                break;
            }
            let next = self.usage_page(window, labels, session, Some(token));
            page = match timeout_at(deadline, next).await {
                Ok(Ok(next)) => next,
                // 次のページの印を断られた: 人の打った問いの誤りではない。
                Ok(Err(Failure::Rejected(detail))) => {
                    let why = Text::new("upstream-next-page").with("detail", detail);
                    return Err(Failure::Unavailable(why));
                }
                Ok(Err(e)) => return Err(e),
                Err(_) => {
                    self.log("ListUsage", "timeout");
                    out.cut = Some(Cut::Time);
                    break;
                }
            };
        }
        Ok(out)
    }

    /// ListUsage の 1 ページ。
    async fn usage_page(
        &self,
        window: Window,
        labels: &[String],
        session: Option<&str>,
        token: Option<String>,
    ) -> Result<ListUsageOutput, Failure> {
        self.client
            .list_usage()
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to))
            .set_label((!labels.is_empty()).then(|| labels.to_vec()))
            .set_session_id(session.map(str::to_owned))
            .max_results(USAGE_PAGE_SIZE)
            .set_next_token(token)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 期間に稼働したか、Key が `key` のセッションを、みな。引き切れなければ誤り（一部だけでは、居なくなったと言えない）。
    pub async fn sessions(&self, which: Sessions<'_>) -> Result<Vec<SessionRow>, Failure> {
        let (window, label) = match which {
            Sessions::Active(window) => (Some(window), None),
            Sessions::Key(key) => (None, Some(format!("tpm.key:{key}"))),
        };
        let mut out = Vec::new();
        let mut token = None;
        loop {
            let page = self
                .client
                .list_sessions()
                .set_active_from(window.map(|window| DateTime::from_millis(window.from)))
                .set_active_to(window.map(|window| DateTime::from_millis(window.to)))
                .set_label(label.clone().map(|label| vec![label]))
                .max_results(SESSIONS_PAGE_SIZE)
                .set_next_token(token)
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| self.failure(&e))?;
            out.extend(page.sessions);
            token = page.next_token;
            if token.is_none() {
                return Ok(out);
            }
        }
    }

    /// 期間に稼働したセッションを、新しく登場した順に、`limit` まで。
    pub async fn active_sessions(
        &self,
        window: Window,
        limit: i32,
    ) -> Result<ListSessionsOutput, Failure> {
        self.client
            .list_sessions()
            .active_from(DateTime::from_millis(window.from))
            .active_to(DateTime::from_millis(window.to))
            .sort("entered")
            .order("desc")
            .max_results(limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 今稼働中のセッション（登場の順に、1 ページまで）。
    pub async fn present(&self) -> Result<Vec<SessionRow>, Failure> {
        let asked = self
            .client
            .list_sessions()
            .active(true)
            .sort("entered")
            .max_results(SESSIONS_PAGE_SIZE);
        let page = asked.customize().mutate_request(ask()).send().await;
        page.map(|page| page.sessions).map_err(|e| self.failure(&e))
    }

    /// 期間の、セッションの id ごとの道具の呼びの数。
    pub async fn tool_calls(&self, window: Window) -> Result<HashMap<String, i64>, Failure> {
        let asked = self
            .client
            .get_tool_use_frame()
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to));
        let frame = asked.customize().mutate_request(ask()).send().await;
        let frame = frame.map_err(|e| self.failure(&e))?;
        let column = |name: &str| {
            let at = frame.fields.iter().position(|field| field.name == name)?;
            frame.values.get(at)
        };
        let (Some(ids), Some(counts)) = (column("sessionId"), column("toolCalls")) else {
            return Err(Failure::Unavailable(self.unreadable("GetToolUseFrame")));
        };
        let mut calls = HashMap::new();
        for (id, count) in ids.iter().zip(counts) {
            if let (Some(Document::String(id)), Some(Document::Number(count))) = (id, count) {
                *calls.entry(id.clone()).or_default() += count.to_f64_lossy() as i64;
            }
        }
        Ok(calls)
    }

    /// 期間の仕事の記録を、[`WORK_MAX_PAGES`] ページまで。
    pub async fn work(&self, window: Window) -> Result<WorkRows, Failure> {
        let mut out = WorkRows {
            rows: Vec::new(),
            names: HashMap::new(),
            truncated: false,
        };
        let mut token = None;
        for _ in 0..WORK_MAX_PAGES {
            let asked = self
                .client
                .list_work()
                .from(DateTime::from_millis(window.from))
                .to(DateTime::from_millis(window.to))
                .max_results(WORK_PAGE_SIZE)
                .set_next_token(token);
            let page = asked.customize().mutate_request(ask()).send().await;
            let page = page.map_err(|e| self.failure(&e))?;
            let sessions = page.sessions.unwrap_or_default().into_iter();
            out.names.extend(sessions.map(|s| (s.id, s.name)));
            out.rows.extend(page.work);
            token = page.next_token;
            if token.is_none() {
                return Ok(out);
            }
        }
        out.truncated = true;
        Ok(out)
    }

    /// 期間に稼働したセッションを、最初の登場の順に、[`LANES_MAX_PAGES`] ページまで。
    pub async fn active(&self, window: Window, label: Option<&str>) -> Result<Active, Failure> {
        let ask = |token| {
            self.client
                .list_sessions()
                .active_from(DateTime::from_millis(window.from))
                .active_to(DateTime::from_millis(window.to))
                .set_label(label.map(|label| vec![label.to_owned()]))
                .sort("entered")
                .order("asc")
                .max_results(SESSIONS_PAGE_SIZE)
                .set_next_token(token)
                .customize()
                .mutate_request(ask())
                .send()
        };
        let mut page = ask(None).await.map_err(|e| self.failure(&e))?;
        let mut out = Active {
            as_of: page.as_of,
            rows: Vec::new(),
            truncated: false,
        };
        for asked in 1.. {
            out.rows.extend(page.sessions);
            let Some(token) = page.next_token else { break };
            if asked == LANES_MAX_PAGES {
                out.truncated = true;
                break;
            }
            page = ask(Some(token)).await.map_err(|e| self.failure(&e))?;
        }
        Ok(out)
    }

    /// 期間に登録されたセッションと、それに触れる線の、線と出来事。
    pub async fn timeline(&self, window: Window, label: Option<&str>) -> Result<Timeline, Failure> {
        let output = self
            .client
            .get_timeline()
            .set_label(label.map(str::to_owned))
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))?;
        let mut events = Vec::new();
        for mut event in output.events {
            match event.session_id.take().filter(|id| !id.is_empty()) {
                Some(id) => events.push((id, event)),
                None => return Err(Failure::Unavailable(self.unreadable("GetTimeline"))),
            }
        }
        Ok(Timeline {
            nodes: output.nodes,
            edges: output.edges,
            events,
        })
    }

    /// セッション 1 つ。無ければ `None`。
    pub async fn session(&self, id: &str) -> Result<Option<GetSessionOutput>, Failure> {
        let asked = self.client.get_session().session_id(id).customize();
        match asked.mutate_request(ask()).send().await {
            Ok(session) => Ok(Some(session)),
            Err(e) if e.as_service_error().is_some_and(|e| e.is_not_found()) => Ok(None),
            Err(e) => match self.failure(&e) {
                // id の形が違う。
                Failure::Rejected(_) => Ok(None),
                e => Err(e),
            },
        }
    }

    /// セッションから線を辿った先（上は根の人まで、下は 1 段）。
    pub async fn lineage(&self, id: &str) -> Result<GetSessionLineageOutput, Failure> {
        let asked = self.client.get_session_lineage().session_id(id);
        let asked = asked.customize().mutate_request(ask());
        asked.send().await.map_err(|e| self.failure(&e))
    }
}
