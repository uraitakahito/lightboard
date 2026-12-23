//! メッセージの画面: 記録の一覧（新しい順）と、絞り込みの列。下へ送ると、続きを読む。
use std::collections::{BTreeSet, HashSet};

use egui::accesskit::Role;
use egui::{
    Align, Color32, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Stroke, TextStyle,
    Ui, WidgetInfo, pos2,
};
use lightboard_core::clock;
use lightboard_core::messages::{Change, Count, Counts, Message, Messages, WAITING};
use lightboard_core::messages::{append, gap, head_of, refresh};
use lightboard_core::number::count;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::{body, gist, shared_head};
use lightboard_core::text::Text;

use crate::i18n::{t, t_with, text};
use crate::link::{Follow, choice, link, link_as};
use crate::list::List;
use crate::parts::{find, heading, marked, note, over, remote, side};
use crate::remote::{Failure, Remote};
use crate::tasks::kind;
use crate::theme::{Colors, colors};

/// 行に出す、本文の中の link の数。
const CHIPS: usize = 3;

/// 行の密度を覚える時の名。
pub const DENSITY: &str = "density";

/// メッセージの画面の状態。
#[derive(Default)]
pub struct Screen {
    /// 頭（いちばん新しい所）の読みと、続きの読み。
    pub first: Remote<Messages>,
    pub more: Remote<Messages>,
    view: View,
    /// 読んだ記録と、出す行の印。印の終わりに、一覧の足（続きの様子）の分が 1 つ在る。
    rows: Vec<Message>,
    ids: Vec<Id>,
    /// 続きの印。
    next: Option<String>,
    /// 絞り込みの候補。絞りを替えて読み直している間も、選べるように残す。
    counts: Option<Counts>,
    /// いちばん新しい読みで、候補だけが読めなかった訳。
    uncounted: Option<Text>,
    /// 探す欄に打っている字。
    typed: String,
    /// 今の印（[`Self::ids`]）を組んだ時の、その場の絞りの字と、絞った後の行の番。
    sifted: String,
    shown: Vec<usize>,
    /// 行を詰めて見る。
    dense: bool,
    /// 下へ送っている間に、頭に足された行の数。
    news: usize,
    /// 読み直した頭と、読んである行の間が空いた。下へ送っている間は差し替えず、押すまで待つ。
    held: bool,
    /// 本文を開いた行。
    open: HashSet<Id>,
    /// 続きを待つ間に来た知らせ（続きの答えは、知らせより前の姿のことがある）。
    changes: Vec<Change>,
    list: List,
    /// 一覧の足が見えている（続きを読む時）。
    at_foot: bool,
}

/// 絞り（空の値と、知らない引数・状態は落としてある）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct View(Pairs);

impl View {
    /// 引数の名（URL に出す順）。
    const NAMES: [&str; 7] = ["project", "key", "to", "from", "state", "q", "at"];

    fn read(query: &Pairs) -> Self {
        let pairs = Self::NAMES.into_iter().filter_map(|name| {
            let value = query::one(query, name)?.trim();
            let known = name != "state" || state(value).is_some();
            (known && !value.is_empty()).then(|| (name.to_owned(), value.to_owned()))
        });
        Self(pairs.collect())
    }

    fn get(&self, name: &str) -> Option<&str> {
        query::one(&self.0, name)
    }

    /// 引数を 1 つ替えた（`None` なら外した）物。続きの印は、絞りが替わると意味が無いので外す。
    fn with(&self, name: &str, value: Option<&str>) -> Self {
        let of = |each: &str| match each {
            "at" => None,
            each if each == name => value,
            each => self.get(each),
        };
        let pairs = Self::NAMES
            .into_iter()
            .filter_map(|each| Some((each.to_owned(), of(each)?.to_owned())));
        Self(pairs.collect())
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
        let next = self.next.as_ref().filter(|_| self.at_foot)?;
        if self.more.state() == "loading" || self.more.failed().is_some() {
            return None;
        }
        let mut pairs = self.view.with("at", None).0;
        pairs.push(("at".to_owned(), next.clone()));
        Some(query::url("/api/messages", &pairs))
    }

    /// 読みの答えを受ける。頭を読めたら `true`。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) -> bool {
        let read = self.first.answered(id, answer);
        if read && let Some(fresh) = self.first.data() {
            // 読めなかった時は、前の候補を残す（消すと、「まだ届いていない」が 0 件に見える）。
            match &fresh.counts {
                Some(Section::Ready(counts)) => {
                    self.counts = Some(counts.clone());
                    self.uncounted = None;
                }
                Some(Section::Failed(why)) => self.uncounted = Some(why.clone()),
                None => {}
            }
            self.held = !self.list.at_top() && gap(&self.rows, fresh);
            if !self.held {
                self.renew();
            }
        }
        if self.more.answered(id, answer)
            && let Some(more) = self.more.data()
        {
            append(&mut self.rows, more.messages.clone());
            for change in self.changes.drain(..) {
                change.apply(&mut self.rows);
            }
            self.next.clone_from(&more.next);
            self.sift();
        }
        read
    }

    /// 読み直した頭を、一覧に入れる。
    fn renew(&mut self) {
        self.held = false;
        let Some(fresh) = self.first.data() else {
            return;
        };
        let (rows, kept) = refresh(std::mem::take(&mut self.rows), fresh.messages.clone());
        self.rows = rows;
        if !kept {
            self.next.clone_from(&fresh.next);
            self.more = Remote::default();
        }
        let before = std::mem::take(&mut self.ids);
        self.sift();
        if !before.is_empty() && !self.list.at_top() {
            // 同じ記録の知らせは何度も来るので、知らせの数でなく、足された行を数える。
            let before: HashSet<Id> = before.into_iter().collect();
            self.news += self.ids.iter().filter(|id| !before.contains(id)).count();
        }
    }

    /// 新着の知らせの中身を受ける。読み直すのは頭だけなので、その先の行の状態は、ここで替える。
    pub fn heard(&mut self, data: &str) {
        // 読めない中身は、読み直しに任せる。
        if let Ok(change) = serde_json::from_str::<Change>(data) {
            change.apply(&mut self.rows);
            if self.more.state() == "loading" {
                self.changes.push(change);
            }
        }
    }

    /// 頭を読んでいるか。
    pub fn loading(&self) -> bool {
        self.first.state() == "loading"
    }

    /// 新着の知らせを聞くか。途中から見ている時は、頭に足されても替わらないので、聞かない。
    pub fn listening(&self) -> bool {
        self.view.get("at").is_none()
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

    /// 読んだ記録を、その場で絞り、出す行を決める（見る所は、pagetray の探し方と同じ、本文と送り手と受け手）。
    fn sift(&mut self) {
        let needle = self.local().to_owned();
        let fits = |row: &Message| {
            [&row.text, &row.from, &row.to]
                .iter()
                .any(|text| text.contains(&needle))
        };
        let rows = self.rows.iter().enumerate();
        self.shown = rows.filter(|(_, row)| fits(row)).map(|(n, _)| n).collect();
        let ids = self.shown.iter().map(|n| Id::unique(self.rows[*n].name()));
        self.ids = ids.chain([Id::unique("messages-foot")]).collect();
        self.sifted = needle;
    }

    /// 行の密度の、覚える時の字。
    pub fn density(&self) -> &'static str {
        if self.dense { "dense" } else { "wide" }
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
            let chosen = self.view.get("project");
            let names = projects.iter().map(|c| c.value.as_str()).chain(chosen);
            let names: BTreeSet<&str> = names.collect();
            let shared = shared_head(&names.into_iter().collect::<Vec<_>>());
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
            choice(ui, &show(value), &count(n), selected, &next.href(), follow);
        }
    }

    /// 描く。`cut` は、新着の知らせが切れているか。頭を読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, cut: bool, follow: &mut Vec<Follow>) -> bool {
        if self.list.at_top() {
            self.news = 0;
            if self.held {
                self.renew();
            }
        }
        self.toolbar(ui, follow);
        if self.local() != self.sifted {
            self.sift();
            self.list.to_top();
        }
        if !self.sifted.is_empty() {
            let all = count(self.rows.len() as i64);
            let shown = count(self.shown.len() as i64);
            let text = t_with(
                "messages-sifted",
                [("all", all.into()), ("shown", shown.into())],
            );
            note(ui, text);
        }
        self.news(ui, cut);
        self.at_foot = false;
        let Self {
            first,
            more,
            view,
            rows,
            ids,
            next,
            typed,
            sifted,
            shown,
            dense,
            open,
            list,
            at_foot,
            ..
        } = self;
        let mut table = Rows {
            view,
            needle: typed.trim(),
            dense: *dense,
            open,
            follow,
        };
        let mut again = false;
        let reload = remote(ui, first, |ui, _| {
            if rows.is_empty() {
                ui.label(RichText::new(t("messages-empty")).color(colors(ui).mute));
                return;
            }
            list.show(ui, "messages", ids, |ui, n| {
                if let Some(row) = shown.get(n) {
                    table.row(ui, &rows[*row], ids[n]);
                } else if sifted.is_empty() {
                    *at_foot = true;
                    again = foot(ui, more, next.is_some());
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
            let read = self.first.data().map_or(0, |fresh| fresh.messages.len());
            let read = count(read as i64);
            Some(t_with("messages-news-many", [("count", read.into())]))
        } else {
            let news = count(self.news as i64);
            (self.news > 0).then(|| t_with("messages-news", [("count", news.into())]))
        };
        if over(ui, label, cut) {
            self.list.to_top();
        }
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
            link(
                ui,
                &t("messages-by-task"),
                &PageScreen::Tasks.path(),
                follow,
            );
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
            if view.get("at").is_some() {
                let head = view.with("at", None).href();
                link(ui, &t("messages-from-middle"), &head, follow);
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

/// 一覧の足: 続きの様子。読み直すなら `true`。
fn foot(ui: &mut Ui, more: &Remote<Messages>, on: bool) -> bool {
    ui.add_space(8.0);
    let mute = colors(ui).mute;
    if let Some(why) = more.failed() {
        // 1 行に並べる（下に足すと、終わりまで送った画面では、釦が隠れる）。
        let line = ui.horizontal(|ui| {
            let again = ui.button(t("reload")).clicked();
            ui.label(RichText::new(text(why)).color(colors(ui).bad));
            again
        });
        return line.inner;
    }
    let text = if on { t("loading") } else { t("messages-end") };
    ui.label(RichText::new(text).color(mute));
    false
}

/// 行を描く時に、どの行も使う物。
struct Rows<'a> {
    view: &'a View,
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
        if !self.needle.is_empty() {
            return head_of(&message.text, self.needle).unwrap_or_else(|| message.text.clone());
        }
        let (chips, rest) = gist(message, CHIPS);
        for chip in chips {
            link(ui, &chip.label, &chip.href, self.follow);
        }
        rest
    }

    /// 畳んだ行に、出していない字が在るか。
    fn folded(&self, message: &Message) -> bool {
        if !self.needle.is_empty() {
            return head_of(&message.text, self.needle).is_some();
        }
        let (chips, rest) = gist(message, CHIPS);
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
            self.name(ui, "from", &message.from)
                .on_hover_text(t("messages-by-sender"));
            ui.label("→");
            self.name(ui, "to", &message.to)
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
        ui.label(text).on_hover_text(clock::iso(at));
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

    /// 送り手・受け手の名。押すと、その名で絞る。
    fn name(&mut self, ui: &mut Ui, param: &str, name: &str) -> Response {
        let href = self.view.with(param, Some(name)).href();
        let label = marked(ui, name, self.needle, colors(ui).accent);
        link_as(ui, label, &href, self.follow)
    }
}

fn state_label(ui: &mut Ui, message: &Message) {
    let colors = colors(ui);
    let color = alarm(colors, &message.state).unwrap_or(colors.mute);
    let name = state_name(&message.state);
    ui.label(RichText::new(name).small().color(color));
}
