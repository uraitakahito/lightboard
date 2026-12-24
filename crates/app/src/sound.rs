//! 現況で、Product Manager の返事待ち（返事待ちの確認のページと、手の操作の頼み）が新しく増えた時に鳴らす音の、入り切りと、
//! 鳴らすかの計算。音を合成して鳴らすのは web の側（[`crate::Effect::Ring`]）。
//!
//! - 鳴らすのは、現況の読み直しの後に、前の読みまでに無かった待ちが在った時だけ。同じ待ちは 2 度目から鳴らさない（消えて、また出ても）。
//! - 画面を開いて初めて読めた待ちは、覚えるだけで鳴らさない（節ごと。初めの読みで読めなかった節は、初めて読めた時に覚える）。
//! - 鳴らした待ちは、tab をまたいで覚え（[`RUNG`]）、ほかの tab がもう鳴らした待ちは鳴らさない（[`fresh`]）。
use std::collections::HashSet;

use lightboard_core::board::Board;

/// 入り切りを覚える名（localStorage）。値は `on` か `off`（無ければ入）。
pub const SOUND: &str = "sound";
/// 鳴らした待ちの名を、tab をまたいで覚える名（localStorage）。値は、名を改行で区切った物（古い順）。
pub const RUNG: &str = "sound-rung";
/// 覚える名の数の限り（古い物から捨てる）。
const KEEP: usize = 200;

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

/// tab をまたいで鳴らした名（[`RUNG`] の値）と、この tab が鳴らしたい名（`new`）から、鳴らすなら次に覚える値を返す。どれも、
/// もうほかの tab が鳴らしてあれば無い（鳴らさない）。
pub fn fresh(rung: &str, new: &[String]) -> Option<String> {
    let mut names: Vec<&str> = rung.lines().filter(|name| !name.is_empty()).collect();
    let unrung: Vec<&str> = new
        .iter()
        .map(String::as_str)
        .filter(|name| !names.contains(name))
        .collect();
    if unrung.is_empty() {
        return None;
    }
    names.extend(unrung);
    let old = names.len().saturating_sub(KEEP);
    Some(names[old..].join("\n"))
}
