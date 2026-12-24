//! 現況: 今居るメンバーとその待ち・間を飛ぶメッセージ・人を待っている物・CI・片付いた物を、1 枚で見せる。
//!
//! 知らせのたびに読み直し、前の答えに無かったメッセージを、送り手から受け手へ飛ばす。知らせが来ても、つなぎ直しても、時々の読み直しでも、同じ
//! 道を通る。
mod lists;
mod map;
pub mod plan;
mod waits;

use std::collections::{HashMap, HashSet};

use egui::{Frame, Margin, Panel, ScrollArea, Ui, vec2};
use lightboard_core::board::{Board, Hop};
use lightboard_core::links::Links;
use lightboard_core::query;
use lightboard_core::screen::Screen as PageScreen;

use crate::link::Follow;
use crate::parts::{over, remote};
use crate::remote::{Failure, Remote};
use crate::sound::Bell;
use lists::Lists;
use map::Map;

/// 一覧を図のまわりに置く、画面の幅。これより狭ければ、図の下に積む。
const WIDE: f32 = 1000.0;
/// 飛ばすメッセージの古さの限り（ミリ秒）。つなぎ直した時に、前の物をまとめて飛ばさない。
const RECENT: i64 = 60_000;

/// 新しいメッセージが来た時に、読み直しを空ける間（秒）と、知らせの無い物（メンバーの待ち・CI）のために読み直す間（秒）。
pub const PAUSES: [f64; 2] = [2.0, 15.0];

/// 現況の画面の状態。
#[derive(Default)]
pub struct Screen {
    pub board: Remote<Board>,
    /// 前の答えに在ったメッセージ。
    seen: Option<HashSet<(String, String)>>,
    map: Map,
    /// 飛ばしたメッセージの数。
    flown: usize,
    /// 新しく来た行（メッセージとページ）と、初めて描いた時刻。
    lit: HashMap<String, Option<f64>>,
    /// 一覧の行の高さ。
    highs: [f32; 2],
    /// 鳴らすかを決めるために見た、返事待ち。
    bell: Bell,
}

impl Screen {
    /// 現況を開いた。前に開いていた時の、飛ばしかけの物は捨てる。
    pub fn moved(&mut self) {
        self.map.clear();
        self.lit.clear();
        // 開いた時にもう在る待ちでは、鳴らさない。
        self.bell = Bell::default();
    }

    /// 読みの答えを受ける。返すのは、新しく増えた Product Manager の返事待ちの名（[`Bell::heard`]）。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> Vec<String> {
        let pages = |board: &Board| -> HashSet<String> {
            let shelf = board.pages.ready().into_iter();
            let recent = shelf.flat_map(|shelf| &shelf.recent);
            recent.map(|page| page.path.clone()).collect()
        };
        let before = self.board.data().map(pages);
        if !self.board.answered(id, answer) {
            return Vec::new();
        }
        let Some(board) = self.board.data() else {
            return Vec::new();
        };
        let rung = self.bell.heard(board);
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
            self.map.renew(members, news);
        }
        rung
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
                    lists.members(ui);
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
            // 横に 3 つ並ぶので、左右の一覧より先に、画面の幅いっぱいに取る。
            Panel::bottom("board-below")
                .default_size(230.0)
                .size_range(80.0..=520.0)
                .show(ui, |ui| {
                    ui.columns(3, |columns| {
                        scroll(&mut columns[0], "members", &mut |ui| lists.members(ui));
                        scroll(&mut columns[1], "checks", &mut |ui| lists.checks(ui));
                        scroll(&mut columns[2], "done", &mut |ui| lists.done(ui));
                    });
                });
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
