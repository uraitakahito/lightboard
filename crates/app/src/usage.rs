//! 使用量の画面: セッションごとの、トークンの数と額。全体・model と役割の行列・役割ごと・課題ごとの表。
use egui::{
    Align, ComboBox, Id, Key, Label, Layout, PopupCloseBehavior, RichText, ScrollArea, Sense,
    TextEdit, TextStyle, TextWrapMode, Ui, UiBuilder, Vec2, WidgetInfo, WidgetText, vec2,
};
use lightboard_core::clock;
use lightboard_core::number::{count, dollars, kilo, per_request, percent};
use lightboard_core::period::{DEFAULT_DAYS, Window};
use lightboard_core::query::{self, Pairs};
use lightboard_core::screen::Screen as PageScreen;
use lightboard_core::usage::labels::{Choice, Choices, Picked, pick};
use lightboard_core::usage::long::Long;
use lightboard_core::usage::summary::{
    BUCKET_WIDTH, Cell as Amount, Clis, Effort, HEAT, Matrix, MatrixRow, Role, Span, Subject,
    Summary, Total, heat, span_hours, spans,
};
use lightboard_core::usage::{CANDIDATE_LIMIT, Cut, Efforts, Tables, Usage};

use crate::chart::{Line, Point};
use crate::i18n::{t, t_with};
use crate::link::{Follow, link};
use crate::parts::{heading, legend, note, section, side, span};
use crate::period::{self, Period};
use crate::remote::{Failure, Remote};
use crate::table::{Cell, Column, Table};
use crate::theme::colors;

/// 候補がこれより多ければ、名で絞る欄を出す。
const SEARCHABLE: usize = 10;

/// 使用量の画面の状態。
#[derive(Default)]
pub struct Screen {
    pub usage: Remote<Usage>,
    /// 欄に出している（打ちかけの）絞り。
    form: Form,
    /// 今の URL の絞り。
    applied: Form,
    /// いちばん新しい候補。絞りを替えて読み直している間も、選べるように残す。
    choices: Choices,
    /// いちばん新しい答えの、行に出てきた CLI。
    clis: Clis,
}

/// 絞り。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Form {
    /// 役割と課題のラベル（`鍵:値`。「すべて」なら無い）と、ほかのラベル。
    picked: Picked,
    /// CLI の名（「すべて」なら無い）。
    cli: Option<String>,
    period: Period,
}

impl Form {
    fn read(query: &Pairs) -> Self {
        let labels: Vec<String> = query::all(query, "label").map(str::to_owned).collect();
        Self {
            picked: pick(&labels),
            cli: query::one(query, "cli").map(str::to_owned),
            period: Period::read(query::one(query, "from"), query::one(query, "to")),
        }
    }

    /// この絞りの、画面の URL。
    fn url(&self) -> String {
        let Picked {
            role,
            subject,
            others,
        } = &self.picked;
        let labels = role.iter().chain(subject).chain(others);
        let mut pairs: Pairs = labels
            .map(|label| label.trim())
            .filter(|label| !label.is_empty())
            .map(|label| ("label".to_owned(), label.to_owned()))
            .collect();
        pairs.extend(self.cli.iter().map(|cli| ("cli".to_owned(), cli.clone())));
        self.period.write(&mut pairs);
        query::url(&PageScreen::Usage.path(), &pairs)
    }
}

impl Screen {
    /// URL の引数が替わった。
    pub fn moved(&mut self, query: &Pairs) {
        self.applied = Form::read(query);
        self.form = self.applied.clone();
    }

    /// 読みの答えを受ける。
    pub fn answered(&mut self, id: u64, answer: &Result<Vec<u8>, Failure>) {
        self.usage.answered(id, answer);
        if let Some(usage) = self.usage.data() {
            self.clis = usage.clis.clone();
            // 候補を引けなかった答えの候補は、空。
            if usage.efforts != Efforts::Unread {
                self.choices = usage.choices.clone();
            }
        }
    }

    /// 絞り込みの列（狭い画面では、畳んで上に置く）。
    pub fn filters(&mut self, ui: &mut Ui, now: i64, follow: &mut Vec<Follow>) {
        side(ui, "usage-filters", |ui| self.form(ui, now, follow));
    }

    fn form(&mut self, ui: &mut Ui, now: i64, follow: &mut Vec<Follow>) {
        let mut choices = self.choices.clone();
        choices.keep(&self.form.picked);
        let picked = &mut self.form.picked;
        let mut submit = select(ui, t("usage-role"), &mut picked.role, &choices.roles);
        submit |= select(
            ui,
            t("usage-subject"),
            &mut picked.subject,
            &choices.subjects,
        );
        let mut clis = self.clis.known.clone();
        if let Some(cli) = &self.form.cli
            && !clis.iter().any(|choice| &choice.value == cli)
        {
            clis.push(Choice {
                value: cli.clone(),
                name: cli.clone(),
                sessions: None,
            });
        }
        submit |= select(ui, t("usage-cli"), &mut self.form.cli, &clis);
        if self.clis.unknown > 0 {
            let rows = sessions(self.clis.unknown);
            note(ui, t_with("usage-cli-unknown", [("rows", rows.into())]));
        }
        submit |= others(ui, &mut picked.others, &choices.others);
        submit |= self.form.period.ui(ui, now);
        period::quick(
            ui,
            now,
            |period| {
                let form = Form {
                    period: period.clone(),
                    ..self.applied.clone()
                };
                form.url()
            },
            follow,
        );
        ui.horizontal_wrapped(|ui| {
            submit |= ui.button(t("filters-apply")).clicked();
            link(ui, &t("filters-clear"), &Form::default().url(), follow);
        });
        if submit {
            follow.push(Follow::Go(self.form.url()));
        }
    }
}

/// 名の付いた、選ぶ欄。替えたら `true`。
fn select(ui: &mut Ui, name: String, value: &mut Option<String>, choices: &[Choice]) -> bool {
    let before = value.clone();
    let label = ui.label(RichText::new(&name).small().color(colors(ui).mute));
    let shown = choices
        .iter()
        .find(|choice| Some(&choice.value) == value.as_ref())
        .map_or_else(|| t("filters-all"), |choice| choice.name.clone());
    // 絞る字は、開いている間だけ持つ。
    let needle_id = ui.scope_id().with((&name, "needle"));
    let combo = ComboBox::from_id_salt(name)
        .selected_text(shown)
        .width(ui.available_width())
        .truncate()
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let needle = if choices.len() > SEARCHABLE {
                needle(ui, needle_id)
            } else {
                String::new()
            };
            let mut chosen = false;
            if needle.is_empty() {
                let all = ui.selectable_value(value, None, t("filters-all"));
                chosen |= all.clicked();
            }
            for choice in choices {
                if choice.name.to_lowercase().contains(&needle) {
                    let text = choice_text(choice, &choice.name);
                    let one = ui.selectable_value(value, Some(choice.value.clone()), text);
                    chosen |= one.clicked();
                }
            }
            // 今の値をもう 1 度選んだ時も閉じる。
            if chosen {
                ui.close();
            }
        });
    if combo.inner.is_none() {
        ui.data_mut(|data| data.remove::<String>(needle_id));
    }
    combo.response.labelled_by(label.id);
    *value != before
}

/// 候補を名で絞る欄。開いた時に、すぐ打てるようにする。返すのは、小文字にした字。
fn needle(ui: &mut Ui, id: Id) -> String {
    let before = ui.data(|data| data.get_temp::<String>(id));
    let opened = before.is_none();
    let mut text = before.unwrap_or_default();
    let edit = TextEdit::singleline(&mut text)
        .hint_text(t("filters-search"))
        .desired_width(f32::INFINITY);
    let edit = ui.add(edit);
    edit.widget_info(|| {
        WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, t("filters-search"))
    });
    if opened {
        edit.request_focus();
    }
    let needle = text.trim().to_lowercase();
    ui.data_mut(|data| data.insert_temp(id, text));
    needle
}

/// 候補の字（`name` と、セッションの数）。
fn choice_text(choice: &Choice, name: &str) -> String {
    let Some(sessions) = choice.sessions else {
        return name.to_owned();
    };
    let n = i64::try_from(sessions).unwrap_or(i64::MAX);
    t_with(
        "filters-choice",
        [("name", name.into()), ("count", n.into())],
    )
}

/// 「ほかのラベル」の欄（今の値と、空の欄 1 つ）。Enter を押すか、候補を選んだら `true`。
fn others(ui: &mut Ui, values: &mut Vec<String>, choices: &[Choice]) -> bool {
    let mut submit = false;
    // 打っている間に欄を詰めると、入力の先が隣の欄に移るので、どの欄も打っていない時に詰める。
    let base = ui.scope_id().with("others");
    let focused = ui.memory(|memory| memory.focused());
    if !(0..values.len()).any(|n| focused == Some(base.with(n))) {
        values.retain(|value| !value.is_empty());
    }
    if values.last().is_none_or(|value| !value.is_empty()) {
        values.push(String::new());
    }
    let label = ui.label(
        RichText::new(t("filters-other"))
            .small()
            .color(colors(ui).mute),
    );
    for (n, value) in values.iter_mut().enumerate() {
        let edit = TextEdit::singleline(value)
            .id(base.with(n))
            .hint_text("tpm.key:EA-1")
            .desired_width(f32::INFINITY);
        let edit = ui.add(edit).labelled_by(label.id);
        submit |= edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    }
    if !choices.is_empty() {
        ui.menu_button(t("filters-other-choices"), |ui| {
            ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                for choice in choices {
                    if ui.button(choice_text(choice, &choice.value)).clicked() {
                        values.push(choice.value.clone());
                        submit = true;
                        ui.close();
                    }
                }
            });
        });
    }
    submit
}

/// 数を出す。
pub fn show(ui: &mut Ui, usage: &Usage) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        window(ui, usage);
        if let Some(cut) = usage.cut {
            let read = count(i64::try_from(usage.read).unwrap_or(i64::MAX));
            let why = match cut {
                Cut::Rows => t_with("usage-cut-rows", [("read", read.into())]),
                Cut::Time => t_with("usage-cut-time", [("read", read.into())]),
            };
            ui.label(RichText::new(why).color(colors(ui).bad));
        }
        match &usage.tables {
            Some(tables) => sections(ui, tables, usage),
            None => {
                ui.label(RichText::new(t("usage-empty")).color(colors(ui).mute));
            }
        }
        let as_of = clock::local(usage.as_of);
        note(ui, t_with("as-of", [("at", as_of.into())])).on_hover_text(clock::iso(usage.as_of));
    });
}

/// 集めた期間。
fn window(ui: &mut Ui, usage: &Usage) {
    let (from, to) = (usage.window.from, usage.window.to);
    let mut text = t_with(
        "usage-window",
        [
            ("from", clock::local(from).into()),
            ("to", clock::local(to).into()),
        ],
    );
    if usage.defaulted {
        text += &t_with("usage-window-defaulted", [("days", DEFAULT_DAYS.into())]);
    }
    span(ui, text, from, to);
}

fn sections(ui: &mut Ui, tables: &Tables, usage: &Usage) {
    let Summary {
        total,
        roles,
        subjects,
        long,
    } = &tables.summary;
    heading(ui, t("usage-total"));
    facts(ui, total);
    note(ui, t("usage-total-note"));
    trend(ui, usage.window, &spans(usage.window, &tables.hours));

    section(ui, "models", t("usage-models"), &matrix(ui, &tables.matrix));
    match usage.efforts {
        Efforts::All => {}
        Efforts::Partial => {
            let sessions = count(CANDIDATE_LIMIT.into());
            note(
                ui,
                t_with("usage-effort-partial", [("sessions", sessions.into())]),
            );
        }
        Efforts::Unread => {
            note(ui, t("usage-effort-unread"));
        }
    }
    keys(ui);
    note(ui, t("usage-note-models"));
    note(ui, t("usage-note-effort"));
    note(ui, t("usage-note-helper-model"));

    let efforts = by_effort(&tables.efforts, total.cost);
    section(ui, "efforts", t("usage-efforts"), &efforts);
    note(ui, t("usage-note-efforts"));

    section(ui, "roles", t("usage-roles"), &by_role(roles, total.cost));
    section(ui, "contexts", t("usage-contexts"), &contexts(roles));
    note(ui, t("usage-note-context"));
    let width = kilo(BUCKET_WIDTH);
    note(ui, t_with("usage-note-bands", [("width", width.into())]));
    section(ui, "subjects", t("usage-subjects"), &by_subject(subjects));
    note(ui, t("usage-note-cost"));
    note(ui, t("usage-note-groups"));
    note(ui, t("usage-note-delay"));
    long_input(ui, long);
}

/// 「境と倍」の字（鍵は core の表が決める。表に無い model は、境だけ）。
fn terms(key: &str, threshold: i64) -> String {
    match key {
        "usage-long-terms-haiku" => t("usage-long-terms-haiku"),
        "usage-long-terms-astra" => t("usage-long-terms-astra"),
        _ => t_with(
            "usage-long-terms-plain",
            [("tokens", kilo(threshold).into())],
        ),
    }
}

/// 長い入力の割増: model ごとの境を越えたリクエストと、余分に払った所。
fn long_input(ui: &mut Ui, long: &Long) {
    heading(ui, t("usage-long"));
    note(ui, t("usage-long-about"));
    if long.models.is_empty() {
        note(ui, t("usage-long-empty"));
    } else {
        let models = Table {
            columns: vec![
                Column::text(t("usage-long-model")),
                Column::text(t("usage-long-terms")),
                Column::number(t("usage-all-requests")),
                Column::number(t("usage-long-over")),
                Column::number(t("usage-long-share")),
                Column::number(t("usage-long-extra")),
                Column::number(t("usage-peak")),
            ],
            rows: long
                .models
                .iter()
                .map(|model| {
                    let mut over = count(model.over);
                    if model.straddle > 0 {
                        let more = t_with(
                            "usage-long-straddle",
                            [("count", count(model.straddle).into())],
                        );
                        over = format!("{over}（{more}）");
                    }
                    let mut peak = kilo(model.peak);
                    if let Some(left) = model.near() {
                        let near = t_with("usage-long-near", [("tokens", kilo(left).into())]);
                        peak = format!("{peak}（{near}）");
                    }
                    vec![
                        Cell::new(model.model.clone()),
                        Cell::new(terms(&model.terms, model.threshold)),
                        Cell::new(count(model.requests)),
                        Cell::new(over),
                        Cell::maybe(percent(model.over, model.requests)),
                        // 出せない余分は、余分に払った所の表と同じ「—」（記録が無いのでなく、記録から出せない）。
                        model.extra.map_or_else(
                            || Cell::quiet("—".to_owned()),
                            |extra| {
                                let extra = dollars(extra);
                                Cell::new(if model.extra_partial {
                                    t_with("usage-long-partial", [("extra", extra.into())])
                                } else {
                                    extra
                                })
                            },
                        ),
                        Cell::new(peak),
                    ]
                })
                .collect(),
            foot: Vec::new(),
        };
        section(ui, "long-models", t("usage-long-models"), &models);
        let payers = long.payers.iter().map(|payer| {
            let agent = payer.agent.clone().unwrap_or_else(|| t("usage-long-main"));
            let role = payer.name.clone().unwrap_or_else(|| t("usage-no-name"));
            (format!("{agent} @ {role}"), payer)
        });
        let rest = long.rest.iter().map(|payer| (t("usage-long-rest"), payer));
        let subjects = long.subjects.iter().map(|payer| {
            let name = payer.name.clone().unwrap_or_else(|| t("usage-no-name"));
            (t_with("usage-long-subject", [("name", name.into())]), payer)
        });
        let plain = long.plain.iter().map(|payer| {
            let role = payer.name.clone().unwrap_or_else(|| t("usage-no-name"));
            let cli = payer.cli.clone().unwrap_or_else(|| "?".to_owned());
            (format!("{role}（{cli}）"), payer)
        });
        let payers = Table {
            columns: vec![
                Column::text(t("usage-long-payer")),
                Column::number(t("usage-long-extra")),
                Column::number(t("usage-long-over")),
            ],
            rows: payers
                .chain(rest)
                .chain(subjects)
                .map(|(name, payer)| {
                    vec![
                        Cell::new(name),
                        Cell::new(dollars(payer.extra)),
                        Cell::new(count(payer.over)),
                    ]
                })
                .chain(plain.map(|(name, payer)| {
                    vec![
                        Cell::new(name),
                        Cell::quiet("—".to_owned()),
                        Cell::new(count(payer.over)),
                    ]
                }))
                .collect(),
            foot: Vec::new(),
        };
        if !payers.rows.is_empty() {
            section(ui, "long-payers", t("usage-long-payers"), &payers);
        }
        note(ui, t("usage-long-note-cost"));
        note(ui, t("usage-long-note-extra"));
        // 段から数えた行（送り手の欄の無い前の行）が在る時だけ。
        if long.banded {
            note(ui, t("usage-long-note-straddle"));
            note(ui, t("usage-long-note-bands"));
        }
    }
    if !long.unknown.is_empty() {
        let models = long.unknown.join("・");
        note(
            ui,
            t_with("usage-long-unknown", [("models", models.into())]),
        );
    }
}

/// 全体の数。
fn facts(ui: &mut Ui, total: &Total) {
    let requests = count(total.helper_requests);
    let cost = dollars(total.helper_cost);
    let helper = match percent(total.helper_cost, total.cost) {
        Some(share) => t_with(
            "usage-helper-share",
            [
                ("requests", requests.into()),
                ("cost", cost.into()),
                ("share", share.into()),
            ],
        ),
        None => t_with(
            "usage-helper",
            [("requests", requests.into()), ("cost", cost.into())],
        ),
    };
    let per = per_request(total.cost, total.api_request_count);
    ui.horizontal_wrapped(|ui| {
        for (name, value) in [
            (t("usage-sessions"), sessions(total.sessions)),
            (t("usage-requests"), count(total.api_request_count)),
            (t("usage-cost"), dollars(total.cost)),
            (
                t("usage-per-request-all"),
                per.unwrap_or_else(|| t("no-record")),
            ),
            (t("usage-helper-requests"), helper),
        ] {
            fact(ui, &name, &value);
        }
    });
}

/// 名と値の札。中の字の幅で場所を取る（並びの残りに入らなければ、次の段に送られる）。
fn fact(ui: &mut Ui, name: &str, value: &str) {
    const MARGIN: Vec2 = vec2(12.0, 8.0);
    let colors = colors(ui);
    let name = RichText::new(name).small().color(colors.mute);
    let value = RichText::new(value).size(18.0);
    let widest = ui.max_rect().width() - 2.0 * MARGIN.x;
    let layout = |text: &RichText| {
        let text = WidgetText::from(text.clone());
        text.into_galley(ui, Some(TextWrapMode::Wrap), widest, TextStyle::Body)
            .size()
    };
    let (above, below) = (layout(&name), layout(&value));
    let size = vec2(above.x.max(below.x).ceil(), above.y + 2.0 + below.y);
    let (rect, _) = ui.allocate_exact_size(size + 2.0 * MARGIN, Sense::hover());
    ui.painter().rect_filled(rect, 6.0, colors.card);
    // 場所は取ってあるので、並びを進めない子に描く。
    let inner = UiBuilder::new().max_rect(rect.shrink2(MARGIN));
    let mut ui = ui.new_child(inner.layout(Layout::top_down(Align::Min)));
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add(Label::new(name).wrap());
    ui.add(Label::new(value).wrap());
}

/// 額の移り変わりの図。
fn trend(ui: &mut Ui, window: Window, spans: &[Span]) {
    let hours = span_hours(window);
    let title = t_with("usage-trend", [("hours", hours.into())]);
    heading(ui, title.clone());
    let points: Vec<Point> = spans
        .iter()
        .map(|span| {
            let from = clock::short(span.from);
            let (day, time) = from.split_once(' ').unwrap_or((&from, ""));
            // 横の字は、日の初めに日付。時ごとの図だけ、ほかの所に時刻も出す。
            let name = match time {
                "00:00" => day,
                _ if hours == 1 => time,
                _ => "",
            };
            Point {
                name: name.to_owned(),
                value: span.total.cost as f64 / 1e6,
                tip: [
                    format!("{from} 〜 {}", clock::short(span.to)),
                    t_with(
                        "usage-trend-value",
                        [
                            ("cost", dollars(span.total.cost).into()),
                            ("requests", requests(span.total.api_request_count).into()),
                        ],
                    ),
                ],
            }
        })
        .collect();
    let Some(largest) = spans.iter().max_by_key(|span| span.total.cost) else {
        return;
    };
    let about = t_with(
        "usage-trend-about",
        [
            ("title", title.into()),
            ("at", clock::short(largest.from).into()),
            ("cost", dollars(largest.total.cost).into()),
        ],
    );
    Line {
        about: &about,
        points: &points,
        tick: &tick,
        color: colors(ui).cost,
    }
    .show(ui);
}

/// 縦の目盛りの字。小数の桁は、刻みで決める（どの目盛りも同じ桁で、隣と同じ字にならない）。
fn tick(value: f64, step: f64) -> String {
    if step >= 1.0 {
        return format!("${}", count(value.round() as i64));
    }
    let digits = (-step.log10()).ceil().max(2.0) as usize;
    format!("${value:.digits$}")
}

/// 行列の地の色の見方。
fn keys(ui: &mut Ui) {
    let [high, low] = HEAT;
    let colors = colors(ui);
    legend(
        ui,
        [
            (
                colors.heat(3),
                t_with("usage-heat-high", [("high", high.into())]),
            ),
            (
                colors.heat(2),
                t_with(
                    "usage-heat-mid",
                    [("low", low.into()), ("high", high.into())],
                ),
            ),
            (
                colors.heat(1),
                t_with("usage-heat-low", [("low", low.into())]),
            ),
        ],
    );
}

fn sessions(n: usize) -> String {
    count(i64::try_from(n).unwrap_or(i64::MAX))
}

/// 「役割（main）と agent type」×「model」の行列。升は、額とリクエストの数。
fn matrix(ui: &Ui, matrix: &Matrix) -> Table {
    let whole = matrix.total.cost;
    let colors = colors(ui);
    let mut columns = vec![Column::text(t("usage-role-or-agent"))];
    columns.extend(
        matrix
            .models
            .iter()
            .map(|(name, _)| Column::number(name.clone())),
    );
    columns.push(Column::number(t("usage-sum")));

    let amount = |amount: &Amount| Cell {
        sub: Some(requests(amount.api_request_count)),
        ground: heat(amount.cost, whole).map(|step| colors.heat(step)),
        about: per_request(amount.cost, amount.api_request_count)
            .map(|cost| t_with("usage-per-request-of", [("cost", cost.into())])),
        ..Cell::new(dollars(amount.cost))
    };
    let row = |name: Cell, row: &MatrixRow| {
        let mut cells = vec![name];
        cells.extend(
            row.cells
                .iter()
                .map(|cell| cell.as_ref().map_or_else(|| Cell::quiet("—"), amount)),
        );
        cells.push(Cell::new(dollars(row.total.cost)));
        cells
    };
    let mut rows: Vec<Vec<Cell>> = matrix
        .roles
        .iter()
        .map(|r| {
            let name = Cell {
                sub: efforts(r),
                ..role(r.name.as_deref())
            };
            row(name, r)
        })
        .collect();
    rows.extend(matrix.helpers.iter().map(|r| row(helper(r), r)));

    // 計の行の、右の端は全体の計。
    let sums = || {
        matrix
            .models
            .iter()
            .map(|(_, sum)| sum)
            .chain([&matrix.total])
    };
    let foot = |name: String, value: &dyn Fn(&Amount) -> Cell| {
        let mut cells = vec![Cell::new(name)];
        cells.extend(sums().map(value));
        cells
    };
    Table {
        columns,
        rows,
        foot: vec![
            foot(t("usage-sum"), &|sum| Cell::new(dollars(sum.cost))),
            foot(t("usage-share"), &|sum| {
                Cell::maybe(percent(sum.cost, whole))
            }),
            foot(t("usage-per-request"), &|sum| {
                Cell::maybe(per_request(sum.cost, sum.api_request_count))
            }),
        ],
    }
}

fn requests(n: i64) -> String {
    t_with(
        "usage-count-requests",
        [("count", n.into()), ("shown", count(n).into())],
    )
}

/// 行のセッションの、effort ごとの数。みなが同じなら、名だけ。
fn efforts(row: &MatrixRow) -> Option<String> {
    if let [(effort, n)] = &*row.efforts
        && *n == row.sessions
    {
        return Some(effort.clone());
    }
    let efforts: Vec<String> = row
        .efforts
        .iter()
        .map(|(effort, n)| {
            let n = i64::try_from(*n).unwrap_or(i64::MAX);
            t_with(
                "usage-effort-sessions",
                [("effort", effort.as_str().into()), ("count", n.into())],
            )
        })
        .collect();
    (!efforts.is_empty()).then(|| efforts.join(&t("list-separator")))
}

/// effort ごとの、main と subagent の計。
fn by_effort(efforts: &[Effort], whole: i64) -> Table {
    Table {
        columns: vec![
            Column::text(t("usage-effort")),
            Column::number(t("usage-sessions")),
            Column::number(t("usage-all-requests")),
            Column::number(t("usage-all-input")),
            Column::number(t("usage-all-output")),
            Column::number(t("usage-all-cost")),
            Column::number(t("usage-share")),
            Column::number(t("usage-all-per-request")),
        ],
        rows: efforts
            .iter()
            .map(|effort| {
                vec![
                    Cell::maybe(effort.name.clone()),
                    Cell::new(sessions(effort.sessions)),
                    Cell::new(count(effort.api_request_count)),
                    Cell::new(kilo(effort.total_input_tokens)),
                    Cell::new(kilo(effort.output_tokens)),
                    Cell::new(dollars(effort.cost)),
                    Cell::maybe(percent(effort.cost, whole)),
                    Cell::maybe(per_request(effort.cost, effort.api_request_count)),
                ]
            })
            .collect(),
        foot: Vec::new(),
    }
}

/// 役割ごとの、main の数と額。
fn by_role(roles: &[Role], whole: i64) -> Table {
    Table {
        columns: vec![
            Column::text(t("usage-role")),
            Column::number(t("usage-sessions")),
            Column::number(t("usage-main-requests")),
            Column::number(t("usage-main-cost")),
            Column::number(t("usage-share")),
            Column::number(t("usage-main-per-request")),
            Column::number(t("usage-helper-cost")),
        ],
        rows: roles
            .iter()
            .map(|r| {
                vec![
                    role(r.name.as_deref()),
                    Cell::new(sessions(r.sessions)),
                    Cell::new(count(r.api_request_count)),
                    Cell::new(dollars(r.cost)),
                    Cell::maybe(percent(r.cost, whole)),
                    Cell::maybe(per_request(r.cost, r.api_request_count)),
                    Cell::new(dollars(r.helper_cost)),
                ]
            })
            .collect(),
        foot: Vec::new(),
    }
}

/// 役割ごとの、main の total input tokens。
fn contexts(roles: &[Role]) -> Table {
    let band = |at: Option<i64>| {
        Cell::maybe(at.map(|at| t_with("tokens-from", [("low", kilo(at).into())])))
    };
    Table {
        columns: vec![
            Column::text(t("usage-role")),
            Column::number(t("usage-median")),
            Column::number(t("usage-p90")),
            Column::number(t("usage-peak")),
            Column::number(t("usage-over-requests")),
            Column::number(t("usage-over-requests-share")),
            Column::number(t("usage-over-cost")),
            Column::number(t("usage-over-cost-share")),
        ],
        rows: roles
            .iter()
            .map(|r| {
                // main の API リクエストが無い役割には、200k 以上の数も無い。
                let any = r.bucket_requests > 0;
                vec![
                    role(r.name.as_deref()),
                    band(r.median),
                    band(r.p90),
                    peak(r.peak_total_input_tokens),
                    Cell::maybe(any.then(|| count(r.over_requests))),
                    Cell::maybe(percent(r.over_requests, r.bucket_requests)),
                    Cell::maybe(any.then(|| dollars(r.over_cost))),
                    Cell::maybe(percent(r.over_cost, r.bucket_cost)),
                ]
            })
            .collect(),
        foot: Vec::new(),
    }
}

/// 課題ごとの、main と subagent の計。
fn by_subject(subjects: &[Subject]) -> Table {
    Table {
        columns: vec![
            Column::text(t("usage-subject")),
            Column::number(t("usage-sessions")),
            Column::number(t("usage-all-requests")),
            Column::number(t("usage-all-cost")),
            Column::number(t("usage-all-per-request")),
            Column::number(t("usage-peak")),
        ],
        rows: subjects
            .iter()
            .map(|s| {
                vec![
                    s.name.as_ref().map_or_else(no_name, Cell::new),
                    Cell::new(sessions(s.sessions)),
                    Cell::new(count(s.api_request_count)),
                    Cell::new(dollars(s.cost)),
                    Cell::maybe(per_request(s.cost, s.api_request_count)),
                    peak(s.peak_total_input_tokens),
                ]
            })
            .collect(),
        foot: Vec::new(),
    }
}

/// 最大の total input tokens（main の API リクエストが無ければ無い）。
fn peak(tokens: i64) -> Cell {
    Cell::maybe((tokens > 0).then(|| kilo(tokens)))
}

fn no_name() -> Cell {
    Cell::quiet(t("usage-no-name"))
}

/// 役割の名の升。重ねると、何をする物かを出す。
fn role(name: Option<&str>) -> Cell {
    let Some(name) = name else { return no_name() };
    let about = match name {
        "tpm" => Some(t("role-tpm")),
        "software-engineer" => Some(t("role-software-engineer")),
        "staff-engineer" => Some(t("role-staff-engineer")),
        "tech-lead" => Some(t("role-tech-lead")),
        "devops-engineer" => Some(t("role-devops-engineer")),
        "sustaining-engineer" => Some(t("role-sustaining-engineer")),
        "auditor" => Some(t("role-auditor")),
        _ => None,
    };
    described(name.to_owned(), about)
}

/// subagent の行の名の升。
fn helper(row: &MatrixRow) -> Cell {
    let name = row.name.clone().unwrap_or_default();
    let about = match name.as_str() {
        "general-purpose" => Some(t("agent-general-purpose")),
        "Explore" => Some(t("agent-explore")),
        "Plan" => Some(t("agent-plan")),
        "web-fetch" => Some(t("agent-web-fetch")),
        "claude-code-guide" => Some(t("agent-claude-code-guide")),
        "statusline-setup" => Some(t("agent-statusline-setup")),
        "audit-reader" => Some(t("agent-audit-reader")),
        "figure-fixer" => Some(t("agent-figure-fixer")),
        _ => None,
    };
    described(t_with("usage-agent", [("name", name.into())]), about)
}

fn described(name: String, about: Option<String>) -> Cell {
    Cell {
        marked: about.is_some(),
        about: Some(about.unwrap_or_else(|| t("usage-no-about"))),
        ..Cell::new(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::ticks;

    #[test]
    fn 縦の目盛りの字は_どれも違う() {
        for (largest, want) in [
            (0.0, "$0 $1"),
            (0.013, "$0.000 $0.005 $0.010 $0.015"),
            (0.3, "$0.00 $0.10 $0.20 $0.30"),
            (1.7, "$0.00 $0.50 $1.00 $1.50 $2.00"),
            (22.1, "$0 $10 $20 $30"),
            (4_100.0, "$0 $2,000 $4,000 $6,000"),
        ] {
            let (step, steps) = ticks(largest);
            let labels: Vec<_> = (0..=steps)
                .map(|n| tick(step * f64::from(n), step))
                .collect();
            assert_eq!(labels.join(" "), want, "{largest}");
        }
    }
}
