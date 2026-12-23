//! 期間の試みを、新しい方から、数と時間の内で読む。callboard の試験を写した物。
mod common;

use axum::Router;
use axum::extract::RawQuery;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use common::network::ok;
use common::{Fake, json as answer, settings_with};
use lightboard::upstream::actions_stopwatch::{DRAW_TIMEOUT, MAX_ATTEMPTS};
use lightboard::upstream::{Failure, Upstreams};
use lightboard_core::clock;
use lightboard_core::period::{Window, parse};
use lightboard_core::query::{self, one};
use serde_json::{Value, json};
use tokio::time::Instant;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

/// 期間の始め（この 3 日を読む）。
fn start() -> i64 {
    parse("2026-12-01T00:00:00Z").unwrap()
}

/// 始まりと終わり（期間の始めからの時間）: 1 日目に 1〜3、2 日目に 4・5、2 日目と 3 日目をまたぐ 6、3 日目に 7。
const RUNS: [(i64, i64); 7] = [
    (2, 4),
    (7, 9),
    (12, 14),
    (26, 28),
    (31, 33),
    (46, 50),
    (60, 62),
];

/// 古い日を聞かれた時の、応え方。
#[derive(Clone, Copy)]
enum Old {
    Silent,
    Broken,
}

/// 初めの `count` 個の試みを、聞かれた期間に掛かる物だけ、古い順に 2 つずつのページで返す。期間の始めが `until` 日目より前なら、
/// `old` のとおりにする。
async fn fake(count: usize, until: i64, old: Old) -> Fake {
    let page = move |RawQuery(q): RawQuery| async move {
        let pairs = query::parse(q.as_deref().unwrap_or_default());
        let hours = |name| (parse(one(&pairs, name).unwrap()).unwrap() - start()) / HOUR;
        let (from, to) = (hours("from"), hours("to"));
        if from < until * 24 {
            match old {
                Old::Silent => std::future::pending::<()>().await,
                Old::Broken => return answer(StatusCode::INTERNAL_SERVER_ERROR, "{}"),
            }
        }
        let hits: Vec<Value> = (1..)
            .zip(&RUNS[..count])
            .filter(|(_, (start, end))| *start < to && *end > from)
            .map(|(id, (hours, _))| attempt(id, *hours))
            .collect();
        let skip = one(&pairs, "nextToken").map_or(0, |token| token.parse().unwrap());
        paged(&hits, skip)
    };
    Fake::start(Router::new().route("/api/run-timelines", get(page))).await
}

fn attempt(id: i64, hours: i64) -> Value {
    json!({
        "repo": "octo/hello", "runId": id, "attempt": 1, "runNumber": id,
        "workflow": "ci", "event": "push", "status": "completed", "url": "https://example.com/",
        "startedAt": clock::iso(start() + hours * HOUR), "hitTimeLimit": false, "jobsKnown": true,
        "seenAt": "2026-12-09T00:00:00Z", "waiting": [], "running": [],
    })
}

fn paged(hits: &[Value], skip: usize) -> Response {
    let end = hits.len().min(skip + 2);
    let mut body = json!({"timelines": hits[skip..end]});
    if end < hits.len() {
        body["nextToken"] = json!(end.to_string());
    }
    ok(&body)
}

/// 読んだ試みの id（小さい順）と、途中で止めたか。
async fn read(fake: &Fake, max: usize) -> Result<(Vec<i64>, bool), Failure> {
    let url = fake.url();
    let upstreams = Upstreams::new(&settings_with(&[(
        "LIGHTBOARD_ACTIONS_STOPWATCH_URL",
        &url,
    )]));
    let window = Window {
        from: start(),
        to: start() + 3 * DAY,
    };
    let deadline = Instant::now() + DRAW_TIMEOUT;
    let stopwatch = upstreams.actions_stopwatch.unwrap();
    let read = stopwatch.attempts(window, deadline, max).await?;
    let mut ids: Vec<i64> = read.timelines.iter().map(|t| t.run_id).collect();
    ids.sort_unstable();
    Ok((ids, read.truncated))
}

#[tokio::test]
async fn 日の境をまたぐ試みも_1_度だけ入れて_みな読む() {
    let fake = fake(7, 0, Old::Silent).await;
    let all = ((1..=7).collect(), false);
    assert_eq!(read(&fake, MAX_ATTEMPTS).await, Ok(all));
}

#[tokio::test]
async fn 数の上限で止めたら_新しい日を残し_読み終えていない日は捨てる() {
    let fake = fake(7, 0, Old::Silent).await;
    assert_eq!(read(&fake, 6).await, Ok((vec![4, 5, 6, 7], true)));
}

#[tokio::test]
async fn いちばん新しい日だけで上限を越えたら_読めた分を返す() {
    let fake = fake(7, 0, Old::Silent).await;
    let (ids, truncated) = read(&fake, 1).await.unwrap();
    assert!(!ids.is_empty() && truncated, "{ids:?}");
}

#[tokio::test]
async fn 古い日が聞けなければ_読めた新しい日を残す() {
    for old in [Old::Silent, Old::Broken] {
        let fake = fake(7, 1, old).await;
        let newer = (vec![4, 5, 6, 7], true);
        assert_eq!(read(&fake, MAX_ATTEMPTS).await, Ok(newer));
    }
}

#[tokio::test]
async fn 新しい日に試みが無くても_読めたとする() {
    let fake = fake(3, 1, Old::Silent).await;
    assert_eq!(read(&fake, MAX_ATTEMPTS).await, Ok((vec![], true)));
}

#[tokio::test]
async fn いちばん新しい日が聞けなければ_誤り() {
    let fake = fake(7, 3, Old::Broken).await;
    assert!(read(&fake, MAX_ATTEMPTS).await.is_err());
}
