//! メンバーの板の「起動時に読んだ物」の節（local-114）: 読んだ数の輪と、読むはずの物・読んだ物の行。
//!
//! 中身は `/api/board/members/{id}` の `reads`（roster が置いた照らしの結果。core の [`Reads`]）。行を押すと、読んだ時の写し
//! （置き場の字の file）か依頼書のページを新しいタブで開く。写しの無い行（読んでいない・秘密の形に当たった）は押せない。
use egui::{Color32, Label, Margin, Pos2, RichText, Sense, Shape, Stroke, Ui, vec2};
use lightboard_core::reads::{Mark, ReadRow, Reads};
use lightboard_core::section::Section;
use lightboard_core::text::Text;

use super::{Lists, faint, head, unread};
use crate::i18n::{t, t_with, text};
use crate::theme::colors;

/// 輪の大きさ（径）。
const RING: f32 = 22.0;

impl Lists<'_> {
    /// 節を描く。`section` が無いのは、読む前（読み込み中）か、読めなかった時。
    pub(super) fn reads(
        &mut self,
        ui: &mut Ui,
        section: Option<&Section<Option<Reads>>>,
        (loading, failed): (bool, &Option<Text>),
    ) {
        head(ui, None, t("board-member-reads"), None);
        let mute = colors(ui).mute;
        let Some(section) = section else {
            let line = match failed {
                Some(why) => RichText::new(t_with(
                    "board-unread",
                    [
                        ("name", t("board-member-reads").into()),
                        ("why", text(why).into()),
                    ],
                ))
                .color(colors(ui).bad),
                None => RichText::new(t("loading")).color(mute),
            };
            ui.add(Label::new(line.small()).wrap());
            return;
        };
        if loading {
            ui.label(RichText::new(t("loading")).small().color(mute));
        }
        let Some(found) = unread(ui, t("board-member-reads"), section) else {
            return;
        };
        let Some(found) = found else {
            let none = RichText::new(t("board-reads-none")).small().color(mute);
            ui.add(Label::new(none).wrap());
            return;
        };
        ring_line(ui, found);
        for row in found.sorted() {
            self.read_row(ui, row);
        }
    }

    /// 行 1 つ: 印と名、その下に説明（種類と、読み方・訳）。
    fn read_row(&mut self, ui: &mut Ui, row: &ReadRow) {
        let show = |ui: &mut Ui| {
            ui.horizontal(|ui| {
                let color = mark_color(ui, row.mark);
                ui.label(RichText::new(row.mark.glyph()).strong().color(color));
                ui.label(row.name()).on_hover_text(&row.path);
            });
            faint(ui, note(row));
        };
        // 押す先は写し。写しの無い依頼書の行（読んでいない依頼書）は、そのページを開く。
        let target = row
            .copy
            .as_deref()
            .or(row.url.as_deref().filter(|_| row.kind == "brief"));
        match target {
            Some(copy) => {
                let copy = copy.to_owned();
                self.row(ui, ("member-reads", &row.path), 2, &copy, show);
            }
            None => {
                // 押す先の無い行は、押せる行と同じ余白で、押せない形に描く。
                egui::Frame::new()
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        show(ui);
                    });
            }
        }
    }
}

/// 輪と「n / m を全部読んだ」と、照らした時刻・圧縮の数。
fn ring_line(ui: &mut Ui, found: &Reads) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(RING, RING), Sense::hover());
        let palette = colors(ui);
        let share = found.share();
        let ink = if share >= 1.0 {
            palette.good
        } else if share >= 0.5 {
            palette.warn
        } else {
            palette.bad
        };
        let center = rect.center();
        let radius = RING / 2.0 - 2.0;
        let painter = ui.painter();
        painter.circle_stroke(center, radius, Stroke::new(3.0, palette.line));
        if share > 0.0 {
            // 上から時計回りに、読んだ割合だけ弧を描く。
            let steps = (48.0 * share).ceil().max(2.0) as usize;
            let points: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let turn = share * (i as f32) / (steps as f32);
                    let angle = std::f32::consts::TAU * turn - std::f32::consts::FRAC_PI_2;
                    center + vec2(angle.cos(), angle.sin()) * radius
                })
                .collect();
            painter.add(Shape::line(points, Stroke::new(3.0, ink)));
        }
        let read = t_with(
            "board-reads-ring",
            [
                ("read", found.ring.read.into()),
                ("expected", found.ring.expected.into()),
            ],
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(read).strong());
            let checked = t_with(
                "board-reads-checked",
                [
                    ("at", checked_at(&found.checked_at).into()),
                    ("compactions", found.compactions.into()),
                ],
            );
            faint(ui, checked);
        });
    });
}

/// 照らした時刻を手元の時刻の字にする（読めなければ、元の字のまま）。
fn checked_at(at: &str) -> String {
    lightboard_core::clock::parse(at).map_or_else(|| at.to_owned(), lightboard_core::clock::local)
}

/// 印の色（読んだ・読んでいない・気になる・そのほか）。
fn mark_color(ui: &Ui, mark: Mark) -> Color32 {
    let palette = colors(ui);
    match mark {
        Mark::Ok => palette.good,
        Mark::Missing => palette.bad,
        Mark::Partial | Mark::Stale | Mark::Extra => palette.warn,
        Mark::Repo | Mark::Other | Mark::Unknown => palette.mute,
    }
}

/// 行の下の字: 種類・読み方（訳）・指した file・写しの無い訳。
fn note(row: &ReadRow) -> String {
    let kind = kind_text(&row.kind);
    let how = match (row.mark, row.reason.as_deref(), row.lines) {
        (Mark::Missing, Some("after-compact"), _) => t("board-reads-after-compact"),
        (Mark::Missing, Some("no-file"), _) => t("board-reads-no-file"),
        (Mark::Partial, _, Some(lines)) if lines.seen > 0 => t_with(
            "board-reads-lines",
            [("seen", lines.seen.into()), ("total", lines.total.into())],
        ),
        (mark, _, _) => mark_text(mark),
    };
    let mut parts = vec![kind, how];
    if let Some(why) = &row.why {
        parts.push(t_with(
            "board-reads-why",
            [("file", why.file.clone().into()), ("line", why.line.into())],
        ));
    }
    if row.copy.is_none() && row.copy_note.as_deref() == Some("secret") {
        parts.push(t("board-reads-secret"));
    }
    parts.join(" · ")
}

/// 種類の字（知らない種類は「そのほか」）。鍵は `t(` に字のまま書く（訳の file との照らしの試験が鍵を読むため）。
fn kind_text(kind: &str) -> String {
    match kind {
        "user" => t("board-reads-kind-user"),
        "project" => t("board-reads-kind-project"),
        "import" => t("board-reads-kind-import"),
        "skill" => t("board-reads-kind-skill"),
        "protocol" => t("board-reads-kind-protocol"),
        "brief" => t("board-reads-kind-brief"),
        "memory" => t("board-reads-kind-memory"),
        "nested" => t("board-reads-kind-nested"),
        "instructions" => t("board-reads-kind-instructions"),
        _ => t("board-reads-kind-other"),
    }
}

fn mark_text(mark: Mark) -> String {
    match mark {
        Mark::Ok => t("board-reads-mark-ok"),
        Mark::Partial => t("board-reads-mark-partial"),
        Mark::Missing => t("board-reads-mark-missing"),
        Mark::Stale => t("board-reads-mark-stale"),
        Mark::Extra => t("board-reads-mark-extra"),
        Mark::Repo => t("board-reads-mark-repo"),
        Mark::Other | Mark::Unknown => t("board-reads-mark-other"),
    }
}
