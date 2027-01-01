//! 現況の図の看板のモデル（`lightboard_app::board::prop`）: モデルの読みと、札の字。モデルは code で作った `.glb`。画面に出る札は
//! `tests/board.rs`。
mod common;

use common::tiny_glb as glb;
use lightboard_app::board::prop::{Loader, Stand, note};
use lightboard_app::model::{Pixels, Skipped, Unread};
use lightboard_app::{Failure, Lang};
use serde_json::json;

/// server が配る、まわりの映り込みの絵。
const SURROUND: &[u8] = include_bytes!("../../server/web-src/surround.bin");

fn loaded(answer: Result<Vec<u8>, Failure>) -> Loader {
    let mut loader = Loader::default();
    assert!(loader.due());
    assert_eq!(loader.state(), "");
    let fetch = loader.fetch(7);
    assert_eq!(fetch.url, "/api/sign-model");
    assert_eq!(loader.state(), "loading");
    // ほかの頼みの答えは受けない。
    assert_eq!(loader.answered(6, &Ok(b"x".to_vec())), []);
    assert_eq!(loader.state(), "loading");
    loader.answered(7, &answer);
    assert!(!loader.due(), "読み直さない");
    loader
}

#[test]
fn 読めたモデルは_看板のモデルになり_中身の無い答えと届かない時は_看板のモデルが無い() {
    let ready = loaded(Ok(glb(&json!({}))));
    assert_eq!(ready.state(), "ready");
    let Stand::Ready(model) = ready.stand() else {
        panic!("{:?}", ready.stand());
    };
    assert_eq!(model.triangles(), 1);
    // 材質の無い形には、まわりの映り込みの絵を頼まない。
    let mut ready = ready;
    assert_eq!(ready.surround(8), None);
    let Stand::Ready(model) = ready.stand() else {
        panic!("{:?}", ready.stand());
    };
    assert_eq!(model.surround, None);
    assert_eq!(note(ready.stand()), None);

    for answer in [Ok(Vec::new()), Err(Failure::Unreachable)] {
        let none = loaded(answer);
        assert_eq!(none.state(), "none");
        assert_eq!(*none.stand(), Stand::None);
        assert_eq!(note(none.stand()), None);
    }
}

#[test]
fn 材質の在るモデルは_絵がみなそろってから看板のモデルになる() {
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
    let mut loader = Loader::default();
    loader.fetch(1);
    let wanted = loader.answered(1, &Ok(common::painted_glb(PNG)));
    let asked: Vec<_> = wanted.iter().map(|d| (d.index, d.media)).collect();
    assert_eq!(asked, [(0, "image/png"), (1, "image/png")]);
    assert_eq!(wanted[0].body.as_slice(), PNG);
    assert_eq!(loader.state(), "loading");
    // まわりの映り込みの絵は、1 度だけ頼む。
    let fetch = loader.surround(2).unwrap();
    assert_eq!((fetch.id, fetch.url.as_str()), (2, "/static/surround.bin"));
    assert_eq!(loader.surround(3), None);
    let pixels = Pixels {
        size: [1, 1],
        rgba: vec![255; 4],
    };
    loader.decoded(1, Some(pixels));
    assert_eq!((loader.state(), loader.stand()), ("loading", &Stand::None));
    // 解けない絵が在っても、看板のモデルは出す（訳を札に出す）。
    loader.decoded(0, None);
    assert_eq!(loader.state(), "loading");
    assert_eq!(loader.answered(2, &Ok(SURROUND.to_vec())), []);
    assert_eq!(loader.state(), "partial");
    let Stand::Ready(model) = loader.stand() else {
        panic!("{:?}", loader.stand());
    };
    assert_eq!(model.surround.as_deref(), Some(SURROUND));
    let (_, detail) = note(loader.stand()).unwrap();
    assert_eq!(detail.len(), 1);
    // 後から来た物は、何も変えない。
    loader.decoded(0, None);
    assert_eq!(loader.state(), "partial");
}

#[test]
fn 映り込みの絵が_読めなくても_大きさが違っても_看板のモデルは出す() {
    for answer in [Err(Failure::Unreachable), Ok(b"short".to_vec())] {
        let mut loader = Loader::default();
        loader.fetch(1);
        loader.answered(1, &Ok(common::painted_glb(b"\x89PNG\r\n\x1a\n")));
        loader.surround(2).unwrap();
        // 映り込みの答えが先に来ても、絵を待つ。
        loader.answered(2, &answer);
        assert_eq!(loader.state(), "loading");
        loader.decoded(0, None);
        loader.decoded(1, None);
        let Stand::Ready(model) = loader.stand() else {
            panic!("{:?}", loader.stand());
        };
        assert_eq!(model.surround, None);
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
    assert_eq!(partial.state(), "partial");
    let (line, detail) = note(partial.stand()).unwrap();
    assert!(line.contains("一部を読んでいません"), "{line}");
    assert!(line.contains('1'), "{line}");
    assert!(detail[0].contains("絵 0"), "{detail:?}");
}
