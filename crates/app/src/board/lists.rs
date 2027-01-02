//! 現況のまわりの一覧: 人を待っている物・メンバーの待ち・片付いた物。どの行も、押すとその物へ移る。
use std::collections::HashMap;

use egui::{
    Color32, CornerRadius, Label, Margin, Rect, Response, RichText, Sense, TextWrapMode, Ui,
    UiBuilder, vec2,
};
use lightboard_core::board::{Board, Hop, Member, MemberPanel, Task, Turn, Work};
use lightboard_core::clock;
use lightboard_core::exchanges::Holder;
use lightboard_core::links::Links;
use lightboard_core::messages::DIRECTOR_ROW;
use lightboard_core::number::count;
use lightboard_core::org::Tier;
use lightboard_core::pages::{Address, Page, link_label};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::tasks::Answerer;
use lightboard_core::tasks::shared_head;

use super::dest::{self, Destination};
use super::drawer::Drawer;
use super::href;
use super::plan::role;
use super::routes::Trails;
use super::turns;
use crate::i18n::{lasted, t, t_with, text};
use crate::link::{Follow, act};
use crate::network::stage::Role;
use crate::pages::{verdict_color, verdict_name};
use crate::parts::{heading, note};
use crate::task;
use crate::tasks::{dot, kind, status_name, way, way_kind};
use crate::theme::colors;

/// 新しい行の地を光らせる長さ（秒）。
pub const GLOW: f64 = 6.0;

pub struct Lists<'a> {
    pub board: &'a Board,
    pub now: i64,
    pub links: Option<&'a Links>,
    /// 看板のモデル（server の設定で置いたモデル）の様子。
    pub prop: &'a super::prop::Stand,
    pub lit: &'a HashMap<String, Option<f64>>,
    pub time: f64,
    /// 1 行の行と、2 行の行の高さ（まだ描いていなければ 0）。
    pub highs: &'a mut [f32; 2],
    pub follow: &'a mut Vec<Follow>,
    /// 新着の知らせが切れている事を、片付いた物の見出しの下に出す（板に置いた時。狭い窓では右上の札が出す）。
    pub cut: bool,
    /// 通った道の、選んだ道と辿る光。
    pub trails: &'a mut Trails,
    /// 見える所まで送る行の id（図の線の札の「左の一覧で見る」。送ったら消す）。
    pub reveal: &'a mut Option<String>,
    /// メンバーの板。
    pub drawer: &'a mut Drawer,
    /// token-usage-view の頭の URL（設定に無ければ無い）。
    pub usage: Option<&'a str>,
    /// 片付いた仕事の粒の明るさ（設定。図の粒と、片付いた物の板の注の両方が読む）。
    pub motes: crate::settings::Motes,
}

mod reads;

/// メンバーの板に並べる課題の数（TPM・Director の下の課題）。
const DRAWER_TASKS: usize = 8;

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
                self.asked(ui, task, turn);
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

    /// 片付いた物の数の字。
    pub fn done_numbers(&self) -> Option<String> {
        let done = self.board.work.ready()?;
        Some(t_with(
            "board-done-short",
            [("merged", done.merged.into()), ("done", done.done.into())],
        ))
    }

    /// 片付いた物（直近 24 時間）。
    pub fn done(&mut self, ui: &mut Ui) {
        let board = self.board;
        heading(ui, t("board-done"));
        if self.cut {
            let cut = RichText::new(t("events-cut"))
                .small()
                .color(colors(ui).warn);
            ui.add(Label::new(cut).wrap());
        }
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
        // 図の粒が 1 件＝1 粒でない輪があれば、その割り（粒の数を件数と読み違えないように）。粒を出さない時は出さない。
        if let Some(per) =
            super::motes::widest(&done.tally).filter(|_| self.motes.power().is_some())
        {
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

    /// Director が答える番 1 つ: 頼んだ者の名・宛先の名を外した種類の字（宛先は見出しの「Director への依頼」で読む）・待った長さ。
    fn asked(&mut self, ui: &mut Ui, task: &Task, turn: &Turn) {
        let since = lasted(self.now - turn.since);
        let href = task::href(&task.key, &task.project, Some(&turn.id));
        self.row(ui, ("turn", &turn.id), 1, &href, |ui| {
            ui.horizontal(|ui| {
                ui.label(super::plan::called(&turn.from));
                ui.label(RichText::new(way_kind(&turn.heading)).small().strong());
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
        self.page_in(ui, "waiting", page);
    }

    /// ページの行（押すと、ページの画面の中で開く）。
    fn page_in(&mut self, ui: &mut Ui, part: &str, page: &Page) {
        let since = lasted(self.now - page.created_at);
        let id = (part, &*page.path);
        self.row(ui, id, 2, &page_href(&page.path), |ui| {
            ui.horizontal(|ui| {
                ui.label(&page.key);
                faint(ui, since).on_hover_text(clock::local(page.created_at));
            });
            under(ui, title(page));
        });
    }

    fn hop(&mut self, ui: &mut Ui, part: &str, hop: &Hop) {
        let href = match &hop.task {
            Some(key) => task::href(key, &hop.project, Some(&hop.id)),
            None => PageScreen::Messages.path(),
        };
        self.hop_to(ui, part, hop, &href);
    }

    /// メッセージ 1 通の行（押すと `href`）。
    fn hop_to(&mut self, ui: &mut Ui, part: &str, hop: &Hop, href: &str) {
        let shared = self.shared();
        let members = self.board.members.ready();
        let from = members.into_iter().flatten();
        let mut from = from.filter(|member| Some(&member.id) == hop.from_id.as_ref());
        let from = from.next().map(|member| role(member).color());
        let now = self.now;
        self.row(ui, (part, &hop.id), 2, href, |ui| {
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

    /// メンバーの板の中身: 頭（今の現況の答えから。立体に重ねた説明と同じ字）・時系列へのボタン・受け持ちの課題・直近のメッセージと
    /// ページ（`/api/board/members/{id}` から）・使用量の link。板に出しているメンバーが去れば、その事と時系列へのボタンだけ。
    pub fn member(&mut self, ui: &mut Ui) {
        let Some(id) = self.drawer.id().map(str::to_owned) else {
            return;
        };
        let board = self.board;
        // 広い窓では、新着の知らせが切れた事を片付いた物の板が出すので、その代わりに出す板でも出す。
        if self.cut {
            let cut = RichText::new(t("events-cut"))
                .small()
                .color(colors(ui).warn);
            ui.add(Label::new(cut).wrap());
        }
        let members = board.members.ready().map_or(&[][..], Vec::as_slice);
        let member = members.iter().find(|member| member.id == id);
        match member {
            Some(member) => {
                let name = ui.label(RichText::new(called(member)).size(15.0).strong());
                inked(ui, &name, role(member).color());
                let lines = super::map::about(member, board.messages.ready(), self.now);
                for line in lines {
                    ui.add(Label::new(RichText::new(line).small()).wrap());
                }
            }
            None => {
                let gone = RichText::new(t("board-member-left")).color(colors(ui).warn);
                ui.add(Label::new(gone).wrap());
            }
        }
        ui.add_space(4.0);
        let session = super::map::session_href(&id);
        self.row(ui, ("member-session", &id), 1, &session, |ui| {
            ui.label(t("board-member-timeline"));
        });
        let Some(member) = member else {
            return;
        };
        // 読んだ中身を写してから描く（行の描きが self を借りるため。5 件と 3 件と、照らしの数十行なので軽い）。
        let read: Option<MemberPanel> = self.drawer.read.data().cloned();
        let loading = self.drawer.read.state() == "loading";
        let failed = self.drawer.read.failed().cloned();
        // 起動時に読んだ物（local-114）は、時系列へのボタンの後、受け持ちの課題の前に置く。
        self.reads(
            ui,
            read.as_ref().map(|read| &read.reads),
            (loading, &failed),
        );
        self.member_tasks(ui, member, members);
        let messages = read.as_ref().map(|read| &read.messages);
        let pages = read.as_ref().map(|read| &read.pages);
        head(ui, None, t("board-member-messages"), None);
        let present = |id: &str| members.iter().any(|member| member.id == id);
        if let Some(hops) =
            drawer_section(ui, t("board-member-messages"), messages, (loading, &failed))
        {
            for hop in &hops {
                // 課題の付いた物は時系列のその課題、無い物は相手が居れば相手の、居なければ自分のセッション。
                let other = if hop.from_id.as_deref() == Some(&*id) {
                    &hop.to_id
                } else {
                    &hop.from_id
                };
                let other = other.as_deref().filter(|other| present(other));
                // Director との道の物（課題の欄が Director の行）は、時系列に課題の筋が無いので、セッションへ移す。
                let task = hop.task.as_deref().filter(|key| *key != DIRECTOR_ROW);
                let href = match (task, other) {
                    (Some(key), _) => href(&PageScreen::Network, "task", key),
                    (None, Some(other)) => super::map::session_href(other),
                    (None, None) => session.clone(),
                };
                self.hop_to(ui, "member", hop, &href);
            }
        }
        head(ui, None, t("board-member-pages"), None);
        if let Some(pages) = drawer_section(ui, t("board-member-pages"), pages, (loading, &failed))
        {
            for page in &pages {
                self.page_in(ui, "member", page);
            }
        }
        if let Some(view) = self.usage {
            head(ui, None, t("panel-usage"), None);
            let pairs = [("session".to_owned(), id.clone())];
            let usage = lightboard_core::query::url(&format!("{view}/"), &pairs);
            self.row(ui, ("member-usage", &id), 1, &usage, |ui| {
                ui.label(t("panel-to-usage"));
            });
        }
    }

    /// 受け持ちの課題: その者の課題。TPM・Director は、自分を上に持つメンバーの課題も（多くて [`DRAWER_TASKS`] 個、残りは数）。
    /// 押すと、時系列のその課題。
    fn member_tasks(&mut self, ui: &mut Ui, member: &Member, members: &[Member]) {
        let mut keys: Vec<&str> = member.task.as_deref().into_iter().collect();
        if matches!(role(member), Role::Tpm | Role::Director) {
            let under = members
                .iter()
                .filter(|m| m.lead.as_deref() == Some(&*member.id));
            for key in under.filter_map(|m| m.task.as_deref()) {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        if keys.is_empty() {
            return;
        }
        head(ui, None, t("board-member-tasks"), Some(keys.len()));
        let tasks = self
            .board
            .messages
            .ready()
            .map_or(&[][..], |flow| flow.tasks.as_slice());
        let rest = keys.len().saturating_sub(DRAWER_TASKS);
        for key in keys.into_iter().take(DRAWER_TASKS) {
            let status = tasks
                .iter()
                .find(|task| task.key == key)
                .map(|task| status_name(&task.status));
            let href = href(&PageScreen::Network, "task", key);
            self.row(ui, ("member-task", key), 1, &href, |ui| {
                ui.horizontal(|ui| {
                    ui.label(key);
                    if let Some(status) = status {
                        faint(ui, status);
                    }
                });
            });
        }
        if rest > 0 {
            note(
                ui,
                t_with("board-member-tasks-more", [("count", rest.into())]),
            );
        }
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

/// メンバーの板の節の中身。読む前・読んでいる間は「読み込み中」、読めなければ訳、空なら「ありません」を出す。読み直している
/// 間は、前の中身を出したまま、小さく「読み込み中」を添える。
fn drawer_section<T: Clone>(
    ui: &mut Ui,
    name: String,
    section: Option<&Section<Vec<T>>>,
    (loading, failed): (bool, &Option<lightboard_core::text::Text>),
) -> Option<Vec<T>> {
    let mute = colors(ui).mute;
    let Some(section) = section else {
        match failed {
            Some(why) => {
                let why = t_with(
                    "board-unread",
                    [("name", name.into()), ("why", text(why).into())],
                );
                ui.add(Label::new(RichText::new(why).small().color(colors(ui).bad)).wrap());
            }
            None => {
                ui.label(RichText::new(t("loading")).small().color(mute));
            }
        }
        return None;
    };
    if loading {
        ui.label(RichText::new(t("loading")).small().color(mute));
    }
    let items = unread(ui, name, section)?;
    if items.is_empty() {
        ui.label(RichText::new(t("board-member-empty")).small().color(mute));
    }
    Some(items.clone())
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

fn title(page: &Page) -> &str {
    if page.title.is_empty() {
        &page.path
    } else {
        &page.title
    }
}
