//! 現況の図の凡例: ルール（[`Rules`]）が既定と違う置き場を、図の隅に 1 行ずつ出す。既定の時は何も出さない。
//!
//! 置き場と項目の名（設定の画面も使う）も、ここで字にする。
use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontId, Galley, Painter, Rect, pos2, vec2};
use lightboard_core::board::Member;

use super::rules::{Item, RAMP, Rules, Slot, Tints, present};
use crate::i18n::{t, t_with};
use crate::network::describe;

/// 凡例に並べる、値の字から色が決まる項目の値の数（越えた分は「ほか N」）。
const MOST: usize = 6;
/// 凡例の字の色と、下に敷く地。
const INK: Color32 = Color32::from_rgb(196, 212, 232);
const MUTE: Color32 = Color32::from_rgb(125, 145, 170);
const UNDER: Color32 = Color32::from_rgba_premultiplied(2, 3, 8, 200);

/// 置き場の名。
pub fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::Height => t("rules-slot-height"),
        Slot::Across => t("rules-slot-across"),
        Slot::Center => t("rules-slot-center"),
        Slot::Size => t("rules-slot-size"),
        Slot::Color => t("rules-slot-color"),
        Slot::Form => t("rules-slot-form"),
        Slot::Glow => t("rules-slot-glow"),
    }
}

/// 項目の名。
pub fn item_name(item: Item) -> String {
    match item {
        Item::Role => t("rules-item-role"),
        Item::Project => t("rules-item-project"),
        Item::Task => t("rules-item-task"),
        Item::Model => t("rules-item-model"),
        Item::Effort => t("rules-item-effort"),
        Item::Pace => t("rules-item-pace"),
        Item::Waiting => t("rules-item-waiting"),
        Item::Still => t("rules-item-still"),
        Item::Age => t("rules-item-age"),
        Item::Undelivered => t("rules-item-undelivered"),
        Item::TeamSize => t("rules-item-team-size"),
        Item::IslandSize => t("rules-item-island-size"),
    }
}

/// 並びの在る項目の、段ごとの名（低い段から）。並びの無い項目には無い。
pub fn steps(item: Item) -> Vec<String> {
    match item {
        Item::Waiting => vec![
            t("rules-step-waiting-0"),
            t("rules-step-waiting-1"),
            t("rules-step-waiting-2"),
            t("rules-step-waiting-3"),
        ],
        Item::Still => vec![
            t("rules-step-still-0"),
            t("rules-step-still-1"),
            t("rules-step-still-2"),
            t("rules-step-still-3"),
        ],
        Item::Age => vec![
            t("rules-step-age-0"),
            t("rules-step-age-1"),
            t("rules-step-age-2"),
            t("rules-step-age-3"),
        ],
        Item::Undelivered => vec![
            t("rules-step-undelivered-0"),
            t("rules-step-undelivered-1"),
            t("rules-step-undelivered-2"),
            t("rules-step-undelivered-3"),
        ],
        Item::Pace => vec![
            t("rules-step-pace-0"),
            t("rules-step-pace-1"),
            t("rules-step-pace-2"),
        ],
        Item::Effort => vec![
            t("rules-step-effort-0"),
            t("rules-step-effort-1"),
            t("rules-step-effort-2"),
            t("rules-step-effort-3"),
        ],
        Item::Role
        | Item::Project
        | Item::Task
        | Item::Model
        | Item::TeamSize
        | Item::IslandSize => Vec::new(),
    }
}

/// 凡例に並べる値の名: 置き場 `slot` が見た目を分ける数だけ（並べた名の数と、見た目の違いの数を合わせる）。
fn names(slot: Slot, item: Item) -> Vec<String> {
    match (slot, item) {
        // 明るさは 2 つ（段 1 からが明るい）。
        (Slot::Glow, Item::Waiting) => vec![t("rules-legend-bright-waiting")],
        (Slot::Glow, Item::Still) => vec![t("rules-legend-bright-still")],
        (Slot::Glow, Item::Undelivered) => vec![t("rules-legend-bright-undelivered")],
        // 大きさは 3 つ（high と、その上は同じ）。
        (Slot::Size, Item::Effort) => vec![
            t("rules-step-effort-0"),
            t("rules-step-effort-1"),
            t("rules-legend-size-effort-top"),
        ],
        _ => steps(item),
    }
}

/// 凡例の 1 行: 「置き場: 項目」と、その後ろに並べる値（色の見本が在れば、字の前に四角で出す）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub values: Vec<(Option<Color32>, String)>,
}

/// 凡例の行。既定のルールなら空。
pub fn lines(rules: &Rules, members: &[Member]) -> Vec<Line> {
    let mut lines: Vec<Line> = rules
        .changed()
        .map(|slot| {
            let item = rules.get(slot);
            let text = t_with(
                "rules-legend-line",
                [
                    ("slot", slot_name(slot).into()),
                    ("item", item_name(item).into()),
                ],
            );
            let paint = slot == Slot::Color;
            let mut values: Vec<(Option<Color32>, String)> = names(slot, item)
                .into_iter()
                .enumerate()
                .map(|(n, name)| (paint.then(|| RAMP[n.min(RAMP.len() - 1)]), name))
                .collect();
            if paint && values.is_empty() {
                let present = present(item, members);
                let tints = Tints::of(item, members);
                let short = |value: &str| match item {
                    Item::Model => describe::model(value).to_owned(),
                    _ => value.to_owned(),
                };
                let shown = present.iter().take(MOST);
                values.extend(shown.map(|value| (Some(tints.get(value)), short(value))));
                if present.len() > MOST {
                    let count = present.len() - MOST;
                    let more = t_with("rules-legend-more", [("count", count.into())]);
                    values.push((None, more));
                }
            }
            Line { text, values }
        })
        .collect();
    if rules.get(Slot::Color) != Slot::Color.standard() {
        lines.push(Line {
            text: t("rules-legend-rest"),
            values: Vec::new(),
        });
    }
    lines
}

/// 凡例の 1 行の字: 頭と、その後ろの値（色の見本と字）。
type Row = (Arc<Galley>, Vec<(Option<Color32>, Arc<Galley>)>);

/// 置いた凡例: 枠の四角と、行ごとの字（[`lay`] が作り、[`paint`] が描く）。
pub struct Laid {
    pub frame: Rect,
    rows: Vec<Row>,
}

const ROW: f32 = 17.0;
const GAP: f32 = 10.0;
const CHIP: f32 = 9.0;
const PAD: f32 = 8.0;

/// 凡例を、枠 `rect` の左下の隅に置く（描かない。目を収める時に、描く前に凡例の所を知るため）。行が無ければ無い。
pub fn lay(painter: &Painter, rect: Rect, lines: &[Line]) -> Option<Laid> {
    if lines.is_empty() {
        return None;
    }
    let font = FontId::proportional(12.0);
    let rows: Vec<_> = lines
        .iter()
        .map(|line| {
            let head = painter.layout_no_wrap(line.text.clone(), font.clone(), INK);
            let values: Vec<_> = line
                .values
                .iter()
                .map(|(color, name)| {
                    let text = painter.layout_no_wrap(name.clone(), font.clone(), MUTE);
                    (*color, text)
                })
                .collect();
            (head, values)
        })
        .collect();
    let width = |(head, values): &Row| {
        let values: f32 = values
            .iter()
            .map(|(color, text)| {
                GAP + text.size().x + if color.is_some() { CHIP + 4.0 } else { 0.0 }
            })
            .sum();
        head.size().x + values
    };
    let wide = rows.iter().map(width).fold(0.0, f32::max);
    let size = vec2(wide + 2.0 * PAD, ROW * rows.len() as f32 + 2.0 * PAD);
    let frame = Align2::LEFT_BOTTOM.anchor_size(rect.left_bottom() + vec2(12.0, -12.0), size);
    Some(Laid { frame, rows })
}

/// 置いた凡例を描く。描いた四角を返す。
pub fn paint(painter: &Painter, laid: Laid) -> Rect {
    let Laid { frame, rows } = laid;
    painter.rect_filled(frame, CornerRadius::same(6), UNDER);
    for (n, (head, values)) in rows.into_iter().enumerate() {
        let top = frame.top() + PAD + ROW * n as f32;
        let mut x = frame.left() + PAD;
        let wide = head.size().x;
        painter.galley(pos2(x, top), head, INK);
        x += wide;
        for (color, text) in values {
            x += GAP;
            if let Some(color) = color {
                let square = Rect::from_min_size(pos2(x, top + 3.0), vec2(CHIP, CHIP));
                painter.rect_filled(square, CornerRadius::same(2), color);
                x += CHIP + 4.0;
            }
            let wide = text.size().x;
            painter.galley(pos2(x, top), text, MUTE);
            x += wide;
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use lightboard_core::board::Pace;

    use super::*;

    fn member(id: &str, model: Option<&str>) -> Member {
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some("software-engineer".to_owned()),
            project: Some("ai".to_owned()),
            task: Some(id.to_owned()),
            address: Some(id.to_owned()),
            org: None,
            lead: None,
            tier: None,
            model: model.map(str::to_owned),
            effort: None,
            since: 0,
            active: None,
            wait: None,
            still: None,
            pace: Pace::Quiet,
        }
    }

    #[test]
    fn 既定のルールでは凡例を出さない() {
        assert_eq!(
            lines(&Rules::STANDARD, &[member("a", Some("claude-x"))]),
            []
        );
    }

    #[test]
    fn 替えた置き場だけを並べ_色を替えた時は_値の色と_線と字の断りを出す() {
        let members: Vec<Member> = (0..8)
            .map(|n| member(&format!("m{n}"), Some(&format!("claude-m{n}"))))
            .chain([member("same", Some("claude-m0")), member("none", None)])
            .collect();
        let rules = Rules::STANDARD
            .with(Slot::Height, Item::Still)
            .with(Slot::Color, Item::Model);
        let lines = lines(&rules, &members);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "高さ（浮き）: 止まっている時間");
        assert_eq!(lines[0].values.len(), 4);
        assert!(lines[0].values.iter().all(|(color, _)| color.is_none()));
        assert_eq!(lines[1].text, "色: model");
        // 8 つの model のうち 6 つと、「ほか 2」。名は短い形で、色は図と同じ今居る値の組の色（どれも違う色）。
        assert_eq!(lines[1].values.len(), 7);
        let tints = Tints::of(Item::Model, &members);
        assert_eq!(
            lines[1].values[0],
            (Some(tints.get("claude-m0")), "m0".to_owned())
        );
        let mut colors: Vec<[u8; 4]> = lines[1].values[..6]
            .iter()
            .filter_map(|(color, _)| color.map(|color| color.to_array()))
            .collect();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), 6);
        assert_eq!(lines[1].values[6], (None, "ほか 2".to_owned()));
        assert_eq!(lines[2].text, "線・名札・一覧の字は役割の色");
        // 見た目の違いの数だけ並べる: 明るさは 1 つ（明るくなる所）、大きさは 3 つ。
        let few = Rules::STANDARD
            .with(Slot::Glow, Item::Still)
            .with(Slot::Size, Item::Effort);
        let few = super::lines(&few, &members);
        let texts = |line: &Line| -> Vec<String> {
            line.values.iter().map(|(_, name)| name.clone()).collect()
        };
        assert_eq!(texts(&few[0]), ["low まで", "medium", "high から"]);
        assert_eq!(texts(&few[1]), ["10 分から明るい"]);
        // 並びの在る項目を色に置くと、段の色を低い段から。
        let stepped = super::lines(&Rules::STANDARD.with(Slot::Color, Item::Pace), &members);
        let colors: Vec<_> = stepped[0].values.iter().map(|(color, _)| *color).collect();
        assert_eq!(colors, [Some(RAMP[0]), Some(RAMP[1]), Some(RAMP[2])]);
    }
}
