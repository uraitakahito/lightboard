//! `GET /api/board/members/{id}`: 現況のメンバーの板の材料。何を聞くか・人に結ぶか・どれかが読めない時。記録は作り物。
mod common;

use std::collections::HashMap;

use axum::Router;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::routing::get as on_get;
use common::artifact_shelf::{FILES, PAGES, file, page};
use common::castlist::asked;
use common::message_records::{fixed, message};
use common::{Fake, NOWHERE, NOWHERE_TOO, get, problem, read, send, settings_with};
use lightboard_core::board::MemberPanel;
use lightboard_core::query::one;
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::{Value, json};
use time::Duration;
use time::format_description::well_known::Rfc3339;

const GARDEN: &str = "019a0000-0000-7000-8000-000000000001";
const MAKER: &str = "019a0000-0000-7000-8000-000000000002";
const POND: &str = "019a0000-0000-7000-8000-000000000003";
const DIRECTOR: &str = "019a0000-0000-7000-8000-000000000004";

fn ago(minutes: i64) -> String {
    let at = common::now() - Duration::minutes(minutes);
    at.format(&Rfc3339).unwrap()
}

fn session(id: &str, name: &str, minutes: i64, labels: Value) -> Value {
    json!({
        "id": id, "name": name, "kind": "ai", "issuer": "test", "sentAt": ago(minutes), "receivedAt": ago(minutes),
        "clockSkew": false, "labels": labels, "firstEnteredAt": ago(minutes), "present": true, "inferred": false,
        "url": format!("/timeline?session={id}"),
    })
}

/// 2 つの班（garden・pond）の TPM と、garden の SWE。`org` なら組織 `org` の下に置き（班の TPM の宛先は名簿の Key
/// `tpm/<班>`）、Director も居る。組織が無ければ、どちらの TPM も宛先は `tpm`。
fn sessions(org: bool) -> Value {
    let tpm = |project: &str, team: &str| {
        let mut labels = json!({"tpm.project": project, "tpm.role": "tpm"});
        if org {
            labels["tpm.org"] = json!("org");
            labels["tpm.key"] = json!(format!("tpm/{team}"));
        }
        labels
    };
    let maker =
        json!({"tpm.project": "/w/garden", "tpm.role": "software-engineer", "tpm.key": "T-1"});
    let director = json!({"tpm.project": "/w/eng", "tpm.role": "director", "tpm.org": "org", "tpm.key": "director"});
    let mut rows = vec![
        session(GARDEN, "garden-tpm.1", 62, tpm("/w/garden", "garden")),
        session(POND, "pond-tpm.1", 61, tpm("/w/pond", "pond")),
        session(MAKER, "t-1-swe.1", 60, maker),
    ];
    if org {
        rows.insert(0, session(DIRECTOR, "director.1", 63, director));
    }
    json!({ "asOf": ago(0), "sessions": rows })
}

fn record(project: &str, id: &str, [from, to]: [&str; 2], minutes: i64) -> Value {
    let more = json!({"heading": "ask-tpm", "from": from, "to": to, "sentAt": ago(minutes), "state": "delivered"});
    message(project, id, more)
}

/// 全ての記録。班 garden と pond の TPM は、どちらも班の中では宛先 `tpm`。
fn records() -> Vec<Value> {
    // 交代の前のセッション（今居ない）が送った、いちばん新しい物。送り手のセッションで前の者に結ぶので、T-1 の板には入らず、
    // 受けた garden の TPM の板には入る。
    let mut before = record("-w-garden", "g-0", ["T-1", "tpm"], 0);
    before["sender"] = json!({
        "issuer": "test", "ref": "x", "resolvedAt": ago(0),
        "session": { "id": "019a0000-0000-7000-8000-000000000009", "name": "t-1-swe.0", "kind": "ai" },
    });
    vec![
        before,
        record("-w-garden", "g-1", ["T-1", "tpm"], 1),
        record("-w-garden", "g-2", ["tpm", "T-1"], 2),
        record("-w-garden", "g-3", ["T-1", "tpm"], 3),
        record("-w-garden", "g-4", ["tpm", "T-1"], 4),
        record("-w-garden", "g-5", ["T-1", "tpm"], 5),
        record("-w-garden", "g-6", ["tpm", "T-1"], 6),
        // 別の班の、同じ宛先の名の物（混ざってはいけない）。
        record("-w-pond", "p-1", ["P-1", "tpm"], 0),
        // 組織の中の、garden の TPM と Director の物。
        record("org", "o-1", ["tpm/garden", "director"], 7),
        record("org", "o-2", ["director", "tpm/pond"], 8),
    ]
}

/// message-records と同じく、project・送り手・受け手で絞り、新しい順に `maxResults` 件返す。
fn message_records() -> Router {
    let route = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        let is = |row: &Value, field: &str, name: &str| {
            query.get(name).is_none_or(|want| row[field] == *want)
        };
        let limit = query.get("maxResults").map_or(100, |n| n.parse().unwrap());
        let mut rows: Vec<Value> = records()
            .into_iter()
            .filter(|row| {
                is(row, "project", "project") && is(row, "from", "from") && is(row, "to", "to")
            })
            .collect();
        rows.sort_by(|a, b| b["sentAt"].as_str().cmp(&a["sentAt"].as_str()));
        rows.truncate(limit);
        common::json(StatusCode::OK, &json!({ "messages": rows }).to_string())
    });
    Router::new().route("/api/messages", route)
}

fn shelf() -> Router {
    let route = on_get(|| async {
        let pages: Vec<Value> = (1..=3).map(|n| page("T-1", "plan", n, json!({}))).collect();
        common::json(StatusCode::OK, &json!({ "pages": pages }).to_string())
    });
    // 照らしの結果（local-114）: MAKER は reads.json を 2 つ（新しい順）と、名の似た写しを置き、POND は読めない中身を置いた。
    let files = on_get(|Query(query): Query<HashMap<String, String>>| async move {
        let reads = |key: &str, n: u32| {
            file(
                "reads",
                "json",
                "application/json",
                json!({"key": key, "n": n.to_string(), "path": format!("/p/{key}/files/reads-{n}.json")}),
            )
        };
        let found = match query.get("session").map(String::as_str) {
            Some(MAKER) => vec![
                file(
                    "read-0123456789ab",
                    "txt",
                    "text/plain",
                    json!({"key": "reads"}),
                ),
                reads("T-1", 2),
                reads("T-1", 1),
            ],
            Some(POND) => vec![reads("T-2", 1)],
            _ => Vec::new(),
        };
        common::json(StatusCode::OK, &json!({ "files": found }).to_string())
    });
    let newest = on_get(|| async { common::json(StatusCode::OK, &reads_json(2).to_string()) });
    let older = on_get(|| async { common::json(StatusCode::OK, &reads_json(1).to_string()) });
    let broken = on_get(|| async { common::json(StatusCode::OK, "{\"version\": 1, \"rows\": 3}") });
    Router::new()
        .route(PAGES, route)
        .route(FILES, files)
        .route("/p/T-1/files/reads-2.json", newest)
        .route("/p/T-1/files/reads-1.json", older)
        .route("/p/T-2/files/reads-1.json", broken)
}

/// roster が置く照らしの結果（作り物）。`read` は読んだ数。
fn reads_json(read: u32) -> Value {
    json!({
        "version": 1, "checkedAt": "2027-01-02T00:00:00.000Z", "compactions": 1, "ring": {"read": read, "expected": 4},
        "session": "s", "key": "T-1", "role": "software-engineer",
        "rows": [
            {"mark": "missing", "kind": "protocol", "path": "~/r/_shared/protocol.md", "reason": "after-compact"},
            {"mark": "ok", "kind": "user", "path": "~/.config/claude/CLAUDE.md", "copy": "http://127.0.0.1:8801/p/reads/files/read-0123456789ab-1.txt"},
        ],
    })
}

fn app(castlist: &str, message_records: &str, shelf: &str) -> Router {
    lightboard::app(&settings_with(&[
        ("LIGHTBOARD_CASTLIST_URL", castlist),
        ("LIGHTBOARD_MESSAGE_RECORDS_URL", message_records),
        ("LIGHTBOARD_ARTIFACT_SHELF_URL", shelf),
    ]))
}

struct Upstream {
    castlist: Fake,
    message_records: Fake,
    shelf: Fake,
}

async fn upstream(org: bool) -> Upstream {
    Upstream {
        castlist: Fake::start(fixed("/api/sessions", StatusCode::OK, sessions(org))).await,
        message_records: Fake::start(message_records()).await,
        shelf: Fake::start(shelf()).await,
    }
}

impl Upstream {
    fn app(&self) -> Router {
        app(
            &self.castlist.url(),
            &self.message_records.url(),
            &self.shelf.url(),
        )
    }
}

fn ids(panel: &MemberPanel) -> Vec<&str> {
    let hops = panel.messages.ready().unwrap();
    hops.iter().map(|hop| hop.id.as_str()).collect()
}

#[tokio::test]
async fn 送った物と受けた物を合わせ_新しい順に_5_件_端を今居る者に結び_交代の前のセッションが送った物は入れない()
 {
    let upstream = upstream(false).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{MAKER}")).await;
    assert_eq!(ids(&panel), ["g-1", "g-2", "g-3", "g-4", "g-5"]);
    let hops = panel.messages.ready().unwrap();
    assert_eq!(hops[0].from_id.as_deref(), Some(MAKER));
    assert_eq!(hops[0].to_id.as_deref(), Some(GARDEN));
    assert_eq!(hops[1].from_id.as_deref(), Some(GARDEN));
    assert_eq!(hops[1].to_id.as_deref(), Some(MAKER));

    // 宛先の名で、その者の project の中を、送り手と受け手で 1 度ずつ聞く（組織の外の者なので、組織の名では聞かない）。
    let asked = asked(&upstream.message_records, "/api/messages");
    let names = ["project", "from", "to", "maxResults"];
    let mut asks: Vec<[Option<&str>; 4]> = asked
        .iter()
        .map(|q| names.map(|name| one(q, name)))
        .collect();
    asks.sort();
    assert_eq!(
        asks,
        [
            [Some("-w-garden"), None, Some("T-1"), Some("10")],
            [Some("-w-garden"), Some("T-1"), None, Some("10")],
        ]
    );
}

#[tokio::test]
async fn ページは_送り手のセッションで_3_件聞く() {
    let upstream = upstream(false).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{MAKER}")).await;
    let pages = panel.pages.ready().unwrap();
    assert_eq!(pages.len(), 3);
    let asked = asked(&upstream.shelf, PAGES);
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "session"), Some(MAKER));
    assert_eq!(one(&asked[0], "maxResults"), Some("3"));
}

#[tokio::test]
async fn 班の_tpm_は_自分の班の中だけを聞き_同じ宛先の名の別の班の物は混ざらない() {
    let upstream = upstream(false).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{GARDEN}")).await;
    // どちらの班の TPM も宛先 `tpm`。pond の p-1 は入らない。交代の前のセッションから受けた g-0 は入る。
    assert_eq!(ids(&panel), ["g-0", "g-1", "g-2", "g-3", "g-4"]);
    let asked = asked(&upstream.message_records, "/api/messages");
    let projects: Vec<Option<&str>> = asked.iter().map(|q| one(q, "project")).collect();
    assert_eq!(projects, [Some("-w-garden"); 2]);
}

#[tokio::test]
async fn 組織の中の_director_との物は_組織の名で聞き_端を結ぶ() {
    let upstream = upstream(true).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{DIRECTOR}")).await;
    assert_eq!(ids(&panel), ["o-1", "o-2"]);
    let hops = panel.messages.ready().unwrap();
    assert_eq!(hops[0].from_id.as_deref(), Some(GARDEN));
    assert_eq!(hops[0].to_id.as_deref(), Some(DIRECTOR));
    assert_eq!(hops[1].to_id.as_deref(), Some(POND));
    let asked = asked(&upstream.message_records, "/api/messages");
    let mut projects: Vec<&str> = asked.iter().filter_map(|q| one(q, "project")).collect();
    projects.sort_unstable();
    projects.dedup();
    assert_eq!(projects, ["-w-eng", "org"]);
}

#[tokio::test]
async fn 今居ない_id_は_404() {
    let upstream = upstream(false).await;
    let (status, headers, body) = send(&upstream.app(), get("/api/board/members/nobody")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    problem(&headers, &body, "NotFound");
    assert!(asked(&upstream.message_records, "/api/messages").is_empty());
}

#[tokio::test]
async fn 読めない上流の節にだけ_訳を入れる() {
    let upstream = upstream(false).await;
    // message-records と置き場が読めない。
    let down = app(&upstream.castlist.url(), NOWHERE, NOWHERE_TOO);
    let panel: MemberPanel = read(&down, &format!("/api/board/members/{MAKER}")).await;
    let failed = |service: &str| {
        Text::new("upstream-failed")
            .with("service", service)
            .with("why", Text::new("upstream-unreachable"))
    };
    assert_eq!(panel.messages, Section::Failed(failed("message-records")));
    assert_eq!(panel.pages, Section::Failed(failed("artifact-shelf")));
    assert_eq!(panel.reads, Section::Failed(failed("artifact-shelf")));

    // castlist が読めなければ、メッセージは聞けない（誰の宛先か分からない）が、ページはセッションの id で聞ける。
    let down = app(
        NOWHERE,
        &upstream.message_records.url(),
        &upstream.shelf.url(),
    );
    let panel: MemberPanel = read(&down, &format!("/api/board/members/{MAKER}")).await;
    assert_eq!(panel.messages, Section::Failed(failed("castlist")));
    assert_eq!(panel.pages.ready().map(Vec::len), Some(3));
    assert!(asked(&upstream.message_records, "/api/messages").is_empty());
}

#[tokio::test]
async fn 起動時に読んだ物は_送り手のセッションの_いちばん新しい_reads_json_を読む() {
    let upstream = upstream(false).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{MAKER}")).await;
    let reads = panel.reads.ready().unwrap().as_ref().expect("置いてある");
    assert_eq!(reads.ring.read, 2);
    assert_eq!(reads.rows.len(), 2);
    assert_eq!(reads.rows[0].reason.as_deref(), Some("after-compact"));
    let asked = asked(&upstream.shelf, FILES);
    assert_eq!(asked.len(), 1);
    assert_eq!(one(&asked[0], "session"), Some(MAKER));
    assert_eq!(one(&asked[0], "q"), Some("reads.json"));
}

#[tokio::test]
async fn 起動時に読んだ物が無ければ_none_で_読めない中身なら節に訳を入れる() {
    let upstream = upstream(false).await;
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{GARDEN}")).await;
    assert_eq!(panel.reads, Section::Ready(None));
    let panel: MemberPanel = read(&upstream.app(), &format!("/api/board/members/{POND}")).await;
    let unreadable = Text::new("upstream-failed")
        .with("service", "artifact-shelf")
        .with("why", Text::new("upstream-unreadable"));
    assert_eq!(panel.reads, Section::Failed(unreadable));
}
