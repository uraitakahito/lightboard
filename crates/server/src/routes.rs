//! `GET /api/board/routes/{id}`: 道 1 つを、project をまたいで message-records から読む（現況の一覧の期間より前に始まった、古い道を選んだ時）。
//!
//! message-records が道の id で絞れない時（版が 4.2.0 より前か、版を読めない時）は聞かず、訳を入れて返す。4.1.0 以下は道の id を読み
//! 捨てて全部を返すので、聞くと、みなを道と取り違える。読めた記録も、道の id の合う物だけを使う（道の欄の無い相手の返事は
//! 入らない。画面は、一覧に無い前の段を足すのにだけ使う）。読み切れなかったら、答えにそう書く。端は結ばない（画面が、今の
//! メンバーで結ぶ）。
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use lightboard_core::routes::{Read, build};
use lightboard_core::section::Section;
use lightboard_core::text::Text;

use crate::errors::Refusal;
use crate::params::Params;
use crate::tasks;
use crate::upstream::Upstreams;
use crate::upstream::message_records::Search;

pub async fn route(
    State(upstreams): State<Arc<Upstreams>>,
    path: Result<Path<String>, PathRejection>,
    uri: Uri,
) -> Result<Json<Section<Read>>, Refusal> {
    Params::read(&uri, &[], &[])?;
    let Ok(Path(id)) = path else {
        return Err(Refusal {
            status: StatusCode::NOT_FOUND,
            kind: "NotFound",
            why: Text::new("board-route-none"),
        });
    };
    if !upstreams.routes_readable().await {
        return Ok(Json(Section::Failed(Text::new("board-routes-unreadable"))));
    }
    let message_records = &upstreams.message_records;
    let search = Search {
        route_id: Some(id.clone()),
        ..Search::default()
    };
    let read = tasks::read(message_records, search, None).await;
    let read = read.map_err(|e| e.refusal(message_records.name))?;
    let (mut rows, partial) = read;
    rows.retain(|row| row.route_id.as_deref() == Some(id.as_str()));
    let route = build(&rows).into_iter().find(|route| route.id == id);
    Ok(Json(Section::Ready(Read { route, partial })))
}
