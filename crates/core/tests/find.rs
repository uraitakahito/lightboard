//! 字の中から、探す字の所を見つける。
use lightboard_core::find::{hits, loose_hits};

#[test]
fn 探す字の所を_重ならずにみな見つける() {
    let found = |text, needle| hits(text, needle).collect::<Vec<_>>();
    assert_eq!(found("pr PR pr", "pr"), [0..2, 6..8]);
    assert_eq!(found("直した所を直す", "直"), [0..3, 15..18]);
    assert_eq!(found("aaaa", "aa"), [0..2, 2..4]);
    assert_eq!(found("何でも", "無い"), []);
    assert_eq!(found("何でも", ""), []);
}

#[test]
fn ゆるく探すと_英字の大文字と小文字を分けない() {
    assert_eq!(loose_hits("Rose と rose", "ROSE"), [0..4, 9..13]);
    // 字の途中で切らない。
    assert_eq!(loose_hits("薔薇 Rose", "rose").first(), Some(&(7..11)));
    assert_eq!(loose_hits("rose", ""), []);
}
