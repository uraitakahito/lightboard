//! 現況の図の置物（`lightboard_app::board::prop`）: モデルの読みと、札の字。モデルは code で作った `.glb`。画面に出る札は
//! `tests/board.rs`。
mod common;

use common::tiny_glb as glb;
use lightboard_app::board::prop::{Loader, Stand, note};
use lightboard_app::model::{Skipped, Unread};
use lightboard_app::{Failure, Lang};
use serde_json::json;

fn loaded(answer: Result<Vec<u8>, Failure>) -> Loader {
    let mut loader = Loader::default();
    assert!(loader.due());
    assert_eq!(loader.state(), "");
    let fetch = loader.fetch(7);
    assert_eq!(fetch.url, "/api/model");
    assert_eq!(loader.state(), "loading");
    // ほかの頼みの答えは受けない。
    loader.answered(6, &Ok(b"x".to_vec()));
    assert_eq!(loader.state(), "loading");
    loader.answered(7, &answer);
    assert!(!loader.due(), "読み直さない");
    loader
}

#[test]
fn 読めたモデルは_置物になり_中身の無い答えと届かない時は_置物が無い() {
    let ready = loaded(Ok(glb(&json!({}))));
    assert_eq!(ready.state(), "ready");
    let Stand::Ready(model) = ready.stand() else {
        panic!("{:?}", ready.stand());
    };
    assert_eq!(model.triangles(), 1);
    assert_eq!(note(ready.stand()), None);

    for answer in [Ok(Vec::new()), Err(Failure::Unreachable)] {
        let none = loaded(answer);
        assert_eq!(none.state(), "none");
        assert_eq!(*none.stand(), Stand::None);
        assert_eq!(note(none.stand()), None);
    }
}

#[test]
fn 読めない訳と_読まなかった部分を_札の字にする() {
    lightboard_app::i18n::set(Lang::Ja);
    let unread = loaded(Ok(b"glTF".to_vec()));
    assert_eq!(unread.state(), "unread");
    let (text, _) = note(unread.stand()).unwrap();
    assert!(text.contains("モデルを読めません"), "{text}");

    let text = |stand: &Stand| note(stand).unwrap().0;
    let large = Stand::Unread(Unread::TooLarge(9 * 1024 * 1024));
    assert!(text(&large).contains("8 MiB"), "{}", text(&large));
    assert!(text(&Stand::Unread(Unread::NotGlb)).contains("glb"));
    let empty = Stand::Unread(Unread::Empty(vec![Skipped::Mode(2)]));
    let (line, detail) = note(&empty).unwrap();
    assert!(line.contains("描ける三角がありません"), "{line}");
    assert_eq!(detail.len(), 1);
    assert!(detail[0].contains("mesh 2"), "{detail:?}");

    // 絵が外の file を指す `.glb`: 形は読め、読まなかった部分の数を出す。
    let partial = loaded(Ok(glb(&json!({"images": [{"uri": "skin.png"}]}))));
    assert_eq!(partial.state(), "ready");
    let (line, detail) = note(partial.stand()).unwrap();
    assert!(line.contains("一部を読んでいません"), "{line}");
    assert!(line.contains('1'), "{line}");
    assert!(detail[0].contains("絵 0"), "{detail:?}");
}
