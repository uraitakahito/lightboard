//! Four Keys の画面: 開発の 4 つの数。週ごとの棒の図と表・repo ごとの表・今の状態。
use egui::{RichText, ScrollArea, Ui};
use lightboard_core::four_keys::{
    CostGap, FourKeys, Metrics, RepoRow, Report, WEEK, Week, week_name,
};
use lightboard_core::number::{count, dollars};
use lightboard_core::screen::Screen;
use lightboard_core::section::Section;
use lightboard_core::usage::Cut;
use lightboard_core::{clock, links::Links};

use crate::chart::{Bar, Bars};
use crate::i18n::{t, t_with, text};
use crate::link::{Follow, link};
use crate::parts::{copyable, heading, legend, note, section, span};
use crate::table::{Cell, Column, Table};
use crate::theme::colors;

/// four-keys に聞く先の、設定の名。
const SETTING: &str = "LIGHTBOARD_FOUR_KEYS_URL";

/// 「週ごと」と「repo ごと」を横に並べる、画面の幅と、並べた時の「週ごと」の幅。
const WIDE: f32 = 1200.0;
const WEEKS: f32 = 600.0;

/// 描く。`links` は、外の画面の URL（まだ読めていなければ無い）。
pub fn show(ui: &mut Ui, data: &FourKeys, links: Option<&Links>, follow: &mut Vec<Follow>) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let Some(report) = &data.report else {
            ui.label(t_with("four-keys-unset", [("name", SETTING.into())]));
            if let Some(links) = links {
                heptascope(ui, links, follow);
            }
            return;
        };
        window(ui, data);
        ui.horizontal_wrapped(|ui| {
            let path = Screen::FourKeys.path();
            if data.recorded {
                ui.label(t("four-keys-mode-recorded"));
                link(ui, &t("four-keys-to-all"), &path, follow);
            } else {
                ui.label(t("four-keys-mode-all"));
                let recorded = format!("{path}?recorded=true");
                link(ui, &t("four-keys-to-recorded"), &recorded, follow);
            }
            if let Some(links) = links {
                ui.separator();
                heptascope(ui, links, follow);
            }
        });
        if ui.available_width() < WIDE {
            weeks(ui, report, data.recorded);
            repos(ui, report);
        } else {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(WEEKS);
                    weeks(ui, report, data.recorded);
                });
                ui.add_space(24.0);
                ui.vertical(|ui| repos(ui, report));
            });
        }
        now(ui, report);
        notes(ui, data.recorded);
    });
}

/// 課題ごとに調べる、外の画面への link。
fn heptascope(ui: &mut Ui, links: &Links, follow: &mut Vec<Follow>) {
    let label = format!("{} ↗", t("four-keys-to-heptascope"));
    link(ui, &label, &format!("{}/", links.heptascope), follow);
}

/// 窓。
fn window(ui: &mut Ui, data: &FourKeys) {
    let (from, to) = (data.window.from, data.window.to);
    let first = week_name(from);
    let last = week_name(to - WEEK);
    let text = t_with(
        "four-keys-window",
        [
            ("first", short(&first).into()),
            ("last", short(&last).into()),
            ("from", clock::local(from).into()),
            ("to", clock::local(to).into()),
        ],
    );
    span(ui, text, from, to);
}

/// 聞けなかった訳。
fn failed(ui: &mut Ui, why: String) {
    ui.label(RichText::new(why).color(colors(ui).bad));
}

fn weeks(ui: &mut Ui, report: &Report, recorded: bool) {
    match &report.metrics {
        Section::Ready(Metrics { weeks, .. }) => {
            let table = by_week(ui, weeks);
            copyable(ui, t("four-keys-weeks"), &table);
            bars(ui, weeks);
            let colors = colors(ui);
            if report.inferred_unread.is_some() {
                let all = t("four-keys-key-all");
                legend(ui, [(colors.deploy, all)]);
            } else if !recorded {
                legend(
                    ui,
                    [
                        (colors.deploy, t("four-keys-key-recorded")),
                        (colors.inferred, t("four-keys-key-inferred")),
                    ],
                );
            }
            table.show(ui, "weeks");
        }
        Section::Failed(why) => {
            heading(ui, t("four-keys-weeks"));
            failed(ui, text(why));
        }
    }
    if let Some(why) = &report.inferred_unread {
        let why = text(why);
        failed(
            ui,
            t_with("four-keys-inferred-unread", [("why", why.into())]),
        );
    }
    if let Some(why) = &report.lead_time_unread {
        let why = text(why);
        failed(
            ui,
            t_with("four-keys-lead-time-unread", [("why", why.into())]),
        );
    }
    match &report.cost_gap {
        None => {}
        Some(CostGap::Unread(why)) => {
            let why = text(why);
            failed(ui, t_with("four-keys-cost-unread", [("why", why.into())]));
        }
        Some(CostGap::Cut { cut, read }) => {
            let read = count(i64::try_from(*read).unwrap_or(i64::MAX));
            let why = match cut {
                Cut::Rows => t_with("four-keys-cost-rows", [("read", read.into())]),
                Cut::Time => t_with("four-keys-cost-time", [("read", read.into())]),
            };
            failed(ui, why);
        }
    }
}

/// 週ごとの、デプロイの数の棒。下に記した物、上に推し量りを積む。
fn bars(ui: &mut Ui, weeks: &[Week]) {
    let Some(most) = weeks.iter().max_by_key(|week| week.deployments) else {
        return;
    };
    let about = t_with(
        "four-keys-chart",
        [
            ("week", short(&most.name).into()),
            ("deployments", count(most.deployments).into()),
        ],
    );
    let bars: Vec<Bar> = weeks
        .iter()
        .map(|week| {
            let inferred = week.inferred.unwrap_or(0).clamp(0, week.deployments);
            let deployments = with_inferred(week.deployments, week.inferred);
            let monday = clock::short(week.monday);
            let monday = monday.split_once(' ').map_or("", |(day, _)| day);
            Bar {
                name: name(week),
                parts: [(week.deployments - inferred) as f64, inferred as f64],
                label: with_inferred_short(count(week.deployments), week.inferred),
                tip: [
                    t_with(
                        "four-keys-week-from",
                        [
                            ("week", week.name.as_str().into()),
                            ("monday", monday.into()),
                        ],
                    ),
                    t_with(
                        "four-keys-deployments-of",
                        [("deployments", deployments.into())],
                    ),
                ],
            }
        })
        .collect();
    Bars {
        about: &about,
        bars: &bars,
        // デプロイは数えられる物なので、端数の目盛りには字を付けない。
        tick: &|value, _| match value.fract() {
            0.0 => count(value as i64),
            _ => String::new(),
        },
        colors: [colors(ui).deploy, colors(ui).inferred],
    }
    .show(ui);
}

fn by_week(ui: &Ui, weeks: &[Week]) -> Table {
    let row = |week: &Week| {
        vec![
            Cell::new(name(week)),
            deployments(ui, week.deployments, week.inferred),
            failure_rate(ui, week.failure_rate, week.inferred_failed),
            Cell::maybe(week.lead_time.map(duration)),
            Cell::maybe(week.cost.map(dollars)),
        ]
    };
    Table {
        columns: vec![
            Column::text(t("four-keys-week")),
            Column::number(t("four-keys-deployments")),
            Column::number(t("four-keys-failure-rate")),
            Column::number(t("four-keys-lead-time")),
            Column::number(t("usage-cost")),
        ],
        rows: weeks.iter().map(row).collect(),
        foot: Vec::new(),
    }
}

fn repos(ui: &mut Ui, report: &Report) {
    match &report.metrics {
        Section::Ready(Metrics { repos, .. }) => {
            section(ui, "repos", t("four-keys-repos"), &by_repo(ui, repos));
        }
        Section::Failed(why) => {
            heading(ui, t("four-keys-repos"));
            failed(ui, text(why));
        }
    }
}

fn by_repo(ui: &Ui, repos: &[RepoRow]) -> Table {
    let with = |cell: Cell, name: &Option<String>| Cell {
        sub: name.as_deref().map(level),
        ..cell
    };
    let row = |repo: &RepoRow| {
        let levels = &repo.levels;
        vec![
            Cell::new(short_repo(&repo.name)),
            with(
                deployments(ui, repo.deployments, repo.inferred),
                &levels.deployment_frequency,
            ),
            with(Cell::maybe(repo.lead_time.map(duration)), &levels.lead_time),
            with(
                failure_rate(ui, repo.failure_rate, repo.inferred_failed),
                &levels.change_failure_rate,
            ),
            with(
                Cell::maybe(repo.recovery.map(duration)),
                &levels.recovery_time,
            ),
        ]
    };
    Table {
        columns: vec![
            Column::text(t("four-keys-repo")),
            Column::number(t("four-keys-deployments")),
            Column::number(t("four-keys-lead-time")),
            Column::number(t("four-keys-failure-rate")),
            Column::number(t("four-keys-recovery")),
        ],
        rows: repos.iter().map(row).collect(),
        foot: Vec::new(),
    }
}

/// 今の状態: 開いた障害・記し忘れの候補・取り込みの時刻。
fn now(ui: &mut Ui, report: &Report) {
    let time = |at: i64| Cell {
        about: Some(clock::iso(at)),
        ..Cell::new(clock::local(at))
    };
    let incidents = report.incidents.by_ref().map(|incidents| Table {
        columns: vec![
            Column::text(t("four-keys-repo")),
            Column::text(t("four-keys-title")),
            Column::text(t("four-keys-started")),
        ],
        rows: incidents
            .iter()
            .map(|i| {
                vec![
                    Cell::new(short_repo(&i.repo)),
                    Cell::new(&i.title),
                    time(i.started_at),
                ]
            })
            .collect(),
        foot: Vec::new(),
    });
    listed(ui, "incidents", t("four-keys-incidents"), incidents);
    let gaps = report.gaps.by_ref().map(|gaps| Table {
        columns: vec![
            Column::text(t("four-keys-repo")),
            Column::text(t("four-keys-gap")),
            Column::text(t("four-keys-version")),
            Column::text(t("four-keys-at")),
        ],
        rows: gaps
            .iter()
            .map(|gap| {
                let kind = match gap.kind.as_str() {
                    "fix-without-incident" => t("four-keys-gap-fix"),
                    "open-too-long" => t("four-keys-gap-open"),
                    "unknown-version" => t("four-keys-gap-version"),
                    other => other.to_owned(),
                };
                vec![
                    Cell::new(short_repo(&gap.repo)),
                    Cell::new(kind),
                    Cell::maybe(gap.what.clone()),
                    time(gap.at),
                ]
            })
            .collect(),
        foot: Vec::new(),
    });
    listed(ui, "gaps", t("four-keys-gaps"), gaps);

    heading(ui, t("four-keys-synced"));
    match &report.synced {
        Section::Ready(synced) => {
            if let Some((at, repo)) = &synced.oldest {
                let text = t_with(
                    "four-keys-synced-at",
                    [
                        ("at", clock::local(*at).into()),
                        ("repo", short_repo(repo).into()),
                    ],
                );
                ui.label(text).on_hover_text(clock::iso(*at));
            } else if synced.never.is_empty() {
                ui.label(t("no-record"));
            }
            if !synced.never.is_empty() {
                let repos: Vec<&str> = synced.never.iter().map(|r| short_repo(r)).collect();
                let repos = repos.join(", ");
                ui.label(t_with("four-keys-never", [("repos", repos.into())]));
            }
        }
        Section::Failed(why) => failed(ui, text(why)),
    }
}

/// 表の節。行が無ければ「ありません」、聞けなければ訳。
fn listed(ui: &mut Ui, id: &str, title: String, table: Section<Table>) {
    match table {
        Section::Ready(table) if !table.rows.is_empty() => {
            let n = i64::try_from(table.rows.len()).unwrap_or(i64::MAX);
            section(ui, id, format!("{title} {}", count(n)), &table);
        }
        Section::Ready(_) => {
            heading(ui, title);
            ui.label(t("four-keys-none"));
        }
        Section::Failed(why) => {
            heading(ui, title);
            failed(ui, text(&why));
        }
    }
}

fn notes(ui: &mut Ui, recorded: bool) {
    ui.add_space(12.0);
    note(ui, t("four-keys-note-sum"));
    note(ui, t("four-keys-note-lead-time"));
    note(ui, t("four-keys-note-cost"));
    if !recorded {
        note(ui, t("four-keys-note-inferred"));
    }
    note(ui, t("four-keys-note-levels"));
    note(ui, t("four-keys-note-synced"));
}

/// 週の短い名（`2026-W49` の `W49`）。
fn short(week: &str) -> &str {
    week.split_once('-').map_or(week, |(_, week)| week)
}

/// repo の短い名（`owner/name` の `name`）。
fn short_repo(repo: &str) -> &str {
    repo.split_once('/').map_or(repo, |(_, name)| name)
}

/// 週の名。今の週には「途中」を添える。
fn name(week: &Week) -> String {
    let name = short(&week.name);
    if week.current {
        t_with("four-keys-week-current", [("week", name.into())])
    } else {
        name.to_owned()
    }
}

/// デプロイの数の升。推し量りを含めば、地を付ける。
fn deployments(ui: &Ui, n: i64, inferred: Option<i64>) -> Cell {
    Cell {
        ground: (inferred > Some(0)).then(|| colors(ui).inferred_ground),
        ..Cell::new(with_inferred(n, inferred))
    }
}

/// 変更障害率の升（整数の %）。デプロイが無ければ「記録なし」。
fn failure_rate(ui: &Ui, rate: Option<f64>, inferred: i64) -> Cell {
    let Some(rate) = rate else {
        return Cell::maybe(None);
    };
    let percent = format!("{}%", (rate * 100.0).round());
    Cell {
        ground: (inferred > 0).then(|| colors(ui).inferred_ground),
        ..Cell::new(with_inferred_short(percent, Some(inferred)))
    }
}

/// 数に、推し量りの分を添える（在れば）。
fn with_inferred(n: i64, inferred: Option<i64>) -> String {
    match inferred {
        Some(inferred) if inferred > 0 => t_with(
            "four-keys-inferred",
            [
                ("count", count(n).into()),
                ("inferred", count(inferred).into()),
            ],
        ),
        _ => count(n),
    }
}

/// [`with_inferred`] の、短い形。
fn with_inferred_short(value: String, inferred: Option<i64>) -> String {
    match inferred {
        Some(inferred) if inferred > 0 => t_with(
            "four-keys-inferred-short",
            [
                ("count", value.into()),
                ("inferred", count(inferred).into()),
            ],
        ),
        _ => value,
    }
}

/// 段の名（知らない字は、そのまま）。
fn level(level: &str) -> String {
    match level {
        "elite" => t("four-keys-elite"),
        "high" => t("four-keys-high"),
        "medium" => t("four-keys-medium"),
        "low" => t("four-keys-low"),
        other => other.to_owned(),
    }
}

/// 長さの字。丸めた後の値で単位を決める: 1 時間未満は分、48 時間未満は時間（小数 1 桁）、その先は日（小数 1 桁）。
fn duration(hours: f64) -> String {
    let round = |x: f64| x.max(0.0).round() as i64;
    let tenths = |n: i64| format!("{}.{}", n / 10, n % 10);
    let (minutes, hour_tenths) = (round(hours * 60.0), round(hours * 10.0));
    if minutes == 0 {
        t("under-minute")
    } else if minutes < 60 {
        t_with("minutes", [("n", minutes.into())])
    } else if hour_tenths < 480 {
        t_with("hours", [("n", tenths(hour_tenths).into())])
    } else {
        let days = tenths(round(hours / 24.0 * 10.0));
        t_with("days", [("n", days.into())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{self, Lang};

    #[test]
    fn 長さの字は_境を_丸めた後の値で決める() {
        let minute = 1.0 / 60.0;
        for (hours, ja, en) in [
            (0.0, "1 分未満", "under 1 min"),
            (0.49 * minute, "1 分未満", "under 1 min"),
            (0.5 * minute, "1 分", "1 min"),
            (59.4 * minute, "59 分", "59 min"),
            // 丸めて 60 分なら時間。
            (59.6 * minute, "1.0 時間", "1.0 h"),
            (47.94, "47.9 時間", "47.9 h"),
            // 丸めて 48.0 時間なら日。
            (47.95, "2.0 日", "2.0 d"),
            (1000.0, "41.7 日", "41.7 d"),
        ] {
            i18n::set(Lang::Ja);
            assert_eq!(duration(hours), ja, "{hours}");
            i18n::set(Lang::En);
            assert_eq!(duration(hours), en, "{hours}");
        }
    }
}
