//! 時系列の画面: メンバーが起こし合った様子を、奥行きが時刻の筒（時のトンネル）で見せる。
//!
//! 期間とラベルの絞りは URL に在り、server が読み直す。役割・model・effort・字の絞りは、読んだ物の中で隠すだけ。
pub(crate) mod describe;
mod panel;
pub mod stage;
pub(crate) mod view;

use std::collections::BTreeSet;

use egui::{
    Align, CollapsingHeader, Color32, ComboBox, Key, Layout, Rect, RichText, Sense, Shape, Stroke,
    TextEdit, Ui, WidgetInfo, pos2, vec2,
};
use lightboard_core::clock;
use lightboard_core::graph::Graph;
use lightboard_core::graph::ci::{Ci, State};
use lightboard_core::number::dollars;
use lightboard_core::period::{self as span, Window};
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;

use crate::i18n::{t, t_with, text};
use crate::link::{Follow, link};
use crate::parts::{check, find, note, remote, side};
use crate::period::{self, Period};
use crate::remote::{Failure, Remote};
use crate::theme::colors;
use panel::{Around, Panel};
use stage::{Counts, Look, Pick, Role};
use view::{Shown, Viewer};

/// 今までの図を、知らせが無くても読み直す間（秒）。CI と額は、知らせが来ない。
const RENEW: f64 = 60.0;
/// 長い期間（読む物が多い）を、読み直す間（秒）。
const LONG: f64 = 120.0;
const DAY: i64 = 24 * 3_600_000;
const MINUTE: i64 = 60_000;
/// パネルの幅と、パネルを下に置く画面の幅。
const PANEL: f32 = 400.0;
const NARROW: f32 = 720.0;

/// 時系列の画面の状態。
#[derive(Default)]
pub struct Screen {
    pub graph: Remote<Graph>,
    pub panel: Panel,
    /// 欄に出している（打ちかけの）絞りと、今の URL の絞り。
    form: Form,
    applied: Form,
    pick: Option<Pick>,
    look: Look,
    viewer: Viewer,
    /// 図は、今の URL の物が在る（選んだ物だけが替わった）。
    same: bool,
    /// 今の図の、もう 1 つの URL（選んだ時に期間を書き足す前の物。ブラウザの「戻る」で、読み直さない）。
    twin: String,
}

/// 絞り（URL の引数）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Form {
    label: String,
    period: Period,
}

impl Form {
    fn read(query: &Pairs) -> Self {
        Self {
            label: query::one(query, "label").unwrap_or_default().to_owned(),
            period: Period::read(query::one(query, "from"), query::one(query, "to")),
        }
    }

    fn pairs(&self) -> Pairs {
        let mut pairs = Pairs::new();
        let label = self.label.trim();
        if !label.is_empty() {
            pairs.push(("label".to_owned(), label.to_owned()));
        }
        self.period.write(&mut pairs);
        pairs
    }

    /// この絞りで、`pick` を選んだ画面の URL。
    fn url(&self, pick: Option<&Pick>) -> String {
        let mut pairs = self.pairs();
        pairs.extend(pick.map(|pick| match pick {
            Pick::Session(id) => ("session".to_owned(), id.clone()),
            Pick::Task(key) => ("task".to_owned(), key.clone()),
        }));
        query::url(&PageScreen::Network.path(), &pairs)
    }

    /// 図 `graph` を見たまま選ぶ時の絞り。始めが無ければ書く: 書かないと、開き直した時に、期間が選んだ物から決まって替わる。
    /// 終わりは、今までの図なら書かない（今に付いていく）。もう終わったセッションから決まった期間なら、書く。
    fn kept(&self, graph: Option<&Graph>) -> Self {
        let mut form = self.clone();
        if let (true, Some(graph)) = (form.period.from.is_empty(), graph) {
            let Window { from, to } = graph.window;
            form.period.from = span::field(from - from.rem_euclid(MINUTE));
            if form.period.to.is_empty() && to < graph.now {
                form.period.to = span::field(to + (-to).rem_euclid(MINUTE));
            }
        }
        form
    }
}

impl Screen {
    /// URL の引数が替わった。`here` は、前もこの画面だった印（ほかの画面から来た時は、図も読み直す）。
    pub fn moved(&mut self, query: &Pairs, here: bool) {
        let applied = Form::read(query);
        let session = query::one(query, "session").map(|id| Pick::Session(id.to_owned()));
        let task = || Some(Pick::Task(query::one(query, "task")?.to_owned()));
        let pick = session.or_else(task);
        let picked = pick != self.pick;
        let (before, kept) = (self.url(), self.applied.kept(self.graph.data()));
        (self.applied, self.pick) = (applied, pick);
        self.form = self.applied.clone();
        let url = self.url();
        let read = self.graph.data().is_some() && self.graph.failed().is_none();
        let same = read && (url == before || self.applied == kept || self.twin == url);
        if !same {
            self.viewer.reset();
            self.twin.clear();
        } else if url != before {
            // 見ている図は同じなので、答えを残して、次から新しい URL で読む。
            self.graph.rename(&url);
            self.twin = before;
        }
        if picked || !same {
            self.viewer.seek();
        }
        self.same = same && here;
    }

    /// 図の材料の URL。
    pub fn url(&self) -> String {
        let mut pairs = self.applied.pairs();
        let period = &self.applied.period;
        if let (Some(Pick::Session(id)), true) = (&self.pick, *period == Period::default()) {
            // 期間が無ければ、server が、このセッションの居た間から決める。
            pairs.push(("session".to_owned(), id.clone()));
        }
        query::url("/api/network/lanes", &pairs)
    }

    /// 移った先の図を、もう読んでいるか。
    pub fn same(&self) -> bool {
        self.same
    }

    /// 移った時に、図を読み直すか（選んだ物だけが替わったなら、読み直さない）。
    pub fn due(&mut self) -> bool {
        !std::mem::take(&mut self.same)
    }

    /// 選んだ物（パネルに出す物）。
    pub fn pick(&self) -> Option<&Pick> {
        self.pick.as_ref()
    }

    /// 選んだ物のパネルの材料の URL。
    pub fn panel_url(&self) -> Option<String> {
        Some(match self.pick.as_ref()? {
            Pick::Session(id) => format!("/api/network/sessions/{}", query::encode(id)),
            Pick::Task(key) => {
                let path = format!("/api/network/tasks/{}", query::encode(key));
                query::url(&path, &self.applied.pairs())
            }
        })
    }

    /// 見た目（役割の色と形）が替わった。図を作り直す（図は、作った時の色と形を覚えている）。
    pub fn restyle(&mut self) {
        self.viewer.stale();
    }

    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        self.panel.answered(id, answer);
        if self.graph.answered(id, answer) {
            self.viewer.stale();
        }
    }

    /// 期間が今まで届いているか（届いていれば、知らせで読み直す）。
    pub fn listening(&self) -> bool {
        self.applied.period.to.is_empty()
    }

    /// 知らせで読み直す間と、知らせが無くても読み直す間（秒）。
    pub fn pauses(&self) -> [f64; 2] {
        let window = self.graph.data().map(|graph| graph.window);
        let long = window.is_some_and(|window| window.to - window.from > 3 * DAY);
        if long { [LONG; 2] } else { [10.0, RENEW] }
    }

    /// 絞り込みの列。
    pub fn filters(&mut self, ui: &mut Ui, now: i64, follow: &mut Vec<Follow>) {
        side(ui, "network-filters", |ui| {
            self.form(ui, now, follow);
            ui.separator();
            let before = self.look.clone();
            self.look(ui);
            if self.look != before {
                self.viewer.stale();
            }
            ui.separator();
            CollapsingHeader::new(t("network-keys")).show(ui, keys);
        });
    }

    fn form(&mut self, ui: &mut Ui, now: i64, follow: &mut Vec<Follow>) {
        let mut submit = self.form.period.ui(ui, now);
        let applied = self.applied.clone();
        // セッションを選んでいる時に期間が無ければ、server が期間をそのセッションから決めるので、始めを書く。
        let alone = matches!(self.pick, Some(Pick::Session(_)));
        let mut day = Period::default();
        if alone {
            day.from = span::field((now - DAY).div_euclid(MINUTE) * MINUTE);
        }
        let href = |period: &Period| {
            let form = Form {
                period: period.clone(),
                ..applied.clone()
            };
            form.url(self.pick.as_ref())
        };
        link(ui, &t("network-day"), &href(&day), follow);
        period::quick(ui, now, href, follow);
        let name = ui.label(
            RichText::new(t("network-label"))
                .small()
                .color(colors(ui).mute),
        );
        let edit = TextEdit::singleline(&mut self.form.label)
            .hint_text("tpm.key:EA-1")
            .desired_width(f32::INFINITY);
        let edit = ui.add(edit).labelled_by(name.id);
        submit |= edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        ui.horizontal_wrapped(|ui| {
            submit |= ui.button(t("filters-apply")).clicked();
            link(ui, &t("filters-clear"), &Form::default().url(None), follow);
        });
        if submit {
            let mut form = self.form.clone();
            if alone && form.period == Period::default() {
                form.period = if applied.period == Period::default() {
                    // 期間には触れていない。見ている期間のまま。
                    applied.kept(self.graph.data()).period
                } else {
                    day
                };
            }
            follow.push(Follow::Go(form.url(self.pick.as_ref())));
        }
    }

    /// 図の中の絞り: 字・役割（色と形の見方を兼ねる）・model・effort・CI。
    fn look(&mut self, ui: &mut Ui) {
        let look = &mut self.look;
        find(ui, "network-find", t("network-find"), &mut look.find);
        ui.add_space(4.0);
        let sessions = self.graph.data().map(|graph| graph.sessions.as_slice());
        let sessions = sessions.unwrap_or_default();
        for role in Role::ALL {
            let count = sessions.iter().filter(|s| Role::of(s) == role).count();
            if count > 0 {
                toggle(ui, role, count, &mut look.hidden);
            }
        }
        let models: BTreeSet<&str> = sessions
            .iter()
            .map(|session| session.model.as_deref().unwrap_or_default())
            .collect();
        choose(ui, "model", &models, &mut look.model);
        let efforts: BTreeSet<&str> = sessions
            .iter()
            .map(|session| session.effort.as_deref().unwrap_or_default())
            .collect();
        choose(ui, "effort", &efforts, &mut look.effort);
        check(ui, &mut look.ci, t("network-ci"));
        if *look != Look::default() && ui.button(t("network-all")).clicked() {
            *look = Look::default();
        }
    }

    /// 選んだ物のパネル（右。狭い画面では、下）。読み直すを押したら `true`。
    /// `usage_view` は、token-usage-view の URL の頭（設定に無ければ無い）。
    pub fn beside(&self, ui: &mut Ui, usage_view: Option<&str>, follow: &mut Vec<Follow>) -> bool {
        let Some(pick) = &self.pick else {
            return false;
        };
        let graph = self.graph.data();
        let kept = self.applied.kept(graph);
        let around = Around {
            graph,
            href: &|pick: Option<&Pick>| kept.url(pick),
            usage_view,
            follow,
        };
        let size = ui.available_size();
        let id = "network-panel";
        let (panel, default) = if size.x < NARROW {
            (egui::Panel::bottom(id), size.y * 0.45)
        } else {
            (egui::Panel::right(id), PANEL.min(size.x * 0.5))
        };
        let most = if size.x < NARROW { size.y } else { size.x } * 0.7;
        // 下に透かしの余白を取る（右の欄の終わりの行が、窓の右下の透かしの下に入らないように）。
        let frame = crate::mark::roomy(egui::Frame::side_top_panel(ui.style()));
        let panel = panel
            .frame(frame)
            .resizable(true)
            .default_size(default)
            .size_range(180.0..=most);
        let shown = panel.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            self.panel.show(ui, pick, around)
        });
        shown.inner
    }

    /// 図。読み直すを押したら `true`。
    pub fn show(&mut self, ui: &mut Ui, cut: bool, calm: bool, follow: &mut Vec<Follow>) -> bool {
        let Self {
            graph,
            applied,
            pick,
            look,
            viewer,
            ..
        } = self;
        let kept = applied.kept(graph.data());
        let href = |pick: Option<&Pick>| kept.url(pick);
        let escape = ui.memory(|memory| memory.focused().is_none())
            && ui.input(|input| input.key_pressed(Key::Escape));
        if pick.is_some() && escape {
            follow.push(Follow::Go(href(None)));
        }
        remote(ui, graph, |ui, graph| {
            let pick = pick.as_ref().map(|pick| pick.settled(graph));
            head(ui, graph, viewer, cut);
            if graph.sessions.is_empty() {
                note(ui, t("network-empty"));
                return;
            }
            let shown = Shown {
                graph,
                look,
                pick: pick.as_ref(),
                calm,
                href: &href,
            };
            viewer.show(ui, &shown, follow);
        })
    }
}

/// 図の上の行: 数・期間・額・CI の記録・目を動かす釦。
fn head(ui: &mut Ui, graph: &Graph, viewer: &mut Viewer, cut: bool) {
    ui.horizontal_wrapped(|ui| {
        let all = Counts {
            lanes: graph.lanes.len(),
            sessions: graph.sessions.len(),
            edges: graph.edges.len(),
        };
        note(ui, total(all));
        // 期間を選んでいない時（直近 24 時間・選んだセッションから決まった期間）も、何を見ているかが分かるように。
        let Window { from, to } = graph.window;
        let as_of = t_with("as-of", [("at", clock::local(graph.as_of).into())]);
        note(
            ui,
            t_with(
                "network-window",
                [
                    ("from", clock::short(from).into()),
                    ("to", clock::short(to).into()),
                ],
            ),
        )
        .on_hover_text(as_of);
        if let Some(seen) = viewer.counts()
            && seen != all
        {
            note(ui, t_with("network-seen", [("counts", total(seen).into())]));
        }
        match &graph.cost {
            Section::Ready(cost) => {
                let total = dollars(cost.total);
                let from = clock::local(cost.window.from);
                let to = clock::local(cost.window.to);
                note(ui, t_with("network-cost", [("cost", total.into())])).on_hover_text(t_with(
                    "network-cost-window",
                    [("from", from.into()), ("to", to.into())],
                ));
            }
            Section::Failed(why) => warn(
                ui,
                t_with("network-cost-failed", [("why", text(why).into())]),
            ),
        }
        match &graph.ci {
            Some(section @ Section::Ready(ci)) => records(ui, ci, &health(section)),
            Some(section) => {
                warn(ui, health(section).text);
            }
            None => {
                note(ui, t("network-ci-unset"));
            }
        }
        if graph.unplaced > 0 {
            let count = graph.unplaced.into();
            note(ui, t_with("network-unplaced", [("count", count)]));
        }
        if graph.truncated {
            warn(ui, t("network-truncated"));
        }
        if cut {
            warn(ui, t("events-cut"));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let fly = if viewer.flying() {
                t("network-stop")
            } else {
                t("network-fly")
            };
            if ui.button(fly).clicked() {
                viewer.fly();
            }
            if ui.button(t("network-whole")).clicked() {
                viewer.whole();
            }
        });
    });
}

fn total(counts: Counts) -> String {
    t_with(
        "network-total",
        [
            ("lanes", counts.lanes.into()),
            ("sessions", counts.sessions.into()),
            ("edges", counts.edges.into()),
        ],
    )
}

fn warn(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).small().color(colors(ui).warn));
}

/// CI の記録が、どこまで在るか（重ねると、repo ごと）。
/// CI の記録の様子: 字と、良いか（良くない時は注意の色で出す）と、repo ごとの取れた所（重ねた時に出す）。時系列の欄と、
/// 現況の台座の 1 行（roster の t-kjxc。CEO が選んだ (a)）が、同じ判じと字を使う。
pub(crate) struct Health {
    pub text: String,
    pub fine: bool,
    pub repos: Vec<String>,
}

/// CI の記録の様子。読めない時は、読めない訳を字にする。
pub(crate) fn health(section: &Section<Ci>) -> Health {
    let ci = match section {
        Section::Ready(ci) => ci,
        Section::Failed(why) => {
            return Health {
                text: t_with("network-ci-unread", [("why", text(why).into())]),
                fine: false,
                repos: Vec::new(),
            };
        }
    };
    let until = ci.until.map(clock::short);
    let (state, fine) = match (ci.state, until) {
        (State::Stopped, Some(until)) => (
            t_with("network-ci-stopped", [("until", until.into())]),
            false,
        ),
        (State::Stopped, None) => (t("network-ci-never"), false),
        _ if ci.repos.is_empty() => (t("network-ci-no-repos"), true),
        (_, None) => (t("network-ci-partial"), false),
        (State::Waiting, Some(until)) => match ci.resumes.map(clock::short) {
            Some(resumes) => {
                let text = t_with(
                    "network-ci-resumes",
                    [("until", until.into()), ("resumes", resumes.into())],
                );
                (text, true)
            }
            None => (
                t_with("network-ci-waiting", [("until", until.into())]),
                true,
            ),
        },
        (State::Running, Some(until)) => {
            (t_with("network-ci-until", [("until", until.into())]), true)
        }
    };
    let repos = ci
        .repos
        .iter()
        .map(|repo| {
            let name = repo.name.as_str().into();
            match repo.until.map(clock::short) {
                Some(until) => t_with("network-ci-repo", [("name", name), ("until", until.into())]),
                None => t_with("network-ci-repo-none", [("name", name)]),
            }
        })
        .collect();
    Health {
        text: state,
        fine,
        repos,
    }
}

fn records(ui: &mut Ui, ci: &Ci, health: &Health) {
    let color = if health.fine {
        colors(ui).mute
    } else {
        colors(ui).warn
    };
    ui.label(RichText::new(&health.text).small().color(color))
        .on_hover_text(health.repos.join("\n"));
    if let Some(since) = ci.since.map(clock::short) {
        note(ui, t_with("network-ci-from", [("since", since.into())]));
    }
    let failing = ci.repos.iter().filter(|repo| repo.failures > 0);
    let failing: Vec<&str> = failing.map(|repo| repo.name.as_str()).collect();
    if !failing.is_empty() {
        let repos = failing.join("・");
        warn(ui, t_with("network-ci-failing", [("repos", repos.into())]));
    }
    if ci.truncated {
        warn(ui, t("network-ci-truncated"));
    }
}

/// 役割 1 つの、出す・隠すを替える行。色と形が、図の見方になる。
fn toggle(ui: &mut Ui, role: Role, count: usize, hidden: &mut BTreeSet<Role>) {
    let on = !hidden.contains(&role);
    let name = describe::role(role);
    let size = vec2(ui.available_width(), 20.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let label = name.clone();
    response
        .widget_info(|| WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, on, &label));
    if response.clicked() && !hidden.remove(&role) {
        hidden.insert(role);
    }
    let colors = colors(ui);
    let painter = ui.painter_at(rect);
    if response.hovered() {
        painter.rect_filled(rect, 3.0, colors.card);
    }
    let ground = Rect::from_center_size(rect.left_center() + vec2(11.0, 0.0), vec2(18.0, 18.0));
    painter.rect_filled(ground, 4.0, view::GROUND);
    let color = if on {
        role.color()
    } else {
        Color32::from_gray(70)
    };
    painter.add(icon(role, ground.shrink(4.0), color));
    let ink = if on { colors.fg } else { colors.mute };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let mut text = egui::text::LayoutJob::simple_singleline(name, font.clone(), ink);
    if !on {
        text.sections[0].format.strikethrough = Stroke::new(1.0, colors.mute);
    }
    let text = ui.fonts_mut(|fonts| fonts.layout_job(text));
    let height = text.size().y;
    painter.galley(rect.left_center() + vec2(28.0, -height / 2.0), text, ink);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let end = rect.right_center() - vec2(4.0, 0.0);
    let count = count.to_string();
    painter.text(end, egui::Align2::RIGHT_CENTER, count, small, colors.mute);
}

/// 役割の形を、真横から見た絵。
fn icon(role: Role, rect: Rect, color: Color32) -> Shape {
    let at = |x: f32, y: f32| rect.min + vec2(x, y) * rect.size();
    let polygon = |points: &[(f32, f32)]| {
        let points = points.iter().map(|(x, y)| at(*x, *y)).collect();
        Shape::convex_polygon(points, color, Stroke::NONE)
    };
    match role {
        Role::Director => polygon(&[
            (0.25, 0.02),
            (0.75, 0.02),
            (1.0, 0.38),
            (1.0, 0.5),
            (0.5, 1.0),
            (0.0, 0.5),
            (0.0, 0.38),
        ]),
        Role::Tpm => polygon(&[(0.05, 0.05), (0.95, 0.05), (0.95, 0.95), (0.05, 0.95)]),
        Role::SoftwareEngineer | Role::Unknown => {
            Shape::circle_filled(rect.center(), rect.width() / 2.0, color)
        }
        Role::StaffEngineer => polygon(&[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0)]),
        Role::TechLead => polygon(&[
            (0.0, 0.5),
            (0.25, 0.1),
            (0.75, 0.1),
            (1.0, 0.5),
            (0.75, 0.9),
            (0.25, 0.9),
        ]),
        Role::DevopsEngineer => polygon(&[(0.3, 0.0), (0.7, 0.0), (0.7, 1.0), (0.3, 1.0)]),
        Role::SustainingEngineer => {
            let bar = Rect::from_min_max(at(0.0, 0.25), at(1.0, 0.75));
            Shape::rect_filled(bar, bar.height() / 2.0, color)
        }
        Role::Auditor => polygon(&[(0.0, 0.0), (1.0, 0.0), (0.5, 1.0)]),
        // 正面から見た輪（塗らずに太い線で描き、中を空ける）。
        Role::ManagingEditor => {
            let width = rect.width() * 0.22;
            let radius = rect.width() / 2.0 - width / 2.0;
            Shape::circle_stroke(rect.center(), radius, Stroke::new(width, color))
        }
        Role::Human => polygon(&[(0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5)]),
    }
}

/// 値 1 つを選ぶ欄（`values` の空の字は「記録なし」）。
fn choose(ui: &mut Ui, name: &str, values: &BTreeSet<&str>, value: &mut Option<String>) {
    let label = |value: &str| {
        if value.is_empty() {
            t("network-no-record")
        } else {
            describe::model(value).to_owned()
        }
    };
    ui.horizontal(|ui| {
        let title = ui.label(RichText::new(name).small().color(colors(ui).mute));
        let shown = value.as_deref().map_or_else(|| t("filters-all"), label);
        let combo = ComboBox::from_id_salt(name)
            .selected_text(shown)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                ui.selectable_value(value, None, t("filters-all"));
                for one in values {
                    ui.selectable_value(value, Some((*one).to_owned()), label(one));
                }
            });
        combo.response.labelled_by(title.id);
    });
}

/// 図の見方（役割の形と色は、上の絞りの行に在る）。
fn keys(ui: &mut Ui) {
    let line = |ui: &mut Ui, color: Color32, dash: bool, text: String| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 14.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 3.0, view::GROUND);
            let ends = [
                pos2(rect.left() + 4.0, rect.center().y),
                pos2(rect.right() - 4.0, rect.center().y),
            ];
            let stroke = Stroke::new(2.0, color);
            if dash {
                painter.extend(Shape::dashed_line(&ends, stroke, 4.0, 3.0));
            } else {
                painter.line_segment(ends, stroke);
            }
            note(ui, text);
        });
    };
    line(ui, stage::LIVE, false, t("network-key-live"));
    line(
        ui,
        Role::SoftwareEngineer.color(),
        false,
        t("network-key-span"),
    );
    line(ui, Role::Tpm.color(), false, t("network-key-launched"));
    line(ui, stage::CONTINUED, true, t("network-key-continued"));
    line(ui, stage::CI_RUN, false, t("network-key-ci"));
    line(ui, stage::CI_LIVE, false, t("network-key-ci-live"));
    line(ui, stage::CI_WAIT, true, t("network-key-wait"));
    line(ui, stage::CI_FAILED, false, t("network-key-failed"));
    note(ui, t("network-key-ci-loose"));
    note(ui, t("network-key-coin"));
    note(ui, t("network-key-effort"));
    note(ui, t("network-key-hands"));
}
