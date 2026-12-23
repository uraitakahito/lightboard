//! artifact-shelf（ページと file の置き場）を呼ぶ所（決まりは [`super`]）。
use artifact_shelf_client::Client;
use artifact_shelf_client::operation::get_file_rules::GetFileRulesOutput;
use artifact_shelf_client::operation::get_page_facets::GetPageFacetsOutput;
use artifact_shelf_client::operation::list_files::ListFilesOutput;
use artifact_shelf_client::operation::list_pages::ListPagesOutput;
use artifact_shelf_client::types::ReviewOf;

use super::{Failure, Upstream, ask};

/// ページを探す条件（ListPages の引数）。
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub project: Option<String>,
    pub key: Option<String>,
    pub kind: Option<String>,
    pub role: Option<String>,
    pub workspace: Option<String>,
    /// 題と本文から探す語。
    pub q: Option<String>,
    /// 返事の状態（`waiting`・`answered`）と、待ちの相手（`review`・`tpm`。無ければ Product Manager）。
    pub reply: Option<String>,
    pub on: Option<String>,
    pub verdict: Option<String>,
    /// 送り手のセッションの id。
    pub session: Option<String>,
    /// 並び（`createdAt` は古い順。無ければ新しい順）。
    pub sort: Option<String>,
    /// 前の答えの続きの印。
    pub at: Option<String>,
    /// 1 度に引く数。
    pub limit: i32,
}

impl Upstream<Client> {
    /// ページを探す。
    pub async fn pages(&self, search: Search) -> Result<ListPagesOutput, Failure> {
        self.client
            .list_pages()
            .set_project(search.project)
            .set_key(search.key)
            .set_kind(search.kind)
            .set_role(search.role)
            .set_workspace(search.workspace)
            .set_q(search.q)
            .set_reply(search.reply)
            .set_on(search.on)
            .set_verdict(search.verdict)
            .set_session(search.session)
            .set_sort(search.sort)
            .set_next_token(search.at)
            .max_results(search.limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 絞り込みの候補と件数・待ちの数（置き場の全部）。
    pub async fn page_facets(&self) -> Result<GetPageFacetsOutput, Failure> {
        self.client
            .get_page_facets()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// `targets`（ページの path）を見た、レビューのページ。
    pub async fn reviews(&self, targets: Vec<String>) -> Result<Vec<ReviewOf>, Failure> {
        self.client
            .list_reviews()
            .set_target(Some(targets))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map(|output| output.reviews)
            .map_err(|e| self.failure(&e))
    }

    /// Key の file（新しい順に `limit` まで）。
    pub async fn files(
        &self,
        project: &str,
        key: &str,
        limit: i32,
    ) -> Result<ListFilesOutput, Failure> {
        self.client
            .list_files()
            .project(project)
            .key(key)
            .max_results(limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 受ける file の種類と、大きさの上限。
    pub async fn file_rules(&self) -> Result<GetFileRulesOutput, Failure> {
        self.client
            .get_file_rules()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }
}
