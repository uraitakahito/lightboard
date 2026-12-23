//! メッセージの画面: 記録の一覧（新しい順）と、絞り込みの列。下へ送ると、続きを読む。
use std::collections::HashSet;

use egui::{Color32, Frame, Id, Label, Margin, Rect, RichText, Stroke, TextStyle, Ui, pos2};
use lightboard_core::clock;
use lightboard_core::messages::{Count, Counts, Message, Messages, WAITING};
use lightboard_core::messages::{append, head_of, refresh};
use lightboard_core::number::count;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::text::Text;

use crate::i18n::{t, t_with, text};
use crate::link::{Follow, choice, link};
use crate::list::List;
use crate::parts::{heading, remote, side};
use crate::remote::{Failure, Remote};
use crate::theme::{Colors, colors};

/// メッセージの画面の状態。
#[derive(Default)]
pub struct Screen {
    /// 頭（いちばん新しい所）の読みと、続きの読み。
    pub first: Remote<Messages>,
    pub more: Remote<Messages>,
    view: View,
    /// 読んだ記録と、その行の印。印の終わりに、一覧の足（続きの様子）の分が 1 つ在る。
    rows: Vec<Message>,
    ids: Vec<Id>,
    /// 続きの印。
    next: Option<String>,
    /// 絞り込みの候補。絞りを替えて読み直している間も、選べるように残す。
    counts: Option<Counts>,
    /// いちばん新しい読みで、候補だけが読めなかった訳。
    uncounted: Option<Text>,
    /// 本文を開いた行。
    open: HashSet<Id>,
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
            *self = Self {
                view,
                counts: self.counts.take(),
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
            let (rows, kept) = refresh(std::mem::take(&mut self.rows), fresh.messages.clone());
            self.rows = rows;
            if !kept {
                self.next.clone_from(&fresh.next);
                self.more = Remote::default();
            }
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
        let more = self.more.answered(id, answer);
        if more && let Some(more) = self.more.data() {
            append(&mut self.rows, more.messages.clone());
            self.next.clone_from(&more.next);
        }
        if read || more {
            let ids = self.rows.iter().map(|row| Id::unique(row.name()));
            self.ids = ids.chain([Id::unique("messages-foot")]).collect();
        }
        read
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
            let same = str::to_owned;
            self.group(ui, t("messages-project"), "project", projects, same, follow);
        });
    }

    /// 候補の組 1 つ。押すと今の絞りに重ね、選んである候補をもう 1 度押すと外す。
    fn group(
        &self,
        ui: &mut Ui,
        title: String,
        name: &str,
        counts: &[Count],
        show: fn(&str) -> String,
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

    /// 描く。頭を読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) -> bool {
        self.toolbar(ui, follow);
        self.at_foot = false;
        let Self {
            first,
            more,
            view,
            rows,
            ids,
            next,
            open,
            list,
            at_foot,
            ..
        } = self;
        let mut again = false;
        let reload = remote(ui, first, |ui, _| {
            if rows.is_empty() {
                ui.label(RichText::new(t("messages-empty")).color(colors(ui).mute));
                return;
            }
            list.show(ui, "messages", ids, |ui, n| {
                if let Some(message) = rows.get(n) {
                    row(ui, view, message, ids[n], open, follow);
                } else {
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

    /// 上の帯: まだ届いていない数・課題の一覧への link・列に候補の無い絞り。
    fn toolbar(&self, ui: &mut Ui, follow: &mut Vec<Follow>) {
        let view = &self.view;
        ui.horizontal_wrapped(|ui| {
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
            if *view != View::default() {
                link(ui, &t("messages-reset"), &View::default().href(), follow);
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

/// メッセージ 1 件。
fn row(
    ui: &mut Ui,
    view: &View,
    message: &Message,
    id: Id,
    open: &mut HashSet<Id>,
    follow: &mut Vec<Follow>,
) {
    let colors = colors(ui);
    let small = |text: String| RichText::new(text).small().color(colors.mute);
    let color = alarm(colors, &message.state);
    let margin = Margin {
        left: 12,
        right: 8,
        top: 8,
        bottom: 10,
    };
    let frame = Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.set_width(ui.available_width());
        // 押せる物の高さでなく、字の高さに詰める。
        ui.spacing_mut().interact_size.y = ui.text_style_height(&TextStyle::Body);
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal_wrapped(|ui| {
            let sent = message.sent_at;
            ui.label(small(clock::local(sent)))
                .on_hover_text(clock::iso(sent));
            match (&message.key, message.task()) {
                (Some(key), Some(task)) => {
                    let thread = PageScreen::Task(task.to_owned()).path();
                    let pairs = [("project".to_owned(), message.project.clone())];
                    link(ui, key, &query::url(&thread, &pairs), follow)
                        .on_hover_text(t("messages-to-thread"));
                }
                (Some(key), None) => {
                    ui.label(key);
                }
                (None, _) => {}
            }
            ui.strong(&message.heading);
            let state = small(state_name(&message.state));
            ui.label(state.color(color.unwrap_or(colors.mute)));
        });
        ui.horizontal_wrapped(|ui| {
            let from = view.with("from", Some(&message.from)).href();
            link(ui, &message.from, &from, follow).on_hover_text(t("messages-by-sender"));
            ui.label("→");
            let to = view.with("to", Some(&message.to)).href();
            link(ui, &message.to, &to, follow).on_hover_text(t("messages-by-recipient"));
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
        let Some(head) = head_of(&message.text) else {
            ui.add(Label::new(&message.text).wrap());
            return;
        };
        let opened = open.contains(&id);
        let shown = if opened { &message.text } else { &head };
        ui.add(Label::new(shown).wrap());
        let toggle = if opened {
            t("messages-fold")
        } else {
            t("messages-unfold")
        };
        if ui.small_button(toggle).clicked() {
            if opened {
                open.remove(&id);
            } else {
                open.insert(id);
            }
        }
    });
    let rect = frame.response.rect;
    let line = Stroke::new(1.0, colors.line);
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    if let Some(color) = color {
        let stripe = Rect::from_min_max(rect.min, pos2(rect.left() + 3.0, rect.bottom()));
        ui.painter().rect_filled(stripe, 0.0, color);
    }
}
