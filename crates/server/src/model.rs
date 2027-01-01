//! `GET /api/sign-model`: 現況の図の看板のモデル（GitHub の台座の真上に描く印。glTF の binary の形 `.glb`）を、読んだ byte のまま返す。
//!
//! モデルの file は lightboard が配らない。使う人が手元に置き、`LIGHTBOARD_SIGN_MODEL_FILE` で名指す。server は起きる時に 1 度だけ
//! 読み（[`load`]）、頭（`glTF` の印と版）だけを見る。中身（形・絵・動き）は画面が読む。設定が無い・読めない時は、本文の無い
//! 204 を返す（画面は看板のモデルを描かない）。
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use tokio::io::AsyncReadExt;

/// モデルの file の上限（byte）。
pub const MODEL_LIMIT: u64 = 8 * 1024 * 1024;

/// `.glb` の頭: 印 `glTF`・版・全体の長さ（どれも 4 byte）。
const HEAD: usize = 12;
const MAGIC: &[u8; 4] = b"glTF";
/// 読む版（glTF 2.0）。
const VERSION: u32 = 2;

/// 読めない訳。
#[derive(Debug)]
pub enum Why {
    /// 開けない・在らない。
    Open(std::io::Error),
    /// 普通の file でない（folder・device・FIFO など）。
    NotFile,
    /// [`MODEL_LIMIT`] を越える。
    TooLarge,
    /// 頭が `glTF` の印でない（`.glb` でない。字の `.gltf` も読まない）。
    NotGlb,
    /// 版が 2 でない。
    Version(u32),
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(e) => write!(f, "開けない（{e}）"),
            Self::NotFile => write!(f, "普通の file でない"),
            Self::TooLarge => write!(f, "{MODEL_LIMIT} byte を越える"),
            Self::NotGlb => write!(f, ".glb でない（頭が glTF の印でない）"),
            Self::Version(version) => write!(f, "glTF の版が {version}（読むのは {VERSION} だけ）"),
        }
    }
}

/// 起きる時に読んだモデル。
#[derive(Debug)]
pub struct Model {
    body: Bytes,
}

impl Model {
    /// 大きさ（byte）。
    pub fn len(&self) -> usize {
        self.body.len()
    }

    pub fn is_empty(&self) -> bool {
        self.body.is_empty()
    }

    /// 読んだ byte のままの答え（スキンの看板のモデルも、同じ形で返す）。
    pub fn answer(&self) -> Response {
        (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("model/gltf-binary"),
                ),
                // 縮めて返す時は、縮める層がこの欄を外す。
                (header::CONTENT_LENGTH, HeaderValue::from(self.len())),
            ],
            Body::from(self.body.clone()),
        )
            .into_response()
    }
}

/// file を読む。読む前に、普通の file か・上限の内かを見て、読む時も上限 +1 byte までしか読まない。見るのは頭だけで、中身は
/// 確かめない（読めない中身の訳は、画面が図の中に出す）。
pub async fn load(path: &Path) -> Result<Model, Why> {
    let meta = tokio::fs::metadata(path).await.map_err(Why::Open)?;
    if !meta.is_file() {
        return Err(Why::NotFile);
    }
    if meta.len() > MODEL_LIMIT {
        return Err(Why::TooLarge);
    }
    let mut bytes = Vec::new();
    tokio::fs::File::open(path)
        .await
        .map_err(Why::Open)?
        .take(MODEL_LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(Why::Open)?;
    // 見た後に伸びた file も断る。
    if bytes.len() as u64 > MODEL_LIMIT {
        return Err(Why::TooLarge);
    }
    let Some(head) = bytes.first_chunk::<HEAD>() else {
        return Err(Why::NotGlb);
    };
    if &head[..4] != MAGIC {
        return Err(Why::NotGlb);
    }
    let version = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    if version != VERSION {
        return Err(Why::Version(version));
    }
    Ok(Model {
        body: Bytes::from(bytes),
    })
}

/// 設定の path から読み、結果を記録に 1 行書く。読めなければ None（server は止めない）。
pub async fn start(path: Option<&Path>) -> Option<Arc<Model>> {
    let path = path?;
    match load(path).await {
        Ok(model) => {
            tracing::info!("sign-model={} bytes={}", path.display(), model.len());
            Some(Arc::new(model))
        }
        Err(why) => {
            tracing::warn!(
                "sign-model={}: 読まない: {why}（看板のモデルを描かない）",
                path.display()
            );
            None
        }
    }
}

/// モデルの byte（設定が無い・読めない時は、本文の無い 204）。無い時も 404 にしないのは、画面が起きるたびに読むので、モデルを
/// 使わない環境でブラウザの console に誤りを出さないため。ほかの `/api/` の答えと同じく、守りの層が控えさせない印
/// （`Cache-Control: no-store`）を付けるので、画面は開くたびに読み直す（`ETag` は付けない）。
pub async fn model(State(model): State<Option<Arc<Model>>>) -> Response {
    match model {
        Some(model) => model.answer(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}
