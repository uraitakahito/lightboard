//! 課題 1 つのやりとり: 頼みから返事までの往復と、片道の知らせを、新しい順に並べる。右の列に、時間の軸の上の棒で出す。
//!
//! 開いた時は、いちばん新しい 1 通の全文を開いておく。
use std::collections::{BTreeSet, HashSet};

use egui::{
    Color32, CornerRadius, Frame, Id, Label, Margin, Rangef, RichText, Sense, Stroke, Ui, UiBuilder,
};
use lightboard_core::axis::Axis;
use lightboard_core::clock;
use lightboard_core::exchanges::{Close, Exchange, idle};
use lightboard_core::messages::Message;
use lightboard_core::number::count;
use lightboard_core::query::{self, Pairs};
use lightboard_core::rows::Row as _;
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::tasks::{Status, Thread, chips, gist, shared_head};

use crate::i18n::{lasted, t, t_with};
use crate::link::{Follow, link};
use crate::list::List;
use crate::parts::{check, find, marked, moment, note, over, remote};
use crate::remote::{Failure, Remote};
use crate::tasks::{dot, kind, status_name, way};
use crate::theme::{Colors, colors};
use crate::tracks::{Track, Tracks, holder, ink, sums};

/// 行に出す、本文の中の link の数。
const CHIPS: usize = 3;
/// 誰も球を持っていなかった長さを出す下限（ミリ秒。返事のすぐ後に次の頼みが来る隙は、出さない）。
const LEAST_IDLE: i64 = 30_000;

/// 思わぬ出来事の知らせか（目に付くように色を替える）。
fn is_incident(message: &Message) -> bool {
    message.heading == "incident"
}

/// 片道の知らせの印の色。
fn tone(colors: &Colors, message: &Message) -> Color32 {
    if is_incident(message) {
        colors.bad
    } else {
        colors.mute
    }
}

/// 課題 1 つの画面の状態。
#[derive(Default)]
pub struct Screen {
    pub thread: Remote<Thread>,
    key: String,
    project: Option<String>,
    /// これから見せる記録の id（URL の `at`）。
    at: Option<String>,
    /// 読めた後の、初めの 1 度（いちばん新しい物を開く）が済んだ。
    begun: bool,
    /// 探す欄の字。
    typed: String,
    /// 片道の知らせを隠す。
    exchanges_only: bool,
    open: HashSet<Id>,
    list: List,
    /// 新しい記録が入った行のうち、まだ見えていない物。
    news: HashSet<Id>,
    tracks: Tracks,
}

/// 行 1 つ: 往復か、片道の知らせ。
#[derive(Clone, Copy)]
struct Item<'a> {
    /// 頼みか、知らせ。
    message: &'a Message,
    exchange: Option<&'a Exchange>,
    /// 往復を閉じた記録。
    reply: Option<&'a Message>,
    /// 閉じた時刻（知らせは、送った時刻）。まだ返事が無ければ無い。
    closed: Option<i64>,
}

impl<'a> Item<'a> {
    /// 新しい順（往復は、頼みの時刻）。
    fn all(thread: &'a Thread) -> Vec<Self> {
        let messages = &thread.messages;
        let exchanges = thread.built.exchanges.iter().map(|exchange| Self {
            message: &messages[exchange.request],
            exchange: Some(exchange),
            reply: exchange.closed_by().map(|n| &messages[n]),
            closed: exchange.closed_at(messages),
        });
        let singles = thread.built.singles.iter().map(|n| Self {
            message: &messages[*n],
            exchange: None,
            reply: None,
            closed: Some(messages[*n].sent_at),
        });
        let mut all: Vec<Self> = exchanges.chain(singles).collect();
        all.sort_by_key(|item| std::cmp::Reverse((item.message.sent_at, &item.message.id)));
        all
    }

    /// 探す字に当たり、「往復だけ」に残るか。
    fn fits(&self, needle: &str, exchanges_only: bool) -> bool {
        (self.exchange.is_some() || !exchanges_only)
            && self.parts().any(|part| part.text.contains(needle))
    }

    fn id(&self) -> Id {
        Id::unique(self.message.name())
    }

    fn parts(&self) -> impl Iterator<Item = &'a Message> {
        [Some(self.message), self.reply].into_iter().flatten()
    }

    /// 頼みから返事までの範囲。
    fn span(&self, now: i64) -> Axis {
        Axis::new(self.message.sent_at, self.closed.unwrap_or(now))
    }
}

impl Screen {
    /// URL が替わった。
    pub fn moved(&mut self, key: &str, query: &Pairs) {
        let get = |name| {
            let value = query::one(query, name).map(str::trim);
            value.filter(|value| !value.is_empty()).map(str::to_owned)
        };
        let project = get("project");
        if (key, &project) != (self.key.as_str(), &self.project) {
            *self = Self {
                key: key.to_owned(),
                project,
                tracks: Tracks::Whole,
                ..Self::default()
            };
        }
        self.at = get("at");
    }

    /// 読む URL。
    pub fn url(&self) -> String {
        let project = self.project.iter();
        let pairs: Pairs = project.map(|p| ("project".to_owned(), p.clone())).collect();
        query::url(&format!("/api/tasks/{}", self.key), &pairs)
    }

    /// 読みの答えを受ける。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        let before = self.rows();
        if !self.thread.answered(id, answer) || !self.begun {
            return;
        }
        if self.list.seen().any(|row| self.open.contains(row)) {
            self.list.hold();
        }
        // 足された行と、返事の付いた行。
        let news = self.rows().into_iter().filter(|row| !before.contains(row));
        self.news.extend(news.map(|(id, _)| id));
    }

    /// 出す行と、返事が付いているか。
    fn rows(&self) -> HashSet<(Id, bool)> {
        let items = self.thread.data().map(Item::all).unwrap_or_default();
        let fits = |item: &&Item<'_>| item.fits(self.typed.trim(), self.exchanges_only);
        let row = |item: &Item<'_>| (item.id(), item.closed.is_some());
        items.iter().filter(fits).map(row).collect()
    }

    /// 初めて読めた時に、いちばん新しい 1 通を開き、名指された記録（URL の `at`・待たせている頼み）へ送る。
    fn begin(&mut self, now: i64) {
        if self.begun && self.at.is_none() {
            return;
        }
        let Some(thread) = self.thread.data() else {
            return;
        };
        let items = Item::all(thread);
        let holding = |id: &str| {
            let has = |item: &&Item<'_>| item.parts().any(|part| part.id == id);
            items.iter().find(has).copied()
        };
        if !self.begun {
            self.begun = true;
            let last = thread.messages.last();
            if let Some(item) = last.and_then(|last| holding(&last.id)) {
                self.open.insert(item.id());
                // 古い頼みへの返事は、下の方の行に在る。
                if self.at.is_none() && item.id() != items[0].id() {
                    self.list.to(item.id());
                }
            }
        }
        if let Some(item) = self.at.take().and_then(|at| holding(&at)) {
            // 絞りに残らないなら、外す（残すと、押しても何も起きないように見える）。
            if !item.fits(self.typed.trim(), self.exchanges_only) {
                self.typed.clear();
                self.exchanges_only &= item.exchange.is_some();
            }
            self.open.insert(item.id());
            self.list.to(item.id());
            self.tracks = Tracks::near(item.span(now), whole(thread, now), now);
        }
    }

    /// 描く。読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, now: i64, cut: bool, follow: &mut Vec<Follow>) -> bool {
        self.begin(now);
        let mut open_all = None;
        self.toolbar(ui, now, &mut open_all, follow);
        // 新着の印は、一覧を描いた後に出す（描いて初めて、どの行が見えているかが分かる）。
        let area = UiBuilder::new().max_rect(ui.available_rect_before_wrap());
        let corner = ui.new_child(area);
        if let Some(thread) = self.thread.data() {
            notes(ui, thread, |project| href(&self.key, project, None), follow);
        }
        let Self {
            key,
            thread,
            typed,
            exchanges_only,
            open,
            list,
            news,
            tracks,
            ..
        } = self;
        let needle = typed.trim();
        let mut unseen = Vec::new();
        let again = remote(ui, thread, |ui, thread| {
            let mut items = Item::all(thread);
            items.retain(|item| item.fits(needle, *exchanges_only));
            let ids: Vec<Id> = items.iter().map(Item::id).collect();
            match open_all {
                Some(true) => open.extend(&ids),
                Some(false) => open.clear(),
                None => {}
            }
            let whole = whole(thread, now);
            let track = tracks.head(ui, whole, now);
            ball(ui, thread, track.as_ref(), now);
            if items.is_empty() {
                ui.label(RichText::new(t("task-empty")).color(colors(ui).mute));
                return;
            }
            let projects = thread
                .projects
                .iter()
                .chain(thread.messages.iter().map(|m| &m.project));
            let projects: BTreeSet<&str> = projects.map(String::as_str).collect();
            let shared = shared_head(&projects.into_iter().collect::<Vec<_>>());
            let mut table = Table {
                needle,
                shared,
                now,
                track,
                open,
                look: None,
                follow,
            };
            list.show(ui, "task", &ids, |ui, n| {
                let at = &items[n].message.id;
                let href = href(key, &thread.project, Some(at));
                table.row(ui, &items[n], &href);
            });
            if let Some(axis) = table.look {
                *tracks = Tracks::near(axis, whole, now);
            }
            for row in list.seen() {
                news.remove(row);
            }
            unseen = ids.into_iter().filter(|row| news.contains(row)).collect();
        });
        let n = count(unseen.len() as i64);
        let mark = unseen
            .first()
            .map(|_| t_with("task-news", [("count", n.into())]));
        if over(&corner, mark, cut) {
            list.to(unseen[0]);
        }
        again
    }

    /// 上の帯: Key・今の様子・探す欄・片道を隠す・みな開く・ほかの画面への link。
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        now: i64,
        open_all: &mut Option<bool>,
        follow: &mut Vec<Follow>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&self.key).size(18.0).strong());
            if let Some(thread) = self.thread.data() {
                if let Some(who) = thread.status.holder() {
                    dot(ui, who);
                }
                if let Status::Waiting(waiting) = thread.status {
                    let held = lasted(now - waiting.since);
                    let text = format!("{} {held}", status_name(&thread.status));
                    let to = ui.small_button(text).on_hover_text(t("task-to-waiting"));
                    if to.clicked() {
                        let requests = thread.built.waiting().map(|e| &thread.messages[e.request]);
                        let oldest =
                            requests.min_by_key(|m| (m.sent_at != waiting.since, m.sent_at));
                        self.at = oldest.map(|request| request.id.clone());
                    }
                } else {
                    ui.label(status_name(&thread.status));
                }
            }
            find(ui, "task-find", t("task-find"), &mut self.typed);
            check(ui, &mut self.exchanges_only, t("task-exchanges-only"));
            if ui.small_button(t("task-open-all")).clicked() {
                *open_all = Some(true);
            }
            if ui.small_button(t("task-fold-all")).clicked() {
                *open_all = Some(false);
            }
            let project = self.thread.data().map(|thread| thread.project.clone());
            let project = project.map(|project| ("project".to_owned(), project));
            let tasks = query::url(&PageScreen::Tasks.path(), &Vec::from_iter(project));
            link(ui, &t("task-to-tasks"), &tasks, follow);
            let pairs = [("key".to_owned(), self.key.clone())];
            let messages = query::url(&PageScreen::Messages.path(), &pairs);
            link(ui, &t("tasks-messages"), &messages, follow);
        });
    }
}

/// 課題 `key` の画面の URL（`at` は、見せる記録）。
pub fn href(key: &str, project: &str, at: Option<&str>) -> String {
    let mut pairs = vec![("project".to_owned(), project.to_owned())];
    pairs.extend(at.map(|at| ("at".to_owned(), at.to_owned())));
    query::url(&PageScreen::Task(key.to_owned()).path(), &pairs)
}

/// 課題の全部の範囲（終わっていなければ、今まで）。端の棒が切れないように、余白を足す。
fn whole(thread: &Thread, now: i64) -> Axis {
    let sent = |message: Option<&Message>| message.map_or(now, |message| message.sent_at);
    let from = sent(thread.messages.first());
    let axis = Axis::new(from, end(thread, now));
    let margin = axis.span() / 50;
    Axis::new(axis.from - margin, axis.to + margin)
}

/// 課題の終わり（返事を待っていれば、今）。
fn end(thread: &Thread, now: i64) -> i64 {
    let last = thread.messages.last().map_or(now, |last| last.sent_at);
    match thread.status {
        Status::Waiting(_) => now,
        Status::Idle | Status::Done => last,
    }
}

/// 数と、読めなかった所の注。
fn notes(ui: &mut Ui, thread: &Thread, href: impl Fn(&str) -> String, follow: &mut Vec<Follow>) {
    let n = |n: usize| count(n as i64).into();
    let ends = [thread.messages.first(), thread.messages.last()];
    let ends = ends.map(|end| end.map_or_else(String::new, |end| clock::short(end.sent_at)));
    let sum = t_with(
        "task-sum",
        [
            ("messages", n(thread.messages.len())),
            ("exchanges", n(thread.built.exchanges.len())),
            ("singles", n(thread.built.singles.len())),
        ],
    );
    ui.horizontal(|ui| {
        note(ui, format!("{sum} ・ {}", ends.join(" – ")));
        if thread.unsure {
            // 古い課題の多くに付くので、控えめに。
            let mark = RichText::new("※").color(colors(ui).mute);
            ui.label(mark).on_hover_text(t("task-unsure"));
        }
    });
    if thread.projects.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            note(ui, t("task-projects"));
            for project in &thread.projects {
                if *project == thread.project {
                    ui.strong(project);
                } else {
                    link(ui, project, &href(project), follow);
                }
            }
        });
    }
    if thread.built.unlinked > 0 {
        let count = n(thread.built.unlinked);
        note(ui, t_with("task-unlinked", [("count", count)]));
    }
    if thread.partial {
        let text = RichText::new(t("task-partial")).color(colors(ui).warn);
        ui.label(text);
    }
}

/// 球の持ち手の行: 左に持ち手ごとの長さ、右に帯。
fn ball(ui: &mut Ui, thread: &Thread, track: Option<&Track>, now: i64) {
    let row = ui.horizontal(|ui| {
        ui.label(t("task-ball"));
        for (who, lasted) in sums(&thread.ball, now) {
            dot(ui, who);
            note(ui, format!("{} {lasted}", holder(who)));
        }
        let from = thread.messages.first().map_or(now, |first| first.sent_at);
        let idle = idle(&thread.ball, from, end(thread, now));
        if idle >= LEAST_IDLE {
            note(ui, format!("{} {}", t("task-idle"), lasted(idle)))
                .on_hover_text(t("task-idle-why"));
        }
    });
    if let Some(track) = track {
        let y = Rangef::point(row.response.rect.center().y).expand(7.0);
        track.ball(ui, y, &thread.ball);
    }
    ui.add_space(4.0);
}

/// 行を描く時に、どの行も使う物。
struct Table<'a> {
    needle: &'a str,
    /// project の名から省く頭。
    shared: &'a str,
    now: i64,
    track: Option<Track>,
    open: &'a mut HashSet<Id>,
    /// 押されて、時間の軸を寄せる範囲。
    look: Option<Axis>,
    follow: &'a mut Vec<Follow>,
}

impl Table<'_> {
    /// 往復か知らせ 1 つ。頭の所を押すと、全文を開く・畳む。
    fn row(&mut self, ui: &mut Ui, item: &Item<'_>, href: &str) {
        let colors = colors(ui);
        let id = item.id();
        let around = ui.max_rect();
        let opened = self.open.contains(&id);
        let sense = UiBuilder::new().sense(Sense::click());
        let head = ui.scope_builder(sense, |ui| {
            let response = ui.response();
            if response.contains_pointer() {
                let corner = CornerRadius::same(4);
                ui.painter().rect_filled(response.rect, corner, colors.card);
            }
            // 字を選ぶ手より、行を押す手を先にする。
            ui.style_mut().interaction.selectable_labels = false;
            let margin = Margin::symmetric(10, 6);
            let inside = Frame::new().inner_margin(margin).show(ui, |ui| {
                let right = self
                    .track
                    .map_or(around.right(), |track| track.x.min - 16.0);
                ui.set_max_width(right - ui.max_rect().left());
                ui.spacing_mut().item_spacing.y = 4.0;
                self.head(ui, item);
            });
            ui.expand_to_include_x(around.right());
            if let Some(track) = &self.track {
                let y = inside.response.rect.center().y;
                let from = item.message.sent_at;
                if let Some(exchange) = item.exchange {
                    let ink = ink(colors, exchange.holder);
                    track.bar(ui, Rangef::point(y).expand(6.0), from, item.closed, ink);
                } else {
                    track.mark(ui, y, from, tone(colors, item.message));
                }
            }
        });
        if head.response.clicked() && !self.open.remove(&id) {
            self.open.insert(id);
        }
        if opened {
            self.body(ui, item, href);
        }
        let bottom = ui.min_rect().bottom();
        let line = Stroke::new(1.0, colors.line);
        ui.painter().hline(around.x_range(), bottom, line);
    }

    /// 畳んでいても見える所: 種類と結び・持ち手と長さ・本文の頭。
    fn head(&mut self, ui: &mut Ui, item: &Item<'_>) {
        let colors = colors(ui);
        let mute = |text: String| RichText::new(text).color(colors.mute);
        let message = item.message;
        ui.horizontal(|ui| {
            ui.label(mute(clock::short(message.sent_at)).small())
                .on_hover_text(moment(message.sent_at));
            let mut name = RichText::new(kind(&message.heading)).strong();
            if is_incident(message) {
                name = name.color(colors.bad);
            }
            ui.label(name).on_hover_text(&message.heading);
            let Some(exchange) = item.exchange else {
                self.links(ui, message);
                return;
            };
            self.links(ui, message);
            ui.label("→");
            match (exchange.close, item.reply) {
                (Close::Replied(_) | Close::Settled(_), Some(reply)) => {
                    ui.strong(kind(&reply.heading))
                        .on_hover_text(&reply.heading);
                    self.links(ui, reply);
                    if let Close::Settled(_) = exchange.close {
                        ui.label(mute(t("task-settled")))
                            .on_hover_text(t("task-settled-why"));
                    }
                }
                (Close::MovedOn(_), _) => {
                    ui.label(mute(t("task-moved-on")))
                        .on_hover_text(t("task-moved-on-why"));
                }
                (Close::Cancelled(_), _) => {
                    ui.label(mute(t("task-cancelled")));
                }
                (Close::Ended(_), _) => {
                    ui.label(mute(t("task-ended")));
                }
                (Close::Left(_), _) => {
                    ui.label(mute(t("task-left")))
                        .on_hover_text(t("task-left-why"));
                }
                _ => {
                    ui.label(RichText::new(t("task-waiting")).color(colors.warn));
                }
            }
            dot(ui, exchange.holder);
            let span = item.span(self.now);
            let to = item.closed.unwrap_or(self.now);
            let mut held = holder(exchange.holder);
            // いつ返事が来たかが分からなければ、長さは言わない。
            if !matches!(exchange.close, Close::MovedOn(_)) {
                held = format!("{held} {}", lasted(to - span.from));
            }
            ui.label(mute(held).small());
        });
        self.line(ui, message, "");
        if let Some(Close::Replied(_) | Close::Settled(_)) =
            item.exchange.map(|exchange| exchange.close)
            && let Some(reply) = item.reply
        {
            self.line(ui, reply, "→ ");
        }
    }

    /// 本文の頭を 1 行で。上に link で並べた名が先頭に在れば、2 度書かない。
    fn line(&self, ui: &mut Ui, message: &Message, before: &str) {
        let (_, rest) = gist(message, CHIPS);
        if rest.is_empty() {
            return;
        }
        let text = format!("{before}{rest}");
        let text = marked(ui, &text, self.needle, colors(ui).mute);
        ui.add(Label::new(text).truncate());
    }

    /// 本文の中の、ページと PR への link。
    fn links(&mut self, ui: &mut Ui, message: &Message) {
        for chip in chips(&message.text).into_iter().take(CHIPS) {
            link(ui, &chip.label, &chip.href, self.follow);
        }
    }

    /// 開いた時の、全文と、この往復にすること。
    fn body(&mut self, ui: &mut Ui, item: &Item<'_>, href: &str) {
        let margin = Margin {
            left: 24,
            right: 16,
            top: 0,
            bottom: 12,
        };
        Frame::new().inner_margin(margin).show(ui, |ui| {
            for part in item.parts() {
                self.part(ui, part);
            }
            ui.horizontal(|ui| {
                if self.track.is_some() && ui.small_button(t("task-look")).clicked() {
                    self.look = Some(item.span(self.now));
                }
                if ui.small_button(t("task-copy-url")).clicked() {
                    self.follow.push(Follow::Copy(href.to_owned()));
                }
            });
        });
    }

    /// 記録 1 通の全文。
    fn part(&self, ui: &mut Ui, message: &Message) {
        let colors = colors(ui);
        let card = Frame::new()
            .fill(colors.bg)
            .stroke(Stroke::new(1.0, colors.line))
            .corner_radius(4)
            .inner_margin(Margin::symmetric(12, 8));
        card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let mute = |text: String| RichText::new(text).small().color(colors.mute);
                ui.strong(kind(&message.heading));
                let (project, shared) = (&message.project, self.shared);
                let [from, to] = way(
                    &message.heading,
                    project,
                    &message.from,
                    &message.to,
                    shared,
                );
                ui.label(mute(format!("{from} → {to}")));
                ui.label(mute(clock::local(message.sent_at)))
                    .on_hover_text(moment(message.sent_at));
                if let Some(at) = message.delivered_at {
                    let at = t_with("messages-delivered-at", [("at", clock::local(at).into())]);
                    ui.label(mute(at));
                }
                let copy = ui.small_button(t("messages-copy"));
                if copy.on_hover_text(t("messages-copy-text")).clicked() {
                    ui.ctx().copy_text(message.text.clone());
                }
            });
            let text = marked(ui, &message.text, self.needle, colors.fg);
            ui.add(Label::new(text).wrap());
        });
    }
}
