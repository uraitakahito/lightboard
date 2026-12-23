//! ページの path と、file の名。
use lightboard_core::pages::{Address, File, Party, is_segment, takes_files};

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
