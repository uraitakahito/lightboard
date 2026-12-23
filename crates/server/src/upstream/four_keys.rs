//! four-keys を呼ぶ所（決まりは [`super`]）。
use aws_smithy_types::DateTime;
use four_keys_client::Client;
use four_keys_client::operation::get_metrics::GetMetricsOutput;
use four_keys_client::operation::list_changes::ListChangesOutput;
use four_keys_client::operation::list_gaps::ListGapsOutput;
use four_keys_client::operation::list_incidents::ListIncidentsOutput;
use futures_util::future::try_join_all;
use lightboard_core::period::Window;

use super::{Failure, TIMEOUT, Upstream, ask, slow};

/// repo の名と、その取り込みの回（種類と、終わりの時刻）。
pub type SyncStates = Vec<(String, Vec<(String, i64)>)>;

impl Upstream<Client> {
    /// 4 つの数（みなの repo）。`recorded` なら、推し量りを使わない答え。
    pub async fn metrics(
        &self,
        window: Window,
        recorded: bool,
    ) -> Result<GetMetricsOutput, Failure> {
        self.client
            .get_metrics()
            .set_recorded_only(recorded.then_some(true))
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 期間に merge した変更。
    pub async fn changes(&self, window: Window) -> Result<ListChangesOutput, Failure> {
        self.client
            .list_changes()
            .from(DateTime::from_millis(window.from))
            .to(DateTime::from_millis(window.to))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 開いている障害。
    pub async fn open_incidents(&self) -> Result<ListIncidentsOutput, Failure> {
        self.client
            .list_incidents()
            .open(true)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 記し忘れの候補。
    pub async fn gaps(&self) -> Result<ListGapsOutput, Failure> {
        self.client
            .list_gaps()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 測る repo ごとの、取り込みの回。repo の一覧を読んでから、repo ごとに並べて聞く。続けて聞くので、合わせて
    /// [`TIMEOUT`] まで待つ。1 つでも聞けなければ誤り。
    pub async fn sync_states(&self) -> Result<SyncStates, Failure> {
        let all = async {
            let repos = self
                .client
                .list_repos()
                .customize()
                .mutate_request(ask())
                .send()
                .await
                .map_err(|e| self.failure(&e))?;
            try_join_all(repos.repos.into_iter().map(|repo| self.runs(repo.name))).await
        };
        match tokio::time::timeout(TIMEOUT, all).await {
            Ok(states) => states,
            Err(_) => {
                self.log("GetSyncState", "timeout");
                Err(Failure::Unavailable(slow()))
            }
        }
    }

    /// repo 1 つ（`owner/name`）の、取り込みの回。
    async fn runs(&self, repo: String) -> Result<(String, Vec<(String, i64)>), Failure> {
        let (owner, name) = repo.split_once('/').unwrap_or((&repo, ""));
        let state = self
            .client
            .get_sync_state()
            .owner(owner)
            .name(name)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))?;
        let runs = state.runs.into_iter();
        let runs = runs.map(|run| (run.kind, run.finished_at.to_millis().unwrap_or_default()));
        Ok((repo, runs.collect()))
    }
}
