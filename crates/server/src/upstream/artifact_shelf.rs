//! artifact-shelf（ページと file の置き場）を呼ぶ所（決まりは [`super`]）。
use artifact_shelf_client::Client;
use artifact_shelf_client::operation::create_file::{CreateFileError, CreateFileOutput};
use artifact_shelf_client::operation::get_file_rules::GetFileRulesOutput;
use artifact_shelf_client::operation::get_page_facets::GetPageFacetsOutput;
use artifact_shelf_client::operation::get_shrink_status::GetShrinkStatusOutput;
use artifact_shelf_client::operation::list_files::ListFilesOutput;
use artifact_shelf_client::operation::list_pages::ListPagesOutput;
use artifact_shelf_client::types::ReviewOf;
use aws_smithy_types::Blob;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use axum::http::StatusCode;
use lightboard_core::text::Text;

use super::{Failure, Upstream, ask, slow};
use crate::errors::Refusal;

/// 画面から上げる file に書く、置いた人の役割（この画面を使うのは CEO だけ。字は前の名の `product-manager` のまま）。
const UPLOAD_ROLE: &str = "product-manager";

/// 上げる file（CreateFile の引数）。
pub struct Upload {
    pub project: String,
    pub key: String,
    /// `<語>.<拡張子>`。番号は、置き場が付ける。
    pub name: String,
    pub media: Option<String>,
    pub body: Vec<u8>,
}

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
    /// 返事の状態（`waiting`・`answered`）と、待ちの相手（`review`・`tpm`。無ければ CEO）。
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

    /// file を置く。置き場が、上げた物（名・種類・大きさ）を断った時は、状態と型を置き場のまま返す。
    pub async fn upload(&self, upload: Upload) -> Result<CreateFileOutput, Refusal> {
        self.client
            .create_file()
            .project(upload.project)
            .key(upload.key)
            .name(upload.name)
            .role(UPLOAD_ROLE)
            .set_content_type(upload.media)
            .body(Blob::new(upload.body))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| {
                let why = self.reason(&e);
                let refused = e.as_service_error().and_then(|e| self.refused(e));
                refused.unwrap_or_else(|| {
                    // 時間切れの時は、置き終えた後に、答えだけが間に合わなかったのかもしれない。
                    let why = match why == slow() {
                        true => Text::new("upstream-slow-maybe-placed"),
                        false => why,
                    };
                    Failure::Unavailable(why).refusal(self.name)
                })
            })
    }

    fn refused(&self, e: &CreateFileError) -> Option<Refusal> {
        let (status, kind) = match e.code()? {
            "ValidationException" => (StatusCode::BAD_REQUEST, "ValidationException"),
            "UnsupportedMediaType" => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UnsupportedMediaType"),
            "PayloadTooLarge" => (StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLarge"),
            _ => return None,
        };
        let why = Text::new("upstream-rejected")
            .with("service", self.name)
            .with("detail", e.message().unwrap_or_default());
        Some(Refusal { status, kind, why })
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

    /// 送り手のセッションが置いた、名に `q` を含む file（新しい順に `limit` まで。メンバーの板の照らしの `reads.json` を探す）。
    pub async fn files_by(
        &self,
        session: &str,
        q: &str,
        limit: i32,
    ) -> Result<ListFilesOutput, Failure> {
        self.client
            .list_files()
            .session(session)
            .q(q)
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

    /// 縮め（古い画像を WebP にする）の今（2.3.0 から。前の版は持たない）。
    pub async fn shrink(&self) -> Result<GetShrinkStatusOutput, Failure> {
        self.client
            .get_shrink_status()
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }
}
