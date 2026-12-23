//! メッセージの記録 1 件から引く物。
use lightboard_core::messages::{Message, task_of};

fn message(key: Option<&str>, deliveries: Option<i32>) -> Message {
    Message {
        project: "p".to_owned(),
        id: "m-1".to_owned(),
        key: key.map(str::to_owned),
        heading: "request".to_owned(),
        from: "a".to_owned(),
        to: "b".to_owned(),
        text: "本文".to_owned(),
        sent_at: 0,
        state: "delivered".to_owned(),
        delivered_at: None,
        via: None,
        deliveries,
        reply_to: None,
        updated_at: 0,
    }
}

#[test]
fn 課題の_key_は_点の前の字() {
    assert_eq!(task_of("t-9.staff"), Some("t-9"));
    assert_eq!(task_of("CAPTURE_1"), Some("CAPTURE_1"));
    // 課題の Key の形でない物。
    let long = "a".repeat(129);
    for key in ["", ".staff", "a b", "課題", "a/b", &long] {
        assert_eq!(task_of(key), None, "{key}");
    }
    assert_eq!(message(Some("t-9.staff"), None).task(), Some("t-9"));
    assert_eq!(message(None, None).task(), None);
}

#[test]
fn 渡し直しの数は_渡した回数から_1_を引いた物() {
    for (deliveries, again) in [(None, 0), (Some(0), 0), (Some(1), 0), (Some(3), 2)] {
        assert_eq!(message(None, deliveries).again(), again);
    }
}
