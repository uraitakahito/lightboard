//! 続きのある一覧の、読み直しと続きのつなぎ方。
use std::collections::HashSet;

/// 一覧の行。
pub trait Row: Clone {
    /// 1 つに決まる名。
    fn name(&self) -> (&str, &str);
}

/// 一覧の答え 1 つ。
pub trait Batch {
    type Row: Row;

    fn rows(&self) -> &[Self::Row];

    /// 続きの印。無ければ、これで終わり。
    fn next(&self) -> Option<&str>;
}

/// 読み直した頭 `fresh` と、前に読んだ `old` の間に、読んでいない行が在るかもしれないか。同じ行が 1 つでも在れば、
/// つながっている。
pub fn gap<B: Batch>(old: &[B::Row], fresh: &B) -> bool {
    let read: HashSet<_> = old.iter().map(Row::name).collect();
    let mut again = fresh.rows().iter();
    fresh.next().is_some() && !old.is_empty() && !again.any(|row| read.contains(&row.name()))
}

/// 読み直した頭 `fresh` を、前に読んだ `old` の続きにつなぐ。つなげた続きが在れば `true`。
///
/// `fresh` の終わりの物が `old` に無ければ、間を読んでいないかもしれないので、`old` は捨てる。
pub fn refresh<R: Row>(mut old: Vec<R>, mut fresh: Vec<R>) -> (Vec<R>, bool) {
    let last = fresh.last().map(Row::name);
    let Some(at) = old.iter().position(|row| Some(row.name()) == last) else {
        return (fresh, false);
    };
    let read = fresh.len();
    append(&mut fresh, old.split_off(at + 1));
    let kept = fresh.len() > read;
    (fresh, kept)
}

/// 続き `more` を足す（もう在る物は飛ばす。読む間に新しい行が入ると、続きの頭が重なる）。
pub fn append<R: Row>(rows: &mut Vec<R>, mut more: Vec<R>) {
    let read: HashSet<_> = rows.iter().map(Row::name).collect();
    more.retain(|row| !read.contains(&row.name()));
    rows.append(&mut more);
}
