//! ページの path と、file の名。
use lightboard_core::pages::{
    Address, File, Mark, Page, Party, Reply, is_segment, link_label, takes_files,
};

#[test]
fn ページの_path_を分ける() {
    let address = |project, key, kind, n| {
        Some(Address {
            project,
            key,
            kind,
            n,
        })
    };
    assert_eq!(
        Address::parse("/p/A-1/plan-12.html"),
        address("p", "A-1", "plan", "12")
    );
    // 種類の名にも `-` が入る。
    assert_eq!(
        Address::parse("/-x.y_z/t-1/pm-answer-3.html"),
        address("-x.y_z", "t-1", "pm-answer", "3")
    );
    let long = format!("/p/A-1/{}-1.html", "k".repeat(33));
    for path in [
        "",
        "p/A-1/plan-1.html",
        "/p/plan-1.html",
        "/p/A-1/x/plan-1.html",
        "/p/../plan-1.html",
        "/p/A-1/plan-1.htm",
        "/p/A-1/plan-.html",
        "/p/A-1/plan-01.html",
        "/p/A-1/plan-1234567890123456789.html",
        "/p/A-1/-1.html",
        "/p/A-1/Plan-1.html",
        "/p/A-1/1plan-1.html",
        "/p/A-1/files/a-1.png",
        "https://example.com/p/A-1/plan-1.html",
        &long,
    ] {
        assert_eq!(Address::parse(path), None, "{path}");
    }
}

#[test]
fn 短い名は_行と違う所だけを足す() {
    let page = Address::parse("/p/A-1/plan-1.html").unwrap();
    assert_eq!(page.label("p", "A-1"), "plan-1");
    assert_eq!(page.label("p", "B-2"), "A-1/plan-1");
    // Key が同じでも、project が違えば、どちらも書く。
    assert_eq!(page.label("q", "A-1"), "p/A-1/plan-1");
}

#[test]
fn file_を置ける所() {
    assert!(is_segment(&"a".repeat(255)) && !is_segment(&"a".repeat(256)));
    assert!(takes_files("p", "t-1"));
    for (project, key) in [("api", "t-1"), ("p", ".."), ("", "t-1"), ("p", "a/b")] {
        assert!(!takes_files(project, key), "{project} {key}");
    }
}

#[test]
fn file_の参照と_図か() {
    let file = |name: &str, media: &str| File {
        path: format!("/p/A-1/files/{name}"),
        name: name.to_owned(),
        media: media.to_owned(),
        size: 1,
        role: "tpm".to_owned(),
        created_at: 0,
        sender: None,
    };
    let image = file("screen-2.png", "image/png");
    assert_eq!(image.reference(), "files/screen-2.png");
    assert!(image.is_image());
    assert!(!file("notes-1.txt", "text/plain; charset=utf-8").is_image());
}

#[test]
fn 待ちの相手は_書いてなければ_product_manager() {
    for (text, party) in [
        (None, Party::ProductManager),
        (Some("pm"), Party::ProductManager),
        (Some("review"), Party::Review),
        (Some("tpm"), Party::Tpm),
    ] {
        assert_eq!(Party::read(text), party);
    }
    assert_eq!(Party::Review.param(), Some("review"));
    assert_eq!(Party::ProductManager.param(), None);
}

#[test]
fn 見た物の_link_の名() {
    let label = |target| link_label(target, "p", "A-1");
    assert_eq!(label("/p/A-1/plan-1.html"), "plan-1");
    assert_eq!(label("/p/B-2/plan-1.html"), "B-2/plan-1");
    assert_eq!(label("https://github.com/o/garden/pull/12"), "garden#12");
    assert_eq!(
        label("https://example.com/a?b=c"),
        "https://example.com/a?b=c"
    );
}

#[test]
fn 印の知らせは_その行の_返事と判定と見た物だけを替える() {
    let page = |path: &str| Page {
        path: path.to_owned(),
        project: "p".to_owned(),
        key: "A-1".to_owned(),
        kind: "review".to_owned(),
        n: "1".to_owned(),
        title: "花壇".to_owned(),
        role: "staff-engineer".to_owned(),
        workspace: String::new(),
        created_at: 1,
        sender: None,
        reply: None,
        verdict: None,
        targets: Vec::new(),
    };
    let mut rows = [page("/p/A-1/review-1.html"), page("/p/A-1/review-2.html")];
    let mark = |json: &str| serde_json::from_str::<Mark>(json).unwrap();
    // 上流の記録そのもの（知らない欄も在る）。
    mark(
        r#"{"path": "/p/A-1/review-2.html", "title": "x", "size": 3, "askedAt": "2026-11-23T00:00:00Z", "waitsOn": "tpm",
            "verdict": "reject", "targets": ["/p/A-1/plan-1.html"]}"#,
    )
    .apply(&mut rows);
    assert_eq!(rows[0], page("/p/A-1/review-1.html"));
    let waiting = Page {
        reply: Some(Reply {
            answered: false,
            on: Party::Tpm,
        }),
        verdict: Some("reject".to_owned()),
        targets: vec!["/p/A-1/plan-1.html".to_owned()],
        ..page("/p/A-1/review-2.html")
    };
    assert_eq!(rows[1], waiting);
    // 答えると、待ちの相手はそのままで、答えた時刻が付く。
    mark(
        r#"{"path": "/p/A-1/review-2.html", "askedAt": "a", "answeredAt": "b", "waitsOn": "tpm"}"#,
    )
    .apply(&mut rows);
    assert!(rows[1].reply.is_some_and(|reply| reply.answered));
    // 一覧に無いページの印は、何もしない。
    let before = rows.clone();
    mark(r#"{"path": "/p/A-1/review-9.html"}"#).apply(&mut rows);
    assert_eq!(rows, before);
}

/// 縮めの今（見立ての前）。前の回は通り、候補は線の下。
fn shrink_status() -> lightboard_core::pages::Shrink {
    use lightboard_core::pages::{Shrink, ShrinkRun, ShrinkState};
    Shrink {
        enabled: true,
        running: false,
        threshold_bytes: 100,
        pending_count: 1,
        pending_bytes: 50,
        shrunk_count: 10,
        saved_bytes: 1_000,
        last_shrunk_at: Some(1_000),
        last_run: Some(ShrinkRun {
            finished_at: 1_000,
            shrunk: 10,
            skipped: 0,
            failed: 0,
            stopped: None,
        }),
        state: ShrinkState::Fine,
    }
}

#[test]
fn 縮めは_落ちた回と_線を越えて2日より進まない時だけ目立たせる() {
    use lightboard_core::pages::{SHRINK_STALE_MS, ShrinkRun, ShrinkState};
    let judge = |change: &dyn Fn(&mut lightboard_core::pages::Shrink), now: i64| {
        let mut shrink = shrink_status();
        change(&mut shrink);
        ShrinkState::judge(&shrink, now)
    };
    let long_after = 1_000 + SHRINK_STALE_MS + 1;
    // 線の下なら、何日縮めていなくても目立たせない（縮めは線を越えた時だけ動く）。
    assert_eq!(judge(&|_| {}, long_after), ShrinkState::Fine);
    let over = |s: &mut lightboard_core::pages::Shrink| s.pending_bytes = 101;
    assert_eq!(judge(&over, 1_000 + SHRINK_STALE_MS), ShrinkState::Fine);
    assert_eq!(judge(&over, long_after), ShrinkState::Behind);
    // 走っている間は、古くても黄にしない（置き場は線を越えるとすぐ回を始める）。
    let going = |s: &mut lightboard_core::pages::Shrink| {
        over(s);
        s.running = true;
    };
    assert_eq!(judge(&going, long_after), ShrinkState::Fine);
    // 前に縮めたのは古いが、前の回は近くに終わった（縮める物が無かった）。
    let ended = |s: &mut lightboard_core::pages::Shrink| {
        over(s);
        if let Some(run) = s.last_run.as_mut() {
            run.finished_at = long_after - 1;
        }
    };
    assert_eq!(judge(&ended, long_after), ShrinkState::Fine);
    // 1 度も走っておらず、今も走っていないのに、線を越えている。走っていれば黄にしない。
    let never = |s: &mut lightboard_core::pages::Shrink| {
        s.pending_bytes = 101;
        s.last_shrunk_at = None;
        s.last_run = None;
    };
    assert_eq!(judge(&never, 0), ShrinkState::Behind);
    let first = |s: &mut lightboard_core::pages::Shrink| {
        never(s);
        s.running = true;
    };
    assert_eq!(judge(&first, 0), ShrinkState::Fine);
    // 長さの上限・止める合図で止めた回は、落ちではない。
    for (stopped, state) in [
        ("time-limit", ShrinkState::Fine),
        ("closing", ShrinkState::Fine),
        ("db: busy", ShrinkState::Failed),
        ("wait: x", ShrinkState::Failed),
    ] {
        let set = |s: &mut lightboard_core::pages::Shrink| {
            s.last_run = Some(ShrinkRun {
                stopped: Some(stopped.to_owned()),
                ..shrink_status().last_run.unwrap()
            });
        };
        assert_eq!(judge(&set, 2_000), state, "{stopped}");
    }
    let failed = |s: &mut lightboard_core::pages::Shrink| {
        if let Some(run) = s.last_run.as_mut() {
            run.failed = 1;
        }
    };
    assert_eq!(judge(&failed, 2_000), ShrinkState::Failed);
    // 止めてあれば、ほかより先に「止めてある」。
    let off = |s: &mut lightboard_core::pages::Shrink| {
        s.enabled = false;
        s.pending_bytes = 101;
    };
    assert_eq!(judge(&off, long_after), ShrinkState::Off);
}
