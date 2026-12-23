//! 盤面のまわりの一覧: 人を待っている物・今の流れ・CI・片付いた物。どの行も、押すとその物へ移る。
use std::collections::HashMap;

use egui::{CornerRadius, Label, Margin, RichText, Sense, Ui, UiBuilder};
use lightboard_core::board::{Board, Hop, Work};
use lightboard_core::clock;
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::ci::Attempt;
use lightboard_core::links::Links;
use lightboard_core::number::count;
use lightboard_core::pages::{Address, Page, link_label};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::Status;

use super::href;
use super::plan::role;
use crate::i18n::{lasted, t, t_with, text};
use crate::link::{Follow, act};
use crate::network::{describe, records};
use crate::pages::{verdict_color, verdict_name};
use crate::parts::{heading, note};
use crate::task;
use crate::tasks::{dot, kind};
use crate::theme::colors;

/// 新しい行の地を光らせる長さ（秒）。
pub const GLOW: f64 = 6.0;
/// CI の行の数。
const CHECKS: usize = 20;

pub struct Lists<'a> {
    pub board: &'a Board,
    pub now: i64,
    pub links: Option<&'a Links>,
    pub lit: &'a HashMap<String, Option<f64>>,
    pub time: f64,
    pub follow: &'a mut Vec<Follow>,
}

/// 流れの 1 行。
enum Item<'a> {
    Hop(&'a Hop),
    Page(&'a Page),
}

impl Lists<'_> {
    /// 人を待っている物: Product Manager・レビューのメンバー・TPM の返事と、まだ届いていないメッセージ。
    pub fn waiting(&mut self, ui: &mut Ui) {
        let board = self.board;
        let tpm: Vec<_> = match &board.messages {
            Section::Ready(flow) => {
                let held = flow.tasks.iter().filter_map(|task| match &task.status {
                    Status::Waiting(waiting) if waiting.holder == Holder::Tpm => {
                        Some((task, waiting.since))
                    }
                    _ => None,
                });
                held.collect()
            }
            Section::Failed(_) => Vec::new(),
        };
        if let Some(shelf) = unread(ui, t("nav-pages"), &board.pages) {
            head(ui, Some(Holder::Pm), t("board-pm"), shelf.waiting.len());
            for page in &shelf.waiting {
                self.page(ui, page, page.created_at);
            }
            head(
                ui,
                Some(Holder::Staff),
                t("board-reviews"),
                shelf.reviews.len(),
            );
            for page in &shelf.reviews {
                self.page(ui, page, page.created_at);
            }
            head(
                ui,
                Some(Holder::Tpm),
                t("board-tpm"),
                shelf.escalated.len() + tpm.len(),
            );
            for page in &shelf.escalated {
                self.page(ui, page, page.created_at);
            }
        }
        for (task, since) in tpm {
            let since = lasted(self.now - since);
            let href = task::href(&task.key, &task.project, None);
            self.row(ui, "", &href, |ui| {
                ui.horizontal(|ui| {
                    ui.label(&task.key);
                    note(ui, since);
                });
            });
        }
        if let Some(flow) = unread(ui, t("nav-messages"), &board.messages) {
            head(ui, None, t("board-undelivered"), flow.undelivered.len());
            if flow.cut {
                note(ui, t("board-cut"));
            }
            for hop in &flow.undelivered {
                self.hop(ui, hop);
            }
        }
    }

    /// 今の流れ: メッセージと、置かれたページを、新しい順に。
    pub fn flow(&mut self, ui: &mut Ui) {
        let board = self.board;
        heading(ui, t("board-flow"));
        let mut items = Vec::new();
        if let Some(flow) = unread(ui, t("nav-messages"), &board.messages) {
            items.extend(flow.recent.iter().map(|hop| (hop.sent_at, Item::Hop(hop))));
        }
        if let Some(shelf) = unread(ui, t("nav-pages"), &board.pages) {
            let pages = shelf.recent.iter();
            items.extend(pages.map(|page| (page.created_at, Item::Page(page))));
        }
        items.sort_by_key(|(at, _)| -at);
        for (_, item) in items {
            match item {
                Item::Hop(hop) => self.hop(ui, hop),
                Item::Page(page) => self.placed(ui, page),
            }
        }
    }

    /// CI: 走っている物・落ちた物を先に。
    pub fn checks(&mut self, ui: &mut Ui) {
        let board = self.board;
        heading(ui, t("board-ci"));
        let Some(ci) = &board.ci else {
            note(ui, t("board-ci-unset"));
            return;
        };
        let Some(ci) = unread(ui, t("board-ci"), ci) else {
            return;
        };
        let live = |attempt: &&Attempt| attempt.live;
        let failed = |attempt: &&Attempt| attempt.failed_at.is_some();
        let numbers = [
            ("live", ci.attempts.iter().filter(live).count()),
            ("failed", ci.attempts.iter().filter(failed).count()),
            ("all", ci.attempts.len()),
        ];
        note(
            ui,
            t_with(
                "board-ci-numbers",
                numbers.map(|(name, n)| (name, n.into())),
            ),
        );
        records(ui, ci);
        let mut attempts: Vec<&Attempt> = ci.attempts.iter().collect();
        attempts.sort_by_key(|attempt| {
            let at = attempt.end.unwrap_or(attempt.start);
            (!attempt.live, attempt.failed_at.is_none(), -at)
        });
        for attempt in attempts.into_iter().take(CHECKS) {
            self.attempt(ui, attempt);
        }
    }

    /// 片付いた物（直近 24 時間）。
    pub fn done(&mut self, ui: &mut Ui) {
        let board = self.board;
        heading(ui, t("board-done"));
        let Some(done) = unread(ui, t("board-done"), &board.work) else {
            return;
        };
        let numbers = [
            ("merged", done.merged),
            ("done", done.done),
            ("reviews", done.reviews),
            ("incidents", done.incidents),
        ];
        note(
            ui,
            t_with(
                "board-done-numbers",
                numbers.map(|(name, n)| (name, n.into())),
            ),
        );
        if done.cut {
            note(ui, t("board-cut"));
        }
        for work in &done.recent {
            self.work(ui, work);
        }
    }

    /// 押すと `href` へ移る行。`id` が新しく来た物なら、しばらく地を光らせる。
    fn row(&mut self, ui: &mut Ui, id: &str, href: &str, show: impl FnOnce(&mut Ui)) {
        let glow = self.lit.get(id).copied().flatten();
        let left = glow.map_or(0.0, |lit| 1.0 - (self.time - lit) / GLOW);
        let row = ui.scope_builder(UiBuilder::new().sense(Sense::click()), |ui| {
            let colors = colors(ui);
            let ground = if ui.response().contains_pointer() {
                Some(colors.card)
            } else {
                (left > 0.0).then(|| colors.accent.gamma_multiply(0.25 * left as f32))
            };
            // 字の大きさは、描いてみるまで分からないので、地は後から敷く。
            let under = ui.painter().add(egui::Shape::Noop);
            ui.style_mut().interaction.selectable_labels = false;
            ui.spacing_mut().item_spacing.y = 1.0;
            let margin = Margin::symmetric(6, 4);
            let inside = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width());
                show(ui);
            });
            if let Some(ground) = ground {
                let rect = inside.response.rect;
                let shape = egui::Shape::rect_filled(rect, CornerRadius::same(4), ground);
                ui.painter().set(under, shape);
            }
        });
        act(&row.response, href, self.follow);
    }

    /// 返事を待つページ。
    fn page(&mut self, ui: &mut Ui, page: &Page, since: i64) {
        let since = lasted(self.now - since);
        self.row(ui, "", &page_href(&page.path), |ui| {
            ui.horizontal(|ui| {
                ui.label(&page.key);
                note(ui, since).on_hover_text(clock::local(page.created_at));
            });
            under(ui, title(page));
        });
    }

    /// 置かれたページ。
    fn placed(&mut self, ui: &mut Ui, page: &Page) {
        self.row(ui, &page.path, &page_href(&page.path), |ui| {
            ui.horizontal(|ui| {
                note(ui, clock::short(page.created_at));
                ui.label(&page.key);
                let name = t_with("board-placed", [("page", name(page).into())]);
                ui.label(RichText::new(name).small().strong());
                if let Some(verdict) = &page.verdict {
                    let ink = verdict_color(colors(ui), verdict);
                    ui.label(RichText::new(verdict_name(verdict)).small().color(ink));
                }
            });
            under(ui, title(page));
        });
    }

    fn hop(&mut self, ui: &mut Ui, hop: &Hop) {
        let href = match &hop.task {
            Some(key) => task::href(key, &hop.project, Some(&hop.id)),
            None => PageScreen::Messages.path(),
        };
        let members = self.board.members.ready();
        let from = members.into_iter().flatten();
        let mut from = from.filter(|member| Some(&member.id) == hop.from_id.as_ref());
        let from = from.next().map(|member| role(member).color());
        self.row(ui, &hop.id, &href, |ui| {
            ui.horizontal(|ui| {
                note(ui, clock::short(hop.sent_at));
                let way = RichText::new(format!("{} → {}", hop.from, hop.to));
                let way = ui.label(way).on_hover_text(&hop.project);
                if let Some(color) = from {
                    // 送り手の役割の色。
                    let line = egui::Stroke::new(2.0, color);
                    let y = way.rect.bottom() + 1.0;
                    ui.painter().hline(way.rect.x_range(), y, line);
                }
                ui.label(RichText::new(kind(&hop.heading)).small().strong());
                if hop.waiting {
                    let waiting = RichText::new(t("state-waiting")).small();
                    ui.label(waiting.color(colors(ui).warn));
                }
            });
            under(ui, &hop.head);
        });
    }

    fn attempt(&mut self, ui: &mut Ui, attempt: &Attempt) {
        let mut lines = describe::attempt(attempt).into_iter();
        let name = lines.next().unwrap_or_default();
        let about = lines.collect::<Vec<_>>().join("\n");
        let until = attempt.end.unwrap_or(self.now);
        let (state, ink) = if attempt.live {
            (Some(t("board-ci-live")), colors(ui).good)
        } else if attempt.failed_at.is_some() {
            (describe::outcome(attempt), colors(ui).bad)
        } else {
            (describe::outcome(attempt), colors(ui).mute)
        };
        self.row(ui, "", &attempt.url, |ui| {
            let line = ui.horizontal(|ui| {
                note(ui, clock::short(until));
                ui.label(name);
                if let Some(state) = state {
                    ui.label(RichText::new(state).small().color(ink));
                }
                note(ui, lasted(until - attempt.start));
            });
            line.response.on_hover_text(about);
        });
    }

    fn work(&mut self, ui: &mut Ui, work: &Work) {
        let target = work.target.as_deref();
        // 置き場のページは、この画面の中で開く。
        let shelf = self.links.map(|links| links.artifact_shelf.as_str());
        let page = target.map(|url| {
            let path = shelf.and_then(|shelf| url.strip_prefix(shelf));
            path.unwrap_or(url)
        });
        let page = page.filter(|path| Address::parse(path).is_some());
        let url = page.map(page_href);
        let url = url.or_else(|| target.map(str::to_owned));
        let url = url.unwrap_or_else(|| href(&PageScreen::Messages, "key", &work.key));
        self.row(ui, "", &url, |ui| {
            ui.horizontal(|ui| {
                note(ui, clock::short(work.at));
                ui.label(&work.key);
                ui.label(RichText::new(kind(&work.kind)).small().strong());
                if let Some(verdict) = &work.verdict {
                    let ink = verdict_color(colors(ui), verdict);
                    ui.label(RichText::new(verdict_name(verdict)).small().color(ink));
                }
                if let Some(target) = target {
                    note(ui, link_label(target, "", &work.key));
                }
            });
        });
    }
}

/// ページを開いた、ページの画面の URL。
fn page_href(path: &str) -> String {
    href(&PageScreen::Pages, "open", path)
}

/// 節の中身。読めなければ、訳を出す。
fn unread<'a, T>(ui: &mut Ui, name: String, section: &'a Section<T>) -> Option<&'a T> {
    match section {
        Section::Ready(data) => Some(data),
        Section::Failed(why) => {
            let why = t_with(
                "board-unread",
                [("name", name.into()), ("why", text(why).into())],
            );
            let why = RichText::new(why).small().color(colors(ui).bad);
            ui.add(Label::new(why).wrap());
            None
        }
    }
}

/// 組の見出しと数。
fn head(ui: &mut Ui, holder: Option<Holder>, name: String, n: usize) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if let Some(holder) = holder {
            dot(ui, holder);
        }
        ui.label(RichText::new(name).size(15.0));
        let n = RichText::new(count(n as i64));
        ui.label(n.color(colors(ui).mute));
    });
}

/// 2 行目（1 行に収める）。
fn under(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        let text = RichText::new(text).small().color(colors(ui).mute);
        ui.add(Label::new(text).truncate());
    }
}

fn name(page: &Page) -> String {
    format!("{}-{}", page.kind, page.n)
}

fn title(page: &Page) -> &str {
    if page.title.is_empty() {
        &page.path
    } else {
        &page.title
    }
}
