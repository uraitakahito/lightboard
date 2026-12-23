//! 画面から file を上げる前の確かめ。
use lightboard_core::pages::{FileType, Files};
use lightboard_core::text::Text;
use lightboard_core::upload::{Ready, check};

fn files() -> Files {
    let kind = |ext: &str, media: &str| FileType {
        ext: ext.to_owned(),
        media: media.to_owned(),
    };
    Files {
        files: Vec::new(),
        cut: false,
        types: vec![kind("png", "image/png"), kind("txt", "text/plain")],
        max_bytes: 2048,
    }
}

#[test]
fn 名は_置き場の語の形にする() {
    let long = format!("{}-.png", "a".repeat(63));
    for (original, name) in [
        ("Screen Shot 2026.PNG", "screen-shot-2026.png"),
        ("花壇.png", "file.png"),
        ("花壇 A_1（朝）.png", "a_1.png"),
        ("__x--y.png", "x--y.png"),
        (&*long, &*format!("{}.png", "a".repeat(63))),
        (
            &*format!("{}.png", "b".repeat(70)),
            &*format!("{}.png", "b".repeat(64)),
        ),
    ] {
        let ready = Ready {
            name: name.to_owned(),
            media: "image/png".to_owned(),
        };
        assert_eq!(check(&files(), original, 1), Ok(ready), "{original}");
    }
}

#[test]
fn 受けない種類_空_大きすぎる物は_訳を返す() {
    let known = Text::new("upload-extension").with("known", ["png", "txt"].as_slice());
    for original in ["a.exe", "png", ".png", "a."] {
        assert_eq!(
            check(&files(), original, 1),
            Err(known.clone()),
            "{original}"
        );
    }
    assert_eq!(check(&files(), "a.txt", 0), Err(Text::new("upload-empty")));
    assert!(check(&files(), "a.txt", 2048).is_ok());
    let big = Text::new("upload-too-big")
        .with("size", "2.5 KiB")
        .with("most", "2.0 KiB");
    assert_eq!(check(&files(), "a.txt", 2560), Err(big));
}
