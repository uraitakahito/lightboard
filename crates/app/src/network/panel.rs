//! 選んだ物のパネル: セッションか課題 1 つの中身と、ほかの画面への link。
use egui::{
    Align, Color32, Grid, Layout, Rect, Response, RichText, ScrollArea, Sense, Shape, Stroke,
    TextStyle, Ui, WidgetInfo, pos2, vec2,
};
use lightboard_core::clock::{local, short};
use lightboard_core::graph::Graph;
use lightboard_core::graph::lanes::fold as same;
use lightboard_core::graph::panel::{
    CompactWindow, Event, Family, Messages, Relative, SessionPanel, Setting, TaskPanel,
};
use lightboard_core::number::{count, dollars, kilo};
use lightboard_core::query;
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::section::Section;
use lightboard_core::usage::long::Line;
use lightboard_core::usage::summary::Peak;

use super::describe;
use super::icon;
use super::stage::{Pick, Role};
use crate::chart::ticks;
use crate::i18n::{t, t_with, text};
use crate::link::{Follow, link, link_as};
use crate::parts::{heading, note, remote};
use crate::remote::{Failure, Remote};
use crate::table::{Cell, Column, Table};
use crate::theme::colors;

const HOUR: i64 = 3_600_000;
/// 使用量の図の高さ。
const HEIGHT: f32 = 150.0;

#[derive(Default)]
pub struct Panel {
    pub session: Remote<SessionPanel>,
    pub task: Remote<TaskPanel>,
}

/// パネルを描く時に要る物。
pub struct Around<'a> {
    pub graph: Option<&'a Graph>,
    pub href: &'a dyn Fn(Option<&Pick>) -> String,
    pub follow: &'a mut Vec<Follow>,
}

impl Panel {
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        self.session.answered(id, answer);
        self.task.answered(id, answer);
    }

    /// `pick` のパネルの様子の名。
    pub fn state(&self, pick: Option<&Pick>) -> &'static str {
        match pick {
            Some(Pick::Session(_)) => self.session.state(),
            Some(Pick::Task(_)) => self.task.state(),
            None => "",
        }
    }

    /// 描く。読み直すを押したら `true`。
    pub fn show(&self, ui: &mut Ui, pick: &Pick, mut around: Around<'_>) -> bool {
        let scroll = ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(match pick {
                Pick::Session(id) => id,
                Pick::Task(key) => key,
            });
        let close = (around.href)(None);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                link(ui, &t("panel-close"), &close, around.follow);
            });
        });
        let shown = scroll.show(ui, |ui| match pick {
            Pick::Session(_) => remote(ui, &self.session, |ui, panel| {
                session(ui, panel, &mut around);
            }),
            Pick::Task(_) => remote(ui, &self.task, |ui, panel| {
                task(ui, panel, &mut around);
            }),
        });
        shown.inner
    }
}

/// 名と、役割の形。
fn title(ui: &mut Ui, role: Option<Role>, name: &str) {
    ui.horizontal(|ui| {
        if let Some(role) = role {
            mark(ui, role, 18.0);
        }
        ui.label(RichText::new(name).size(18.0));
    });
}

/// 役割の形と色。
fn mark(ui: &mut Ui, role: Role, size: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, super::view::GROUND);
    let shape = icon(role, rect.shrink(size * 0.2), role.color());
    ui.painter().add(shape);
    response.on_hover_text(describe::role(role));
}

/// セッションの役割: 図のセッションが在れば、図と同じ見分け（Director の印も見る）。無ければラベルの役割の名から。
fn role_of(around: &Around<'_>, id: &str, kind: &str, role: Option<&str>) -> Role {
    let graph = around.graph;
    let seen = graph.and_then(|graph| graph.sessions.iter().find(|s| s.id == id));
    seen.map_or_else(|| Role::named(kind, role), Role::of)
}

fn session(ui: &mut Ui, panel: &SessionPanel, around: &mut Around<'_>) {
    let labels = &panel.labels;
    let role = role_of(
        around,
        &panel.id,
        &panel.kind,
        labels.get("tpm.role").map(String::as_str),
    );
    title(ui, Some(role), &panel.name);
    ui.horizontal_wrapped(|ui| {
        note(ui, describe::role(role));
        state(ui, panel.present, panel.inferred);
        if let Some(kind) = &panel.presence {
            note(
                ui,
                t_with("panel-latest", [("event", happened(kind).into())]),
            );
        }
        if panel.skewed {
            let skewed = RichText::new(t("panel-skewed")).small();
            ui.label(skewed.color(colors(ui).warn))
                .on_hover_text(t("panel-skewed-about"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(key) = &panel.task {
            let href = (around.href)(Some(&Pick::Task(key.clone())));
            let name = t_with("panel-to-task", [("key", key.as_str().into())]);
            link(ui, &name, &href, around.follow);
        }
        if let Some(key) = &panel.key {
            let messages = |name: &str| {
                let pairs = [(name.to_owned(), key.clone())];
                query::url(&PageScreen::Messages.path(), &pairs)
            };
            if panel.on_axis {
                link(ui, &t("panel-sent"), &messages("from"), around.follow);
                link(ui, &t("panel-received"), &messages("to"), around.follow);
            } else {
                link(ui, &t("panel-messages"), &messages("key"), around.follow);
            }
        }
    });
    ui.add_space(4.0);
    facts(ui, "panel-facts", |ui| {
        let setting = panel.setting.as_ref();
        fact(ui, t("panel-setting"), setting.map(now));
        fact(ui, "CLI".to_owned(), panel.cli.clone());
        fact(ui, t("panel-entered"), panel.entered.map(local));
        if !panel.present {
            fact(ui, t("panel-exited"), panel.exited.map(local));
        }
        fact(ui, t("panel-registered"), Some(local(panel.registered)));
    });
    used(ui, panel, around);
    relatives(ui, &panel.family, around);
    if panel.settings.len() > 1 {
        let title = t_with("panel-settings", [("count", panel.settings.len().into())]);
        fold(ui, "settings", title, |ui| {
            settings(&panel.settings).show(ui, "panel-settings");
        });
    }
    let title = t_with("panel-events", [("count", panel.events.len().into())]);
    fold(ui, "events", title, |ui| {
        events(&panel.events).show(ui, "panel-events");
    });
    let title = t_with("panel-labels", [("count", labels.len().into())]);
    fold(ui, "labels", title, |ui| {
        facts(ui, "panel-labels", |ui| {
            for (name, value) in labels {
                fact(ui, name.clone(), Some(value.clone()));
            }
        });
    });
    fold(ui, "ids", t("panel-ids"), |ui| {
        facts(ui, "panel-ids", |ui| {
            fact(ui, "id".to_owned(), Some(panel.id.clone()));
            fact(ui, "issuer".to_owned(), Some(panel.issuer.clone()));
            for binding in &panel.bindings {
                let old = !binding.current;
                let mut name = binding.kind.clone();
                if binding.is_key {
                    name += &t("panel-id-key");
                }
                if old {
                    name += &t("panel-id-old");
                }
                let at = t_with("panel-received-at", [("at", local(binding.at).into())]);
                fact(ui, name, Some(binding.value.clone())).on_hover_text(at);
            }
        });
    });
    as_of(ui, panel.as_of);
}

fn task(ui: &mut Ui, panel: &TaskPanel, around: &mut Around<'_>) {
    title(ui, None, &panel.key);
    let lane = panel.lane.as_ref();
    ui.horizontal_wrapped(|ui| {
        if let Some(lane) = lane {
            let (text, color) = if lane.live {
                (t("network-present"), colors(ui).good)
            } else {
                (t("network-gone"), colors(ui).mute)
            };
            ui.label(RichText::new(text).small().color(color));
        }
        // 記録の無い課題の画面は、開いても空なので、link を出さない。
        if let Section::Ready(Some(messages)) = &panel.messages {
            let pairs = [("project".to_owned(), messages.project.clone())];
            let href = query::url(&PageScreen::Task(panel.key.clone()).path(), &pairs);
            link(ui, &t("panel-thread"), &href, around.follow);
        }
        let pairs = [("key".to_owned(), panel.key.clone())];
        let pages = query::url(&PageScreen::Pages.path(), &pairs);
        link(ui, &t("panel-pages"), &pages, around.follow);
    });
    if panel.truncated {
        warn(ui, t("network-truncated"));
    }
    ui.add_space(4.0);
    match lane {
        Some(lane) => facts(ui, "panel-facts", |ui| {
            fact(ui, t("panel-start"), Some(local(lane.start)));
            let end = (!lane.live).then(|| local(lane.end));
            fact(
                ui,
                t("panel-end"),
                end.or_else(|| Some(t("network-present"))),
            );
            let lanes = around.graph.map(|graph| graph.lanes.as_slice());
            let lane = lanes
                .unwrap_or_default()
                .iter()
                .find(|l| same(&l.key) == same(&panel.key));
            let cost = lane
                .filter(|lane| lane.cost > 0)
                .map(|lane| dollars(lane.cost));
            fact(ui, t("panel-cost"), cost);
        }),
        None => {
            note(ui, t("panel-no-lane"));
        }
    }
    heading(ui, t("panel-task-messages"));
    match &panel.messages {
        Section::Ready(Some(messages)) => self::messages(ui, messages),
        Section::Ready(None) => {
            note(ui, t("panel-no-messages"));
        }
        Section::Failed(why) => bad(ui, t_with("panel-unread", [("why", text(why).into())])),
    }
    if let Some(lane) = lane {
        heading(
            ui,
            t_with("panel-members", [("count", lane.sessions.len().into())]),
        );
        for member in &lane.sessions {
            ui.horizontal(|ui| {
                mark(
                    ui,
                    role_of(around, &member.id, "ai", member.role.as_deref()),
                    14.0,
                );
                let href = (around.href)(Some(&Pick::Session(member.id.clone())));
                link(ui, &member.name, &href, around.follow);
                state(ui, member.present, member.inferred);
            });
        }
    }
    as_of(ui, panel.as_of);
}

fn messages(ui: &mut Ui, messages: &Messages) {
    let number = |n: usize| Some(count(i64::try_from(n).unwrap_or(i64::MAX)));
    facts(ui, "panel-messages", |ui| {
        // 同じ Key が複数の project に在っても、数えるのは 1 つなので、どれを数えたかを書く。
        fact(ui, t("messages-project"), Some(messages.project.clone()));
        fact(ui, t("panel-count"), number(messages.count));
        fact(ui, t("panel-exchanges"), number(messages.exchanges));
        fact(ui, t("panel-waiting"), number(messages.waiting));
        fact(ui, t("panel-last"), Some(local(messages.last)));
    });
    if messages.partial {
        note(ui, t("panel-partial"));
    }
}

/// 居る・居ない。
fn state(ui: &mut Ui, present: bool, inferred: bool) {
    let colors = colors(ui);
    let (text, color) = match (present, inferred) {
        (true, _) => (t("network-present"), colors.good),
        (_, true) => (t("network-lost"), colors.warn),
        _ => (t("network-gone"), colors.mute),
    };
    ui.label(RichText::new(text).small().color(color));
}

fn as_of(ui: &mut Ui, at: i64) {
    ui.add_space(12.0);
    note(ui, t_with("as-of", [("at", local(at).into())]));
}

fn warn(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).small().color(colors(ui).warn));
}

fn bad(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).small().color(colors(ui).bad));
}

/// 名と値の並び。
fn facts(ui: &mut Ui, id: &str, show: impl FnOnce(&mut Ui)) {
    Grid::new(id)
        .num_columns(2)
        .spacing([12.0, 4.0])
        .show(ui, show);
}

fn fact(ui: &mut Ui, name: String, value: Option<String>) -> Response {
    ui.label(RichText::new(name).small().color(colors(ui).mute));
    let value = match value {
        Some(value) => ui.label(value),
        None => ui.label(RichText::new(t("no-record")).color(colors(ui).mute)),
    };
    ui.end_row();
    value
}

fn fold(ui: &mut Ui, id: &str, title: String, show: impl FnOnce(&mut Ui)) {
    ui.add_space(6.0);
    egui::CollapsingHeader::new(title)
        .id_salt(id)
        .show(ui, show);
}

fn setting(setting: &Setting) -> String {
    format!("{}・{}", describe::model(&setting.model), setting.effort)
}

/// 今の model と effort（指定か実際かと、受けた時刻も）。
fn now(now: &Setting) -> String {
    t_with(
        "panel-setting-now",
        [
            ("setting", setting(now).into()),
            ("source", source(now).into()),
            ("at", local(now.at).into()),
        ],
    )
}

fn source(setting: &Setting) -> String {
    match (setting.source.as_str(), setting.mismatch) {
        ("requested", _) => t("panel-requested"),
        (_, false) => t("panel-observed"),
        (_, true) => t("panel-mismatch"),
    }
}

fn settings(settings: &[Setting]) -> Table {
    let source = |setting: &Setting| Cell {
        about: setting.mismatch.then(|| t("panel-mismatch-about")),
        marked: setting.mismatch,
        ..Cell::new(source(setting))
    };
    let row = |one: &Setting| {
        vec![
            Cell {
                about: one.skewed.then(|| t("panel-skewed-about")),
                marked: one.skewed,
                ..Cell::new(local(one.at))
            },
            Cell::new(setting(one)),
            source(one),
        ]
    };
    Table {
        columns: vec![
            Column::text(t("panel-at")),
            Column::text(t("panel-setting")),
            Column::text(t("panel-source")),
        ],
        rows: settings.iter().rev().map(row).collect(),
        foot: Vec::new(),
    }
}

fn events(events: &[Event]) -> Table {
    let row = |event: &Event| {
        let tokens = event.tokens.map(shrunk);
        let parts = [&tokens, &event.reason, &event.source, &event.detail];
        let parts: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
        let sent = t_with("panel-sent-at", [("at", local(event.sent_at).into())]);
        vec![
            Cell {
                about: event.skewed.then_some(sent),
                marked: event.skewed,
                ..Cell::new(local(event.at))
            },
            Cell {
                about: Some(event.kind.clone()),
                ..Cell::new(happened(&event.kind))
            },
            Cell::quiet(parts.join("・")),
        ]
    };
    Table {
        columns: vec![
            Column::text(t("panel-at")),
            Column::text(t("panel-event")),
            Column::text(t("panel-detail")),
        ],
        // 新しい順。
        rows: events.iter().rev().map(row).collect(),
        foot: Vec::new(),
    }
}

/// 出来事の名（知らない種類は、その id のまま）。
fn happened(kind: &str) -> String {
    match kind {
        "entered" => t("event-entered"),
        "reentered" => t("event-reentered"),
        "forked" => t("event-forked"),
        "compacted" => t("event-compacted"),
        "cleared" => t("event-cleared"),
        "exited" => t("event-exited"),
        "closed" => t("event-closed"),
        "reported_in" => t("event-reported-in"),
        "model_unreadable" => t("event-model-unreadable"),
        "retracted" => t("event-retracted"),
        other => other.to_owned(),
    }
}

/// 要約の、前と後のトークン。
fn shrunk((before, after): (i64, i64)) -> String {
    format!("{} → {}", kilo(before), kilo(after))
}

/// 起こした向き。
const ARROW: &str = "→";

/// 起こした・継いだセッション。
fn relatives(ui: &mut Ui, family: &Section<Family>, around: &mut Around<'_>) {
    heading(ui, t("panel-family"));
    let family = match family {
        Section::Ready(family) => family,
        Section::Failed(why) => {
            return bad(ui, t_with("panel-unread", [("why", text(why).into())]));
        }
    };
    let handed_over = t("panel-handed");
    let mut row = |ui: &mut Ui, name: String, all: &[Relative], between: &str| {
        if all.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            note(ui, name);
            for (n, one) in all.iter().enumerate() {
                if n > 0 {
                    // 鎖の途中の、起こしたのでなく、後を継いだ所。
                    let handed = between == ARROW && all[n - 1].link == "continued";
                    let between = if handed { &handed_over } else { between };
                    ui.label(RichText::new(between).color(colors(ui).mute));
                }
                let name = RichText::new(one.name.as_ref().unwrap_or(&one.id));
                let href = (around.href)(Some(&Pick::Session(one.id.clone())));
                let name = name.color(colors(ui).accent);
                link_as(ui, name, &href, around.follow);
            }
        });
    };
    // 起こした人から順に。矢印は、起こした向き。
    row(ui, t("panel-ancestors"), &family.ancestors, ARROW);
    row(ui, t("panel-children"), &family.children, "・");
    row(ui, t("panel-before"), &family.before, "・");
    row(ui, t("panel-after"), &family.after, "・");
    let none = [
        &family.ancestors,
        &family.children,
        &family.before,
        &family.after,
    ];
    if none.iter().all(|all| all.is_empty()) {
        note(ui, t("panel-alone"));
    }
}

/// 直近の使用量: 額と、文脈の伸び（main の total input tokens）。
fn used(ui: &mut Ui, panel: &SessionPanel, around: &mut Around<'_>) {
    heading(ui, t("panel-usage"));
    let usage = match &panel.usage {
        Section::Ready(usage) => usage,
        Section::Failed(why) => {
            return bad(ui, t_with("panel-unread", [("why", text(why).into())]));
        }
    };
    let total = &usage.total;
    if total.sessions == 0 {
        note(ui, t("panel-no-usage"));
        return;
    }
    let mut spent = t_with(
        "panel-spent",
        [
            ("cost", dollars(total.cost).into()),
            ("requests", count(total.api_request_count).into()),
        ],
    );
    if total.helper_requests > 0 {
        spent += &t_with(
            "panel-helpers",
            [
                ("cost", dollars(total.helper_cost).into()),
                ("requests", count(total.helper_requests).into()),
            ],
        );
    }
    ui.label(spent);
    if usage.cut.is_some() {
        warn(ui, t("panel-usage-cut"));
    }
    if let Some(largest) = usage.peaks.iter().map(|peak| peak.tokens).max() {
        let largest = kilo(largest);
        ui.label(t_with("panel-largest", [("tokens", largest.into())]));
        let window = panel.compact_window();
        let long = &usage.long;
        let main = Chart {
            peaks: &usage.peaks,
            events: &panel.events,
            window,
            line: long.main_line.as_ref(),
            hours: &long.main_hours,
        };
        context(ui, &main);
        let keys = match window {
            Some(_) => t("panel-context-keys"),
            None => t("panel-context-keys-unwindowed"),
        };
        note(ui, keys);
        // subagent に境の在る model の行が在れば、その図も出す。
        if !long.helper.is_empty() {
            ui.label(t("panel-helper-context"));
            let helper = Chart {
                peaks: &long.helper,
                events: &[],
                window: None,
                line: long.helper_line.as_ref(),
                hours: &long.helper_hours,
            };
            context(ui, &helper);
        }
        if long.main_line.is_some() || long.helper_line.is_some() {
            note(ui, t("panel-long-keys"));
        }
    }
    note(ui, t("panel-usage-note"));
    let label = panel.key.iter();
    let label = label.map(|key| ("label".to_owned(), format!("tpm.key:{key}")));
    let pairs: Vec<_> = label.collect();
    let href = query::url(&PageScreen::Usage.path(), &pairs);
    link(ui, &t("panel-to-usage"), &href, around.follow);
}

/// 文脈の伸びの図に描く物。
#[derive(Clone, Copy)]
struct Chart<'a> {
    peaks: &'a [Peak],
    /// 要約の時刻を拾う出来事（subagent の図には無い）。
    events: &'a [Event],
    window: Option<CompactWindow>,
    /// 長い入力の割増の境。
    line: Option<&'a Line>,
    /// 割増のリクエストの在った時（時の初め）。
    hours: &'a [i64],
}

/// 文脈の伸びの図: 時ごとの、最大の total input tokens の段と、要約の起きた時刻と、自動の圧縮の窓・割増の境（在れば）。
fn context(ui: &mut Ui, chart: &Chart<'_>) {
    let Chart {
        peaks,
        events,
        window,
        line,
        hours,
    } = *chart;
    // 数の在る間だけを描く。離れた所の要約まで入れると、線が端に縮む。
    let (Some(first), Some(last)) = (peaks.first(), peaks.last()) else {
        return;
    };
    let (from, to) = (first.at, last.at + HOUR);
    let inside = |event: &&Event| event.kind == "compacted" && (from..=to).contains(&event.at);
    let squeezed: Vec<&Event> = events.iter().filter(inside).collect();
    let largest = peaks.iter().map(|peak| peak.tokens).max().unwrap_or(0);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    let about = t_with("panel-context-about", [("tokens", kilo(largest).into())]);
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Image, true, &about));
    let colors = colors(ui);
    let font = TextStyle::Small.resolve(ui.style());
    let painter = ui.painter_at(rect);
    let layout = |text: String| painter.layout_no_wrap(text, font.clone(), colors.mute);
    // 縦の目盛りは、窓の線を含める。
    // 縦の目盛りは、窓の線と割増の境の線を含める。
    let lines = window
        .map_or(0, |w| w.tokens)
        .max(line.map_or(0, |l| l.tokens));
    let (step, steps) = ticks(largest.max(lines) as f64);
    let labels: Vec<_> = (0..=steps)
        .map(|n| layout(kilo((step * f64::from(n)) as i64)))
        .collect();
    let gutter = labels.iter().map(|l| l.size().x).fold(0.0, f32::max) + 8.0;
    let area = Rect::from_min_max(rect.min + vec2(gutter, 8.0), rect.max - vec2(8.0, 20.0));
    let x = |at: i64| {
        area.left() + area.width() * ((at - from) as f64 / (to - from).max(1) as f64) as f32
    };
    let top = step * f64::from(steps);
    let y = |tokens: f64| area.bottom() - area.height() * (tokens / top) as f32;
    for (n, label) in labels.into_iter().enumerate() {
        let at = y(step * n as f64);
        let ink = if n == 0 { colors.mute } else { colors.line };
        painter.hline(area.x_range(), at, Stroke::new(1.0, ink));
        let corner = pos2(
            area.left() - 8.0 - label.size().x,
            at - label.size().y / 2.0,
        );
        painter.galley(corner, label, colors.mute);
    }
    let (start, end) = (layout(short(from)), layout(short(to)));
    painter.galley(pos2(area.left(), area.bottom() + 4.0), start, colors.mute);
    let corner = pos2(area.right() - end.size().x, area.bottom() + 4.0);
    painter.galley(corner, end, colors.mute);
    let dashed = |ends: [egui::Pos2; 2], color: Color32| {
        painter.extend(Shape::dashed_line(&ends, Stroke::new(1.0, color), 4.0, 3.0));
    };
    if let Some(window) = window {
        let limit = y(window.tokens as f64);
        // 赤の実線（同じ図の破線とは別の意味）。
        painter.hline(area.x_range(), limit, Stroke::new(1.5, colors.bad));
        // 渡していないセッションの窓は推しなので、名で分ける。
        let tokens = kilo(window.tokens);
        let name = if window.set {
            t_with("panel-context-window", [("tokens", tokens.into())])
        } else {
            t_with("panel-context-window-default", [("tokens", tokens.into())])
        };
        let name = painter.layout_no_wrap(name, font.clone(), colors.bad);
        // 線の上に入らなければ（線が図の上の端に在る時）、線の下に書く。
        let above = limit - name.size().y - 1.0;
        let top = if above < rect.top() {
            limit + 2.0
        } else {
            above
        };
        painter.galley(pos2(area.right() - name.size().x, top), name, colors.bad);
    }
    // 境の名は、段の線に隠れないよう、線の後に地を敷いて描く。
    let mut long_name = None;
    if let Some(line) = line {
        // 黄の破線（圧縮の窓の赤い実線とは、形と名でも分ける）。
        let at = y(line.tokens as f64);
        dashed([pos2(area.left(), at), pos2(area.right(), at)], colors.warn);
        let tokens = kilo(line.tokens);
        let name = match line.terms.as_str() {
            "usage-long-terms-haiku" => {
                t_with("panel-long-line-haiku", [("tokens", tokens.into())])
            }
            "usage-long-terms-astra" => {
                t_with("panel-long-line-astra", [("tokens", tokens.into())])
            }
            _ => t_with("panel-long-line-plain", [("tokens", tokens.into())]),
        };
        let name = painter.layout_no_wrap(name, font.clone(), colors.warn);
        let above = at - name.size().y - 1.0;
        let top = if above < rect.top() { at + 2.0 } else { above };
        long_name = Some((pos2(area.left() + 4.0, top), name));
    }
    // 記録の無い時では、線を切る。割増のリクエストの在った時は赤。
    for run in peaks.chunk_by(|a, b| a.at + HOUR == b.at) {
        let points = run.iter().flat_map(|peak| {
            let y = y(peak.tokens as f64);
            [pos2(x(peak.at), y), pos2(x(peak.at + HOUR), y)]
        });
        painter.line(points.collect(), Stroke::new(2.0, colors.cost));
        for peak in run.iter().filter(|peak| hours.contains(&peak.at)) {
            let y = y(peak.tokens as f64);
            let ends = [pos2(x(peak.at), y), pos2(x(peak.at + HOUR), y)];
            painter.line_segment(ends, Stroke::new(3.0, colors.bad));
        }
    }
    if let Some((at, name)) = long_name {
        let ground = egui::Rect::from_min_size(at, name.size()).expand(1.0);
        painter.rect_filled(ground, 2.0, ui.visuals().panel_fill);
        painter.galley(at, name, colors.warn);
    }
    for event in &squeezed {
        let x = x(event.at);
        dashed([pos2(x, area.top()), pos2(x, area.bottom())], colors.mute);
    }
    let Some(at) = response.hover_pos() else {
        return;
    };
    let near = |event: &&&Event| (x(event.at) - at.x).abs() < 4.0;
    let tip = if let Some(event) = squeezed.iter().find(near) {
        let tokens = event.tokens.map(shrunk).unwrap_or_default();
        Some([
            format!("{} {tokens}", happened(&event.kind)),
            local(event.at),
        ])
    } else {
        let inside = |peak: &&_| {
            let peak: &lightboard_core::usage::summary::Peak = peak;
            (x(peak.at)..=x(peak.at + HOUR)).contains(&at.x)
        };
        let peak = peaks.iter().find(inside);
        peak.map(|peak| [kilo(peak.tokens), short(peak.at)])
    };
    if let Some([value, head]) = tip {
        response.on_hover_ui_at_pointer(|ui| {
            ui.label(RichText::new(value).size(15.0));
            ui.label(RichText::new(head).small().color(colors.mute));
        });
    }
}
