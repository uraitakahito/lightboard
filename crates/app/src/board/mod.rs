//! 盤面: 今居るメンバーと、その間を飛ぶメッセージ・人を待っている物・CI・片付いた物を、1 枚で見せる。
//!
//! 知らせのたびに読み直し、前の答えに無かったメッセージを、送り手から受け手へ飛ばす。知らせが来ても、つなぎ直しても、時々の読み直しでも、同じ
//! 道を通る。
mod lists;
mod map;
pub mod plan;

use std::collections::{HashMap, HashSet};

use egui::{Frame, Margin, Panel, ScrollArea, Ui, vec2};
use lightboard_core::board::{Board, Hop};
use lightboard_core::links::Links;
use lightboard_core::query;
use lightboard_core::screen::Screen as PageScreen;

use crate::link::Follow;
use crate::parts::{over, remote};
use crate::remote::{Failure, Remote};
use lists::Lists;
use map::Map;

/// 一覧を図のまわりに置く、画面の幅。これより狭ければ、図の下に積む。
const WIDE: f32 = 1000.0;
/// 飛ばすメッセージの古さの限り（ミリ秒）。つなぎ直した時に、前の物をまとめて飛ばさない。
const RECENT: i64 = 60_000;

/// 新しいメッセージが来た時に、読み直しを空ける間（秒）と、知らせの無い物（メンバー・CI）のために読み直す間（秒）。1 度に
/// 7 日分の記録を読む（0.2 秒ほど）ので、後の方は短くしない。
pub const PAUSES: [f64; 2] = [2.0, 30.0];

/// 盤面の状態。
#[derive(Default)]
pub struct Screen {
    pub board: Remote<Board>,
    /// 前の答えに在ったメッセージと、メンバーごとの道具の呼びの数。
    seen: Option<HashSet<(String, String)>>,
    calls: HashMap<String, i64>,
    map: Map,
    /// 飛ばしたメッセージの数。
    flown: usize,
    /// 新しく来た行（メッセージとページ）と、初めて描いた時刻。
    lit: HashMap<String, Option<f64>>,
    /// 一覧の行の高さ。
    highs: [f32; 2],
}

impl Screen {
    /// 盤面を開いた。前に開いていた時の、飛ばしかけの物は捨てる。
    pub fn moved(&mut self) {
        self.map.clear();
        self.lit.clear();
    }

    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        let pages = |board: &Board| -> HashSet<String> {
            let shelf = board.pages.ready().into_iter();
            let recent = shelf.flat_map(|shelf| &shelf.recent);
            recent.map(|page| page.path.clone()).collect()
        };
        let before = self.board.data().map(pages);
        if !self.board.answered(id, answer) {
            return;
        }
        let Some(board) = self.board.data() else {
            return;
        };
        if let Some(before) = before.filter(|before| !before.is_empty()) {
            let new = pages(board).into_iter().filter(|p| !before.contains(p));
            self.lit.extend(new.map(|path| (path, None)));
        }
        let mut news = Vec::new();
        // メンバーを読めない回は、送り手と受け手を結べない。見た事にせず、次に読めた時に飛ばす。
        if let (Some(flow), Some(_)) = (board.messages.ready(), board.members.ready()) {
            let name = |hop: &Hop| (hop.project.clone(), hop.id.clone());
            if let Some(seen) = &self.seen {
                let new = flow.recent.iter().rev();
                let new = new.filter(|hop| !seen.contains(&name(hop)));
                news.extend(new.filter(|hop| board.now - hop.sent_at < RECENT).cloned());
            }
            self.seen = Some(flow.recent.iter().map(name).collect());
        }
        self.lit
            .extend(news.iter().map(|hop| (hop.id.clone(), None)));
        self.flown += news.len();
        // 読めなかった回は、図は前のメンバーのまま（`Map` が持つ）。
        if let Some(members) = board.members.ready() {
            let calls = members.iter();
            let calls = calls.filter_map(|m| Some((m.id.clone(), m.calls?)));
            let calls: HashMap<String, i64> = calls.collect();
            let more = |(id, now): (&String, &i64)| (self.calls.get(id)? < now).then(|| id.clone());
            let moved = calls.iter().filter_map(more).collect();
            self.calls = calls;
            self.map.renew(members, news, moved);
        }
    }

    /// 飛ばしたメッセージの数（ブラウザの試験が見る）。
    pub fn flown(&self) -> usize {
        self.flown
    }

    /// 描く。読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, around: &Around<'_>, follow: &mut Vec<Follow>) -> bool {
        over(ui, None, around.cut);
        let time = ui.input(|input| input.time);
        for lit in self.lit.values_mut() {
            lit.get_or_insert(time);
        }
        self.lit
            .retain(|_, lit| lit.is_none_or(|lit| time - lit < lists::GLOW));
        let Self {
            board,
            map,
            lit,
            highs,
            ..
        } = self;
        remote(ui, board, |ui, board| {
            let mut lists = Lists {
                board,
                // 端末と server の時計のずれで、経った時間が負にならないように。
                now: around.now.max(board.now),
                links: around.links,
                lit,
                time,
                highs,
                follow,
            };
            if ui.available_width() < WIDE {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let size = vec2(ui.available_width(), 380.0);
                    map.show(ui, size, &mut lists, around.calm, false);
                    lists.waiting(ui);
                    lists.flow(ui);
                    lists.checks(ui);
                    lists.done(ui);
                });
                return;
            }
            let scroll = |ui: &mut Ui, id: &str, show: &mut dyn FnMut(&mut Ui)| {
                let area = ScrollArea::vertical().id_salt(id).auto_shrink(false);
                area.show(ui, show);
            };
            Panel::left("board-waiting")
                .default_size(280.0)
                .size_range(200.0..=460.0)
                .show(ui, |ui| {
                    scroll(ui, "waiting", &mut |ui| lists.waiting(ui));
                });
            Panel::right("board-flow")
                .default_size(320.0)
                .size_range(220.0..=560.0)
                .show(ui, |ui| scroll(ui, "flow", &mut |ui| lists.flow(ui)));
            Panel::bottom("board-below")
                .default_size(190.0)
                .size_range(80.0..=460.0)
                .show(ui, |ui| {
                    ui.columns(2, |columns| {
                        scroll(&mut columns[0], "checks", &mut |ui| lists.checks(ui));
                        scroll(&mut columns[1], "done", &mut |ui| lists.done(ui));
                    });
                });
            Frame::new().inner_margin(Margin::ZERO).show(ui, |ui| {
                let size = ui.available_size();
                map.show(ui, size, &mut lists, around.calm, true);
            });
        })
    }
}

/// 描く時に、まわりから受ける物。
pub struct Around<'a> {
    pub now: i64,
    pub cut: bool,
    pub calm: bool,
    pub links: Option<&'a Links>,
}

/// 画面 `screen` の、引数を 1 つ付けた URL。
fn href(screen: &PageScreen, name: &str, value: &str) -> String {
    query::url(&screen.path(), &[(name.to_owned(), value.to_owned())])
}
