//! セッションの居る・居ないと、居た間。callboard の試験を写した物。
use lightboard_core::graph::presence::Presence::{In, Lost, Out};
use lightboard_core::graph::presence::{Presence, Stay, stays};

fn stay(start: i64, end: Option<i64>, lost: bool) -> Stay {
    Stay { start, end, lost }
}

#[test]
fn 出来事の振り分け() {
    for kind in ["entered", "reentered", "forked"] {
        assert_eq!(Presence::of(kind, false), Some(In), "{kind}");
    }
    for kind in ["cleared", "exited", "closed"] {
        assert_eq!(Presence::of(kind, false), Some(Out), "{kind}");
    }
    assert_eq!(Presence::of("closed", true), Some(Lost));
    for kind in ["compacted", "reported_in", "model_unreadable", "registered"] {
        assert_eq!(Presence::of(kind, false), None, "{kind}");
    }
}

#[test]
fn 停止と再入で_2_本_居るままなら終わりは無し() {
    assert_eq!(
        stays(&[(10, In), (20, Out), (30, In)]),
        [stay(10, Some(20), false), stay(30, None, false)]
    );
}

#[test]
fn 居る間の登場と居ない間の退場は何もしない() {
    assert_eq!(
        stays(&[(5, Out), (10, In), (15, In), (20, Out), (25, Out)]),
        [stay(10, Some(20), false)]
    );
}

#[test]
fn 推しの幕引きには印を付け_終わりは始めより前にしない() {
    assert_eq!(stays(&[(10, In), (40, Lost)]), [stay(10, Some(40), true)]);
    assert_eq!(stays(&[(10, In), (8, Lost)]), [stay(10, Some(10), true)]);
}

#[test]
fn 出来事が無ければ_居た間も無い() {
    assert!(stays(&[]).is_empty());
}
