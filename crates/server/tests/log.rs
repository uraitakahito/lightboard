//! 上流に聞けない時の記録: 訳を引けるだけの字を残し、答えの本文の字は出さない。
// 記録の書き先は process に 1 つなので、この file の試験は 1 つだけにする。
mod common;

use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get as route;
use common::castlist::refusal;
use common::{Fake, NOWHERE, get, json, send, settings_with};

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn 聞けない訳を記録に_1_行残し_答えの本文は出さない() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .init();
    let ask = |url: String| {
        let log = log.clone();
        async move {
            log.0.lock().unwrap().clear();
            let app = lightboard::app(&settings_with(&[("LIGHTBOARD_CASTLIST_URL", &url)]));
            let (status, _, _) = send(&app, get("/api/network/lanes")).await;
            assert!(!status.is_success());
            let text = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
            // ほかの問いと並べて聞くことがあるので、記録の順は決まらない。
            let line = text
                .lines()
                .find(|line| line.contains("operation=\"ListSessions\""));
            line.unwrap_or_else(|| panic!("記録が無い: {text}"))
                .to_owned()
        }
    };
    // 届かない: つながらない訳が、鎖の終わりまで出る。
    let line = ask(NOWHERE.to_owned()).await;
    assert!(line.contains("upstream=\"castlist\""), "{line}");
    assert!(line.contains(NOWHERE), "{line}");
    assert!(line.to_lowercase().contains("connect"), "{line}");
    // 誤りの答え: 状態と、誤りの型の名まで。
    let refusing = Fake::start(Router::new().route(
        "/api/sessions",
        route(|| async {
            refusal(
                StatusCode::INTERNAL_SERVER_ERROR,
                "InternalError",
                "SECRET-MESSAGE",
            )
        }),
    ))
    .await;
    let line = ask(refusing.url()).await;
    assert!(
        line.contains("500") && line.contains("InternalError"),
        "{line}"
    );
    assert!(!line.contains("SECRET"), "{line}");
    // 型の名の無い誤りの答え: 状態まで。
    for body in [r#"{"message": "SECRET-MESSAGE"}"#, "<p>SECRET-BODY</p>"] {
        let bare = Fake::start(Router::new().route(
            "/api/sessions",
            route(move || async move { json(StatusCode::BAD_GATEWAY, body) }),
        ))
        .await;
        let line = ask(bare.url()).await;
        assert!(line.contains("502"), "{line}");
        assert!(!line.contains("SECRET"), "{line}");
    }
    // 読めない答え: 状態と、何が合わないかまで。
    for (body, why) in [
        (r#"{"sessions": "SECRET-BODY"}"#, "expected"),
        (r#"{"sessions": [{"id": "SECRET-BODY"#, "end of stream"),
        ("<p>SECRET-BODY</p>", "expected"),
    ] {
        let broken = Fake::start(Router::new().route(
            "/api/sessions",
            route(move || async move { json(StatusCode::OK, body) }),
        ))
        .await;
        let line = ask(broken.url()).await;
        assert!(line.contains("200"), "{line}");
        assert!(line.contains(why), "{line}");
        assert!(!line.contains("SECRET"), "{line}");
    }
}
