//! mark の輪郭の読み（作った形だけで調べる。GitHub の mark は使わない）。
use lightboard_core::mark::{Fill, MOST_POINTS, Mark, Unread, outline};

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
fn 塗りの規則は_属性の_evenodd_か_nonzero_で_書かなければ_nonzero() {
    let fill = |svg: &str| outline(svg).map(|m| m.fill);
    assert_eq!(fill(&svg(r#"d="M0 0H4V4H0Z""#)), Ok(Fill::EvenOdd));
    assert_eq!(
        fill(r#"<svg><path d="M0 0H4V4H0Z"/></svg>"#),
        Ok(Fill::NonZero)
    );
    assert_eq!(
        fill(r#"<svg><path fill-rule="nonzero" d="M0 0H4V4H0Z"/></svg>"#),
        Ok(Fill::NonZero)
    );
    // svg に書いた規則も効く。
    let root = r#"<svg fill-rule="evenodd"><path d="M0 0H4V4H0Z"/></svg>"#;
    assert_eq!(fill(root), Ok(Fill::EvenOdd));
}

#[test]
fn 読めない塗りの規則と_style_で書いた規則と_path_ごとに違う規則は読まない() {
    for svg in [
        r#"<svg><path fill-rule="inherit" d="M0 0H4V4H0Z"/></svg>"#,
        r#"<svg><path style="fill-rule:evenodd" d="M0 0H4V4H0Z"/></svg>"#,
        r#"<svg><style>path{fill-rule:evenodd}</style><path d="M0 0H4V4H0Z"/></svg>"#,
        r#"<svg><path d="M0 0H4V4H0Z"/><path fill-rule="evenodd" d="M5 5H9V9H5Z"/></svg>"#,
        // g と入れ子の svg の規則は path へ受け継がれるが読まないので、読まない（書かない時の nonzero と取り違えない）。
        r#"<svg><g fill-rule="evenodd"><path d="M0 0H4V4H0Z"/></g></svg>"#,
        r#"<svg><svg fill-rule="evenodd"><path d="M0 0H4V4H0Z"/></svg></svg>"#,
    ] {
        assert_eq!(outline(svg), Err(Unread::Fill), "{svg}");
    }
    // 塗りの規則でない style は読む。
    let color = r#"<svg><path style="fill:#000" d="M0 0H4V4H0Z"/></svg>"#;
    assert!(outline(color).is_ok());
}

#[test]
fn s_は前の曲線の制御点を折り返し_前が曲線でなければ今の点() {
    let s = outline(&svg(r#"d="M0 0C0 4 4 4 4 0S8 -4 8 0Z""#)).unwrap();
    let c = outline(&svg(r#"d="M0 0C0 4 4 4 4 0C4 -4 8 -4 8 0Z""#)).unwrap();
    assert_eq!(s, c);
    let relative = outline(&svg(r#"d="M0 0c0 4 4 4 4 0s4 -4 4 0z""#)).unwrap();
    assert_eq!(relative, c);
    let first = outline(&svg(r#"d="M0 0L0 4S4 4 4 0Z""#)).unwrap();
    let plain = outline(&svg(r#"d="M0 0L0 4C0 4 4 4 4 0Z""#)).unwrap();
    assert_eq!(first, plain);
}

#[test]
fn 弧は楕円の上を折り_半周は_10_に折る() {
    // 半径 2 の半円（0,0 → 4,0）と弦。fit の後は中心 (0, -0.5)・半径 1。
    let mark = outline(&svg(r#"d="M0 0A2 2 0 0 1 4 0Z""#)).unwrap();
    let line = &mark.outlines[0];
    assert_eq!(line.len(), 11);
    for p in line {
        let r = (p[0].powi(2) + (p[1] + 0.5).powi(2)).sqrt();
        assert!((r - 1.0).abs() < 1e-3, "{p:?}");
    }
    // 相対の命令と、詰めて書いた旗（`01`）。
    let packed = outline(&svg(r#"d="m0 0a2 2 0 014 0z""#)).unwrap();
    assert_eq!(packed, mark);
    // 半径が足りなければ、端に届くまで広げる。
    let small = outline(&svg(r#"d="M0 0A1 1 0 0 1 4 0Z""#)).unwrap();
    assert_eq!(small, mark);
}

#[test]
fn 弧の旗で_大きい方と回る向きを選ぶ() {
    let count = |d: &str| outline(&svg(&format!(r#"d="{d}""#))).unwrap().outlines[0].len();
    // 半径 3 で端の間が 4 なので、小さい方は半周より短く、大きい方は長い。
    assert!(count("M0 0A3 3 0 0 1 4 0Z") < 11);
    assert!(count("M0 0A3 3 0 1 1 4 0Z") > 11);
    // 回る向きを替えると、反対側へ膨らむ（y の符号が替わる）。
    let side = |d: &str| {
        let line = &outline(&svg(&format!(r#"d="{d}L2 9Z""#))).unwrap().outlines[0];
        line[5][1] < line[0][1]
    };
    assert_ne!(side("M0 0A2 2 0 0 1 4 0"), side("M0 0A2 2 0 0 0 4 0"));
}

#[test]
fn 極端な半径で有限でない点が出る弧は読まない() {
    for d in ["M0 0A1e-30 1e-30 0 0 1 4 0Z", "M0 0A1e30 1e30 0 0 1 4 0Z"] {
        let read = outline(&svg(&format!(r#"d="{d}""#)));
        assert!(
            read.as_ref().map_or(true, |m| m
                .outlines
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())),
            "{d}: {read:?}"
        );
    }
}

#[test]
fn 半径が_0_の弧は直線で_旗が_0_1_でなければ読まない() {
    let arc = outline(&svg(r#"d="M0 0A0 2 0 0 1 4 0L4 4Z""#)).unwrap();
    let line = outline(&svg(r#"d="M0 0L4 0L4 4Z""#)).unwrap();
    assert_eq!(arc, line);
    assert_eq!(
        outline(&svg(r#"d="M0 0A2 2 0 2 1 4 0Z""#)),
        Err(Unread::Number)
    );
}

#[test]
fn octicons_と同じ書き方を読む() {
    // 塗りの規則を書かない・小文字の弧・詰めた旗・命令を書かずに続く弧・s・v（作った形。GitHub の mark ではない）。
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M12 1a11 11 0 100 22 11 11 0 000-22zm0 4a7 7 0 110 14 7 7 0 010-14zm-1 3c.5 0 1 .5 1 1s-.5 1-1 1v-2z"/></svg>"#;
    let mark = outline(svg).unwrap();
    assert_eq!(mark.fill, Fill::NonZero);
    assert_eq!(mark.outlines.len(), 3);
}

#[test]
fn 知らない命令は読まない() {
    for (d, c) in [("M0 0Q1 1 2 0Z", 'Q'), ("M0 0T2 0Z", 'T')] {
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
fn json_の形は_outlines_の点の組と塗りの規則() {
    let mark = outline(&svg(r#"d="M0 0H4V4H0Z""#)).unwrap();
    let json = serde_json::to_string(&mark).unwrap();
    assert_eq!(
        json,
        r#"{"outlines":[[[-1.0,1.0],[1.0,1.0],[1.0,-1.0],[-1.0,-1.0]]],"fill":"evenodd"}"#
    );
    let back: Mark = serde_json::from_str(&json).unwrap();
    assert_eq!(back, mark);
    assert_eq!(back.points(), 4);
    // 前の形（塗りの規則の無い JSON）は偶奇と読む。
    let old: Mark = serde_json::from_str(r#"{"outlines":[]}"#).unwrap();
    assert_eq!(old.fill, Fill::EvenOdd);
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
