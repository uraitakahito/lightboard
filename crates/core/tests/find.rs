//! 字の中から、探す字の所を見つける。
use lightboard_core::find::Needle;

fn hits<'a>(text: &'a str, needle: &str) -> Vec<&'a str> {
    let needle = Needle::new(needle);
    let ranges: Vec<_> = needle.hits(text).collect();
    ranges.into_iter().map(|range| &text[range]).collect()
}

#[test]
fn 大文字と小文字を分けずに_みな見つける() {
    assert_eq!(hits("PR と pr と Pr", "pr"), ["PR", "pr", "Pr"]);
    assert_eq!(hits("Ärger ärger", "ÄR"), ["Är", "är"]);
    assert_eq!(hits("直した所を直す", "直す"), ["直す"]);
    // 重ならない。
    assert_eq!(hits("aaaa", "aa"), ["aa", "aa"]);
    // 途中まで合って外れた所から、もう 1 度始める。
    assert_eq!(hits("aab", "ab"), ["ab"]);
    assert_eq!(hits("終わりが a", "ab"), [""; 0]);
    // 小文字にすると長さの変わる字の後でも、範囲は元の字のまま。
    assert_eq!(hits("İstanbul x", "x"), ["x"]);
}

#[test]
fn 前後の空白は落とし_空なら何も指さない() {
    assert_eq!(hits("a b", " b "), ["b"]);
    assert_eq!(hits("a b", "  "), [""; 0]);
    assert!(Needle::new(" ").is_in("何でも"));
    assert!(Needle::new("何").is_in("何でも"));
    assert!(!Needle::new("無い").is_in("何でも"));
}
