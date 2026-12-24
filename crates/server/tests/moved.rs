//! 前の URL からの送り: 置いたページや記録に残る link が、今の画面で開く。
mod common;

use axum::http::{StatusCode, header};
use common::{get, send, settings};
use lightboard_core::{clock, query};

const ID: &str = "019a0000-0000-7000-8000-000000000003";

/// `path` の答えの status と、送り先。
async fn asked(path: &str) -> (StatusCode, Option<String>) {
    let (status, headers, _) = send(&lightboard::app(&settings()), get(path)).await;
    let to = headers.get(header::LOCATION);
    // 送り先を、ブラウザに覚えさせない。
    if to.is_some() {
        assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{path}");
    }
    (status, to.map(|to| to.to_str().unwrap().to_owned()))
}

#[tokio::test]
async fn 前の_url_を_今の画面へ_308_で送る() {
    let session = format!("/graph/network?session={ID}");
    for (old, new) in [
        // セッションの前の画面。
        (format!("/actors/{ID}"), session.clone()),
        (
            format!("/actors/{ID}?label=a:b&from=2026-12-01"),
            session.clone(),
        ),
        // 前のタイムライン。知らない引数は落とす。
        ("/graph/timeline".to_owned(), "/graph/network".to_owned()),
        (
            "/graph/timeline?label=tpm.key:t-1&from=2026-12-01&view=x&to=2026-12-02".to_owned(),
            "/graph/network?label=tpm.key:t-1&from=2026-12-01&to=2026-12-02".to_owned(),
        ),
        // 相関図の横の盤だけを返していた path。
        (format!("/graph/network/session/{ID}"), session.clone()),
        (
            format!("/graph/network/actor/{ID}?from=2026-12-01&actor=x"),
            format!("/graph/network?from=2026-12-01&session={ID}"),
        ),
        (
            "/graph/network/task/AI-82?label=a:b".to_owned(),
            "/graph/network?label=a:b&task=AI-82".to_owned(),
        ),
        // 引数の前の名。ほかの引数と並びは残し、今の名も在れば、そちらを取る。
        (format!("/graph/network?actor={ID}"), session),
        (
            format!("/pages/?q=%E6%B0%B4&actor={ID}&open=%2Fp%2Ft-1%2Fplan-1.html"),
            format!("/pages/?q=%E6%B0%B4&session={ID}&open=%2Fp%2Ft-1%2Fplan-1.html"),
        ),
        (
            "/pages/?actor=old&session=new".to_owned(),
            "/pages/?session=new".to_owned(),
        ),
        // 終わりの「/」の在る無し。
        ("/pages".to_owned(), "/pages/".to_owned()),
        (
            format!("/pages?actor={ID}"),
            format!("/pages/?session={ID}"),
        ),
        ("/usage?role=tpm".to_owned(), "/usage/?role=tpm".to_owned()),
        ("/four-keys".to_owned(), "/four-keys/".to_owned()),
        ("/messages/".to_owned(), "/messages".to_owned()),
        ("/messages/tasks/".to_owned(), "/messages/tasks".to_owned()),
        (
            "/messages/tasks/AI-82/?at=n".to_owned(),
            "/messages/tasks/AI-82?at=n".to_owned(),
        ),
    ] {
        let to = (StatusCode::PERMANENT_REDIRECT, Some(new.clone()));
        assert_eq!(asked(&old).await, to, "{old}");
        // 送り先は、もう送らない。
        assert_eq!(asked(&new).await, (StatusCode::OK, None), "{new}");
    }
}

#[tokio::test]
async fn 前のセッションの一覧は_同じ期間の相関図へ送る() {
    let to = |path: &'static str| async move {
        let (status, to) = asked(path).await;
        assert_eq!(status, StatusCode::PERMANENT_REDIRECT, "{path}");
        to.unwrap()
    };
    // 期間の名を替え、初めのラベルだけを残し、一覧だけの引数と空の値を落とす。
    let sent = "/actors/?label=a:b&label=c:d&active_from=2026-12-01&active_to=2026-12-02&sort=x";
    assert_eq!(
        to(sent).await,
        "/graph/network?label=a:b&from=2026-12-01&to=2026-12-02"
    );
    // 期間が無ければ、前の一覧の既定（直近 7 日）を付ける。
    for path in ["/actors", "/actors/?active_from="] {
        let to = to(path).await;
        let pairs = query::parse(to.strip_prefix("/graph/network").unwrap());
        let at = |name: &str| clock::parse(query::one(&pairs, name).unwrap()).unwrap();
        assert_eq!(at("to") - at("from"), 7 * 24 * 60 * 60 * 1000, "{to}");
    }
}

#[tokio::test]
async fn 知らない_path_は_送らない() {
    for path in [
        "/actors/a/b",
        "/actors/%E3%81%82",
        "/graph/network/session/",
        "/graph/network/lanes",
        "/graph/network/other/1",
        "/no/such/",
        "//example.com/",
        "/api/home/",
    ] {
        assert_eq!(asked(path).await, (StatusCode::NOT_FOUND, None), "{path}");
    }
}
