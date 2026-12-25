//! 偽の artifact-shelf の、ページと file の記録。callboard の試験の見本から写した（作り物の data）。
use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::message_records::fixed;

pub const SESSION: &str = "019a0000-0000-7000-8000-00000000000a";

pub const PAGES: &str = "/api/pages";
pub const FACETS: &str = "/api/pages/facets";
pub const REVIEWS: &str = "/api/reviews";
pub const FILES: &str = "/api/files";
pub const RULES: &str = "/api/files/rules";

/// ページの記録 1 件（要る欄だけ）に、`more` の欄を足した物。
pub fn page(key: &str, kind: &str, n: u32, more: Value) -> Value {
    let base = json!({
        "project": "p", "key": key, "kind": kind, "n": n.to_string(), "title": format!("{kind} の題"),
        "role": "software-engineer", "workspace": "workspace:1", "createdAt": "2026-11-24T00:00:00Z",
        "size": 10, "path": format!("/p/{key}/{kind}-{n}.html"),
    });
    with(base, more)
}

/// file の記録 1 件に、`more` の欄を足した物。
pub fn file(name: &str, ext: &str, media: &str, more: Value) -> Value {
    let base = json!({
        "project": "p", "key": "A-1", "name": name, "ext": ext, "n": "1", "type": media, "size": 512, "sha256": "cd",
        "role": "tpm", "workspace": "", "createdAt": "2026-11-23T15:00:00Z", "path": format!("/p/A-1/files/{name}-1.{ext}"),
    });
    with(base, more)
}

fn with(mut base: Value, more: Value) -> Value {
    for (name, value) in more.as_object().unwrap() {
        base[name] = value.clone();
    }
    base
}

/// castlist が名を答えた送り手。
pub fn sender(id: &str, name: &str) -> Value {
    json!({"issuer": "i", "ref": "ref:a", "session": {"id": id, "name": name, "kind": "ai"}, "resolvedAt": "2026-11-24T00:00:01Z"})
}

/// 候補の答え（GetPageFacets）。
pub fn facets() -> Value {
    let count = |value: &str, count: i64| json!({ "value": value, "count": count });
    json!({
        "waiting": 2, "answered": 1, "reviewWaiting": 3, "escalated": 4,
        "senders": [{ "value": SESSION, "count": 2, "note": "t-1-swe.1" }],
        "roles": [count("software-engineer", 3)],
        "workspaces": [{ "value": "workspace:1", "count": 3, "note": "A-1, B-2" }, count("", 1)],
        "kinds": [count("plan", 2)],
        "keys": [count("A-1", 4)],
        "projects": [count("p", 4)],
        "verdicts": [count("concerns", 1), count("approve", 2)],
    })
}

/// 上げられる物の決まり（GetFileRules）。
pub fn rules() -> Value {
    json!({ "types": [{ "ext": "png", "type": "image/png" }], "maxBytes": 16_777_216 })
}

/// 一覧と、見たレビューと、候補を返す道。
pub fn shelf(pages: Value, reviews: Value) -> Router {
    fixed(PAGES, StatusCode::OK, pages)
        .merge(fixed(REVIEWS, StatusCode::OK, reviews))
        .merge(fixed(FACETS, StatusCode::OK, facets()))
}
