//! message-records（メッセージの記録）を呼ぶ所（決まりは [`super`]）。
use message_records_client::Client;
use message_records_client::operation::get_message_facets::GetMessageFacetsOutput;
use message_records_client::operation::list_messages::ListMessagesOutput;

use super::{Failure, Upstream, ask};

/// 記録を探す条件（ListMessages の引数）。
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub project: Option<String>,
    pub key: Option<String>,
    pub to: Option<String>,
    pub from: Option<String>,
    pub state: Option<String>,
    pub heading: Option<String>,
    /// 本文・送り手・受け手に含む字。
    pub q: Option<String>,
    /// 前の答えの続きの印。
    pub at: Option<String>,
    /// 1 度に引く数。
    pub limit: i32,
    /// 道の id（pagetray 4.2.0 から。前の版は読み捨てて、絞らずに返すので、先に版を見る。[`super::Upstreams::routes_readable`]）。
    pub route_id: Option<String>,
}

impl Upstream<Client> {
    /// 記録を探す（送った時刻の新しい順）。
    pub async fn messages(&self, search: Search) -> Result<ListMessagesOutput, Failure> {
        self.client
            .list_messages()
            .set_project(search.project)
            .set_key(search.key)
            .set_to(search.to)
            .set_from(search.from)
            .set_state(search.state)
            .set_heading(search.heading)
            .set_q(search.q)
            .set_next_token(search.at)
            .set_route_id(search.route_id)
            .max_results(search.limit)
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }

    /// 絞り込みの候補と、その記録の数（置き場の全部）。`key` は、候補に必ず入れる Key。
    pub async fn message_facets(
        &self,
        key: Option<&str>,
    ) -> Result<GetMessageFacetsOutput, Failure> {
        self.client
            .get_message_facets()
            .set_key(key.map(str::to_owned))
            .customize()
            .mutate_request(ask())
            .send()
            .await
            .map_err(|e| self.failure(&e))
    }
}
