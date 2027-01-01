//! `GET /api/skins`・`GET /api/skins/{name}/sign`: 使う人が置いたスキンの folder を、起きる時に 1 度だけ読んで配る。
//!
//! スキンは lightboard が配らない（repo にも image にも入れない。標準の見た目は code の既定）。使う人が folder を置き、
//! `LIGHTBOARD_SKINS_DIR` で名指す。その直下の folder 1 つがスキン 1 つで、中の `skin.json`（欄は
//! [`lightboard_core::skins::Body`] と `sign`）と、`sign` に書いた看板のモデル（`.glb`）を読む。
//!
//! 守り: folder の名は英小文字・数字・`-` だけ（[`name_ok`]）で、`standard` は標準の名に取っておく。スキンは [`MOST`] 個まで、
//! `skin.json` は [`JSON_LIMIT`] まで、モデルは 1 つ [`model::MODEL_LIMIT`]・合わせて [`TOTAL_LIMIT`] まで。symlink は folder も
//! file も読まない。直下の普通の file（README など）は、記録に出さずに飛ばす。`sign` は、その folder の直下の `.glb` の名だけ（`/`・`..` を断る）。読めないスキンは、訳を添えて一覧に
//! 並べる（ほかのスキンは使える）。server が見るのは形と大きさと置き場所までで、名（役割・形・置き場・項目）と色は画面が見る。
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as Named, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lightboard_core::skins::{Body, Entry, Listing, MOST, STANDARD, Sign, Unread, name_ok};
use serde_json::Value;
use tokio::io::AsyncReadExt;

use crate::model::{self, Model};

/// `skin.json` の上限（byte）。
pub const JSON_LIMIT: u64 = 64 * 1024;
/// スキンのモデルの、合わせた上限（byte）。
pub const TOTAL_LIMIT: u64 = 32 * 1024 * 1024;
/// スキンの欄を書く file の名。
const FILE: &str = "skin.json";

/// 起きる時に読んだスキン。
#[derive(Debug, Default)]
pub struct Skins {
    listing: Listing,
    /// スキンの folder の名 → その看板のモデル。
    signs: HashMap<String, Arc<Model>>,
}

impl Skins {
    pub fn listing(&self) -> &Listing {
        &self.listing
    }
}

/// 普通の file か（symlink は違う）と、その大きさ。
async fn plain(path: &Path) -> Option<u64> {
    let meta = tokio::fs::symlink_metadata(path).await.ok()?;
    meta.is_file().then_some(meta.len())
}

/// `skin.json` を読む。
async fn read(path: &Path) -> Result<Value, Unread> {
    let len = plain(path).await.ok_or(Unread::NoFile)?;
    if len > JSON_LIMIT {
        return Err(Unread::TooLarge);
    }
    let mut bytes = Vec::new();
    let file = tokio::fs::File::open(path).await;
    file.map_err(|_| Unread::NoFile)?
        .take(JSON_LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Unread::NoFile)?;
    // 見た後に伸びた file も断る。
    if bytes.len() as u64 > JSON_LIMIT {
        return Err(Unread::TooLarge);
    }
    serde_json::from_slice(&bytes).map_err(|_| Unread::Shape)
}

/// `sign` に書ける名: その folder の直下の `.glb`（英数字と `.`・`_`・`-`。頭は `.` でない）。
fn sign_name_ok(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-');
    name.len() <= 64
        && name.ends_with(".glb")
        && !name.starts_with('.')
        && !name.contains("..")
        && name.bytes().all(allowed)
}

/// スキン 1 つを読む。モデルは、合わせた大きさ `total` に足す。
async fn skin(dir: &Path, total: &mut u64) -> Result<(Body, Sign, Option<Model>), Unread> {
    let value = read(&dir.join(FILE)).await?;
    // 欄の並び（`[]`）は、欄の無い物として読めてしまうので、ここで断る。
    if !value.is_object() {
        return Err(Unread::Shape);
    }
    let sign = match value.get("sign") {
        None => None,
        Some(Value::Null) => return Ok((body(value)?, Sign::None, None)),
        Some(Value::String(name)) => Some(name.clone()),
        Some(_) => return Err(Unread::Shape),
    };
    let body = body(value)?;
    let Some(name) = sign else {
        return Ok((body, Sign::Default, None));
    };
    if !sign_name_ok(&name) {
        return Err(Unread::SignName);
    }
    let path = dir.join(&name);
    plain(&path).await.ok_or(Unread::SignFile)?;
    let model = model::load(&path).await.map_err(|_| Unread::SignFile)?;
    // 断ったモデルは数えない（後の、収まるモデルは読める）。
    let next = *total + model.len() as u64;
    if next > TOTAL_LIMIT {
        return Err(Unread::Total);
    }
    *total = next;
    Ok((body, Sign::Own, Some(model)))
}

fn body(value: Value) -> Result<Body, Unread> {
    serde_json::from_value(value).map_err(|_| Unread::Shape)
}

/// folder を読む。folder そのものを開けない時だけ誤り。
pub async fn load(dir: &Path) -> std::io::Result<Skins> {
    let mut names = Vec::new();
    let mut entries = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        names.push(entry.file_name());
    }
    names.sort();
    let mut skins = Skins::default();
    let mut total = 0;
    for name in names {
        let path = dir.join(&name);
        let meta = tokio::fs::symlink_metadata(&path).await;
        // 普通の file（folder の README など）はスキンでないと分かるので、記録に出さずに飛ばす（起きるたびに警告を出さない）。
        if meta.as_ref().is_ok_and(std::fs::Metadata::is_file) {
            tracing::debug!("skins: {}: 読まない（普通の file）", path.display());
            continue;
        }
        let folder = meta.is_ok_and(|meta| meta.is_dir());
        let id = name.to_str().filter(|name| folder && name_ok(name));
        let Some(id) = id else {
            tracing::warn!(
                "skins: {}: 読まない（folder でない（symlink など）か、名が英小文字・数字・- の 32 字までの形でない）",
                path.display()
            );
            continue;
        };
        if skins.listing.skins.len() == MOST {
            tracing::warn!("skins: {id} から後は読まない（スキンは {MOST} 個まで）");
            break;
        }
        let read = if id == STANDARD {
            Err(Unread::Reserved)
        } else {
            skin(&path, &mut total).await
        };
        let entry = match read {
            Ok((body, sign, model)) => {
                tracing::info!("skin={id} sign={sign:?}");
                if let Some(model) = model {
                    skins.signs.insert(id.to_owned(), Arc::new(model));
                }
                Entry {
                    id: id.to_owned(),
                    body: Some(body),
                    sign,
                    unread: None,
                }
            }
            Err(why) => {
                tracing::warn!("skin={id}: 読まない: {why:?}");
                Entry {
                    id: id.to_owned(),
                    body: None,
                    sign: Sign::Default,
                    unread: Some(why),
                }
            }
        };
        skins.listing.skins.push(entry);
    }
    Ok(skins)
}

/// 設定の folder から読み、結果を記録に書く。設定が無い・開けない時は、空の一覧（server は止めない）。
pub async fn start(dir: Option<&Path>) -> Arc<Skins> {
    let Some(dir) = dir else {
        return Arc::default();
    };
    match load(dir).await {
        Ok(skins) => {
            let count = skins.listing.skins.len();
            tracing::info!("skins={} count={count}", dir.display());
            Arc::new(skins)
        }
        Err(why) => {
            tracing::warn!("skins={}: 読まない: 開けない（{why}）", dir.display());
            Arc::default()
        }
    }
}

/// スキンの一覧（設定が無ければ空）。
pub async fn list(State(skins): State<Arc<Skins>>) -> Json<Listing> {
    Json(skins.listing.clone())
}

/// スキンの看板のモデルの byte（そのスキンが無い・モデルを持たない時は、本文の無い 204）。
pub async fn sign(State(skins): State<Arc<Skins>>, Named(name): Named<String>) -> Response {
    match skins.signs.get(&name) {
        Some(model) => model.answer(),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}
