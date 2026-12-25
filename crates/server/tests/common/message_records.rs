//! 偽の message-records の、メッセージの記録。callboard の試験の見本から写した（作り物の data）。
use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use serde_json::{Value, json};

use super::json as answer;

/// メッセージの記録 1 件（要る欄だけ。まだ届いていない）に、`more` の欄を足した物。
pub fn message(project: &str, id: &str, more: Value) -> Value {
    let mut out = json!({
        "project": project, "id": id, "heading": "request", "from": "t-1.swe.1", "to": "tpm",
        "text": "本文", "sentAt": "2026-11-24T00:00:00Z", "state": "waiting",
        "createdAt": "2026-11-24T00:00:01Z", "updatedAt": "2026-11-24T00:00:01Z",
    });
    for (name, value) in more.as_object().unwrap() {
        out[name] = value.clone();
    }
    out
}

/// 候補の答え（GetMessageFacets）。
pub fn facets() -> Value {
    let count = |value: &str, count: i64| json!({ "value": value, "count": count });
    json!({
        "states": [count("waiting", 2), count("delivered", 1)],
        "to": [count("tpm", 3)],
        "from": [count("pm.1", 2)],
        "keys": [count("A-1", 4)],
        "projects": [count("p", 4), count("q", 2)],
    })
}

/// 一覧の道（ListMessages）。いつも `list` を返す。
pub fn list(list: Value) -> Router {
    fixed("/api/messages", StatusCode::OK, list)
}

/// いつも同じ答えを返す道。
pub fn fixed(path: &str, status: StatusCode, body: Value) -> Router {
    let route = get(move || async move { answer(status, &body.to_string()) });
    Router::new().route(path, route)
}

pub const FACETS: &str = "/api/messages/facets";
