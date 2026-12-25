//! 字の中から、探す字の所を見つける。
use std::ops::Range;

/// `text` の中の、`needle` の所（byte の範囲。前から順で、重ならない）。`needle` が空なら無い。大文字と小文字は分ける
/// （message-records の `q` と同じ。その場で見つけた行が、全部から探し直した時に消えない）。
pub fn hits<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = Range<usize>> + 'a {
    let found = (!needle.is_empty()).then(|| text.match_indices(needle));
    let found = found.into_iter().flatten();
    found.map(|(at, hit)| at..at + hit.len())
}

/// [`hits`] と同じ。ただし、英字の大文字と小文字を分けない（ページの一覧の、その場の絞りに合わせる）。
pub fn loose_hits(text: &str, needle: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    while !needle.is_empty() && from < text.len() {
        let here = from..from + needle.len();
        if text
            .get(here.clone())
            .is_some_and(|part| part.eq_ignore_ascii_case(needle))
        {
            from = here.end;
            found.push(here);
        } else {
            from += text[from..].chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}
