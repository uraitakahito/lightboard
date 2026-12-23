//! 置き場（artifact-shelf）の file: 画面から上げる道と、図の中継。
//!
//! - `POST /api/artifact-shelf/projects/{project}/keys/{key}/files?name=…`: 本文を、そのまま置く。ブラウザから受けるのは、
//!   名・種類・中身だけ（だれが・いつ・何番かは、名乗らせない）。来るのは、この画面からの要求だけ（[`crate::guard`]）。
//! - `GET /api/artifact-shelf/files/{project}/{key}/{name}`: 図の中身。画面は図を自分で描くので、置き場から直には読めない
//!   （ほかの origin の中身は、ブラウザが読ませない）。返すのは図だけで、ほかの file は置き場で開く。
use std::sync::Arc;

use artifact_shelf_client::operation::create_file::CreateFileError;
use aws_smithy_runtime_api::client::result::SdkError;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use http_body_util::{BodyExt, Limited};
use lightboard_core::pages::{File, is_segment, takes_files};
use lightboard_core::text::Text;

use crate::UPLOAD_LIMIT;
use crate::errors::Refusal;
use crate::pages::sender;
use crate::params::{Params, invalid};
use crate::upstream::artifact_shelf::Upload;
use crate::upstream::{Failure, Fetched, TIMEOUT, Upstreams, millis, slow};

pub const UPLOAD: &str = "/api/artifact-shelf/projects/{project}/keys/{key}/files";
pub const IMAGE: &str = "/api/artifact-shelf/files/{project}/{key}/{name}";

/// 中継する図の型。
const IMAGES: [&str; 4] = ["image/gif", "image/jpeg", "image/png", "image/webp"];

/// file を上げる道か。
pub fn is_upload(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/api/artifact-shelf/projects/") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    matches!(parts[..], [project, "keys", key, "files"] if !project.is_empty() && !key.is_empty())
}

pub async fn upload(
    State(upstreams): State<Arc<Upstreams>>,
    Path((project, key)): Path<(String, String)>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<File>), Refusal> {
    let params = Params::read(&uri, &[], &["name"])?;
    if !takes_files(&project, &key) {
        return Err(invalid(Text::new("files-folder")));
    }
    let Some(name) = params.text("name") else {
        return Err(invalid(Text::new("files-name")));
    };
    let media = headers.get(header::CONTENT_TYPE);
    let media = media.and_then(|v| v.to_str().ok()).map(str::to_owned);
    let shelf = &upstreams.artifact_shelf;
    let upload = Upload {
        project,
        key,
        name,
        media,
        body: body.into(),
    };
    let placed = shelf.upload(upload).await.map_err(|e| {
        let why = shelf.reason(&e);
        refused(&e).unwrap_or_else(|| {
            // 時間切れの時は、置き終えた後に、答えだけが間に合わなかったのかもしれない。
            let why = match why == slow() {
                true => Text::new("upstream-slow-maybe-placed"),
                false => why,
            };
            Failure::Unavailable(why).refusal(shelf.name)
        })
    })?;
    let file = File {
        name: format!("{}-{}.{}", placed.name, placed.n, placed.ext),
        path: placed.path,
        media: placed.r#type,
        size: placed.size,
        role: placed.role,
        created_at: millis(placed.created_at),
        sender: placed.sender.map(sender),
    };
    Ok((StatusCode::CREATED, Json(file)))
}

/// 置き場が、上げた物を断った（名・種類・大きさ）。状態と型は、置き場のまま。
fn refused(
    e: &SdkError<CreateFileError, aws_smithy_runtime_api::client::orchestrator::HttpResponse>,
) -> Option<Refusal> {
    let e = e.as_service_error()?;
    let (status, kind) = match e.code()? {
        "ValidationException" => (StatusCode::BAD_REQUEST, "ValidationException"),
        "UnsupportedMediaType" => (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UnsupportedMediaType"),
        "PayloadTooLarge" => (StatusCode::PAYLOAD_TOO_LARGE, "PayloadTooLarge"),
        _ => return None,
    };
    let why = Text::new("upstream-rejected")
        .with("service", "artifact-shelf")
        .with("detail", e.message().unwrap_or_default());
    Some(Refusal { status, kind, why })
}

pub async fn image(
    State(upstreams): State<Arc<Upstreams>>,
    Path((project, key, name)): Path<(String, String, String)>,
) -> Result<Response, Refusal> {
    let missing = || Refusal {
        status: StatusCode::NOT_FOUND,
        kind: "NotFound",
        why: Text::new("files-missing"),
    };
    if !takes_files(&project, &key) || !is_segment(&name) {
        return Err(missing());
    }
    let shelf = &upstreams.artifact_shelf;
    let failed = |why: Text| Failure::Unavailable(why).refusal(shelf.name);
    let read = async {
        let path = format!("/{project}/{key}/files/{name}");
        let Fetched {
            status,
            media,
            body,
        } = upstreams.fetch(shelf, &path).await.map_err(failed)?;
        match status {
            StatusCode::OK => {}
            StatusCode::NOT_FOUND | StatusCode::GONE => return Err(missing()),
            _ => {
                let why = Text::new("upstream-returned").with("status", status.as_u16());
                return Err(failed(why));
            }
        }
        let Some(media) = IMAGES.into_iter().find(|image| *image == media) else {
            return Err(Refusal {
                status: StatusCode::UNSUPPORTED_MEDIA_TYPE,
                kind: "UnsupportedMediaType",
                why: Text::new("files-not-image"),
            });
        };
        let body = Limited::new(body, UPLOAD_LIMIT).collect().await;
        let body = body.map_err(|_| failed(Text::new("upstream-unreadable")))?;
        Ok((media, body.to_bytes()))
    };
    let answer = tokio::time::timeout(TIMEOUT, read).await;
    let (media, body) = answer.unwrap_or_else(|_| Err(failed(slow())))?;
    let kind = [(header::CONTENT_TYPE, HeaderValue::from_static(media))];
    Ok((kind, Body::from(body)).into_response())
}

#[cfg(test)]
mod tests {
    use super::is_upload;

    #[test]
    fn 上げる道は_1_つの形だけ() {
        assert!(is_upload("/api/artifact-shelf/projects/p/keys/A-1/files"));
        for path in [
            "/api/artifact-shelf/projects/p/keys/A-1/files/x",
            "/api/artifact-shelf/projects/p/keys/A-1/files/",
            "/api/artifact-shelf/projects//keys/A-1/files",
            "/api/artifact-shelf/projects/p/keys//files",
            "/api/artifact-shelf/projects/p/keys/A-1/pages",
            "/api/artifact-shelf/files/p/A-1/a-1.png",
            "/pages/",
        ] {
            assert!(!is_upload(path), "{path}");
        }
    }
}
