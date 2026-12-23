//! 字の型（鍵と、差し込む値）の、JSON の形と、組み立て。
use lightboard_core::text::{Arg, Text};
use serde_json::json;

/// JSON にして、読み戻す。
fn round_trip(text: &Text) -> Text {
    serde_json::from_value(serde_json::to_value(text).expect("JSON にする")).expect("読み戻す")
}

#[test]
fn 値の無い字は_鍵だけを書く() {
    let text = Text::new("home-version");
    assert_eq!(
        serde_json::to_value(&text).unwrap(),
        json!({"key": "home-version"})
    );
    assert_eq!(round_trip(&text), text);
}

#[test]
fn 数の値は数で_字の値は字で書く() {
    // 字の "007" は字のまま（数にすると 7 になる）。数だけが、言語の言い分け（単数・複数）を選べる。
    let text = Text::new("nav-sessions")
        .with("id", "007")
        .with("n", 7_usize);
    assert_eq!(
        serde_json::to_value(&text).unwrap(),
        json!({"key": "nav-sessions", "values": {"id": "007", "n": 7}})
    );
    assert_eq!(round_trip(&text), text);
}

#[test]
fn 値は_入れた順でなく名の順に書く() {
    let text = Text::new("event-at").with("name", "se").with("at", "12:00");
    assert_eq!(
        serde_json::to_string(&text).unwrap(),
        r#"{"key":"event-at","values":{"at":"12:00","name":"se"}}"#
    );
}

#[test]
fn ほかの字を_鍵と値のまま入れ子にする() {
    let text = Text::new("errors-unreachable")
        .with("service", "castlist")
        .with("why", Text::new("upstream-returned").with("status", 404));
    assert_eq!(
        serde_json::to_value(&text).unwrap(),
        json!({"key": "errors-unreachable", "values": {
            "service": "castlist",
            "why": {"key": "upstream-returned", "values": {"status": 404}},
        }})
    );
    assert_eq!(round_trip(&text), text);
}

#[test]
fn 名の並びは_並びのまま書く() {
    // 区切りの字は言語で替わるので、server は継がない。
    let text = Text::new("params-unknown")
        .with("name", "nope")
        .with("known", ["from", "to"]);
    assert_eq!(
        serde_json::to_value(&text).unwrap(),
        json!({"key": "params-unknown", "values": {"name": "nope", "known": {"list": ["from", "to"]}}})
    );
    assert_eq!(round_trip(&text), text);
}

#[test]
fn 鍵の無い字は_字のまま書く() {
    // 上流が返した断りの文など、訳を持たない字。
    let text = Text::plain("期間が長すぎます");
    assert_eq!(
        serde_json::to_value(&text).unwrap(),
        json!("期間が長すぎます")
    );
    assert_eq!(round_trip(&text), text);
    assert_eq!(text.key(), None);
}

#[test]
fn 鍵の無い字を値に入れると_字の値になる() {
    let text = Text::new("errors-rejected").with("detail", Text::plain("期間が長すぎます"));
    assert_eq!(
        text.value("detail"),
        Some(&Arg::Str("期間が長すぎます".to_owned()))
    );
    assert_eq!(round_trip(&text), text);
}

#[test]
fn 大きすぎる数は_入る上の端で止める() {
    let text = Text::new("n").with("n", u64::MAX);
    assert_eq!(text.value("n"), Some(&Arg::Num(i64::MAX)));
}

#[test]
fn 鍵も字も無い_json_は_読めない() {
    assert!(serde_json::from_value::<Text>(json!({"values": {"n": 1}})).is_err());
    assert!(serde_json::from_value::<Text>(json!(3)).is_err());
}

#[test]
fn 人に見せない所では_鍵と値を並べて書く() {
    // log と、curl で見る誤りの答え。訳は画面だけが持つ。
    let text = Text::new("errors-unreachable")
        .with("service", "castlist")
        .with("why", Text::new("upstream-returned").with("status", 404))
        .with("known", ["from", "to"]);
    assert_eq!(
        text.to_string(),
        "errors-unreachable (known: from, to; service: castlist; why: upstream-returned (status: 404))"
    );
    assert_eq!(Text::new("home-version").to_string(), "home-version");
    assert_eq!(
        Text::plain("期間が長すぎます").to_string(),
        "期間が長すぎます"
    );
}
