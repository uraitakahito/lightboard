//! 偽の castlist の、使用量の行（ListUsage）とセッション（ListSessions）。callboard の試験の見本から写した（作り物の data）。
use std::time::Duration;

use axum::Router;
use axum::extract::RawQuery;
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use lightboard_core::query::{one, parse};
use serde_json::{Value, json};

use super::{Fake, json as answer};

pub const PM: &str = "019a0000-0000-7000-8000-000000000001";
pub const TPM: &str = "019a0000-0000-7000-8000-000000000002";
pub const SE1: &str = "019a0000-0000-7000-8000-000000000003";
pub const SE2: &str = "019a0000-0000-7000-8000-000000000004";

/// 使用量の行。`counts` は、リクエストの数・額・最大の total input tokens・段（番号・リクエストの数・額）。
pub fn row(
    session: &str,
    agent: Option<&str>,
    at: &str,
    (requests, cost, peak): (i64, i64, i64),
    buckets: &[(i32, i64, i64)],
) -> Value {
    let buckets: Vec<Value> = buckets
        .iter()
        .map(|(bucket, requests, cost)| json!({"bucket": bucket, "apiRequestCount": requests, "costMicroUsd": cost}))
        .collect();
    let mut row = json!({
        "id": "u-1", "sessionId": session, "model": "claude-opus-5-5", "speed": "standard", "serviceTier": "standard",
        "fromAt": at, "toAt": at, "apiRequestCount": requests,
        "inputTokens": 10, "outputTokens": 20, "cacheReadTokens": 30, "cacheWrite5mTokens": 0, "cacheWrite1hTokens": 40,
        "webSearchRequests": 0, "webFetchRequests": 0, "costMicroUsd": cost, "peakTotalInputTokens": peak,
        "buckets": buckets, "sentAt": at, "receivedAt": at, "clockSkew": false,
    });
    if let Some(agent) = agent {
        row["agent"] = json!(agent);
    }
    row
}

/// 見本の行。額の計は $7.26、リクエストは 16。se.1 の main は同じ時・同じ種類の行が 2 つ在る。
pub fn rows() -> Vec<Value> {
    let hour = "2026-11-22T01:40:00Z";
    vec![
        row(
            SE1,
            None,
            hour,
            (3, 1_500_000, 61_000),
            &[(1, 1, 500_000), (2, 2, 1_000_000)],
        ),
        row(SE1, None, hour, (2, 500_000, 230_000), &[(9, 2, 500_000)]),
        row(
            SE1,
            Some("Explore"),
            hour,
            (4, 250_000, 30_000),
            &[(1, 4, 250_000)],
        ),
        row(
            SE2,
            None,
            "2026-11-22T02:10:00Z",
            (5, 2_000_000, 120_000),
            &[(0, 1, 100_000), (4, 4, 1_900_000)],
        ),
        row(
            TPM,
            None,
            hour,
            (1, 3_000_000, 990_000),
            &[(39, 1, 3_000_000)],
        ),
        row(PM, None, hour, (1, 10_000, 10_000), &[(0, 1, 10_000)]),
    ]
}

/// 行に出てきたセッション。se.1 は課題のラベルが 2 つ、se.2 は `tpm.key` だけ、tpm.1 は役割だけ、pm.1 は無し。
pub fn sessions() -> Vec<Value> {
    [
        (
            SE1,
            "se.1",
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-1", "tpm.key": "t-old"}),
        ),
        (
            SE2,
            "se.2",
            json!({"tpm.role": "software-engineer", "tpm.key": "t-2"}),
        ),
        (TPM, "tpm.1", json!({"tpm.role": "tpm"})),
        (PM, "pm.1", json!({})),
    ]
    .map(|(id, name, labels)| json!({"id": id, "name": name, "labels": labels}))
    .to_vec()
}

/// ListUsage の答えの 1 ページ。`next` が在れば、次のページの印を付ける。
pub fn page(rows: Vec<Value>, sessions: Vec<Value>, next: Option<&str>) -> Value {
    let mut page = json!({"asOf": "2026-11-22T06:00:00Z", "usage": rows, "sessions": sessions});
    if let Some(next) = next {
        page["nextToken"] = json!(next);
    }
    page
}

/// 期間に稼働したセッション（ListSessions の行）。役割は se 2・tpm 1、課題は t-1 に 2・t-2 に 1。pm.1 は effort が無い。
pub fn active() -> Vec<Value> {
    [
        (
            SE1,
            "se.1",
            Some("medium"),
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-1", "tpm.launch": "l-1"}),
        ),
        (
            SE2,
            "se.2",
            Some("high"),
            json!({"tpm.role": "software-engineer", "tpm.subject": "t-2", "tpm.key": "t-2"}),
        ),
        (
            TPM,
            "tpm.1",
            Some("medium"),
            json!({"tpm.role": "tpm", "tpm.subject": "t-1"}),
        ),
        (PM, "pm.1", None, json!({})),
    ]
    .map(|(id, name, effort, labels)| {
        let at = "2026-11-22T01:00:00Z";
        let mut row = json!({
            "id": id, "name": name, "kind": "ai", "issuer": "test", "sentAt": at, "receivedAt": at, "clockSkew": false,
            "labels": labels, "present": true, "inferred": false, "url": format!("http://127.0.0.1/sessions/{id}"),
        });
        if let Some(effort) = effort {
            row["effort"] = json!(effort);
        }
        row
    })
    .to_vec()
}

/// 上流の誤りの答え。
pub fn refusal(status: StatusCode, kind: &'static str, message: &str) -> Response {
    let body = json!({"message": message}).to_string();
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        body,
    )
        .into_response()
}

/// ListUsage の道: `pages[0]` は印の無い問いへ、`pages[n]` は `nextToken=p<n>` の問いへ返す（ほかの印は 400）。
/// `slow` ページ目の問いには、`delay` 待ってから答える。
pub fn usage_route(pages: Vec<Value>, slow: Option<(usize, Duration)>) -> Router {
    Router::new().route(
        "/api/usage",
        get(move |RawQuery(query): RawQuery| {
            let pairs = parse(query.as_deref().unwrap_or_default());
            let n = match one(&pairs, "nextToken") {
                None => Some(0),
                Some(token) => token.strip_prefix('p').and_then(|n| n.parse().ok()),
            };
            let page = n.and_then(|n: usize| pages.get(n).cloned());
            async move {
                if let Some((_, delay)) = slow.filter(|(slow, _)| n == Some(*slow)) {
                    tokio::time::sleep(delay).await;
                }
                match page {
                    Some(page) => answer(StatusCode::OK, &page.to_string()),
                    None => refusal(
                        StatusCode::BAD_REQUEST,
                        "ValidationException",
                        "nextToken が読めない",
                    ),
                }
            }
        }),
    )
}

/// ListSessions の道。どの問いにも、`delay` 待ってから `page` を返す。
pub fn sessions_route(page: Value, delay: Duration) -> Router {
    Router::new().route(
        "/api/sessions",
        get(move || {
            let page = page.to_string();
            async move {
                tokio::time::sleep(delay).await;
                answer(StatusCode::OK, &page)
            }
        }),
    )
}

pub fn active_page() -> Value {
    json!({"asOf": "2026-11-22T06:00:00Z", "sessions": active()})
}

/// `pages` を返す偽の castlist（セッションは [`active`]）。
pub async fn start(pages: Vec<Value>) -> Fake {
    Fake::start(usage_route(pages, None).merge(sessions_route(active_page(), Duration::ZERO))).await
}

/// 見本の 1 ページを返す偽の castlist。
pub async fn sample() -> Fake {
    start(vec![page(rows(), sessions(), None)]).await
}

/// `path` が受けた問いの引数を、問いごとに。
pub fn asked(fake: &Fake, path: &str) -> Vec<Vec<(String, String)>> {
    fake.seen()
        .iter()
        .filter_map(|seen| {
            let (at, query) = seen.uri.split_once('?').unwrap_or((&seen.uri, ""));
            (at == path).then(|| parse(query))
        })
        .collect()
}
