//! メッセージの記録 1 件から引く物。
use lightboard_core::messages::{
    Change, Message, Messages, head_of, is_ask_pm, is_other_tpm_reply, is_other_tpm_request,
    is_to_other_tpm, task_of,
};
use lightboard_core::rows::{append, gap, refresh};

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
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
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
fn key_の無い_director_との道の記録は_送り手が班の_tpm_なら_director_の行() {
    // 班の TPM の Key `tpm/<班>` は置き場が Key に受けないので、記録に Key が無い（roster の t-y9w8）。
    let sent = |key: Option<&str>, heading: &str, from: &str| Message {
        heading: heading.to_owned(),
        from: from.to_owned(),
        ..message(key, None)
    };
    let cases = [
        // 本物の形: Key が無く、送り手が班の TPM。
        (None, "report-director", "tpm/ai", Some("director")),
        (None, "ask-director", "tpm/web-capture", Some("director")),
        // 送り手が班の TPM でない（前の形の `tpm`・名の無い班・ほかの者）。
        (None, "report-director", "tpm", None),
        (None, "ask-director", "tpm/", None),
        (None, "report-director", "t-9", None),
        // Director との道の見出しでない（班の TPM の送るほかの物は、メンバーの課題の Key で送る）。
        (None, "brief", "tpm/ai", None),
        (None, "instruct", "tpm/ai", None),
        (None, "director-notify", "tpm/ai", None),
        // Key が在れば、今までどおり Key で決める。
        (Some("t-9.staff"), "report-director", "tpm/ai", Some("t-9")),
        (
            Some("tpm/ai"),
            "report-director",
            "tpm/ai",
            Some("director"),
        ),
        (Some("director"), "instruct", "director", Some("director")),
    ];
    for (key, heading, from, task) in cases {
        let got = sent(key, heading, from);
        assert_eq!(got.task(), task, "{key:?} {heading} {from}");
    }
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

#[test]
fn 知らせの中身で_その行の後から替わる欄だけを替える() {
    let mut read = rows(&["m-1", "m-2"]);
    let change = |id: &str, at: &str| -> Change {
        let data = format!(
            r#"{{"project":"p","id":"{id}","heading":"request","sender":{{"ref":"x"}},"state":"waiting","via":"wake",
                "deliveries":2,"deliveredAt":"1970-01-01T00:00:01.5Z","updatedAt":"{at}"}}"#
        );
        serde_json::from_str(&data).unwrap()
    };
    change("m-2", "1970-01-01T00:00:02Z").apply(&mut read);
    assert_eq!(read[0], rows(&["m-1"])[0]);
    let after = Message {
        state: "waiting".to_owned(),
        via: Some("wake".to_owned()),
        deliveries: Some(2),
        delivered_at: Some(1500),
        updated_at: 2000,
        ..rows(&["m-2"])[0].clone()
    };
    assert_eq!(read[1], after);
    // 前の知らせ・在らない行・読めない時刻では、替えない。
    let old = read.clone();
    change("m-2", "1970-01-01T00:00:01Z").apply(&mut read);
    change("m-9", "1970-01-01T00:00:03Z").apply(&mut read);
    change("m-1", "いつか").apply(&mut read);
    assert_eq!(read, old);
}

#[test]
fn ceo_への問いの見出しも_product_manager_への問いと読む() {
    assert!(is_ask_pm("ask-pm"));
    assert!(is_ask_pm("ask-ceo"));
    assert!(is_ask_pm("ask-human"));
    for other in [
        "ask-tpm",
        "ask-review",
        "ask-other-tpm",
        "ask-ceo2",
        "ask-human2",
        "",
    ] {
        assert!(!is_ask_pm(other), "{other}");
    }
}

#[test]
fn director_との見出しも_ほかの_project_の_tpm_への頼みか返事に分ける() {
    for heading in ["ask-other-tpm", "ask-director", "instruct"] {
        assert!(
            is_other_tpm_request(heading) && !is_other_tpm_reply(heading),
            "{heading}"
        );
        assert!(is_to_other_tpm(heading), "{heading}");
    }
    for heading in ["notify-other-tpm", "director-notify", "report-director"] {
        assert!(
            is_other_tpm_reply(heading) && !is_other_tpm_request(heading),
            "{heading}"
        );
        assert!(is_to_other_tpm(heading), "{heading}");
    }
    for heading in ["ask-tpm", "notify", "director", "instructs", ""] {
        assert!(!is_to_other_tpm(heading), "{heading}");
    }
}
