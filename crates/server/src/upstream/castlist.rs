//! castlist を呼ぶ所（決まりは [`super`]）。
use std::collections::HashSet;
use std::time::Duration;

use aws_smithy_types::DateTime;
use castlist_client::Client;
use castlist_client::operation::list_sessions::ListSessionsOutput;
use castlist_client::operation::list_usage::ListUsageOutput;
use castlist_client::types::{SessionRow, Usage, UsageSession};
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

impl Upstream<Client> {
    /// 期間の内の、使用量の行。次のページの印をたどって、みな引く（[`USAGE_MAX_PAGES`] ページまで）。
    ///
    /// 待つのは、全部のページで [`TIMEOUT`] まで。初めのページが間に合わなければ誤り、2 ページ目より後なら、読めた分を返す。
    pub async fn usage(&self, window: Window, labels: &[String]) -> Result<UsageRows, Failure> {
        let deadline = Instant::now() + TIMEOUT - DEADLINE_MARGIN;
        let Ok(first) = timeout_at(deadline, self.usage_page(window, labels, None)).await else {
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
            let next = self.usage_page(window, labels, Some(token));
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
        token: Option<String>,
    ) -> Result<ListUsageOutput, Failure> {
        self.client
            .list_usage()
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to))
            .set_label((!labels.is_empty()).then(|| labels.to_vec()))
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
}
