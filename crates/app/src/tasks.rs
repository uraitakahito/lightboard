//! 課題の一覧: 今、誰の返事を待っているかでまとめ、待ちの長い物から並べる。右の列に、球の持ち手の移り変わりを、
//! どの課題も同じ時間の軸で並べる。
use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui::{
    CornerRadius, Id, Label, Margin, Rangef, RichText, Sense, Stroke, Ui, UiBuilder, WidgetInfo,
    vec2,
};
use lightboard_core::axis::Axis;
use lightboard_core::clock;
use lightboard_core::exchanges::Holder;
use lightboard_core::messages::{
    ASK_DIRECTOR, ASK_OTHER_TPM, DIRECTOR_NOTIFY, INSTRUCT, NOTIFY_OTHER_TPM, REPORT_DIRECTOR,
    is_to_other_tpm,
};
use lightboard_core::number::count;
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::{Screen as PageScreen, is_task_key};
use lightboard_core::tasks::{DAYS, DEFAULT_DAYS, Status, Task, Tasks, shared_head};

use crate::i18n::{lasted, t, t_with};
use crate::link::{Follow, act, choice, link, link_as};
use crate::list::List;
use crate::parts::{check, find, heading, marked, note, over, remote, side};
use crate::remote::Remote;
use crate::theme::colors;
use crate::tracks::{Track, Tracks, holder, ink, sums};

/// 覚える、外した project の名。
pub const HIDDEN: &str = "lightboard-hidden-projects";

/// 課題の一覧の状態。
#[derive(Default)]
pub struct Screen {
    pub tasks: Remote<Tasks>,
    /// 一覧から外した project（名指した時だけ出す）。
    hidden: BTreeSet<String>,
    view: View,
    /// 探す欄の字。
    typed: String,
    list: List,
    tracks: Tracks,
}

/// 様子の組（並べる順）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// この者の返事待ち。
    Waiting(Holder),
    Idle,
    Done,
}

impl Group {
    const ALL: [Self; 6] = [
        Self::Waiting(Holder::Pm),
        Self::Waiting(Holder::Staff),
        Self::Waiting(Holder::Tpm),
        Self::Waiting(Holder::Member),
        Self::Idle,
        Self::Done,
    ];

    fn of(status: &Status) -> Self {
        match status {
            Status::Waiting(waiting) => Self::Waiting(waiting.holder),
            Status::Idle => Self::Idle,
            Status::Done => Self::Done,
        }
    }

    /// URL に書く字。
    fn id(self) -> &'static str {
        match self {
            Self::Waiting(Holder::Pm) => "pm",
            Self::Waiting(Holder::Staff) => "staff",
            Self::Waiting(Holder::Tpm) => "tpm",
            Self::Waiting(Holder::Member) => "member",
            Self::Idle => "idle",
            Self::Done => "done",
        }
    }

    fn name(self) -> String {
        match self {
            Self::Waiting(who) => t_with("status-waiting", [("who", holder(who).into())]),
            Self::Idle => t("status-idle"),
            Self::Done => t("status-done"),
        }
    }
}

/// 様子の絞り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Only {
    /// 誰の返事でも、返事待ち。
    Waiting,
    Group(Group),
}

impl Only {
    fn read(text: &str) -> Option<Self> {
        if text == "waiting" {
            return Some(Self::Waiting);
        }
        // roster が利用者の呼び名を CEO・HUMAN に替えた後に書かれた URL も受ける（書くのは、まだ前の `pm`）。
        let text = if matches!(text, "ceo" | "human") {
            "pm"
        } else {
            text
        };
        let group = Group::ALL.into_iter().find(|group| group.id() == text)?;
        Some(Self::Group(group))
    }

    fn id(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Group(group) => group.id(),
        }
    }

    fn fits(self, group: Group) -> bool {
        match self {
            Self::Waiting => matches!(group, Group::Waiting(_)),
            Self::Group(only) => only == group,
        }
    }
}

/// 絞り（URL の引数）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct View {
    project: Option<String>,
    only: Option<Only>,
    days: i64,
}

impl Default for View {
    fn default() -> Self {
        Self {
            project: None,
            only: None,
            days: DEFAULT_DAYS,
        }
    }
}

impl View {
    /// 知らない引数と値は、無いのと同じ。`waiting=1` は callboard の物。
    fn read(query: &Pairs) -> Self {
        let get = |name| query::one(query, name).map(str::trim);
        let days = get("days").and_then(|days| days.parse().ok());
        let waiting = get("waiting").filter(|value| *value == "1");
        Self {
            project: get("project").filter(|p| !p.is_empty()).map(str::to_owned),
            only: get("status")
                .and_then(Only::read)
                .or(waiting.map(|_| Only::Waiting)),
            days: days
                .filter(|days| DAYS.contains(days))
                .unwrap_or(DEFAULT_DAYS),
        }
    }

    fn href(&self) -> String {
        let mut pairs = Pairs::new();
        let mut push = |name: &str, value: &str| pairs.push((name.to_owned(), value.to_owned()));
        if let Some(project) = &self.project {
            push("project", project);
        }
        if let Some(only) = self.only {
            push("status", only.id());
        }
        if self.days != DEFAULT_DAYS {
            push("days", &self.days.to_string());
        }
        query::url(&PageScreen::Tasks.path(), &pairs)
    }

    fn fits(&self, task: &Task, hidden: &BTreeSet<String>) -> bool {
        self.in_project(task, hidden) && self.in_status(task)
    }

    fn in_project(&self, task: &Task, hidden: &BTreeSet<String>) -> bool {
        match &self.project {
            Some(project) => *project == task.project,
            None => !hidden.contains(&task.project),
        }
    }

    fn in_status(&self, task: &Task) -> bool {
        let group = Group::of(&task.status);
        self.only.is_none_or(|only| only.fits(group))
    }
}

/// 一覧の行。
enum Row<'a> {
    Head(Group, usize),
    Task(&'a Task),
}

impl Row<'_> {
    fn id(&self) -> Id {
        match self {
            Self::Head(group, _) => Id::unique(("group", group.id())),
            Self::Task(task) => Id::unique((&task.project, &task.key)),
        }
    }
}

/// 組ごとに、見出しと課題を並べる。返事待ちは待ちの長い順、ほかは新しい順（答えの順）。
fn rows<'a>(tasks: &[&'a Task]) -> Vec<Row<'a>> {
    let mut rows = Vec::new();
    for group in Group::ALL {
        let own = tasks.iter().filter(|task| Group::of(&task.status) == group);
        let mut own: Vec<&Task> = own.copied().collect();
        if own.is_empty() {
            continue;
        }
        own.sort_by_key(|task| match task.status {
            Status::Waiting(waiting) => waiting.since,
            Status::Idle | Status::Done => 0,
        });
        rows.push(Row::Head(group, own.len()));
        rows.extend(own.into_iter().map(Row::Task));
    }
    rows
}

/// 名を並べる project（答えに在る物と、絞っている物）。左の列と行で、同じ頭を省く。
fn projects<'a>(tasks: &'a [Task], view: &'a View) -> Vec<&'a str> {
    let own = tasks.iter().map(|task| task.project.as_str());
    let mut projects: Vec<&str> = own.chain(view.project.as_deref()).collect();
    projects.sort_unstable();
    projects.dedup();
    projects
}

/// 課題のやりとりの URL。
fn thread(task: &Task) -> String {
    let pairs = [("project".to_owned(), task.project.clone())];
    query::url(&PageScreen::Task(task.key.clone()).path(), &pairs)
}

impl Screen {
    /// URL の引数が替わった。
    pub fn moved(&mut self, query: &Pairs) {
        let view = View::read(query);
        if view != self.view {
            self.view = view;
            self.list.to_top();
        }
    }

    /// 読む URL。project と様子は、画面の中で絞る（件数を、絞った後も出せるように）。
    pub fn url(&self) -> String {
        let pairs = [("days".to_owned(), self.view.days.to_string())];
        query::url("/api/tasks", &pairs)
    }

    /// 外した project の名。
    pub fn hidden(&self) -> &BTreeSet<String> {
        &self.hidden
    }

    /// 外した project を戻す。読めない値は、無いのと同じ。
    pub fn restore(&mut self, names: &str) {
        self.hidden = serde_json::from_str(names).unwrap_or_default();
    }

    /// 絞り込みの列: 様子と project。どちらの件数も、もう一方の絞りの内の数。外した project が替われば、覚える字を返す。
    pub fn filters(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) -> Option<String> {
        let mut switched = None;
        let tasks = self.tasks.data().map_or(&[][..], |data| &data.tasks);
        side(ui, "tasks-filters", |ui| {
            let counted = |only: Only| {
                let own = tasks
                    .iter()
                    .filter(|task| self.view.in_project(task, &self.hidden));
                own.filter(|task| only.fits(Group::of(&task.status)))
                    .count()
            };
            heading(ui, t("tasks-status"));
            let groups = Group::ALL.map(Only::Group);
            for only in [Only::Waiting].into_iter().chain(groups) {
                let name = match only {
                    Only::Waiting => t("tasks-waiting"),
                    Only::Group(group) => group.name(),
                };
                let selected = self.view.only == Some(only);
                let next = View {
                    only: (!selected).then_some(only),
                    ..self.view.clone()
                };
                let n = count(counted(only) as i64);
                choice(ui, &name, &name, &n, selected, &next.href(), follow);
            }
            let projects = projects(tasks, &self.view);
            let shared = shared_head(&projects);
            heading(ui, t("tasks-project"));
            for project in projects {
                let own = tasks.iter().filter(|task| task.project == project);
                let n = own.filter(|task| self.view.in_status(task)).count();
                let selected = self.view.project.as_deref() == Some(project);
                let next = View {
                    project: (!selected).then(|| project.to_owned()),
                    ..self.view.clone()
                };
                let n = count(n as i64);
                let name = project.strip_prefix(shared).unwrap_or(project);
                ui.horizontal(|ui| {
                    let mut listed = !self.hidden.contains(project);
                    let label = t_with("tasks-listed", [("project", project.into())]);
                    let check = check(ui, &mut listed, ()).on_hover_text(&label);
                    let enabled = ui.is_enabled();
                    check.widget_info(|| {
                        WidgetInfo::selected(Role::CheckBox, enabled, listed, &label)
                    });
                    if check.changed() {
                        switched = Some(project.to_owned());
                    }
                    choice(ui, name, project, &n, selected, &next.href(), follow);
                });
            }
        });
        let project = switched?;
        if !self.hidden.remove(&project) {
            self.hidden.insert(project);
        }
        self.list.to_top();
        serde_json::to_string(&self.hidden).ok()
    }

    /// 描く。読み直すなら `true`。
    pub fn show(&mut self, ui: &mut Ui, now: i64, cut: bool, follow: &mut Vec<Follow>) -> bool {
        let entered = self.toolbar(ui, follow);
        over(ui, None, cut);
        let Self {
            tasks,
            hidden,
            view,
            typed,
            list,
            tracks,
        } = self;
        let needle = typed.trim();
        remote(ui, tasks, |ui, data| {
            let found = |task: &&Task| {
                let kind = kind(&task.heading);
                let texts = [&task.key, &task.heading, &kind, &task.head];
                view.fits(task, hidden) && texts.iter().any(|text| text.contains(needle))
            };
            let shown: Vec<&Task> = data.tasks.iter().filter(found).collect();
            if entered {
                go(needle, &shown, follow);
            }
            if data.partial {
                let from = clock::short(data.from);
                note(ui, t_with("tasks-partial", [("from", from.into())]));
            }
            if shown.is_empty() {
                ui.label(RichText::new(t("tasks-empty")).color(colors(ui).mute));
                return;
            }
            let track = tracks.head(ui, Axis::new(data.from, now), now);
            let rows = rows(&shown);
            let ids: Vec<Id> = rows.iter().map(Row::id).collect();
            let projects = projects(&data.tasks, view);
            // project が 1 つだけなら、行ごとに書かない。
            let many = view.project.is_none() && projects.len() > 1;
            let table = Table {
                needle,
                now,
                track,
                project: many.then(|| shared_head(&projects)),
            };
            list.show(ui, "tasks", &ids, |ui, n| match rows[n] {
                Row::Head(group, n) => head(ui, group, n),
                Row::Task(task) => table.row(ui, task, follow),
            });
        })
    }

    /// project ごと外したので、今の一覧に出ていない課題の数。
    fn left_out(&self) -> usize {
        let tasks = self.tasks.data().map_or(&[][..], |data| &data.tasks);
        let out = |task: &&Task| self.view.project.is_none() && self.hidden.contains(&task.project);
        let own = tasks.iter().filter(out);
        own.filter(|task| self.view.in_status(task)).count()
    }

    /// 上の帯: 探す欄・期間・メッセージの一覧への link・外した課題の数。Enter を押したら `true`。
    fn toolbar(&mut self, ui: &mut Ui, follow: &mut Vec<Follow>) -> bool {
        let line = ui.horizontal_wrapped(|ui| {
            let entered = find(ui, "tasks-find", t("tasks-find"), &mut self.typed);
            for days in DAYS {
                let label = t_with("tasks-days", [("days", days.into())]);
                if ui.selectable_label(self.view.days == days, label).clicked() {
                    let view = View {
                        days,
                        ..self.view.clone()
                    };
                    follow.push(Follow::Go(view.href()));
                }
            }
            // いちばん長く待たせている物から消えるので、読んでいない所が在る事を書く。
            let outside = RichText::new(t("tasks-days-note")).small();
            ui.label(outside.color(colors(ui).mute));
            let messages = PageScreen::Messages.path();
            link(ui, &t("tasks-messages"), &messages, follow);
            // 外した事は覚え続ける。狭い画面では絞り込みの列が畳まれるので、ここにも出す。
            let out = self.left_out();
            if out > 0 {
                let out = t_with("tasks-left-out", [("count", count(out as i64).into())]);
                ui.label(RichText::new(out).small().color(colors(ui).mute));
            }
            entered
        });
        ui.add_space(4.0);
        line.inner
    }
}

/// 探す欄の Enter: 1 つに決まれば、その課題を開く。一覧に無くても、Key をそのまま打てば開ける（期間より古い課題）。
fn go(needle: &str, shown: &[&Task], follow: &mut Vec<Follow>) {
    let same = shown.iter().find(|task| task.key == needle);
    let href = match (same, shown) {
        (Some(task), _) | (None, [task]) => thread(task),
        // ただの語で、無い課題を開きに行かない（`EA-1`・`t-abcd` のように、Key には `-` が入る）。
        (None, []) if needle.contains('-') && is_task_key(needle) => {
            PageScreen::Task(needle.to_owned()).path()
        }
        _ => return,
    };
    follow.push(Follow::Go(href));
}

/// 今の様子の名。
pub fn status_name(status: &Status) -> String {
    Group::of(status).name()
}

/// 持ち手の色の点。
pub fn dot(ui: &mut Ui, who: Holder) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
    let color = ink(colors(ui), who);
    ui.painter().circle_filled(rect.center(), 5.0, color);
}

/// 見出しの名。知らない見出しは、書かれた字のまま。
pub fn kind(heading: &str) -> String {
    match heading {
        "brief" => t("kind-brief"),
        "dismiss" => t("kind-dismiss"),
        "ask-pm" | "ask-ceo" | "ask-human" => t("kind-ask-pm"),
        "ask-review" => t("kind-ask-review"),
        "ask-tpm" => t("kind-ask-tpm"),
        "ask-devops" => t("kind-ask-devops"),
        "ask-lead" => t("kind-ask-lead"),
        "done" => t("kind-done"),
        "end" => t("kind-end"),
        "review" => t("kind-review"),
        "answer" => t("kind-answer"),
        "notify" => t("kind-notify"),
        "merged" => t("kind-merged"),
        "doc-fix" => t("kind-doc-fix"),
        "incident" => t("kind-incident"),
        ASK_OTHER_TPM => t("kind-ask-other-tpm"),
        NOTIFY_OTHER_TPM => t("kind-notify-other-tpm"),
        ASK_DIRECTOR => t("kind-ask-director"),
        DIRECTOR_NOTIFY => t("kind-director-notify"),
        INSTRUCT => t("kind-instruct"),
        REPORT_DIRECTOR => t("kind-report-director"),
        "note" => t("kind-note"),
        "copy" => t("kind-copy"),
        other => other.to_owned(),
    }
}

/// 「送り手 → 受け手」と名を前に出す一覧の行（現況の今の流れ・まだ届いていないメッセージ・畳んだ見出し）の、種類の字。宛先は
/// 行の受け手で読むので、[`kind`] の字から宛先の名を外す（CEO の決め、t-nast confirm-9 の項目 1 の A）。名を出さない所（名札・
/// 左の板・課題とメッセージの画面）は [`kind`] のまま。
pub fn way_kind(heading: &str) -> String {
    match heading {
        "ask-pm" | "ask-ceo" | "ask-human" => t("way-ask-pm"),
        "ask-tpm" | "ask-lead" => t("way-ask-tpm"),
        "ask-devops" | ASK_DIRECTOR | ASK_OTHER_TPM => t("way-ask"),
        DIRECTOR_NOTIFY | REPORT_DIRECTOR => t("way-answer-or-notice"),
        INSTRUCT => t("way-instruct"),
        NOTIFY_OTHER_TPM => t("kind-notify"),
        other => kind(other),
    }
}

/// 現況の飛ぶ光の札の字。送りの種類だけを英語で言い、宛先の名を書かない（宛先は尾の行き先で読む。日本語の画面でも英語。
/// CEO の決め、t-nast confirm-6）。一覧の字は [`kind`] のまま。知らない見出しは、書かれた字のまま。
pub fn comet(heading: &str) -> String {
    match heading {
        "ask-pm" | "ask-ceo" | "ask-human" | "ask-tpm" | "ask-devops" | "ask-lead"
        | ASK_OTHER_TPM | ASK_DIRECTOR => t("comet-ask"),
        DIRECTOR_NOTIFY | REPORT_DIRECTOR => t("comet-answer-or-notice"),
        INSTRUCT => t("comet-instruction"),
        "notify" | NOTIFY_OTHER_TPM => t("comet-notice"),
        "brief" => t("comet-brief"),
        "dismiss" => t("comet-dismiss"),
        "ask-review" => t("comet-ask-review"),
        "done" => t("comet-done"),
        "end" => t("comet-end"),
        "review" => t("comet-review"),
        "answer" => t("comet-answer"),
        "merged" => t("comet-merged"),
        "doc-fix" => t("comet-doc-fix"),
        "incident" => t("comet-incident"),
        "note" => t("comet-note"),
        "copy" => t("comet-copy"),
        other => other.to_owned(),
    }
}

/// 送り手と受け手の名。ほかの project の TPM メンバーへ送った物は、記録ではどちらも `tpm` なので、記録の project の TPM から、ほかの
/// project の TPM へと書く（宛先の project は、記録に無い）。Director との見出しは、Director の側を「Director」と書く（上へ送る
/// 物は受け手、下へ送る物は送り手）。`shared` は、project の名から省く頭。
pub fn way(heading: &str, project: &str, from: &str, to: &str, shared: &str) -> [String; 2] {
    if !is_to_other_tpm(heading) {
        return [from.to_owned(), to.to_owned()];
    }
    let project = project.strip_prefix(shared).unwrap_or(project);
    let tpm = t_with("way-tpm-of", [("project", project.to_owned().into())]);
    match heading {
        ASK_DIRECTOR | REPORT_DIRECTOR => [tpm, t("way-director")],
        INSTRUCT | DIRECTOR_NOTIFY => [t("way-director"), t("way-other-tpm")],
        _ => [tpm, t("way-other-tpm")],
    }
}

/// 組の見出し。
fn head(ui: &mut Ui, group: Group, n: usize) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if let Group::Waiting(who) = group {
            dot(ui, who);
        }
        ui.label(RichText::new(group.name()).size(16.0));
        let n = count(n as i64);
        ui.label(RichText::new(n).color(colors(ui).mute));
    });
    ui.add_space(2.0);
}

/// 行を描く時に、どの行も使う物。
struct Table<'a> {
    needle: &'a str,
    now: i64,
    track: Option<Track>,
    /// project の名を書くなら、省く頭。
    project: Option<&'a str>,
}

impl Table<'_> {
    /// 課題 1 つ。行のどこを押しても、やりとりを開く。
    fn row(&self, ui: &mut Ui, task: &Task, follow: &mut Vec<Follow>) {
        let colors = colors(ui);
        let sense = UiBuilder::new().sense(Sense::click());
        let row = ui.scope_builder(sense, |ui| {
            let around = ui.max_rect();
            if ui.response().contains_pointer() {
                let rect = ui.response().rect;
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(4), colors.card);
            }
            // 字を選ぶ手より、行を押す手を先にする。
            ui.style_mut().interaction.selectable_labels = false;
            let margin = Margin::symmetric(10, 7);
            let inside = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                let right = self
                    .track
                    .map_or(around.right(), |track| track.x.min - 16.0);
                ui.set_max_width(right - ui.max_rect().left());
                self.text(ui, task, follow);
            });
            let rect = inside.response.rect;
            ui.expand_to_include_x(around.right());
            if let Some(track) = &self.track {
                let y = Rangef::point(rect.center().y).expand(6.0);
                track.ball(ui, y, &task.ball);
            }
            let line = Stroke::new(1.0, colors.line);
            ui.painter().hline(around.x_range(), rect.bottom(), line);
        });
        act(&row.response, &thread(task), follow);
    }

    fn text(&self, ui: &mut Ui, task: &Task, follow: &mut Vec<Follow>) {
        let colors = colors(ui);
        let small = |text: String| RichText::new(text).small().color(colors.mute);
        ui.horizontal(|ui| {
            let key = marked(ui, &task.key, self.needle, colors.accent);
            link_as(ui, key, &thread(task), follow);
            if let Some(shared) = self.project {
                let name = task.project.strip_prefix(shared).unwrap_or(&task.project);
                ui.label(small(name.to_owned()))
                    .on_hover_text(&task.project);
            }
            if let Status::Waiting(waiting) = task.status {
                let since = lasted(self.now - waiting.since);

                ui.label(since).on_hover_text(clock::local(waiting.since));
                if waiting.count > 1 {
                    let others = count(waiting.count as i64 - 1);
                    ui.label(small(t_with("tasks-others", [("count", others.into())])));
                }
            }
            let n = count(task.count as i64);
            let n = t_with("tasks-count", [("count", n.into())]);
            let last = clock::short(task.last);
            let times = ui.label(small(format!("{n} ・ {last}")));
            times.on_hover_ui(|ui| {
                let span = [task.first, task.last].map(clock::local);
                ui.label(span.join(" – "));
                for (who, lasted) in sums(&task.ball, self.now) {
                    ui.label(format!("{}: {lasted}", holder(who)));
                }
            });
        });
        ui.horizontal(|ui| {
            let kind = RichText::new(kind(&task.heading)).strong().small();
            ui.label(kind).on_hover_text(&task.heading);
            let head = marked(ui, &task.head, self.needle, colors.mute);
            ui.add(Label::new(head).truncate());
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    #[test]
    fn 光の札は日英とも同じ英語で_宛先の名を書かない() {
        let headings = [
            ("ask-human", "Ask"),
            ("ask-ceo", "Ask"),
            ("ask-pm", "Ask"),
            ("ask-tpm", "Ask"),
            ("ask-devops", "Ask"),
            ("ask-lead", "Ask"),
            (ASK_OTHER_TPM, "Ask"),
            (ASK_DIRECTOR, "Ask"),
            (DIRECTOR_NOTIFY, "Answer or notice"),
            (REPORT_DIRECTOR, "Answer or notice"),
            (INSTRUCT, "Instruction"),
            ("notify", "Notice"),
            (NOTIFY_OTHER_TPM, "Notice"),
            ("brief", "Brief"),
            ("dismiss", "Wrap-up"),
            ("ask-review", "Ask for review"),
            ("done", "Result"),
            ("end", "Wrapped up"),
            ("review", "Verdict"),
            ("answer", "Answer"),
            ("merged", "Merged"),
            ("doc-fix", "Doc fix"),
            ("incident", "Incident"),
            ("note", "Note"),
            ("copy", "Copy"),
        ];
        for lang in [Lang::Ja, Lang::En] {
            crate::i18n::set(lang);
            for (heading, label) in headings {
                let got = comet(heading);
                assert_eq!(got, label, "{heading}");
                for name in ["Director", "TPM", "DevOps", "HUMAN", "CEO", "Tech Lead"] {
                    assert!(!got.contains(name), "{heading}: {got}");
                }
            }
            // 一覧の字は替えない。
            assert_ne!(kind(ASK_DIRECTOR), comet(ASK_DIRECTOR));
            assert_eq!(comet("unknown-heading"), "unknown-heading");
        }
    }

    #[test]
    fn 送り手と受け手を出す行の種類は宛先の名を外し_note_と_copy_は画面の言葉() {
        crate::i18n::set(Lang::Ja);
        let ja = [
            ("ask-human", "確認"),
            ("ask-ceo", "確認"),
            ("ask-tpm", "相談"),
            ("ask-lead", "相談"),
            ("ask-devops", "頼み"),
            (ASK_DIRECTOR, "頼み"),
            (ASK_OTHER_TPM, "頼み"),
            (DIRECTOR_NOTIFY, "答え・知らせ"),
            (REPORT_DIRECTOR, "答え・知らせ"),
            (INSTRUCT, "指示"),
            (NOTIFY_OTHER_TPM, "知らせ"),
            ("ask-review", "レビュー依頼"),
            ("brief", "依頼書"),
            ("note", "一言"),
            ("copy", "写し"),
        ];
        for (heading, label) in ja {
            let got = way_kind(heading);
            assert_eq!(got, label, "{heading}");
            for name in ["Director", "TPM", "DevOps", "HUMAN", "CEO", "Tech Lead"] {
                assert!(!got.contains(name), "{heading}: {got}");
            }
        }
        // 名を出さない所の字（名札・左の板・課題の画面）は、宛先の名を持ったまま。
        assert_eq!(kind("ask-human"), "HUMAN に確認");
        assert_eq!(kind("ask-ceo"), "HUMAN に確認");
        assert_eq!(kind("note"), "一言");
        assert_eq!(kind("copy"), "写し");
        crate::i18n::set(Lang::En);
        assert_eq!(way_kind("ask-devops"), "Ask");
        assert_eq!(way_kind(DIRECTOR_NOTIFY), "Answer or notice");
        assert_eq!(kind("note"), "Note");
        assert_eq!(kind("copy"), "Copy");
        assert_eq!(kind("ask-devops"), "Ask DevOps");
    }
}
