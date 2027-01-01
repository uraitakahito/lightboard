//! 現況: 今居るメンバーとその待ち・間を飛ぶメッセージ・人を待っている物・CI・片付いた物を、1 枚で見せる。
//!
//! 知らせのたびに読み直し、前の答えに無かったメッセージを、送り手から受け手へ飛ばす。知らせが来ても、つなぎ直しても、時々の読み直しでも、同じ
//! 道を通る。
pub mod cards;
mod crown;
mod dest;
pub mod drawer;
mod github;
pub mod legend;
mod lists;
mod map;
mod motes;
pub mod plan;
pub mod prop;
mod routes;
pub mod rules;
mod turns;
mod waits;

use std::collections::{HashMap, HashSet};

use egui::{ScrollArea, Ui, vec2};
use lightboard_core::board::{Board, Hop};
use lightboard_core::links::Links;
use lightboard_core::query;
use lightboard_core::screen::Screen as PageScreen;

use crate::link::Follow;
use crate::parts::{over, remote};
use crate::remote::{Failure, Remote};
use crate::sound::Bell;
use cards::Folds;
use drawer::Drawer;
use lists::Lists;
use map::{Cover, Map};
use routes::Trails;

/// 一覧を図の上に浮かべる、画面の幅。これより狭ければ、図の下に積む。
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
    /// たたんだ板。
    folds: Folds,
    /// 覚えさせる、たたみ方（替えた時だけ）。
    save: Option<String>,
    /// 通った道（選んだ道・辿る光・古い道の取り寄せ）。
    pub trails: Trails,
    /// 見える所まで送る一覧の行（図の線の札の「左の一覧で見る」）。
    reveal: Option<String>,
    /// メンバーの板（図のメンバーを押すと開く）。
    pub drawer: Drawer,
}

impl Screen {
    /// 現況を開いた。前に開いていた時の、飛ばしかけの物は捨てる。
    pub fn moved(&mut self) {
        self.map.clear();
        self.lit.clear();
        self.trails.moved();
        self.drawer.close();
        // 開いた時にもう在る待ちでは、鳴らさない。
        self.bell = Bell::default();
    }

    /// 読みの答えを受ける。返すのは、新しく増えた CEO の返事待ちの名（[`Bell::heard`]）。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> Vec<String> {
        let pages = |board: &Board| -> HashSet<String> {
            let shelf = board.pages.ready().into_iter();
            let recent = shelf.flat_map(|shelf| &shelf.recent);
            recent.map(|page| page.path.clone()).collect()
        };
        let board = self.board.data();
        let members = board.and_then(|board| board.members.ready());
        let flow = board.and_then(|board| board.messages.ready());
        self.trails
            .answered(id, answer, members.map_or(&[], Vec::as_slice), flow);
        let before = self.board.data().map(pages);
        self.drawer.read.answered(id, answer);
        if !self.board.answered(id, answer) {
            return Vec::new();
        }
        self.drawer.reloaded();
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
            self.trails.renew(flow, board.now);
        }
        self.lit
            .extend(news.iter().map(|hop| (hop.id.clone(), None)));
        self.flown += news.len();
        // 読めなかった回は、図は前のメンバーのまま（`Map` が持つ）。
        if let Some(members) = board.members.ready() {
            let turns: Vec<_> = turns::all(board).collect();
            let facts = rules::Facts {
                turns: &turns,
                now: board.now,
                flow: board.messages.ready(),
                // 置き方は色を使わない（色の組は `Map` が今居るメンバーから決める）。
                tints: rules::Tints::empty(),
            };
            self.map.renew_at(members, news, &facts);
        }
        rung
    }

    /// 覚えたたたみ方を戻す。
    pub fn restore(&mut self, value: &str) {
        self.folds = Folds::restore(value);
    }

    /// たたんだ板（並べる順）。
    pub fn folded_cards(&self) -> Vec<cards::Card> {
        cards::Card::ALL
            .into_iter()
            .filter(|card| self.folds.folded(*card))
            .collect()
    }

    /// たたんだ板の名（ブラウザの試験が見る）。
    pub fn folded(&self) -> String {
        self.folds.saved()
    }

    /// 替えたたたみ方（覚えさせる値）。
    pub fn take_save(&mut self) -> Option<String> {
        self.save.take()
    }

    /// 取り寄せる古い道の URL（app が読みに行く）。
    pub fn take_want(&mut self) -> Option<String> {
        self.trails.take_want()
    }

    /// メンバーの板の材料を読む URL（app が読みに行く）。
    pub fn take_member_want(&mut self) -> Option<String> {
        self.drawer.take_want()
    }

    /// 板に出しているメンバーの id（閉じていれば空。ブラウザの試験が見る）。
    pub fn member(&self) -> String {
        self.drawer.id().unwrap_or_default().to_owned()
    }

    /// メンバー `id` の立体の、画面の点（試験が、立体を押すのに使う）。
    pub fn member_point(&self, id: &str) -> Option<egui::Pos2> {
        self.map.member_point(id)
    }

    /// 選んだ道の id（選んでいなければ空。ブラウザの試験が見る）。
    pub fn picked_route(&self) -> String {
        self.trails.picked.clone().unwrap_or_default()
    }

    /// 道 `id` の跡の、画面の点（試験が、跡を押して道を選ぶのに使う）。
    pub fn trail_point(&self, id: &str) -> Option<egui::Pos2> {
        self.map.trail_point(id)
    }

    /// 飛ばしたメッセージの数（ブラウザの試験が見る）。
    pub fn flown(&self) -> usize {
        self.flown
    }

    /// 描く。読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, around: &Around<'_>, follow: &mut Vec<Follow>) -> bool {
        let wide = ui.available_width() >= WIDE;
        if !wide || self.board.data().is_none() {
            // 広い窓では、片付いた物の板が出す（板が出るのは、答えが届いてから）。
            over(ui, None, around.cut);
        }
        let time = ui.input(|input| input.time);
        // 図の線の札で「左の一覧で見る」を押した: 人を待っている物の板を開き、その行を新着と同じ光で灯して、見える所まで送る。
        if let Some(row) = self.map.take_reveal() {
            if self.folds.open(cards::Card::Waiting) {
                self.save = Some(self.folds.saved());
            }
            self.lit.insert(row.clone(), None);
            self.reveal = Some(row);
            ui.ctx().request_repaint();
        }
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
            folds,
            save,
            trails,
            reveal,
            drawer,
            ..
        } = self;
        // Esc は、1 度に 1 つだけ外す: 留めた線の札 → 選んだ道の跡 → メンバーの板。
        if ui.input(|input| input.key_pressed(egui::Key::Escape))
            && !map.unpin()
            && trails.picked.take().is_none()
        {
            drawer.close();
        }
        drawer.tick(time);
        let opened = drawer.id().map(str::to_owned);
        let reload = remote(ui, board, |ui, board| {
            map.span(around.plinth);
            map.rule(around.rules, board);
            let mut lists = Lists {
                board,
                // 端末と server の時計のずれで、経った時間が負にならないように。
                now: around.now.max(board.now),
                links: around.links,
                prop: around.prop,
                lit,
                time,
                highs,
                follow,
                cut: wide && around.cut,
                trails,
                reveal,
                drawer,
                usage: around
                    .links
                    .and_then(|links| links.token_usage_view.as_deref()),
                motes: around.motes,
            };
            if !wide {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    // 4 層の高さに合わせた帯（AI-137。380 では扇が 2 割ほど小さく写った）。
                    let size = vec2(ui.available_width(), 480.0);
                    map.show(ui, size, &mut lists, around.calm, around.crown, None);
                    // メンバーの板は、一覧のいちばん上に積み、開いた時に見える所まで送る。
                    if lists.drawer.id().is_some() {
                        let shown = cards::stacked(ui, &mut lists);
                        if std::mem::take(&mut lists.drawer.reveal) {
                            shown.scroll_to_me(Some(egui::Align::TOP));
                        }
                    }
                    lists.waiting(ui);
                    lists.done(ui);
                });
                return;
            }
            // 図を窓いっぱいに描き、一覧は図の上に浮かべる。板は図と別の層なので、先に置いて枠を知る。
            // 中の盤の余白にも描き、図を窓の縁まで広げる（盤の中の描ける所は、余白を含む）。ただし、読み直せなかった訳と
            // 「読み直す」が上に在れば、その下から（図と板で覆わない）。
            let mut area = ui.clip_rect();
            if ui.cursor().top() > ui.max_rect().top() + 0.5 {
                area.min.y = ui.cursor().top();
            }
            let placed = cards::show(ui, area, *folds, &mut lists, around.calm);
            if let Some(after) = placed.flipped {
                *folds = after;
                *save = Some(after.saved());
            }
            let cover = Cover {
                area,
                lens: placed.lens,
                narrow: placed.narrow,
                rects: &placed.cover,
                drawer: placed.drawer,
            };
            map.show(
                ui,
                area.size(),
                &mut lists,
                around.calm,
                around.crown,
                Some(&cover),
            );
        });
        // 図で押して開いた・替えた板は、次の描きで出す。
        if self.drawer.id() != opened.as_deref() {
            ui.ctx().request_repaint();
        }
        reload
    }
}

/// 描く時に、まわりから受ける物。
pub struct Around<'a> {
    pub now: i64,
    pub cut: bool,
    pub calm: bool,
    /// Director の段の形（設定）。
    pub crown: crate::settings::Crown,
    /// 片付いた仕事の粒の明るさ（設定）。
    pub motes: crate::settings::Motes,
    /// GitHub の台座の長さ（設定）。
    pub plinth: crate::settings::Plinth,
    /// 置き場ごとのルール。
    pub rules: rules::Rules,
    pub links: Option<&'a Links>,
    /// 看板のモデル（server の設定で置いたモデル）の様子。
    pub prop: &'a prop::Stand,
}

/// 画面 `screen` の、引数を 1 つ付けた URL。
fn href(screen: &PageScreen, name: &str, value: &str) -> String {
    query::url(&screen.path(), &[(name.to_owned(), value.to_owned())])
}
