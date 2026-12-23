//! メッセージの記録 1 件から引く物。
use lightboard_core::messages::{Message, Messages, append, gap, head_of, refresh, task_of};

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

fn rows(ids: &[&str]) -> Vec<Message> {
    let row = |id: &&str| Message {
        id: (*id).to_owned(),
        ..message(None, None)
    };
    ids.iter().map(row).collect()
}

fn ids(rows: &[Message]) -> Vec<&str> {
    rows.iter().map(|row| row.id.as_str()).collect()
}

#[test]
fn 読み直した頭を_読んであった続きにつなぐ() {
    // 頭の 3 件を読み直した。新しい 1 件が入り、状態の替わった物は新しい方を取る。
    let mut fresh = rows(&["new", "a", "b"]);
    fresh[1].state = "expired".to_owned();
    let (joined, kept) = refresh(rows(&["a", "b", "c", "d"]), fresh);
    assert_eq!(
        (ids(&joined), kept),
        (vec!["new", "a", "b", "c", "d"], true)
    );
    assert_eq!(joined[1].state, "expired");
    // 続きをまだ読んでいない。
    let (joined, kept) = refresh(rows(&["a", "b"]), rows(&["new", "a", "b"]));
    assert_eq!((ids(&joined), kept), (vec!["new", "a", "b"], false));
    // 間が空いた（新しい物が、読む数より多い）なら、前の続きは捨てる。
    let (joined, kept) = refresh(rows(&["a", "b", "c"]), rows(&["x", "y", "z"]));
    assert_eq!((ids(&joined), kept), (vec!["x", "y", "z"], false));
    let (joined, kept) = refresh(rows(&["a"]), Vec::new());
    assert_eq!((ids(&joined), kept), (vec![], false));
    // 同じ id でも、project が違えば別の物。
    let mut other = rows(&["b"]);
    other[0].project = "q".to_owned();
    let (joined, kept) = refresh(rows(&["a", "b", "c"]), other);
    assert_eq!((ids(&joined), kept), (vec!["b"], false));
}

#[test]
fn 間が空いたのは_同じ記録が_1_つも無く_続きが在る時だけ() {
    let is_gap = |old: &[&str], fresh: &[&str], next: Option<&str>| {
        let fresh = Messages {
            messages: rows(fresh),
            next: next.map(str::to_owned),
            counts: None,
        };
        gap(&rows(old), &fresh)
    };
    assert!(is_gap(&["c", "d"], &["a", "b"], Some("n")));
    assert!(!is_gap(&["c", "d"], &["a", "b", "c"], Some("n")));
    // 絞りから行が外れて、答えが古い方へ伸びた。
    assert!(!is_gap(&["b", "c"], &["c", "d"], Some("n")));
    // 終わりまで読めている・まだ何も読んでいない。
    assert!(!is_gap(&["c", "d"], &["a", "b"], None));
    assert!(!is_gap(&[], &["a", "b"], Some("n")));
}

#[test]
fn 続きは_重なる物を飛ばして足す() {
    let mut read = rows(&["a", "b"]);
    append(&mut read, rows(&["b", "c"]));
    assert_eq!(ids(&read), ["a", "b", "c"]);
}

#[test]
fn 長い本文は_頭だけを見せる() {
    let head_of = |text: &str| head_of(text, "");
    assert_eq!(head_of(&"あ".repeat(200)), None);
    assert_eq!(head_of("1\n2\n3\n4\n5"), None);
    assert_eq!(
        head_of("1\n2\r\n3\n4\n5\n6").as_deref(),
        Some("1 2 3 4 5 6")
    );
    let head = head_of(&"あ".repeat(201)).unwrap();
    assert_eq!(head, "あ".repeat(120) + "…");
}

#[test]
fn 探す字が後ろに在れば_その周りを見せる() {
    let text = format!("{}ここ{}", "あ".repeat(300), "い".repeat(300));
    let around = format!("…{}ここ{}…", "あ".repeat(40), "い".repeat(78));
    assert_eq!(head_of(&text, "ここ"), Some(around));
    // 終わりの近く。
    let end = format!("{}ここ", "あ".repeat(300));
    let around = format!("…{}ここ", "あ".repeat(40));
    assert_eq!(head_of(&end, "ここ"), Some(around));
    // 頭の中に在る・どこにも無いなら、頭。
    let head = Some("あ".repeat(120) + "…");
    assert_eq!(head_of(&text, "あ"), head);
    assert_eq!(head_of(&text, "無い"), head);
}
