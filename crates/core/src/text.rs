//! 画面に出す字（鍵と、差し込む値）。
//!
//! server は、人に見せる字を組まずに、訳の鍵と値で返す。言語ごとの字は画面（crates/app）が持ち、選んだ言語で組む。
//! だから、値の中に入る字（訳の中の訳）と名の並びも、組まずに鍵と値のまま運ぶ。
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// 画面に出す字。
///
/// JSON の形は 2 つ: 訳の鍵を持つ字は `{"key": "…", "values": {…}}`（値が無ければ `values` は書かない）、
/// 鍵の無い字は、字そのもの（`"…"`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Text {
    /// 訳の鍵と、差し込む値（名の順に並ぶ）。
    Keyed {
        key: Cow<'static, str>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        values: BTreeMap<String, Arg>,
    },
    /// 訳を持たない字（上流が返した断りの文など）。
    Plain(String),
}

/// 差し込む値。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    /// 数。言語の言い分け（単数・複数）を選べるのは、数だけ。
    Num(i64),
    /// 言語で形の替わらない字（id・呼ぶ先の名など）。
    Str(String),
    /// 名の並び。区切りの字は言語で替わるので、画面が継ぐ。
    List { list: Vec<String> },
    /// ほかの字（鍵の在る物だけ。鍵の無い字は `Str` にする。[`From<Text>`] がそう分ける）。
    Text(Box<Text>),
}

impl Text {
    /// 訳の鍵の字。
    pub fn new(key: &'static str) -> Self {
        Self::Keyed {
            key: Cow::Borrowed(key),
            values: BTreeMap::new(),
        }
    }

    /// 訳を持たない字。
    pub fn plain(text: impl Into<String>) -> Self {
        Self::Plain(text.into())
    }

    /// 値を 1 つ差し込む（鍵の無い字には、差し込む所が無いので、何もしない）。
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Arg>) -> Self {
        if let Self::Keyed { values, .. } = &mut self {
            values.insert(name.to_owned(), value.into());
        }
        self
    }

    /// 訳の鍵（鍵の無い字なら `None`）。
    pub fn key(&self) -> Option<&str> {
        match self {
            Self::Keyed { key, .. } => Some(key),
            Self::Plain(_) => None,
        }
    }

    /// 名 `name` の値。
    pub fn value(&self, name: &str) -> Option<&Arg> {
        match self {
            Self::Keyed { values, .. } => values.get(name),
            Self::Plain(_) => None,
        }
    }
}

impl From<&str> for Arg {
    fn from(text: &str) -> Self {
        Self::Str(text.to_owned())
    }
}

impl From<String> for Arg {
    fn from(text: String) -> Self {
        Self::Str(text)
    }
}

impl From<Text> for Arg {
    /// 鍵の無い字は、字の値にする（JSON の形が同じなので、読み戻した時に別の値にならないように）。
    fn from(text: Text) -> Self {
        match text {
            Text::Plain(text) => Self::Str(text),
            keyed => Self::Text(Box::new(keyed)),
        }
    }
}

impl<const N: usize> From<[&str; N]> for Arg {
    fn from(list: [&str; N]) -> Self {
        Self::from(list.as_slice())
    }
}

impl From<&[&str]> for Arg {
    fn from(list: &[&str]) -> Self {
        Self::List {
            list: list.iter().map(|&name| name.to_owned()).collect(),
        }
    }
}

macro_rules! arg_from_number {
    ($($number:ty),*) => {$(
        impl From<$number> for Arg {
            /// `i64` に入らない大きな数は、入る上の端で止める。
            fn from(n: $number) -> Self {
                Self::Num(i64::try_from(n).unwrap_or(i64::MAX))
            }
        }
    )*};
}
arg_from_number!(i32, i64, u16, u32, u64, usize);

/// log と、`curl` で見る誤りの答えのための字（鍵と値を並べる）。画面には、訳した字を出す。
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plain(text) => f.write_str(text),
            Self::Keyed { key, values } => {
                f.write_str(key)?;
                for (i, (name, value)) in values.iter().enumerate() {
                    f.write_str(if i == 0 { " (" } else { "; " })?;
                    write!(f, "{name}: {value}")?;
                }
                if values.is_empty() {
                    Ok(())
                } else {
                    f.write_str(")")
                }
            }
        }
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Num(n) => write!(f, "{n}"),
            Self::Str(text) => f.write_str(text),
            Self::List { list } => f.write_str(&list.join(", ")),
            Self::Text(text) => write!(f, "{text}"),
        }
    }
}
