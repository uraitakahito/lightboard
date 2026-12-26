//! mark の輪郭の読み（作った形だけで調べる。GitHub の mark は使わない）。
use lightboard_core::mark::{MOST_POINTS, Mark, Unread, outline};

fn svg(path: &str) -> String {
    format!(r#"<svg viewBox="0 0 10 10"><path fill-rule="evenodd" {path}/></svg>"#)
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn 四角は_中心が_0_で端が_1_になり_y_は上が正() {
    let mark = outline(&svg(r#"d="M0 0L4 0L4 4L0 4Z""#)).unwrap();
    assert_eq!(mark.outlines.len(), 1);
    let line = &mark.outlines[0];
    assert_eq!(line.len(), 4);
    assert!(near(line[0], [-1.0, 1.0]), "{line:?}");
    assert!(near(line[1], [1.0, 1.0]), "{line:?}");
    assert!(near(line[2], [1.0, -1.0]), "{line:?}");
    assert!(near(line[3], [-1.0, -1.0]), "{line:?}");
}

#[test]
fn 長い辺の端が_1_で_短い辺は縮まない() {
    let mark = outline(&svg(r#"d="M0 0H8V2H0Z""#)).unwrap();
    let ys: Vec<f32> = mark.outlines[0].iter().map(|p| p[1]).collect();
    assert!(ys.iter().all(|y| (y.abs() - 0.25).abs() < 1e-3), "{ys:?}");
}

#[test]
fn 穴のある形は_輪郭が_2_つ() {
    let mark = outline(&svg(r#"d="M0 0H10V10H0Z M3 3H7V7H3Z""#)).unwrap();
    assert_eq!(mark.outlines.len(), 2);
    assert!(
        near(mark.outlines[1][0], [-0.4, 0.4]),
        "{:?}",
        mark.outlines[1]
    );
}

#[test]
fn 相対の命令は_今の点からの差で読む() {
    let absolute = outline(&svg(r#"d="M1 1L5 1L5 5L1 5Z""#)).unwrap();
    let relative = outline(&svg(r#"d="m1 1l4 0l0 4l-4 0z""#)).unwrap();
    assert_eq!(absolute, relative);
    let hv = outline(&svg(r#"d="m1 1h4v4h-4z""#)).unwrap();
    assert_eq!(absolute, hv);
}

#[test]
fn m_の後の数は_l_として続く_区切りの無い数も読む() {
    let mark = outline(&svg(r#"d="M0,0 4,0 4,4-0,4z""#)).unwrap();
    assert_eq!(mark.outlines[0].len(), 4);
    let dots = outline(&svg(r#"d="M0 0L.5.5L1-1z""#)).unwrap();
    assert_eq!(dots.outlines[0].len(), 3);
    let exponent = outline(&svg(r#"d="M0 0L4e1 0L4e1 4e1z""#)).unwrap();
    assert_eq!(exponent.outlines[0].len(), 3);
}

#[test]
fn 曲線は_1_つを_10_に折る() {
    let mark = outline(&svg(r#"d="M0 0C0 4 4 4 4 0Z""#)).unwrap();
    assert_eq!(mark.outlines[0].len(), 11);
    let c = outline(&svg(r#"d="M0 0c0 4 4 4 4 0z""#)).unwrap();
    assert_eq!(mark, c);
}

#[test]
fn 同じ倍率の_scale_は形を変えず_ほかの変形は読まない() {
    let plain = outline(&svg(r#"d="M0 0H4V4H0Z""#)).unwrap();
    let scaled = outline(&svg(r#"transform="scale(64)" d="M0 0H4V4H0Z""#)).unwrap();
    assert_eq!(plain, scaled);
    for t in ["translate(1 1)", "scale(1 2)", "rotate(45)", "scale(0)"] {
        let read = outline(&svg(&format!(r#"transform="{t}" d="M0 0H4V4H0Z""#)));
        assert_eq!(read, Err(Unread::Transform(t.to_owned())), "{t}");
    }
}

#[test]
fn 塗りが偶奇でなければ読まない() {
    let nonzero = r#"<svg><path d="M0 0H4V4H0Z"/></svg>"#;
    assert_eq!(outline(nonzero), Err(Unread::Fill));
    let named = r#"<svg><path fill-rule="nonzero" d="M0 0H4V4H0Z"/></svg>"#;
    assert_eq!(outline(named), Err(Unread::Fill));
    // svg に書いた規則も効く。
    let root = r#"<svg fill-rule="evenodd"><path d="M0 0H4V4H0Z"/></svg>"#;
    assert!(outline(root).is_ok());
}

#[test]
fn 知らない命令は読まない() {
    for (d, c) in [
        ("M0 0Q1 1 2 0Z", 'Q'),
        ("M0 0S1 1 2 0Z", 'S'),
        ("M0 0A1 1 0 0 1 2 0Z", 'A'),
    ] {
        assert_eq!(
            outline(&svg(&format!(r#"d="{d}""#))),
            Err(Unread::Command(c)),
            "{d}"
        );
    }
}

#[test]
fn path_が無い_空の_d_数の形の違いは読まない() {
    assert_eq!(outline("<svg></svg>"), Err(Unread::NoPath));
    assert_eq!(
        outline(r#"<svg><path fill-rule="evenodd"/></svg>"#),
        Err(Unread::NoPath)
    );
    // 注の中の path は読まない。
    assert_eq!(
        outline(r#"<svg><!-- <path fill-rule="evenodd" d="M0 0H4V4Z"/> --></svg>"#),
        Err(Unread::NoPath)
    );
    assert_eq!(outline(&svg(r#"d="""#)), Err(Unread::Flat));
    assert_eq!(outline(&svg(r#"d="M0 0L4""#)), Err(Unread::Number));
    assert_eq!(outline(&svg(r#"d="M0 0Lx 1""#)), Err(Unread::Number));
}

#[test]
fn 点が上限を越えれば読まない() {
    let many: String = (0..=MOST_POINTS)
        .map(|i| format!("L{i} {}", i % 7))
        .collect();
    assert_eq!(
        outline(&svg(&format!(r#"d="M0 0{many}Z""#))),
        Err(Unread::TooMany)
    );
}

#[test]
fn json_の形は_outlines_の点の組() {
    let mark = outline(&svg(r#"d="M0 0H4V4H0Z""#)).unwrap();
    let json = serde_json::to_string(&mark).unwrap();
    assert_eq!(
        json,
        r#"{"outlines":[[[-1.0,1.0],[1.0,1.0],[1.0,-1.0],[-1.0,-1.0]]]}"#
    );
    let back: Mark = serde_json::from_str(&json).unwrap();
    assert_eq!(back, mark);
    assert_eq!(back.points(), 4);
}

#[test]
fn path_でない_tag_の変形と_見えない形を持ちうる_tag_は読まない() {
    let group =
        r#"<svg><g transform="rotate(45)"><path fill-rule="evenodd" d="M0 0H4V4H0Z"/></g></svg>"#;
    assert_eq!(
        outline(group),
        Err(Unread::Transform("rotate(45)".to_owned()))
    );
    for name in ["defs", "clipPath", "mask", "symbol"] {
        let svg = format!(
            r#"<svg><{name}><path fill-rule="evenodd" d="M0 0H9V9H0Z"/></{name}><path fill-rule="evenodd" d="M0 0H4V4H0Z"/></svg>"#
        );
        assert_eq!(
            outline(&svg),
            Err(Unread::Hidden(name.to_owned())),
            "{name}"
        );
    }
    // 変形の無い g は読む。
    let plain = r#"<svg><g><path fill-rule="evenodd" d="M0 0H4V4H0Z"/></g></svg>"#;
    assert!(outline(plain).is_ok());
}

#[test]
fn 倍率の違う_path_は_倍率を掛けて釣り合いを保つ() {
    let svg = r#"<svg fill-rule="evenodd"><path d="M0 0H4V4H0Z"/><path transform="scale(2)" d="M0 0H4V4H0Z"/></svg>"#;
    let mark = outline(svg).unwrap();
    // 2 つ目は 0〜8 で、1 つ目は左上の 4 分の 1。
    assert!(
        near(mark.outlines[0][2], [0.0, 0.0]),
        "{:?}",
        mark.outlines[0]
    );
    assert!(
        near(mark.outlines[1][2], [1.0, -1.0]),
        "{:?}",
        mark.outlines[1]
    );
}

#[test]
fn z_の後に_m_を挟まずに続く命令は_始めの点から新しい輪郭を始める() {
    let mark = outline(&svg(r#"d="M0 0H4V4Z L8 0 L8 4""#)).unwrap();
    assert_eq!(mark.outlines.len(), 2);
    assert_eq!(mark.outlines[1].len(), 3);
    // 新しい輪郭の始めは、前の輪郭の始め（0, 0）。
    assert_eq!(mark.outlines[1][0], mark.outlines[0][0]);
}
