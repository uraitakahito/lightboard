//! 窓の右下の角の、画面の版と今の日時の透かし（roster の t-6hm3・AI-135）。data は作り物。
mod common;

use std::time::Duration;

use common::{NOW, answer_fetch, harness, sized};
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightboard_app::{App, Failure, Lang, mark};
use lightboard_core::messages::{Message, Messages};

/// 透かしの字（版は書き込まず、画面に埋めた版から組む。日時は試験の今の日本時間）。
fn text() -> String {
    format!(
        "lightboard {} · 2026-11-23 12:34:56 JST",
        env!("CARGO_PKG_VERSION")
    )
}

fn mark_rect(harness: &Harness<'_, App>) -> Rect {
    harness
        .ctx
        .memory(|memory| memory.area_rect(mark::id()))
        .expect("透かしが在る")
}

#[test]
fn どの画面にも_右下の角に版と日時の透かしを_1_つ出す() {
    for lang in [Lang::Ja, Lang::En] {
        for path in [
            "/",
            "/board",
            "/timeline",
            "/pages/",
            "/messages",
            "/messages/tasks",
            "/settings/about",
            "/settings/sound",
        ] {
            let harness = harness(App::new(lang, path, ""));
            let shown = harness.query_all_by_label(&text()).count();
            assert_eq!(shown, 1, "{lang:?} {path}");
            // 右下の角（窓は 1280×800）。
            let rect = mark_rect(&harness);
            assert!(
                rect.right() > 1200.0 && rect.bottom() > 780.0 && rect.bottom() <= 800.0,
                "{lang:?} {path}: {rect:?}"
            );
            // 窓の下の端から空けた高さの内に収まる。
            assert!(
                rect.top() >= 800.0 - mark::ROOM,
                "{lang:?} {path}: {rect:?}"
            );
        }
    }
}

#[test]
fn 透かしは押せず_押しは下の物へ通る() {
    let harness = harness(App::new(Lang::Ja, "/", ""));
    let center = mark_rect(&harness).center();
    let at = harness.ctx.layer_id_at(center).map(|layer| layer.id);
    assert_ne!(at, Some(mark::id()));
}

fn message(n: usize) -> Message {
    Message {
        project: "garden".to_owned(),
        id: format!("m-{n}"),
        key: Some("T-7.review".to_owned()),
        heading: "request".to_owned(),
        from: "herdr:rose".to_owned(),
        to: "herdr:tulip".to_owned(),
        text: format!("本文 m-{n}"),
        sent_at: 1_795_300_000_000,
        state: "delivered".to_owned(),
        delivered_at: None,
        via: None,
        deliveries: None,
        reply_to: None,
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
        updated_at: 1_795_300_000_000,
    }
}

#[test]
fn 一覧を終わりまで巻いても_最後の行は透かしの下に入らない() {
    let answer = Messages {
        messages: (0..80).map(message).collect(),
        next: None,
        counts: None,
    };
    let body: Result<Vec<u8>, Failure> = Ok(serde_json::to_vec(&answer).unwrap());
    let mut app = App::new(Lang::Ja, "/messages", "");
    answer_fetch(&mut app, "/api/messages", body);
    let mut harness = harness(app);
    for _ in 0..60 {
        harness.key_press(Key::PageDown);
        harness.run();
    }
    let mark = mark_rect(&harness);
    let last = harness.get_by_label_contains("本文 m-79").rect();
    assert!(
        last.bottom() <= mark.top(),
        "最後の行 {last:?} が透かし {mark:?} の下に入る"
    );
}

#[test]
fn 狭い窓でも_透かしは左の端を越えない() {
    for lang in [Lang::Ja, Lang::En] {
        let harness = sized(App::new(lang, "/", ""), egui::vec2(360.0, 640.0));
        let rect = mark_rect(&harness);
        assert!(
            rect.left() >= 0.0 && rect.right() <= 360.0,
            "{lang:?}: {rect:?}"
        );
    }
}

#[test]
fn 次の秒の境目に_描き直しを頼む() {
    // 試験の今は 12:34:56.789 なので、次の秒まで 211 ミリ秒。
    assert_eq!(mark::next_second(NOW), Duration::from_millis(211));
    assert_eq!(mark::next_second(1_000), Duration::from_secs(1));
    assert_eq!(mark::next_second(1_999), Duration::from_millis(1));
    assert_eq!(mark::next_second(-1), Duration::from_millis(1));
}
