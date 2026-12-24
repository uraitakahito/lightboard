//! API の URL の引数を読む所。
//!
//! 引数の名は、画面の URL と同じ（画面は、自分の URL の引数を、そのまま API に渡す）。知らない名・1 つだけの名の重なり・
//! 読めない値は、名を書いた 400。空の値は、付けなかったのと同じに扱う。
use axum::http::{StatusCode, Uri};
use lightboard_core::query::{self, Pairs};
use lightboard_core::text::Text;

use crate::errors::Refusal;

/// 引数の誤り（400）。
pub fn invalid(why: Text) -> Refusal {
    Refusal {
        status: StatusCode::BAD_REQUEST,
        kind: "ValidationException",
        why,
    }
}

/// 引数（名と値の並び）。知らない名と、1 つだけの名の重なりは、読む時に断る。
pub struct Params(Pairs);

impl Params {
    /// `once` は 1 つだけ、`many` は何度でも付けられる名。
    pub fn read(uri: &Uri, many: &[&str], once: &[&str]) -> Result<Self, Refusal> {
        let pairs = query::parse(uri.query().unwrap_or_default());
        for (i, (name, _)) in pairs.iter().enumerate() {
            let name = name.as_str();
            if many.contains(&name) {
                continue;
            }
            if !once.contains(&name) {
                let known = [many, once].concat();
                return Err(invalid(
                    Text::new("params-unknown")
                        .with("name", name)
                        .with("known", known.as_slice()),
                ));
            }
            if query::one(&pairs[..i], name).is_some() {
                return Err(invalid(Text::new("params-once").with("name", name)));
            }
        }
        Ok(Self(pairs))
    }

    /// 字の引数（前後の空白を落とす）。空白だけなら、付けなかったのと同じ。
    pub fn text(&self, name: &str) -> Option<String> {
        let value = query::one(&self.0, name)?.trim();
        (!value.is_empty()).then(|| value.to_owned())
    }

    /// 名の引数（castlist の名の形）。
    pub fn name(&self, name: &str) -> Result<Option<String>, Refusal> {
        match self.text(name) {
            Some(value) if !is_name(&value) => {
                Err(invalid(Text::new("params-name").with("value", value)))
            }
            value => Ok(value),
        }
    }

    /// 時刻の引数（UNIX のミリ秒）。
    pub fn time(&self, name: &str) -> Result<Option<i64>, Refusal> {
        let Some(value) = query::one(&self.0, name) else {
            return Ok(None);
        };
        match lightboard_core::period::parse(value) {
            Some(at) => Ok(Some(at)),
            None => Err(invalid(Text::new("params-time").with("name", name))),
        }
    }

    /// `true` だけを受ける引数。無ければ `false`。
    pub fn flag(&self, name: &str) -> Result<bool, Refusal> {
        match query::one(&self.0, name) {
            None => Ok(false),
            Some("true") => Ok(true),
            Some(_) => Err(invalid(Text::new("params-true").with("name", name))),
        }
    }

    /// ラベルの絞り（`label`。どれも `鍵:値`）。
    pub fn labels(&self) -> Result<Vec<String>, Refusal> {
        query::all(&self.0, "label")
            .map(|value| match value.split_once(':') {
                Some((key, text)) if is_name(key) && is_value(text) => Ok(value.to_owned()),
                _ => Err(invalid(Text::new("params-label").with("value", value))),
            })
            .collect()
    }
}

/// ラベルの鍵と CLI の名: 英小文字・数字・`-`・`.` で 64 字まで（castlist の決まり）。
fn is_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

/// ラベルの値: 空でなく、制御文字の無い、256 字までの字。
fn is_value(text: &str) -> bool {
    !text.is_empty() && text.chars().count() <= 256 && !text.chars().any(char::is_control)
}
