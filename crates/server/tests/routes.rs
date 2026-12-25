//! `GET /api/board/routes/{id}`: 古い道を message-records から読む。message-records が道の id で絞れない版（4.2.0 より前）か、版を読めない
//! 時は聞かない（4.1.0 以下は道の id を読み捨てて、絞らずに全部を返す）。記録は作り物。
mod common;

use axum::Router;
use axum::http::StatusCode;
use common::castlist::asked;
use common::message_records::{fixed, list, message};
use common::{Fake, healthy, read, settings_with};
use lightboard_core::routes::Read;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};

fn app(url: &str) -> Router {
    lightboard::app(&settings_with(&[("LIGHTBOARD_MESSAGE_RECORDS_URL", url)]))
}

/// 道の記録 2 件と、道に入っていない記録 1 件（絞らない上流は、これも返す）。
fn rows() -> Value {
    let on = |id: &str, more: Value| {
        let mut row = message("p", id, more);
        row["routeId"] = json!("r-1");
        row
    };
    json!({"messages": [
        on("r-2", json!({"heading": "done", "from": "K", "to": "tpm", "replyTo": "r-1", "causeBy": "reply",
            "sentAt": "2026-11-24T00:10:00Z"})),
        message("p", "x-1", json!({"heading": "ask-tpm", "from": "L", "to": "tpm"})),
        on("r-1", json!({"heading": "brief", "from": "tpm", "to": "K", "causeBy": "opened"})),
    ]})
}

#[tokio::test]
async fn message_records_が_4_2_0_なら_道の_id_で聞き_道の記録だけで組む() {
    let message_records = Fake::start(healthy("4.2.0").merge(list(rows()))).await;
    let answer: Section<Read> = read(&app(&message_records.url()), "/api/board/routes/r-1").await;
    let Section::Ready(Read {
        route: Some(route),
        partial: false,
    }) = answer
    else {
        panic!("道が無い: {answer:?}");
    };
    assert_eq!(route.id, "r-1");
    assert!(!route.old);
    let heads: Vec<&str> = route.steps.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(heads, ["brief", "done"]);
    let asked = asked(&message_records, "/api/messages");
    assert_eq!(asked.len(), 1);
    assert!(asked[0].contains(&("routeId".to_owned(), "r-1".to_owned())));
    assert!(
        !asked[0].iter().any(|(name, _)| name == "project"),
        "project をまたいで聞く"
    );
}

#[tokio::test]
async fn message_records_が_4_1_0_か_版を読めない時は_道の_id_で聞かない() {
    let not_found = fixed("/healthz", StatusCode::NOT_FOUND, json!({}));
    for health in [healthy("4.1.0"), healthy("v4.1.9"), not_found] {
        // 4.1.0 は道の id を読み捨てて全部を返す（道に入っていない記録も）。
        let message_records = Fake::start(health.merge(list(rows()))).await;
        let answer: Section<Read> =
            read(&app(&message_records.url()), "/api/board/routes/r-1").await;
        assert_eq!(
            answer,
            Section::Failed(Text::new("board-routes-unreadable"))
        );
        assert!(asked(&message_records, "/api/messages").is_empty());
    }
}

#[tokio::test]
async fn 版より新しい_message_records_も聞く() {
    for version in ["4.10.0", "5.0.0", "4.2.1-rc.1"] {
        let message_records = Fake::start(healthy(version).merge(list(rows()))).await;
        let answer: Section<Read> =
            read(&app(&message_records.url()), "/api/board/routes/r-1").await;
        assert!(
            matches!(answer, Section::Ready(Read { route: Some(_), .. })),
            "{version}"
        );
    }
}
