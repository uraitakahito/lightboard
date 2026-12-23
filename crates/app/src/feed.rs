//! 続きのある一覧: 頭を読み直し、下へ送ると続きを読む。読んだ行を、その場で絞る。
//!
//! 下へ送っている間は、読んでいる行を動かさない。頭に足された行は数えて印に出し、読み直した頭と読んである行の間が空いて
//! いれば、押すまで差し替えない。
//!
//! 読み直すのは頭だけなので、終わりに足される並び（ページの古い順）では、終わりまで読んだ後に足された行は、開き直すまで出ない。
use std::collections::HashSet;

use egui::{Id, RichText, Ui};
use lightboard_core::number::count;
use lightboard_core::rows::{Batch, Row, append, gap, refresh};
use serde::de::DeserializeOwned;

use crate::i18n::{t, t_with, text};
use crate::list::List;
use crate::parts::{over, remote};
use crate::remote::{Failure, Remote};
use crate::theme::colors;

/// その場の絞り。
pub struct Sift<'a, R> {
    /// 絞りが替わったかを見る字（絞っていなければ空）。
    pub key: &'a str,
    pub fits: &'a dyn Fn(&R) -> bool,
}

/// 一覧に添える字。
pub struct Words {
    /// 行が無い時。
    pub empty: String,
    /// 終わりまで読んだ時の、一覧の足。
    pub end: String,
}

/// 答えを受けて、替わった所。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub first: bool,
    pub more: bool,
}

pub struct Feed<B: Batch> {
    /// 頭の読みと、続きの読み。
    pub first: Remote<B>,
    pub more: Remote<B>,
    pub list: List,
    rows: Vec<B::Row>,
    /// 続きの印。
    next: Option<String>,
    /// 今の [`Self::shown`] を決めた絞りの字と、絞った後の行の番。
    sifted: String,
    shown: Vec<usize>,
    /// 出す行の印。終わりに、一覧の足（続きの様子）の分が 1 つ在る。
    ids: Vec<Id>,
    /// 下へ送っている間に、頭に足された行の数。
    news: usize,
    /// 読み直した頭と、読んである行の間が空いた。下へ送っている間は差し替えず、押すまで待つ。
    held: bool,
    /// 一覧の足が見えている（続きを読む時）。
    at_foot: bool,
}

impl<B: Batch> Default for Feed<B> {
    fn default() -> Self {
        Self {
            first: Remote::default(),
            more: Remote::default(),
            list: List::default(),
            rows: Vec::new(),
            next: None,
            sifted: String::new(),
            shown: Vec::new(),
            ids: Vec::new(),
            news: 0,
            held: false,
            at_foot: false,
        }
    }
}

impl<B: Batch + DeserializeOwned> Feed<B> {
    /// 読んだ行の全部。
    pub fn rows(&self) -> &[B::Row] {
        &self.rows
    }

    pub fn rows_mut(&mut self) -> &mut [B::Row] {
        &mut self.rows
    }

    /// 絞った後の行の数。
    pub fn shown(&self) -> usize {
        self.shown.len()
    }

    /// 続きを読む時なら、その印。
    pub fn wanted(&self) -> Option<&str> {
        let idle = self.more.state() != "loading" && self.more.failed().is_none();
        self.next.as_deref().filter(|_| self.at_foot && idle)
    }

    /// 読みの答えを受ける。
    pub fn answered(
        &mut self,
        id: u64,
        answer: &Result<Vec<u8>, Failure>,
        sift: &Sift<'_, B::Row>,
    ) -> Read {
        let first = self.first.answered(id, answer);
        if first && let Some(fresh) = self.first.data() {
            self.held = !self.list.at_top() && gap(&self.rows, fresh);
            if !self.held {
                self.renew(sift);
            }
        }
        let more = self.more.answered(id, answer);
        if more && let Some(more) = self.more.data() {
            append(&mut self.rows, more.rows().to_vec());
            self.next = more.next().map(str::to_owned);
            self.sift(sift);
        }
        Read { first, more }
    }

    /// 読み直した頭を、一覧に入れる。
    fn renew(&mut self, sift: &Sift<'_, B::Row>) {
        self.held = false;
        let Some(fresh) = self.first.data() else {
            return;
        };
        let (rows, kept) = refresh(std::mem::take(&mut self.rows), fresh.rows().to_vec());
        self.rows = rows;
        if !kept {
            self.next = fresh.next().map(str::to_owned);
            self.more = Remote::default();
        }
        let before = std::mem::take(&mut self.ids);
        self.sift(sift);
        if !before.is_empty() && !self.list.at_top() {
            // 同じ行の知らせは何度も来るので、知らせの数でなく、足された行を数える。
            // 古い順の一覧では、新しい行は終わりに付く（上へ送っても無い）ので、前からの行より上の物だけ。
            let before: HashSet<Id> = before.into_iter().collect();
            let rows = &self.ids[..self.shown.len()];
            let last = rows.iter().rposition(|id| before.contains(id));
            let above = &rows[..last.unwrap_or(rows.len())];
            self.news += above.iter().filter(|id| !before.contains(id)).count();
        }
    }

    fn sift(&mut self, sift: &Sift<'_, B::Row>) {
        let rows = self.rows.iter().enumerate();
        let fits = rows.filter(|(_, row)| (sift.fits)(row));
        self.shown = fits.map(|(n, _)| n).collect();
        let ids = self.shown.iter().map(|n| Id::unique(self.rows[*n].name()));
        self.ids = ids.chain([Id::unique("feed-foot")]).collect();
        sift.key.clone_into(&mut self.sifted);
    }

    /// 描く前に、送った所と絞りに合わせる。
    pub fn settle(&mut self, sift: &Sift<'_, B::Row>) {
        if self.list.at_top() {
            self.news = 0;
            if self.held {
                self.renew(sift);
            }
        }
        if sift.key != self.sifted {
            self.sift(sift);
            self.list.to_top();
        }
    }

    /// 描く。`cut` は、新着の知らせが切れているか、`draw` は、行 1 つを描く手。頭を読み直すなら `true`。
    pub fn show(
        &mut self,
        ui: &mut Ui,
        cut: bool,
        words: &Words,
        mut draw: impl FnMut(&mut Ui, &B::Row, Id),
    ) -> bool {
        self.news(ui, cut);
        self.at_foot = false;
        let Self {
            first,
            more,
            list,
            rows,
            next,
            sifted,
            shown,
            ids,
            at_foot,
            ..
        } = self;
        let mut again = false;
        let reload = remote(ui, first, |ui, _| {
            if rows.is_empty() {
                ui.label(RichText::new(&words.empty).color(colors(ui).mute));
                return;
            }
            list.show(ui, "feed", ids, |ui, n| {
                if let Some(row) = shown.get(n) {
                    draw(ui, &rows[*row], ids[n]);
                } else if sifted.is_empty() {
                    *at_foot = true;
                    again = foot(ui, more, next.is_some(), &words.end);
                }
            });
        });
        if again {
            *more = Remote::default();
        }
        reload
    }

    /// 新着の印（押すと先頭へ）と、知らせが切れている事。一覧の右上に重ねて出す（場所を取ると、読んでいる行が下がる）。
    fn news(&mut self, ui: &Ui, cut: bool) {
        let label = if self.held {
            let read = self.first.data().map_or(0, |fresh| fresh.rows().len());
            let read = count(read as i64);
            Some(t_with("feed-news-many", [("count", read.into())]))
        } else {
            let news = count(self.news as i64);
            (self.news > 0).then(|| t_with("feed-news", [("count", news.into())]))
        };
        if over(ui, label, cut) {
            self.list.to_top();
        }
    }
}

/// 一覧の足: 続きの様子。続きをもう 1 度読むなら `true`。
fn foot<B: DeserializeOwned>(ui: &mut Ui, more: &Remote<B>, on: bool, end: &str) -> bool {
    ui.add_space(8.0);
    if let Some(why) = more.failed() {
        // 1 行に並べる（下に足すと、終わりまで送った画面では、釦が隠れる）。
        let line = ui.horizontal(|ui| {
            let again = ui.button(t("reload")).clicked();
            ui.label(RichText::new(text(why)).color(colors(ui).bad));
            again
        });
        return line.inner;
    }
    let text = if on { t("loading") } else { end.to_owned() };
    ui.label(RichText::new(text).color(colors(ui).mute));
    false
}
