//! 答えの中の、節ごとの成否。
use lightboard_core::section::Section;
use lightboard_core::text::Text;
use serde_json::json;

#[test]
fn 読めた節は_data_を_読めない節は_訳を書く() {
    let ready = Section::Ready(vec![1, 2]);
    assert_eq!(
        serde_json::to_value(&ready).unwrap(),
        json!({"state": "ready", "data": [1, 2]})
    );
    let failed: Section<Vec<i32>> = Section::Failed(Text::new("upstream-slow").with("seconds", 4));
    assert_eq!(
        serde_json::to_value(&failed).unwrap(),
        json!({"state": "failed", "data": {"key": "upstream-slow", "values": {"seconds": 4}}})
    );
    for section in [ready, failed] {
        let json = serde_json::to_value(&section).unwrap();
        assert_eq!(
            serde_json::from_value::<Section<Vec<i32>>>(json).unwrap(),
            section
        );
    }
}

#[test]
fn result_から作り_読めた時だけ中を替える() {
    let ok: Section<i32> = Ok(2).into();
    assert_eq!(ok.map(|n| n * 10), Section::Ready(20));
    let failed: Section<i32> = Err(Text::new("x")).into();
    assert_eq!(
        failed.map(|n| n * 10),
        Section::<i32>::Failed(Text::new("x"))
    );
}

#[test]
fn 読めた中身と_訳を_別々に取り出せる() {
    let ok = Section::Ready(2);
    assert_eq!((ok.ready(), ok.failed()), (Some(&2), None));
    let failed: Section<i32> = Section::Failed(Text::new("x"));
    assert_eq!(
        (failed.ready(), failed.failed()),
        (None, Some(&Text::new("x")))
    );
}
