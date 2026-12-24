//! 現況で、Product Manager の返事待ち（返事待ちの確認のページと、手の操作の頼み）が新しく増えた時に鳴らす音の、入り切りと、
//! 鳴らすかの計算。音を合成して鳴らすのは web の側（[`crate::Effect::Ring`]）。
//!
//! - 鳴らすのは、現況の読み直しの後に、前の読みまでに無かった待ちが在った時だけ。同じ待ちは 2 度目から鳴らさない（消えて、また出ても）。
//! - 画面を開いて初めて読めた待ちは、覚えるだけで鳴らさない（節ごと。初めの読みで読めなかった節は、初めて読めた時に覚える）。
//! - 鳴らした待ちは、tab をまたいで少しの間だけ覚え（[`RUNG`]）、ほかの tab がその間に鳴らした待ちは鳴らさない（[`fresh`]）。
//!   覚えるのは、同じ待ちを 2 つの tab が読み直す間だけ。片付いた後に同じ字で頼み直した物は、開き直した画面では、また鳴る。
use std::collections::HashSet;

use lightboard_core::board::Board;

/// 入り切りを覚える名（localStorage）。値は `on` か `off`（無ければ入）。
pub const SOUND: &str = "sound";
/// 鳴らした待ちを、tab をまたいで覚える名（localStorage）。値は、行ごとに「鳴らした時刻（UNIX のミリ秒） 名」（古い順）。
pub const RUNG: &str = "sound-rung";
/// 鳴らした待ちを覚える長さ（ミリ秒）。隠れた tab の読み直し（1 分ごと）が、ブラウザに絞られて遅れても、足りる長さ。
pub const REMEMBER: i64 = 10 * 60_000;

/// 音の様子（上の帯の印）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// 鳴らせる。
    On,
    /// 入っているが、ブラウザが鳴らさせない（開き直した後は、画面を 1 度押すまで鳴らせない）。
    Locked,
    /// 切ってある。
    Off,
}

/// 返事待ちのうち、前の読みまでに見た物（節ごと。まだ読めていない節は無い）。
#[derive(Debug, Default)]
pub struct Bell {
    pages: Option<HashSet<String>>,
    hands: Option<HashSet<String>>,
}

impl Bell {
    /// 読み直した答えから、新しく増えた待ちの名を返す（並びは、確認のページ・手の操作の頼みの順）。
    pub fn heard(&mut self, board: &Board) -> Vec<String> {
        let pages = board.pages.ready().map(|shelf| {
            let pages = shelf.waiting.iter();
            pages.map(|page| format!("page {}", page.path)).collect()
        });
        let hands = board.members.ready().map(|members| {
            let hands = members.iter().filter_map(|member| {
                let wait = member.wait.as_ref().filter(|wait| wait.hand)?;
                // 字を替えて頼み直した時は、別の待ち。
                let text = wait.text.as_deref().unwrap_or_default();
                Some(format!("hand {} {}", member.id, text.replace('\n', " ")))
            });
            hands.collect()
        });
        let mut new = Vec::new();
        for (seen, now) in [(&mut self.pages, pages), (&mut self.hands, hands)] {
            let Some(now): Option<Vec<String>> = now else {
                continue;
            };
            match seen {
                Some(seen) => new.extend(now.into_iter().filter(|name| seen.insert(name.clone()))),
                None => *seen = Some(now.into_iter().collect()),
            }
        }
        new
    }
}

/// tab をまたいで鳴らした待ち（[`RUNG`] の値）と、この tab が鳴らしたい名（`new`）と、今の時刻（`now`。UNIX のミリ秒）から、
/// 鳴らすなら次に覚える値を返す。どれも、[`REMEMBER`] の内にほかの tab が鳴らしてあれば無い（鳴らさない）。それより古い物と、
/// 読めない行は、見ないで捨てる。
pub fn fresh(rung: &str, new: &[String], now: i64) -> Option<String> {
    let lately = rung.lines().filter_map(|line| {
        let (at, name) = line.split_once(' ')?;
        let at: i64 = at.parse().ok()?;
        (now - at < REMEMBER).then_some((at, name))
    });
    let mut kept: Vec<(i64, &str)> = lately.collect();
    let unrung: Vec<&str> = new
        .iter()
        .map(String::as_str)
        .filter(|name| !kept.iter().any(|(_, kept)| kept == name))
        .collect();
    if unrung.is_empty() {
        return None;
    }
    kept.extend(unrung.into_iter().map(|name| (now, name)));
    let lines: Vec<String> = kept
        .iter()
        .map(|(at, name)| format!("{at} {name}"))
        .collect();
    Some(lines.join("\n"))
}
