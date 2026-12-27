//! 現況のまわりの一覧: 人を待っている物・メンバーの待ち・今の流れ・CI・片付いた物。どの行も、押すとその物へ移る。
use std::collections::HashMap;

use egui::{
    Color32, CornerRadius, Label, Margin, Rect, Response, RichText, Sense, TextWrapMode, Ui,
    UiBuilder, vec2,
};
use lightboard_core::board::{Board, Flow, Hop, Member, Pace, Task, Turn, Wait, Work};
use lightboard_core::clock;
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::ci::Attempt;
use lightboard_core::links::Links;
use lightboard_core::number::count;
use lightboard_core::org::Tier;
use lightboard_core::pages::{Address, Page, link_label};
use lightboard_core::routes::Route;
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::Answerer;
use lightboard_core::tasks::shared_head;

use super::dest::{self, Destination};
use super::href;
use super::plan::role;
use super::routes::{DRAWN, Note, Trails};
use super::turns;
use super::waits;
use crate::i18n::{lasted, t, t_with, text};
use crate::link::{Follow, act};
use crate::network::stage::Role;
use crate::network::{describe, records};
use crate::pages::{verdict_color, verdict_name};
use crate::parts::{heading, note};
use crate::task;
use crate::tasks::{dot, kind, way, way_kind};
use crate::theme::colors;

/// 新しい行の地を光らせる長さ（秒）。
pub const GLOW: f64 = 6.0;
/// CI の行の数。
const CHECKS: usize = 20;

pub struct Lists<'a> {
    pub board: &'a Board,
    pub now: i64,
    pub links: Option<&'a Links>,
    /// 紋の看板の mark（読めた時だけ）。
    pub mark: Option<&'a lightboard_core::mark::Mark>,
    pub lit: &'a HashMap<String, Option<f64>>,
    pub time: f64,
    /// 1 行の行と、2 行の行の高さ（まだ描いていなければ 0）。
    pub highs: &'a mut [f32; 2],
    pub follow: &'a mut Vec<Follow>,
    /// 新着の知らせが切れている事を、今の流れの見出しの下に出す（板に置いた時。狭い窓では右上の札が出す）。
    pub cut: bool,
    /// 通った道の、選んだ道と辿る光。
    pub trails: &'a mut Trails,
    /// 見える所まで送る行の id（図の線の札の「左の一覧で見る」。送ったら消す）。
    pub reveal: &'a mut Option<String>,
}

/// 流れの 1 行。
enum Item<'a> {
    Hop(&'a Hop),
    Page(&'a Page),
}

impl<'a> Lists<'a> {
    /// project の名から省く頭（今居るメンバーの project に共通の物）。
    fn shared(&self) -> &'a str {
        let members = self.board.members.ready().into_iter().flatten();
        let mut projects: Vec<&'a str> = members.filter_map(|m| m.project.as_deref()).collect();
        projects.sort_unstable();
        projects.dedup();
        shared_head(&projects)
    }

    /// 人を待っている物: CEO への確認・レビュー依頼・Director と TPM への依頼と、TPM からの依頼・控え・まだ届いていないメッセージ。
    pub fn waiting(&mut self, ui: &mut Ui) {
        let board = self.board;
        let tpm = turns_of(board, Answerer::Tpm);
        let shelf = unread(ui, t("nav-pages"), &board.pages);
        if let Some(shelf) = shelf {
            // 数と行は、返事待ちのページ（答える者が読む物）と、ページの無い番を合わせる（図の線と光と同じ元）。
            for (holder, answerer, name, pages) in [
                (Holder::Pm, Answerer::Pm, t("board-pm"), &shelf.waiting),
                (
                    Holder::Staff,
                    Answerer::Review,
                    t("board-reviews"),
                    &shelf.reviews,
                ),
            ] {
                let bare = turns::without_page(board, answerer, pages);
                head(ui, Some(holder), name, Some(pages.len() + bare.len()));
                for page in pages {
                    self.page(ui, page);
                }
                for (task, turn) in bare {
                    self.turn(ui, task, turn, &task.key);
                }
            }
        }
        let escalated = shelf.map(|shelf| shelf.escalated.as_slice());
        let partial = board.messages.ready().filter(|flow| flow.partial);
        // Director が答える番（部下の TPM メンバーの頼み）。Director が居なくて番も無ければ出さない。
        let director = turns_of(board, Answerer::Director);
        // Director が居る時か、Director の番が在る時（Director が居ない間も、番を畳んだ札の数とそろえて見せる）。
        if self.has_director() || !director.is_empty() {
            head(
                ui,
                Some(Holder::Tpm),
                t("board-director"),
                self.director_count(),
            );
            for (task, turn) in &director {
                self.turn(ui, task, turn, &task.key);
            }
        }
        head(ui, Some(Holder::Tpm), t("board-tpm"), self.tpm_count());
        if let Some(flow) = partial {
            let from = clock::short(flow.from);
            note(ui, t_with("tasks-partial", [("from", from.into())]));
        }
        if let Section::Failed(why) = &board.members {
            let why = t_with("board-members-unread", [("why", text(why).into())]);
            ui.add(Label::new(RichText::new(why).small().color(colors(ui).bad)).wrap());
        }
        for page in escalated.unwrap_or_default() {
            self.page(ui, page);
        }
        for (task, turn) in tpm {
            self.turn(ui, task, turn, &task.key);
        }
        if board.messages.ready().is_some() {
            let asked = turns_of(board, Answerer::OtherTpm);
            // 読み切れていない時は、在る分だけを数え、無いとは言わない。
            let partial = board.messages.ready().is_some_and(|flow| flow.partial);
            let n = Some(asked.len()).filter(|n| *n > 0 || !partial);
            head(ui, Some(Holder::Tpm), t("board-tpm-waits"), n);
            for (task, turn) in asked {
                let to = turns::other_name(turn, self.shared(), board);
                self.turn(ui, task, turn, &format!("→ {to}"));
            }
            // 番を残らず読めない時は、控えかどうか分からないので、数も行も出さない。
            let standby = turns::standby(board);
            head(ui, None, t("board-standby"), standby.as_ref().map(Vec::len));
            for member in standby.unwrap_or_default() {
                self.standing(ui, member);
            }
        }
        if let Some(flow) = unread(ui, t("nav-messages"), &board.messages) {
            head(
                ui,
                None,
                t("board-undelivered"),
                Some(flow.undelivered.len()),
            );
            if flow.cut {
                note(ui, t("board-cut"));
            }
            for hop in &flow.undelivered {
                self.hop(ui, "late", hop);
            }
        }
    }

    /// 今居るメンバーに Director が居るか。
    fn has_director(&self) -> bool {
        let members = self.board.members.ready().into_iter().flatten();
        members
            .into_iter()
            .any(|member| member.tier == Some(Tier::Director))
    }

    /// Director の返事待ちの数（分からなければ `None`）。
    fn director_count(&self) -> Option<usize> {
        let board = self.board;
        let known = board.members.ready().is_some() && board.messages.ready().is_some();
        let n = known.then(|| turns_of(board, Answerer::Director).len());
        let partial = board.messages.ready().is_some_and(|flow| flow.partial);
        n.filter(|n| *n > 0 || !partial)
    }

    /// TPM の返事待ちの数（分からなければ `None`）。
    fn tpm_count(&self) -> Option<usize> {
        let board = self.board;
        // 課題は、メンバーとメッセージの両方が読めないと数えられない。読めない時に「0」と見せない。
        let known = board.members.ready().is_some() && board.messages.ready().is_some();
        let escalated = board.pages.ready().map(|shelf| shelf.escalated.len());
        let n = escalated
            .filter(|_| known)
            .map(|n| n + turns_of(board, Answerer::Tpm).len());
        let partial = board.messages.ready().is_some_and(|flow| flow.partial);
        // 読み切れていない時は、在る分だけを数え、無いとは言わない。
        n.filter(|n| *n > 0 || !partial)
    }

    /// 人を待っている物の数: CEO・レビュー・TPM・まだ届いていないメッセージ（分からなければ `None`）。
    pub fn waiting_counts(&self) -> [Option<usize>; 4] {
        let shelf = self.board.pages.ready();
        let flow = self.board.messages.ready();
        let bare =
            |pages: &[Page], answerer| turns::without_page(self.board, answerer, pages).len();
        [
            shelf.map(|shelf| shelf.waiting.len() + bare(&shelf.waiting, Answerer::Pm)),
            shelf.map(|shelf| shelf.reviews.len() + bare(&shelf.reviews, Answerer::Review)),
            // TPM の数には、Director が答える番も足す（畳んだ板の見出しは 4 つの数だけ）。
            self.tpm_count()
                .map(|n| n + self.director_count().unwrap_or_default()),
            flow.map(|flow| flow.undelivered.len()),
        ]
    }

    /// 今の流れの、いちばん新しい 1 行（送り手 → 受け手 と見出し）。
    pub fn latest(&self) -> Option<String> {
        let hop = self.board.messages.ready()?.recent.first();
        let page = self
            .board
            .pages
            .ready()
            .and_then(|shelf| shelf.recent.first());
        let page_first =
            page.is_some_and(|page| hop.is_none_or(|hop| hop.sent_at < page.created_at));
        if let Some(page) = page.filter(|_| page_first) {
            let name = t_with("board-placed", [("page", name(page).into())]);
            return Some(format!("{} {name}", page.key));
        }
        hop.map(|hop| {
            let [from, to] = [&hop.from, &hop.to].map(|name| super::plan::called(name));
            format!("{from} → {to} {}", way_kind(&hop.heading))
        })
    }

    /// CI の数の字（設定に無い・読めなければ `None`）。
    pub fn check_numbers(&self) -> Option<String> {
        let ci = self.board.ci.as_ref()?.ready()?;
        let live = ci.attempts.iter().filter(|attempt| attempt.live).count();
        let failed = ci.attempts.iter().filter(|a| a.failed_at.is_some()).count();
        Some(t_with(
            "board-ci-short",
            [("live", live.into()), ("failed", failed.into())],
        ))
    }

    /// 片付いた物の数の字。
    pub fn done_numbers(&self) -> Option<String> {
        let done = self.board.work.ready()?;
        Some(t_with(
            "board-done-short",
            [("merged", done.merged.into()), ("done", done.done.into())],
        ))
    }

    /// 今の流れ: メッセージと、置かれたページを、新しい順に。
    pub fn flow(&mut self, ui: &mut Ui) {
        let board = self.board;
        heading(ui, t("board-flow"));
        if self.cut {
            let cut = RichText::new(t("events-cut"))
                .small()
                .color(colors(ui).warn);
            ui.add(Label::new(cut).wrap());
        }
        let mut items = Vec::new();
        if let Some(flow) = unread(ui, t("nav-messages"), &board.messages) {
            self.routes(ui, flow);
            items.extend(flow.recent.iter().map(|hop| (hop.sent_at, Item::Hop(hop))));
        }
        if let Some(shelf) = unread(ui, t("nav-pages"), &board.pages) {
            let pages = shelf.recent.iter();
            items.extend(pages.map(|page| (page.created_at, Item::Page(page))));
        }
        items.sort_by_key(|(at, _)| -at);
        for (_, item) in items {
            match item {
                Item::Hop(hop) => self.hop(ui, "sent", hop),
                Item::Page(page) => self.placed(ui, page),
            }
        }
    }

    /// 通った道: 新しい順に [`DRAWN`] 本まで（ほかは数だけ）。押すと選び、もう 1 度押すと外す（Esc でも）。
    fn routes(&mut self, ui: &mut Ui, flow: &Flow) {
        if flow.routes.is_empty() {
            return;
        }
        head(ui, None, t("board-routes"), Some(flow.routes.len()));
        for route in flow.routes.iter().take(DRAWN) {
            self.route(ui, route);
        }
        let shown = self.trails.shown(flow);
        if shown.more > 0 {
            let more = t_with("board-routes-more", [("count", (shown.more as i64).into())]);
            note(ui, more);
        }
        let why = match &shown.note {
            Some(Note::Unreadable) => Some(t("board-routes-unreadable")),
            Some(Note::Failed(why)) => {
                Some(t_with("board-routes-failed", [("why", text(why).into())]))
            }
            Some(Note::Partial) => Some(t("board-routes-partial")),
            None => None,
        };
        if let Some(why) = why {
            note(ui, why);
        }
        let picked = shown.picked.into_iter().flat_map(|route| &route.steps);
        if picked.clone().any(|step| step.estimated) {
            note(ui, t("board-routes-estimated"));
        }
        ui.add_space(4.0);
        ui.separator();
    }

    /// 道 1 つ: 課題の Key・段の数・今の持ち手（閉じた道は「閉じた」）・最後に動いた時刻。選んだ道は地を塗る。
    fn route(&mut self, ui: &mut Ui, route: &Route) {
        let picked = self.trails.picked.as_deref() == Some(route.id.as_str());
        let sense = UiBuilder::new()
            .id_salt(("route", &route.id))
            .sense(Sense::click());
        let now = self.now;
        let key = route.key.clone().unwrap_or_else(|| route.project.clone());
        let steps = t_with(
            "board-route-steps",
            [("count", (route.steps.len() as i64).into())],
        );
        let holder = match &route.holder {
            None => t("board-route-closed"),
            Some(end) if end.pm => t("board-route-pm"),
            Some(end) => end.name.clone(),
        };
        let row = ui.scope_builder(sense, |ui| {
            let colors = colors(ui);
            let near = ui.response().contains_pointer() || ui.response().has_focus();
            let ground = if picked {
                Some(colors.accent.gamma_multiply(0.3))
            } else {
                near.then_some(colors.card)
            };
            let under = ui.painter().add(egui::Shape::Noop);
            let style = ui.style_mut();
            style.interaction.selectable_labels = false;
            style.wrap_mode = Some(TextWrapMode::Truncate);
            let inside = egui::Frame::new()
                .inner_margin(Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(&key);
                        faint(ui, steps.clone());
                        faint(ui, holder.clone());
                        when(ui, now, route.last);
                    });
                });
            if let Some(ground) = ground {
                let shape =
                    egui::Shape::rect_filled(inside.response.rect, CornerRadius::same(4), ground);
                ui.painter().set(under, shape);
            }
        });
        let label = format!("{key} {steps} {holder}");
        row.response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, picked, &label));
        let row = row.response.on_hover_cursor(egui::CursorIcon::PointingHand);
        if row.clicked() {
            self.trails.pick(route);
        }
    }

    /// 道の数の字（たたんだ札。道が無ければ `None`）。
    pub fn route_count(&self) -> Option<String> {
        let n = self.board.messages.ready()?.routes.len();
        (n > 0).then(|| t_with("board-routes-short", [("count", (n as i64).into())]))
    }

    /// メンバーと、その待ち・止まっている時間。CEO の手待ちと、長く止まっている者を先に、ほかは来た順。
    pub fn members(&mut self, ui: &mut Ui) {
        let board = self.board;
        let count = board.members.ready().map(Vec::len);
        head(ui, None, t("board-members"), count);
        // 読めない訳は、図と「人を待っている物」に出ている。
        let mut members: Vec<&Member> = board.members.ready().into_iter().flatten().collect();
        members.sort_by_key(|member| {
            let hand = member.wait.as_ref().is_some_and(|wait| wait.hand);
            (!hand, member.pace != Pace::Stuck)
        });
        let shared = self.shared();
        for member in &members {
            // どの project にも居る役割（TPM など）は、名だけでは見分けられない。
            let alike = members
                .iter()
                .filter(|other| called(other) == called(member));
            let project = member.project.as_deref().filter(|_| alike.count() > 1);
            let project = project.map(|project| project.strip_prefix(shared).unwrap_or(project));
            self.member(ui, member, project);
        }
    }

    fn member(&mut self, ui: &mut Ui, member: &Member, project: Option<&str>) {
        let now = self.now;
        let board = self.board;
        let href = href(&PageScreen::Network, "session", &member.id);
        self.row(ui, ("member", &member.id), 2, &href, |ui| {
            ui.horizontal(|ui| {
                let name = ui.label(called(member)).on_hover_text(&member.name);
                inked(ui, &name, role(member).color());
                if let Some(project) = project.filter(|project| !project.is_empty()) {
                    faint(ui, project.to_owned());
                }
                if member.wait.as_ref().is_some_and(|wait| wait.hand) {
                    let hand = RichText::new(t("board-hand")).small().strong();
                    ui.label(hand.color(colors(ui).warn));
                }
                if let Some(permit) = member.wait.as_ref().and_then(waits::permit) {
                    // CEO の手が要らない待ち（判じるのは DevOps）なので、控えめな色。
                    let permit = RichText::new(permit).small().strong();
                    ui.label(permit.color(colors(ui).mute));
                }
                let still = RichText::new(waits::still(member, now)).small();
                let still = ui.label(still.color(waits::ink(ui, member)));
                if let Some(at) = member.active {
                    let at = clock::local(at);
                    still.on_hover_text(t_with("board-active", [("at", at.into())]));
                }
            });
            let wait = member
                .wait
                .as_ref()
                .map(|wait| lead_words(board, member, wait));
            // 折らずに切るので、重ねると全部を出す。
            let wait = wait.unwrap_or_else(|| t("board-wait-none"));
            under(ui, &wait).on_hover_text(wait);
        });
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
        let live = ci.attempts.iter().filter(live).count();
        let failed = ci.attempts.iter().filter(failed).count();
        note(
            ui,
            t_with(
                "board-ci-numbers",
                [
                    ("live", live.into()),
                    ("failed", failed.into()),
                    ("all", ci.attempts.len().into()),
                ],
            ),
        );
        records(ui, ci);
        // 記録の無い repo の CI は、ここに出ない。
        let repos = ci.repos.iter().map(|repo| short(&repo.name));
        let repos = repos.collect::<Vec<_>>().join("・");
        note(ui, t_with("board-ci-repos", [("repos", repos.into())]));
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
        note(
            ui,
            t_with(
                "board-done-numbers",
                [
                    ("merged", done.merged.into()),
                    ("done", done.done.into()),
                    ("reviews", done.reviews.into()),
                    ("incidents", done.incidents.into()),
                ],
            ),
        );
        if done.cut {
            note(ui, t("board-cut"));
        }
        // 図の粒が 1 件＝1 粒でない輪があれば、その割り（粒の数を件数と読み違えないように）。
        if let Some(per) = super::motes::widest(&done.tally) {
            note(ui, t_with("board-done-grain", [("per", per.into())]));
        }
        for work in &done.recent {
            self.work(ui, work);
        }
    }

    /// 押すと `href` へ移る行。どの字も折らないので、高さは `lines`（1 か 2）で決まる。`id` が新しく来た物なら、しばらく地を
    /// 光らせる。
    fn row(
        &mut self,
        ui: &mut Ui,
        (part, id): (&str, &str),
        lines: usize,
        href: &str,
        show: impl FnOnce(&mut Ui),
    ) {
        let high = self.highs[lines - 1];
        let room = vec2(ui.available_width(), high);
        let reveal = self.reveal.as_deref() == Some(id);
        if high > 0.0 && !reveal && !ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, room))
        {
            // 見えない行は、組まずに場所だけを空ける。
            ui.allocate_space(room);
            return;
        }
        let glow = self.lit.get(id).copied().flatten();
        let left = glow.map_or(0.0, |lit| 1.0 - (self.time - lit) / GLOW);
        // 読み直して行が増えても、開いたメニューや指の下の行が、ほかの行に移らないように、名を付ける。
        let sense = UiBuilder::new()
            .id_salt((part, id, href))
            .sense(Sense::click());
        let dest = Destination::of(href);
        let row = ui.scope_builder(sense, |ui| {
            let colors = colors(ui);
            // 指の下と、keyboard の focus の行は、同じ姿。
            let near = ui.response().contains_pointer() || ui.response().has_focus();
            let ground = near.then_some(colors.card);
            // 新しく来た行は、地を塗らずに左の線で知らせる（板の透けた地の上で、字と地の比を下げない）。
            let glow = (left > 0.0).then(|| colors.accent.gamma_multiply(left as f32));
            // 高さは描いてみるまで分からないので、地は後から敷く。
            let under = ui.painter().add(egui::Shape::Noop);
            let style = ui.style_mut();
            style.interaction.selectable_labels = false;
            style.wrap_mode = Some(TextWrapMode::Truncate);
            ui.spacing_mut().item_spacing.y = 1.0;
            let margin = Margin::symmetric(6, 4);
            // 右に、行き先の印の場所を空ける。
            let inside = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                ui.set_width(ui.available_width() - dest::ROOM);
                show(ui);
            });
            let rect = inside.response.rect;
            let mark = Rect::from_min_max(
                rect.right_top(),
                rect.right_bottom() + vec2(dest::ROOM, 0.0),
            );
            dest.paint(ui, mark);
            // 印の所も、行の押せる所に入れる。
            ui.advance_cursor_after_rect(mark);
            let rect = rect.union(mark);
            if let Some(ground) = ground {
                let shape = egui::Shape::rect_filled(rect, CornerRadius::same(4), ground);
                ui.painter().set(under, shape);
            }
            if let Some(glow) = glow {
                let line = egui::Stroke::new(3.0, glow);
                ui.painter().vline(rect.left() + 1.5, rect.y_range(), line);
            }
        });
        self.highs[lines - 1] = row.response.rect.height();
        if reveal {
            ui.scroll_to_rect(row.response.rect, Some(egui::Align::Center));
            *self.reveal = None;
        }
        if dest == Destination::GitHub {
            let name = t_with(
                "board-open-github",
                [("name", link_label(href, "", "").into())],
            );
            let role = egui::accesskit::Role::Link;
            row.response
                .widget_info(|| egui::WidgetInfo::labeled(role, true, &name));
        }
        let row = row.response.on_hover_cursor(egui::CursorIcon::PointingHand);
        act(&row, href, self.follow);
    }

    /// 答える番 1 つ: 名（課題の Key か、宛先）・見出し・待った長さ。押すと、その頼みの所の課題のやりとりへ。
    fn turn(&mut self, ui: &mut Ui, task: &Task, turn: &Turn, name: &str) {
        let since = lasted(self.now - turn.since);
        let href = task::href(&task.key, &task.project, Some(&turn.id));
        self.row(ui, ("turn", &turn.id), 1, &href, |ui| {
            ui.horizontal(|ui| {
                ui.label(name);
                ui.label(RichText::new(kind(&turn.heading)).small().strong());
                faint(ui, since);
            });
        });
    }

    /// 控えのメンバー（次の依頼を待つ。急がない）: 名と、待ちを替えてからの長さ。押すと、時系列のそのセッション。
    fn standing(&mut self, ui: &mut Ui, member: &Member) {
        let href = href(&PageScreen::Network, "session", &member.id);
        let since = member
            .wait
            .as_ref()
            .map(|wait| lasted(self.now - wait.changed));
        self.row(ui, ("standby", &member.id), 1, &href, |ui| {
            ui.horizontal(|ui| {
                faint(ui, called(member).to_owned());
                if let Some(since) = since {
                    faint(ui, since);
                }
            });
        });
    }

    /// 返事を待つページ。
    fn page(&mut self, ui: &mut Ui, page: &Page) {
        let since = lasted(self.now - page.created_at);
        let id = ("waiting", &*page.path);
        self.row(ui, id, 2, &page_href(&page.path), |ui| {
            ui.horizontal(|ui| {
                ui.label(&page.key);
                faint(ui, since).on_hover_text(clock::local(page.created_at));
            });
            under(ui, title(page));
        });
    }

    /// 置かれたページ。
    fn placed(&mut self, ui: &mut Ui, page: &Page) {
        let now = self.now;
        self.row(
            ui,
            ("placed", &page.path),
            2,
            &page_href(&page.path),
            |ui| {
                ui.horizontal(|ui| {
                    when(ui, now, page.created_at);
                    ui.label(&page.key);
                    let name = t_with("board-placed", [("page", name(page).into())]);
                    ui.label(RichText::new(name).small().strong());
                    if let Some(verdict) = &page.verdict {
                        let ink = verdict_color(colors(ui), verdict);
                        ui.label(RichText::new(verdict_name(verdict)).small().color(ink));
                    }
                });
                under(ui, title(page));
            },
        );
    }

    fn hop(&mut self, ui: &mut Ui, part: &str, hop: &Hop) {
        let shared = self.shared();
        let href = match &hop.task {
            Some(key) => task::href(key, &hop.project, Some(&hop.id)),
            None => PageScreen::Messages.path(),
        };
        let members = self.board.members.ready();
        let from = members.into_iter().flatten();
        let mut from = from.filter(|member| Some(&member.id) == hop.from_id.as_ref());
        let from = from.next().map(|member| role(member).color());
        let now = self.now;
        self.row(ui, (part, &hop.id), 2, &href, |ui| {
            ui.horizontal(|ui| {
                when(ui, now, hop.sent_at);
                let [sender, recipient] =
                    way(&hop.heading, &hop.project, &hop.from, &hop.to, shared);
                let [sender, recipient] =
                    [&sender, &recipient].map(|name| super::plan::called(name));
                let way = RichText::new(format!("{sender} → {recipient}"));
                let way = ui.label(way).on_hover_text(&hop.project);
                if let Some(color) = from {
                    inked(ui, &way, color);
                }
                ui.label(RichText::new(way_kind(&hop.heading)).small().strong());
                if hop.waiting && part != "late" {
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
        let now = self.now;
        let again = attempt.attempt.to_string();
        self.row(ui, ("ci", &again), 1, &attempt.url, |ui| {
            let line = ui.horizontal(|ui| {
                when(ui, now, until);
                ui.label(short(&name));
                if let Some(state) = state {
                    ui.label(RichText::new(state).small().color(ink));
                }
                faint(ui, lasted(until - attempt.start));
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
        let now = self.now;
        self.row(ui, ("work", &work.id), 1, &url, |ui| {
            ui.horizontal(|ui| {
                when(ui, now, work.at);
                ui.label(&work.key);
                ui.label(RichText::new(kind(&work.kind)).small().strong());
                if let Some(verdict) = &work.verdict {
                    let ink = verdict_color(colors(ui), verdict);
                    ui.label(RichText::new(verdict_name(verdict)).small().color(ink));
                }
                if let Some(target) = target {
                    faint(ui, link_label(target, "", &work.key));
                }
            });
        });
    }
}

/// 答える番を、答える者ごとに引く。
/// 答える者が `answerer` の番と、その課題（頼みの古い順）。
fn turns_of(board: &Board, answerer: Answerer) -> Vec<(&Task, &Turn)> {
    let Section::Ready(flow) = &board.messages else {
        return Vec::new();
    };
    let mut held: Vec<(&Task, &Turn)> = flow
        .tasks
        .iter()
        .flat_map(|task| task.turns.iter().map(move |turn| (task, turn)))
        .filter(|(_, turn)| turn.answerer == answerer)
        .collect();
    held.sort_by_key(|(_, turn)| turn.since);
    held
}

/// ページを開いた、ページの画面の URL。
pub(super) fn page_href(path: &str) -> String {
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

/// repo の名から、持ち主を外す（どれも同じ）。
fn short(name: &str) -> &str {
    name.split_once('/').map_or(name, |(_, repo)| repo)
}

/// 組の見出しと数（分からなければ、出さない）。
fn head(ui: &mut Ui, holder: Option<Holder>, name: String, n: Option<usize>) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if let Some(holder) = holder {
            dot(ui, holder);
        }
        ui.label(RichText::new(name).size(15.0));
        if let Some(n) = n {
            ui.label(RichText::new(count(n as i64)).color(colors(ui).mute));
        }
    });
}

/// 控えめな小さい字（折らない）。
fn faint(ui: &mut Ui, text: String) -> Response {
    let ink = colors(ui).mute;
    ui.label(RichText::new(text).small().color(ink))
}

/// メンバーを呼ぶ名。
fn called(member: &Member) -> &str {
    member
        .address
        .as_deref()
        .map_or(&member.name, super::plan::called)
}

/// 名の下に、役割の色の線を引く。
fn inked(ui: &Ui, name: &Response, color: Color32) {
    let y = name.rect.bottom() + 1.0;
    let line = egui::Stroke::new(2.0, color);
    ui.painter().hline(name.rect.x_range(), y, line);
}

/// 2 行目。空でも、高さは同じにする。
fn under(ui: &mut Ui, text: &str) -> Response {
    let text = if text.is_empty() { " " } else { text };
    faint(ui, text.to_owned())
}

/// 時刻の字: 今日の物は時刻だけ、ほかは日付も。
fn when(ui: &mut Ui, now: i64, at: i64) {
    let text = clock::short(at);
    let day = |at: i64| clock::japan(at).date();
    let text = match text.split_once(' ') {
        Some((_, time)) if day(at) == day(now) => time.to_owned(),
        _ => text,
    };
    faint(ui, text).on_hover_text(clock::local(at));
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

/// 一覧の行の待ちの字。TPM・Director の行の CEO の待ちは、図の札と同じく、その組織の返事待ちの確認の数を添える（手の頼みは
/// 行に印が既にあるので「何を」だけ）。メンバーの行と、ほかの待ちは、今までどおり（t-baw9）。
fn lead_words(board: &Board, member: &Member, wait: &Wait) -> String {
    let lead = matches!(role(member), Role::Tpm | Role::Director);
    // org の無い行（前の版のセッション）は数が分からないので、今の字のまま。
    let owed = lead.then(|| turns::pm_owed_by(board, member)).flatten();
    let ceo = match (owed, wait.hand) {
        (None, _) => None,
        (Some(_), true) => waits::ceo_what(wait).map(str::to_owned),
        (Some(owed), false) => waits::ceo(wait, owed).map(|(line, _)| line),
    };
    ceo.unwrap_or_else(|| waits::words(wait))
}
