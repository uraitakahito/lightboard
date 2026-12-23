//! 字の中から、探す字の所を見つける。大文字と小文字は分けない。
use std::ops::Range;

/// 探す字（同じ字を何度も探す時に、作り直さないように持つ）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needle(Vec<char>);

impl Needle {
    /// 前後の空白は落とす。
    pub fn new(text: &str) -> Self {
        Self(text.trim().chars().map(fold).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `text` に含まれるか。空なら、何にでも含まれる。
    pub fn is_in(&self, text: &str) -> bool {
        self.is_empty() || self.hits(text).next().is_some()
    }

    /// `text` の中の、含まれる所（byte の範囲。前から順で、重ならない）。空なら無い。
    pub fn hits<'a>(&'a self, text: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
        let mut from = 0;
        std::iter::from_fn(move || {
            let first = *self.0.first()?;
            let rest = &text[from..];
            let hit = rest.char_indices().find_map(|(at, c)| {
                let end = (fold(c) == first).then(|| self.end(&rest[at..]))??;
                Some(from + at..from + at + end)
            })?;
            from = hit.end;
            Some(hit)
        })
    }

    /// `text` の頭がこの字なら、その終わり（byte）。
    fn end(&self, text: &str) -> Option<usize> {
        let mut chars = text.chars();
        for want in &self.0 {
            if fold(chars.next()?) != *want {
                return None;
            }
        }
        Some(text.len() - chars.as_str().len())
    }
}

/// 小文字にする（長さが変わる字は、初めの 1 字だけを見る）。
fn fold(c: char) -> char {
    if c.is_ascii() {
        c.to_ascii_lowercase()
    } else {
        c.to_lowercase().next().unwrap_or(c)
    }
}
