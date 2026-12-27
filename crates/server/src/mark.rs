//! `GET /api/github-mark`: 現況の「紋の看板」に描く mark の輪郭（[`lightboard_core::mark`]）。
//!
//! mark の file は lightboard が配らない。使う人が手元に置き、`LIGHTBOARD_GITHUB_MARK_FILE` で名指す。server は起きる時に
//! 1 度だけ読み（[`load`]）、読んだ輪郭を返す。設定が無い・読めない時は 404（画面は看板を描かない）。
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lightboard_core::mark::{Mark, Unread, outline};
use lightboard_core::text::Text;
use tokio::io::AsyncReadExt;

use crate::errors;

/// mark の file の上限（byte）。
pub const MARK_LIMIT: u64 = 64 * 1024;

/// 読めない訳。
#[derive(Debug)]
pub enum Why {
    /// 開けない・在らない。
    Open(std::io::Error),
    /// 普通の file でない（folder・device・FIFO など）。
    NotFile,
    /// [`MARK_LIMIT`] を越える。
    TooLarge,
    /// UTF-8 の字でない。
    NotText,
    /// SVG として読めない。
    Unread(Unread),
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(e) => write!(f, "開けない（{e}）"),
            Self::NotFile => write!(f, "普通の file でない"),
            Self::TooLarge => write!(f, "{MARK_LIMIT} byte を越える"),
            Self::NotText => write!(f, "UTF-8 の字でない"),
            Self::Unread(why) => write!(f, "{why}"),
        }
    }
}

/// file を読む。読む前に、普通の file か・上限の内かを見て、読む時も上限 +1 byte までしか読まない（大きな file・
/// folder・device や FIFO の path で、起きるのが止まったり、ふくらんだりしない）。
pub async fn load(path: &Path) -> Result<Mark, Why> {
    let meta = tokio::fs::metadata(path).await.map_err(Why::Open)?;
    if !meta.is_file() {
        return Err(Why::NotFile);
    }
    if meta.len() > MARK_LIMIT {
        return Err(Why::TooLarge);
    }
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await
        .map_err(Why::Open)?
        .take(MARK_LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(Why::Open)?;
    // 見た後に伸びた file も断る。
    if bytes.len() as u64 > MARK_LIMIT {
        return Err(Why::TooLarge);
    }
    let svg = String::from_utf8(bytes).map_err(|_| Why::NotText)?;
    outline(&svg).map_err(Why::Unread)
}

/// 設定の path から読み、結果を記録に 1 行書く。読めなければ None（server は止めない）。
pub async fn start(path: Option<&Path>) -> Option<Arc<Mark>> {
    let path = path?;
    match load(path).await {
        Ok(mark) => {
            tracing::info!(
                "github-mark={} outlines={} points={}",
                path.display(),
                mark.outlines.len(),
                mark.points()
            );
            Some(Arc::new(mark))
        }
        Err(why) => {
            tracing::warn!(
                "github-mark={}: 読まない: {why}（看板を描かない）",
                path.display()
            );
            None
        }
    }
}

pub async fn mark(State(mark): State<Option<Arc<Mark>>>) -> Response {
    match mark {
        Some(mark) => Json(mark.as_ref().clone()).into_response(),
        None => errors::reply(
            StatusCode::NOT_FOUND,
            "NotFound",
            Text::new("errors-not-found").with("path", "/api/github-mark"),
        ),
    }
}
