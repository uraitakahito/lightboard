//! 前の URL からの送り: 置いたページや記録に残る link が、今の画面で開く。
mod common;

use axum::http::{StatusCode, header};
use common::{get, send, settings, settings_with};
use lightboard::config::Settings;

const ID: &str = "019a0000-0000-7000-8000-000000000003";

/// `path` の答えの status と、送り先。
async fn asked(path: &str) -> (StatusCode, Option<String>) {
    asked_with(&settings(), path).await
}

/// `settings` で起こした時の、`path` の答えの status と、送り先。
async fn asked_with(settings: &Settings, path: &str) -> (StatusCode, Option<String>) {
    let (status, headers, _) = send(&lightboard::app(settings), get(path)).await;
    let to = headers.get(header::LOCATION);
    // 送り先を、ブラウザに覚えさせない。
    if to.is_some() {
        assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{path}");
    }
    (status, to.map(|to| to.to_str().unwrap().to_owned()))
}

#[tokio::test]
async fn 前の_url_を_今の画面へ_308_で送る() {
    for (old, new) in [
        // 引数の前の名。ほかの引数と並びは残し、今の名も在れば、そちらを取る。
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
        ("/timeline/".to_owned(), "/timeline".to_owned()),
        ("/messages/".to_owned(), "/messages".to_owned()),
        ("/messages/tasks/".to_owned(), "/messages/tasks".to_owned()),
        (
            "/messages/tasks/EA-1/?at=n".to_owned(),
            "/messages/tasks/EA-1?at=n".to_owned(),
        ),
    ] {
        let to = (StatusCode::PERMANENT_REDIRECT, Some(new.clone()));
        assert_eq!(asked(&old).await, to, "{old}");
        // 送り先は、もう送らない。
        assert_eq!(asked(&new).await, (StatusCode::OK, None), "{new}");
    }
}

#[tokio::test]
async fn 時系列の画面の前の_url_は_送らない() {
    // 前の名は相関図。CEO の決めで、前の path（callboard の頃の物も）は送らない（roster の t-u35f）。
    for path in [
        "/graph/network".to_owned(),
        "/graph/network/".to_owned(),
        format!("/graph/network?session={ID}"),
        format!("/graph/network?actor={ID}"),
        "/graph/network?label=tpm.key:t-1&from=2026-12-01".to_owned(),
        format!("/graph/network/session/{ID}"),
        "/graph/network/task/EA-1".to_owned(),
        "/graph/timeline".to_owned(),
        "/graph/timeline?from=2026-12-01".to_owned(),
        "/actors".to_owned(),
        "/actors/".to_owned(),
        format!("/actors/{ID}"),
    ] {
        assert_eq!(asked(&path).await, (StatusCode::NOT_FOUND, None), "{path}");
    }
    // 今の画面では、前の引数の名を替えない（前に無かった URL）。
    let path = format!("/timeline?actor={ID}");
    assert_eq!(asked(&path).await, (StatusCode::OK, None), "{path}");
}

#[tokio::test]
async fn four_keys_の画面は_four_keys_view_へ引数ごと送る() {
    let view = settings_with(&[(
        "LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL",
        "http://127.0.0.1:9021/",
    )]);
    for (old, new) in [
        (
            "/four-keys/?recorded=true",
            "http://127.0.0.1:9021/?recorded=true",
        ),
        (
            "/four-keys?recorded=true",
            "http://127.0.0.1:9021/?recorded=true",
        ),
        ("/four-keys/", "http://127.0.0.1:9021/"),
        ("/four-keys", "http://127.0.0.1:9021/"),
        // 引数は読み直さず、字のまま付ける。
        (
            "/four-keys/?a=%E6%B0%B4&a=2&b",
            "http://127.0.0.1:9021/?a=%E6%B0%B4&a=2&b",
        ),
    ] {
        let to = (StatusCode::PERMANENT_REDIRECT, Some(new.to_owned()));
        assert_eq!(asked_with(&view, old).await, to, "{old}");
    }
    // 前の版でも画面でなかった下の道は、送らない。
    for path in ["/four-keys/a", "/four-keys/a/"] {
        let not_found = (StatusCode::NOT_FOUND, None);
        assert_eq!(asked_with(&view, path).await, not_found, "{path}");
    }
}

#[tokio::test]
async fn 使用量の画面は_token_usage_view_へ_引数を付けずに送る() {
    let view = settings_with(&[(
        "LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL",
        "http://127.0.0.1:9022/",
    )]);
    for old in [
        "/usage/",
        "/usage",
        // 引数（期間・ラベル・CLI）は、token-usage-view では名も形も違い、知らない引数は断られるので、付けない。
        "/usage/?label=tpm.role:tpm&cli=claude&from=2026-12-01T00:00&to=2026-12-02T00:00",
        // callboard の前の URL も。
        "/usage?role=tpm",
        // 下の道も。
        "/usage/a",
        "/usage/a/?b=1",
    ] {
        let to = (
            StatusCode::PERMANENT_REDIRECT,
            Some("http://127.0.0.1:9022/".to_owned()),
        );
        assert_eq!(asked_with(&view, old).await, to, "{old}");
    }
    // 名の頭が同じだけの道は、送らない。
    for path in ["/usages", "/usage-old/"] {
        let not_found = (StatusCode::NOT_FOUND, None);
        assert_eq!(asked_with(&view, path).await, not_found, "{path}");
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
        // 送り先の four-keys-view が設定に無い。
        "/four-keys/",
        "/four-keys?recorded=true",
        "/api/four-keys",
        // 送り先の token-usage-view が設定に無い。
        "/usage/",
        "/usage?role=tpm",
        "/usage/a",
        "/api/usage",
    ] {
        assert_eq!(asked(path).await, (StatusCode::NOT_FOUND, None), "{path}");
    }
}
