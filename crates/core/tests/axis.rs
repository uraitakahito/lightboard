//! 時間の軸。
use lightboard_core::axis::Axis;
use lightboard_core::period::parse;

const HOUR: i64 = 60 * 60 * 1000;

fn at(text: &str) -> i64 {
    parse(text).unwrap()
}

/// 日本の時刻の 11-23 09:00 から 24 時間。
fn day() -> Axis {
    let from = at("2026-11-23T00:00:00Z");
    Axis::new(from, from + 24 * HOUR)
}

fn labels(axis: Axis, most: usize) -> Vec<String> {
    axis.ticks(most).into_iter().map(|t| t.label).collect()
}

#[test]
fn 目盛りは_日本の時刻の切りのよい所に置き_日の境は月と日で書く() {
    assert_eq!(labels(day(), 6), ["12:00", "18:00", "11-24", "06:00"]);
    assert_eq!(labels(day(), 3), ["12:00", "11-24"]);
    let month = Axis::new(day().from, day().from + 30 * 24 * HOUR);
    let ticks = month.ticks(8);
    assert!((3..=8).contains(&ticks.len()), "{ticks:?}");
    let year = Axis::new(day().from, day().from + 365 * 24 * HOUR);
    assert!((3..=8).contains(&year.ticks(8).len()));
    // 日の境が見えなければ、初めの目盛りに日も書く。
    let hours = Axis::new(day().from, day().from + 3 * HOUR);
    assert_eq!(labels(hours, 5), ["11-23 09:00", "10:00", "11:00", "12:00"]);
    // 狭い範囲は、分で刻む。
    let least = Axis::new(day().from, day().from);
    assert_eq!(labels(least, 7).len(), 6);
}

#[test]
fn 広げても_指した時刻は動かず_全体の外へは出ない() {
    let whole = day();
    let view = whole.zoomed(0.25, 4.0, whole);
    assert_eq!(view.span(), 6 * HOUR);
    assert_eq!(view.at(0.25), whole.at(0.25));
    // 端を指して広げても、縮めても、全体の中。
    assert_eq!(whole.zoomed(0.0, 4.0, whole).from, whole.from);
    assert_eq!(view.zoomed(0.9, 0.01, whole), whole);
    // いちばん狭い範囲で止まる。
    assert_eq!(whole.zoomed(0.5, 1e9, whole).span(), HOUR / 12);
}

#[test]
fn ずらしても_全体の外へは出ない() {
    let whole = day();
    let view = Axis::new(whole.from + HOUR, whole.from + 3 * HOUR);
    assert_eq!(view.moved(0.5, whole).from, whole.from + 2 * HOUR);
    assert_eq!(view.moved(-9.0, whole).from, whole.from);
    assert_eq!(view.moved(99.0, whole).to, whole.to);
    assert_eq!(whole.moved(0.3, whole), whole);
}

#[test]
fn 所と時刻は_行き来できる() {
    let axis = day();
    assert_eq!(axis.place(axis.from + 6 * HOUR), 0.25);
    assert_eq!(axis.at(0.25), axis.from + 6 * HOUR);
    assert!(axis.place(axis.from - HOUR) < 0.0);
    // 前後の余白も、全体の中だけ。
    let end = Axis::new(axis.to - 10 * HOUR, axis.to);
    assert_eq!(end.around(axis), Axis::new(axis.to - 12 * HOUR, axis.to));
}
