//! スキンの一覧（`GET /api/skins`）。server が、使う人の置いた folder（設定 `LIGHTBOARD_SKINS_DIR`）を起きる時に 1 度読んで配る。
//!
//! 使う人との約束は、folder の中の `skin.json` の欄の名（[`Body`]）だけ。この答えの形は、同じ image の server と画面の間の物で、
//! 約束にしない。server が見るのは、形（欄の型）と大きさと置き場所まで。名（役割・形・置き場・項目）と色の見やすさは、
//! 画面が見て、合わない 1 つだけを標準に戻す。
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 一覧を読む path。
pub const PATH: &str = "/api/skins";
/// 標準のスキンの名（code の既定。この名の folder は読まない）。
pub const STANDARD: &str = "standard";
/// スキンの数の上限。
pub const MOST: usize = 16;
/// folder の名の長さの上限。
pub const NAME_MOST: usize = 32;

/// 一覧。folder の名の順。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub skins: Vec<Entry>,
}

/// スキン 1 つ。読めなかった物も、訳を添えて並べる（設定の画面が訳を出す）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// folder の名（[`name_ok`] の形）。
    pub id: String,
    /// 読めた `skin.json`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    /// 看板のモデルを、どこから出すか。
    #[serde(default)]
    pub sign: Sign,
    /// 読めなかった訳。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<Unread>,
}

/// `skin.json` の欄。どれも無くてよく、知らない欄は読み飛ばす。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body {
    /// 見せる名（言語の名 `ja`・`en` → 字）。無ければ folder の名。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub name: BTreeMap<String, String>,
    /// 役割の名 → 色（`#rrggbb`）。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    /// 役割の名 → 形の名。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forms: BTreeMap<String, String>,
    /// 置き場の名 → 項目の名。
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: BTreeMap<String, String>,
}

/// 看板のモデルの出どころ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sign {
    /// server の設定のモデル（`GET /api/sign-model`。スキンが `sign` を書かない時）。
    #[default]
    Default,
    /// スキンの folder のモデル（`GET /api/skins/<名>/sign`）。
    Own,
    /// 出さない（スキンが `"sign": null` と書いた時）。
    None,
}

/// スキンを読めなかった訳。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Unread {
    /// 名が標準のスキンの物（[`STANDARD`]）。
    Reserved,
    /// `skin.json` が無い・開けない・普通の file でない。
    NoFile,
    /// `skin.json` が大きすぎる。
    TooLarge,
    /// `skin.json` が JSON でないか、欄の型が違う。
    Shape,
    /// `sign` が、その folder の直下の `.glb` の名でない。
    SignName,
    /// `sign` のモデルを読めない（無い・大きすぎる・`.glb` でない）。
    SignFile,
    /// モデルの大きさの合わせた上限を越えた。
    Total,
}

/// folder の名として受ける形: 英小文字・数字・`-` だけで、[`NAME_MOST`] 字まで。
pub fn name_ok(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (1..=NAME_MOST).contains(&name.len()) && name.bytes().all(allowed)
}

/// スキンの folder の看板のモデルを読む path。
pub fn sign_path(id: &str) -> String {
    format!("{PATH}/{id}/sign")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_の名は_英小文字と数字と_だけを受ける() {
        for name in ["a", "stuck", "calm-2", &"a".repeat(32)] {
            assert!(name_ok(name), "{name}");
        }
        for name in [
            "",
            "A",
            "a b",
            "a/b",
            "..",
            ".git",
            "a_b",
            "ねこ",
            &"a".repeat(33),
        ] {
            assert!(!name_ok(name), "{name}");
        }
    }

    #[test]
    fn 読めた欄だけを字にし_無い欄は書かない() {
        let entry = Entry {
            id: "stuck".to_owned(),
            body: Some(Body {
                rules: [("height".to_owned(), "still".to_owned())].into(),
                ..Body::default()
            }),
            sign: Sign::Default,
            unread: None,
        };
        let text = serde_json::to_string(&entry).unwrap();
        assert_eq!(
            text,
            r#"{"id":"stuck","body":{"rules":{"height":"still"}},"sign":"default"}"#
        );
        assert_eq!(serde_json::from_str::<Entry>(&text).unwrap(), entry);
        // skin.json の知らない欄は読み飛ばし、型の違う欄は断る。
        let body: Body = serde_json::from_str(r#"{"later":1,"name":{"ja":"止まり"}}"#).unwrap();
        assert_eq!(body.name["ja"], "止まり");
        assert!(serde_json::from_str::<Body>(r##"{"colors":["#fff"]}"##).is_err());
    }
}
