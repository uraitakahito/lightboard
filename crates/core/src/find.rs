//! 字の中から、探す字の所を見つける。
use std::ops::Range;

/// `text` の中の、`needle` の所（byte の範囲。前から順で、重ならない）。`needle` が空なら無い。大文字と小文字は分ける
/// （pagetray の `q` と同じ。その場で見つけた行が、全部から探し直した時に消えない）。
pub fn hits<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let found = (!needle.is_empty()).then(|| text.match_indices(needle));
    let found = found.into_iter().flatten();
    found.map(|(at, hit)| at..at + hit.len())
}
