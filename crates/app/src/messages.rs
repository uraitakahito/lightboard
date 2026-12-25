//! メッセージの画面: 記録の一覧（新しい順）と、絞り込みの列。下へ送ると、続きを読む。
use std::collections::{BTreeSet, HashSet};

use egui::accesskit::Role;
use egui::{
    Align, Color32, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Stroke, TextStyle,
    Ui, WidgetInfo, pos2,
};
use lightboard_core::clock;
use lightboard_core::messages::{Change, Count, Counts, Message, Messages, WAITING, head_of};
use lightboard_core::number::count;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::{Chip, body, brief, chips, gist, shared_head};
use lightboard_core::text::Text;

use crate::feed::{Feed, Sift, Words};
use crate::i18n::{t, t_with, text};
use crate::link::{Follow, choice, link, link_as};
use crate::parts::{find, heading, marked, moment, note, side};
use crate::remote::Failure;
use crate::tasks::{kind, way};
use crate::theme::{Colors, colors};

/// 行に出す、本文の中の link の数。
const CHIPS: usize = 3;

/// 行の密度を覚える時の名。
pub const DENSITY: &str = "lightboard-density";

/// メッセージの画面の状態。
#[derive(Default)]
pub struct Screen {
    pub feed: Feed<Messages>,
    view: View,
    /// 絞り込みの候補。絞りを替えて読み直している間も、選べるように残す。
    counts: Option<Counts>,
    /// いちばん新しい読みで、候補だけが読めなかった訳。
    uncounted: Option<Text>,
    /// 探す欄に打っている字。
    typed: String,
    /// 行を詰めて見る。
    dense: bool,
    /// 本文を開いた行。
    open: HashSet<Id>,
    /// 続きを待つ間に来た知らせ（続きの答えは、知らせより前の姿のことがある）。
    changes: Vec<Change>,
}

/// 絞り（空の値と、知らない引数・状態は落としてある）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct View(Pairs);

impl View {
    /// 引数の名（URL に出す順）。
    const NAMES: [&str; 6] = ["project", "key", "to", "from", "state", "q"];

    fn read(query: &Pairs) -> Self {
        let known = |name: &str, value: &str| name != "state" || state(value).is_some();
        Self(query::pick(query, &Self::NAMES, known))
    }

    fn get(&self, name: &str) -> Option<&str> {
        query::one(&self.0, name)
    }

    /// 引数を 1 つ替えた（`None` なら外した）物。
    fn with(&self, name: &str, value: Option<&str>) -> Self {
        Self(query::with(&self.0, &Self::NAMES, &[(name, value)]))
    }

    /// この絞りの、画面の URL。
    fn href(&self) -> String {
        query::url(&PageScreen::Messages.path(), &self.0)
    }
}

/// 状態の名。知らない状態なら無い。
fn state(value: &str) -> Option<String> {
    Some(match value {
        WAITING => t("state-waiting"),
        "delivered" => t("state-delivered"),
        "undeliverable" => t("state-undeliverable"),
        "expired" => t("state-expired"),
        "carried" => t("state-carried"),
        _ => return None,
    })
}

/// 黙って見過ごすと困る状態の色。
fn alarm(colors: &Colors, state: &str) -> Option<Color32> {
    match state {
        WAITING => Some(colors.warn),
        "undeliverable" | "expired" => Some(colors.bad),
        _ => None,
    }
}

fn state_name(value: &str) -> String {
    state(value).unwrap_or_else(|| value.to_owned())
}

/// 渡した時の名。決めていない名は、書かれた字のまま出す。
fn via(value: &str) -> String {
    match value {
        "gate" => t("via-gate"),
        "wake" => t("via-wake"),
        "prompt" => t("via-prompt"),
        "max-deliveries" => t("via-max-deliveries"),
        "ttl" => t("via-ttl"),
        "closed" => t("via-closed"),
        other => other.to_owned(),
    }
}

impl Screen {
    /// URL の引数が替わった。
    pub fn moved(&mut self, query: &Pairs) {
        let view = View::read(query);
        if view != self.view {
            // 探す字が替わらないなら（ほかの絞りを押した時など）、打ちかけの字を残す。
            let typed = if view.get("q") == self.view.get("q") {
                std::mem::take(&mut self.typed)
            } else {
                view.get("q").unwrap_or_default().to_owned()
            };
            *self = Self {
                typed,
                view,
                counts: self.counts.take(),
                dense: self.dense,
                ..Self::default()
            };
        }
    }

    /// 頭を読む URL。
    pub fn url(&self) -> String {
        query::url("/api/messages", &self.view.0)
    }

    /// 続きを読む URL（今、読む時なら）。
    pub fn more_url(&self) -> Option<String> {
        let next = self.feed.wanted()?;
        let mut pairs = self.view.0.clone();
        pairs.push(("at".to_owned(), next.to_owned()));
        Some(query::url("/api/messages", &pairs))
    }

    /// 読みの答えを受ける。頭を読めたら `true`。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> bool {
        let needle = self.local().to_owned();
        let read = self
            .feed
            .answered(id, answer, &sift(&needle, &fits(&needle)));
        if read.first
            && let Some(fresh) = self.feed.first.data()
        {
            // 読めなかった時は、前の候補を残す（消すと、「まだ届いていない」が 0 件に見える）。
            match &fresh.counts {
                Some(Section::Ready(counts)) => {
                    self.counts = Some(counts.clone());
                    self.uncounted = None;
                }
                Some(Section::Failed(why)) => self.uncounted = Some(why.clone()),
                None => {}
            }
        }
        if read.more {
            for change in self.changes.drain(..) {
                change.apply(self.feed.rows_mut());
            }
        }
        read.first
    }

    /// 新着の知らせの中身を受ける。読み直すのは頭だけなので、その先の行の状態は、ここで替える。
    pub fn heard(&mut self, data: &str) {
        // 読めない中身は、読み直しに任せる。
        if let Ok(change) = serde_json::from_str::<Change>(data) {
            change.apply(self.feed.rows_mut());
            if self.feed.more.state() == "loading" {
                self.changes.push(change);
            }
        }
    }

    /// 頭を読んでいるか。
    pub fn loading(&self) -> bool {
        self.feed.first.state() == "loading"
    }

    /// 打った字が、今の URL の探す字と違う（まだ全部からは探していない）なら、その字。
    fn local(&self) -> &str {
        let applied = self.view.get("q").unwrap_or_default();
        if self.typed.trim() == applied {
            ""
        } else {
            self.typed.trim()
        }
    }

    /// 行の密度の、覚える時の字。
    pub fn density(&self) -> &'static str {
        if self.dense { "dense" } else { "wide" }
    }

    /// 覚えた密度を消した（既定の「広げる」に戻す）。
    pub fn forget(&mut self) {
        self.dense = false;
    }

    /// 今の密度が既定と違うか。
    pub fn dense(&self) -> bool {
        self.dense
    }

    /// 覚えた密度に戻す。
    pub fn restore(&mut self, density: &str) {
        match density {
            "dense" => self.dense = true,
            "wide" => self.dense = false,
            _ => {}
        }
    }

    fn waiting(&self) -> i64 {
        self.counts.as_ref().map_or(0, Counts::waiting)
    }

    /// tab の題。まだ届いていない物が在れば、その数を頭に出す。
    pub fn title(&self) -> String {
        let name = t("nav-messages");
        match self.waiting() {
            0 => name,
            n => {
                let waiting = t_with("messages-waiting", [("count", count(n).into())]);
                format!("{waiting} ・ {name}")
            }
        }
    }

    /// 絞り込みの列: 状態と project の候補。受け手・送り手・Key は数百あり、並べても選べないので、行の名を押して絞る。
    pub fn filters(&self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        side(ui, "messages-filters", |ui| {
            if let Some(why) = &self.uncounted {
                ui.label(RichText::new(text(why)).color(colors(ui).bad));
            }
            let none = Vec::new();
            let counts = self.counts.as_ref();
            let states = counts.map_or(&none, |counts| &counts.states);
            self.group(ui, t("messages-state"), "state", states, state_name, follow);
            let projects = counts.map_or(&none, |counts| &counts.projects);
            let shared = shared(counts, &self.view);
            let short = |name: &str| name.strip_prefix(shared).unwrap_or(name).to_owned();
            let title = t("messages-project");
            self.group(ui, title, "project", projects, short, follow);
        });
    }

    /// 候補の組 1 つ。押すと今の絞りに重ね、選んである候補をもう 1 度押すと外す。
    fn group(
        &self,
        ui: &mut Ui,
        title: String,
        name: &str,
        counts: &[Count],
        show: impl Fn(&str) -> String,
        follow: &mut Vec<Follow>,
    ) {
        let current = self.view.get(name);
        let listed = counts.iter().map(|c| (c.value.as_str(), c.count));
        // 0 件の候補は、答えに無い。今の絞りが見えなくならないように足す。
        let missing = current.filter(|value| !counts.iter().any(|c| c.value == *value));
        let mut choices = listed.chain(missing.map(|value| (value, 0))).peekable();
        if choices.peek().is_none() {
            return;
        }
        heading(ui, title);
        for (value, n) in choices {
            let selected = current == Some(value);
            let next = self.view.with(name, (!selected).then_some(value));
            let label = show(value);
            let n = count(n);
            choice(ui, &label, value, &n, selected, &next.href(), follow);
        }
    }

    /// 描く。`cut` は、新着の知らせが切れているか。頭を読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, cut: bool, follow: &mut Vec<Follow>) -> bool {
        self.toolbar(ui, follow);
        let needle = self.local().to_owned();
        self.feed.settle(&sift(&needle, &fits(&needle)));
        if !needle.is_empty() {
            let all = count(self.feed.rows().len() as i64);
            let shown = count(self.feed.shown() as i64);
            let text = t_with(
                "messages-sifted",
                [("all", all.into()), ("shown", shown.into())],
            );
            note(ui, text);
        }
        let words = Words {
            empty: t("messages-empty"),
            end: t("messages-end"),
        };
        let mut table = Rows {
            view: &self.view,
            shared: shared(self.counts.as_ref(), &self.view),
            needle: self.typed.trim(),
            dense: self.dense,
            open: &mut self.open,
            follow,
        };
        let draw = |ui: &mut Ui, message: &Message, id| table.row(ui, message, id);
        self.feed.show(ui, cut, &words, draw)
    }

    /// 上の帯: 探す欄・行の密度・まだ届いていない数・課題の一覧への link・列に候補の無い絞り。
    fn toolbar(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        ui.horizontal_wrapped(|ui| {
            if find(ui, "find", t("messages-find"), &mut self.typed) {
                let q = Some(self.typed.trim()).filter(|q| !q.is_empty());
                follow.push(Follow::Go(self.view.with("q", q).href()));
            }
            ui.selectable_value(&mut self.dense, false, t("messages-wide"));
            ui.selectable_value(&mut self.dense, true, t("messages-dense"));
            let view = &self.view;
            let waiting = self.waiting();
            if waiting > 0 {
                let label = t_with("messages-waiting", [("count", count(waiting).into())]);
                let only = View::default().with("state", Some(WAITING));
                link(ui, &label, &only.href(), follow);
            }
            let project = view.get("project");
            let project = project.map(|p| ("project".to_owned(), p.to_owned()));
            let tasks = Vec::from_iter(project);
            let tasks = query::url(&PageScreen::Tasks.path(), &tasks);
            link(ui, &t("messages-by-task"), &tasks, follow);
            // 列に候補の無い絞り。
            for name in ["to", "from", "key", "q"] {
                let Some(value) = view.get(name) else {
                    continue;
                };
                let label = match name {
                    "to" => t_with("messages-to", [("value", value.into())]),
                    "from" => t_with("messages-from", [("value", value.into())]),
                    "key" => t_with("messages-key", [("value", value.into())]),
                    _ => t_with("messages-q", [("value", value.into())]),
                };
                let without = view.with(name, None).href();
                link(ui, &format!("{label} ×"), &without, follow)
                    .on_hover_text(t("messages-tag-remove"));
            }
            if (*view != View::default() || !self.typed.is_empty())
                && link(ui, &t("messages-reset"), &View::default().href(), follow).clicked()
            {
                self.typed.clear();
            }
        });
        ui.add_space(4.0);
    }
}

/// 読んだ記録の、その場の絞り。見る所は、message-records の探し方と同じ、本文と送り手と受け手。
fn fits(needle: &str) -> impl Fn(&Message) -> bool + '_ {
    move |row| {
        let mut texts = [&row.text, &row.from, &row.to].into_iter();
        texts.any(|text| text.contains(needle))
    }
}

fn sift<'a>(key: &'a str, fits: &'a dyn Fn(&Message) -> bool) -> Sift<'a, Message> {
    Sift { key, fits }
}

/// 行を描く時に、どの行も使う物。
struct Rows<'a> {
    view: &'a View,
    /// project の名から省く頭。
    shared: &'a str,
    /// 色を付ける字。
    needle: &'a str,
    dense: bool,
    open: &'a mut HashSet<Id>,
    follow: &'a mut Vec<Follow>,
}

impl Rows<'_> {
    /// メッセージ 1 件。
    fn row(&mut self, ui: &mut Ui, message: &Message, id: Id) {
        let colors = colors(ui);
        let alarm = alarm(colors, &message.state);
        let opened = self.open.contains(&id);
        let line = self.dense && !opened;
        let margin = Margin {
            left: 12,
            right: 8,
            top: if line { 3 } else { 8 },
            bottom: if line { 3 } else { 10 },
        };
        let frame = Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            // 押せる物の高さでなく、字の高さに詰める。
            ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
            ui.spacing_mut().item_spacing.y = 5.0;
            if line {
                self.line(ui, message, id);
            } else {
                self.full(ui, message, id, opened);
            }
        });
        let rect = frame.response.rect;
        let border = Stroke::new(1.0, colors.line);
        ui.painter().hline(rect.x_range(), rect.bottom(), border);
        if let Some(color) = alarm {
            let stripe = Rect::from_min_max(rect.min, pos2(rect.left() + 3.0, rect.bottom()));
            ui.painter().rect_filled(stripe, 0.0, color);
        }
    }

    /// 詰めた 1 行: 時刻・Key・種類・本文の頭。送り手などは、開くと出る。
    fn line(&mut self, ui: &mut Ui, message: &Message, id: Id) {
        ui.horizontal(|ui| {
            self.toggle(ui, id, false);
            self.time(ui, clock::short(message.sent_at), message.sent_at);
            self.key(ui, message);
            ui.strong(kind(&message.heading))
                .on_hover_text(&message.heading);
            if alarm(colors(ui), &message.state).is_some() {
                state_label(ui, message);
            }
            let head = self.head(ui, message);
            let head = head.lines().collect::<Vec<_>>().join(" ");
            let head = marked(ui, &head, self.needle, colors(ui).fg);
            ui.add(Label::new(head).truncate());
        });
    }

    /// 畳んだ行の本文。中の link は、短い名にして先に並べ、続けて出す字を返す。探している時は、当たった所を見せる。
    fn head(&mut self, ui: &mut Ui, message: &Message) -> String {
        let gist = if self.dense { gist } else { brief };
        let (chips, rest) = gist(message, CHIPS);
        self.links(ui, chips);
        if self.needle.is_empty() {
            return rest;
        }
        head_of(&message.text, self.needle).unwrap_or_else(|| message.text.clone())
    }

    /// 本文の中の link（本文の字は、押せない）。
    fn links(&mut self, ui: &mut Ui, chips: Vec<Chip>) {
        for chip in chips {
            link(ui, &chip.label, &chip.href, self.follow);
        }
    }

    /// 畳んだ行に、出していない字が在るか。
    fn folded(&self, message: &Message) -> bool {
        if !self.needle.is_empty() {
            return head_of(&message.text, self.needle).is_some();
        }
        let (chips, rest) = brief(message, CHIPS);
        !chips.is_empty() || rest != body(message)
    }

    fn full(&mut self, ui: &mut Ui, message: &Message, id: Id, opened: bool) {
        let mute = colors(ui).mute;
        let small = |text: String| RichText::new(text).small().color(mute);
        ui.horizontal(|ui| {
            self.time(ui, clock::local(message.sent_at), message.sent_at);
            self.key(ui, message);
            ui.strong(kind(&message.heading))
                .on_hover_text(&message.heading);
            state_label(ui, message);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let copy = ui.small_button(t("messages-copy"));
                if copy.on_hover_text(t("messages-copy-text")).clicked() {
                    ui.ctx().copy_text(message.text.clone());
                }
                if opened || self.dense || self.folded(message) {
                    self.toggle(ui, id, opened);
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            let (project, shared) = (&message.project, self.shared);
            let [from, to] = way(
                &message.heading,
                project,
                &message.from,
                &message.to,
                shared,
            );
            self.name(ui, "from", &message.from, &from)
                .on_hover_text(t("messages-by-sender"));
            ui.label("→");
            self.name(ui, "to", &message.to, &to)
                .on_hover_text(t("messages-by-recipient"));
            if let Some(at) = message.delivered_at {
                let text = t_with("messages-delivered-at", [("at", clock::local(at).into())]);
                ui.label(small(text)).on_hover_text(clock::iso(at));
            }
            if let Some(name) = &message.via {
                ui.label(small(t_with("messages-via", [("via", via(name).into())])));
            }
            if message.again() > 0 {
                let again = count(message.again().into());
                ui.label(small(t_with("messages-again", [("count", again.into())])));
            }
        });
        let copy = |body: Response| {
            body.context_menu(|ui| {
                if ui.button(t("messages-copy-text")).clicked() {
                    ui.ctx().copy_text(message.text.clone());
                    ui.close();
                }
            });
        };
        let ink = colors(ui).fg;
        if opened {
            let links = chips(&message.text);
            if !links.is_empty() {
                ui.horizontal_wrapped(|ui| self.links(ui, links));
            }
            let whole = marked(ui, &message.text, self.needle, ink);
            copy(ui.add(Label::new(whole).wrap()));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let head = self.head(ui, message);
            if !head.is_empty() {
                copy(ui.label(marked(ui, &head, self.needle, ink)));
            }
        });
    }

    /// 開く・畳む釦。
    fn toggle(&mut self, ui: &mut Ui, id: Id, opened: bool) {
        let label = if opened {
            t("messages-fold")
        } else {
            t("messages-unfold")
        };
        let clicked = if self.dense && !opened {
            let button = ui.small_button("+").on_hover_text(&label);
            let enabled = ui.is_enabled();
            button.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, &label));
            button.clicked()
        } else {
            ui.small_button(label).clicked()
        };
        if clicked && !self.open.remove(&id) {
            self.open.insert(id);
        }
    }

    fn time(&self, ui: &mut Ui, text: String, at: i64) {
        let text = RichText::new(text).small().color(colors(ui).mute);
        ui.label(text).on_hover_text(moment(at));
    }

    /// Key。課題の Key なら、その課題のやりとりへの link。
    fn key(&mut self, ui: &mut Ui, message: &Message) {
        match (&message.key, message.task()) {
            (Some(key), Some(task)) => {
                let thread = PageScreen::Task(task.to_owned()).path();
                let pairs = [("project".to_owned(), message.project.clone())];
                link(ui, key, &query::url(&thread, &pairs), self.follow)
                    .on_hover_text(t("messages-to-thread"));
            }
            (Some(key), None) => {
                ui.label(key);
            }
            (None, _) => {}
        }
    }

    /// 送り手・受け手の名（`shown` と書く）。押すと、その名で絞る。
    fn name(&mut self, ui: &mut Ui, param: &str, name: &str, shown: &str) -> Response {
        let href = self.view.with(param, Some(name)).href();
        let label = marked(ui, shown, self.needle, colors(ui).accent);
        link_as(ui, label, &href, self.follow)
    }
}

/// project の名に共通の頭（候補と、選んである project の名から）。
fn shared<'a>(counts: Option<&'a Counts>, view: &'a View) -> &'a str {
    let projects = counts.into_iter().flat_map(|counts| &counts.projects);
    let names = projects
        .map(|c| c.value.as_str())
        .chain(view.get("project"));
    let names: BTreeSet<&str> = names.collect();
    shared_head(&names.into_iter().collect::<Vec<_>>())
}

fn state_label(ui: &mut Ui, message: &Message) {
    let colors = colors(ui);
    let color = alarm(colors, &message.state).unwrap_or(colors.mute);
    let name = state_name(&message.state);
    ui.label(RichText::new(name).small().color(color));
}
