//! `GET /healthz`: lightboard 自身が生きているか。
mod common;

use axum::http::{StatusCode, header};
use common::{get, send, settings};
use serde_json::Value;

#[tokio::test]
async fn 上流が止まっていても_ok_と版と今の時刻を返す() {
    let (status, headers, body) = send(&lightboard::app(&settings()), get("/healthz")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(headers[header::CONTENT_TYPE], "application/json");
    let json: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
    let now = json["now"].as_str().unwrap();
    assert!(
        time::OffsetDateTime::parse(now, &time::format_description::well_known::Rfc3339).is_ok(),
        "{now}"
    );
    assert_eq!(json.as_object().unwrap().len(), 3, "{body}");
}
