//! 現況の「紋の看板」に描く mark の輪郭（`GET /api/github-mark`）。
//!
//! mark（GitHub の Invertocat）は GitHub, Inc. の商標なので、看板の mark は lightboard が配らない（repo にも image にも入れない。
//! 現況の一覧の行き先の小さい印は別で、画面に入れて配る。NOTICE）。
//! 使う人が手元に置いた SVG を、server が起きる時に 1 度読み（[`outline`]）、画面へは輪郭の点と塗りの規則だけを渡す。
//! 画面は描く大きさごとに、SVG と同じ塗りの規則（偶奇か巻き数）で白 1 色に塗る（線で描くので、どの大きさでもぼけない）。
//!
//! 形を変えないため、読めない物は読まない（看板を出さない）: 知らない命令（Q・T など）・回す・ずらす変形・
//! 属性の evenodd・nonzero でない塗りの規則（style で書いた物・path ごとに違う物も）・多すぎる点。
use std::fmt;

use serde::{Deserialize, Serialize};

/// 輪郭の点の上限（越えれば読まない）。
pub const MOST_POINTS: usize = 2_000;
/// 曲線 1 つを折る数（弧は、半周を同じ数に折る）。
const BENDS: usize = 10;

/// 閉じた折れ線の組と、塗りの規則。点は -1〜1（中心が 0、長い辺の端が ±1。y は上が正）。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub outlines: Vec<Vec<[f32; 2]>>,
    /// 前の形（`outlines` だけ）の JSON は、偶奇と読む。
    #[serde(default)]
    pub fill: Fill,
}

/// 塗りの規則（SVG の `fill-rule`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    /// 偶奇（`evenodd`）: 輪郭を奇数回またいだ所を塗る。
    #[default]
    EvenOdd,
    /// 巻き数（`nonzero`。SVG で書かない時の規則）: 輪郭の向きを足して 0 でない所を塗る。
    NonZero,
}

impl Mark {
    /// 点の数。
    pub fn points(&self) -> usize {
        self.outlines.iter().map(Vec::len).sum()
    }
}

/// 読めない訳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// `<path d=…>` が無い。
    NoPath,
    /// 知らない命令。
    Command(char),
    /// 数の形が違う・命令の数が足りない。
    Number,
    /// 塗りの規則を読めない（属性の `evenodd`・`nonzero` でない・`style` で書いた・path ごとに違う）。
    Fill,
    /// path の `scale(n)` でない変形と、path でない tag の変形。
    Transform(String),
    /// 見える形でない path を持ちうる tag（`defs`・`clipPath`・`mask`・`symbol`・`pattern`・`use`）。
    Hidden(String),
    /// 点が [`MOST_POINTS`] を越える。
    TooMany,
    /// 広さが無い（点が 1 つの所に集まる）。
    Flat,
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPath => write!(f, "<path d=…> が無い"),
            Self::Command(c) => write!(f, "知らない命令 {c}（読めるのは M・L・H・V・C・S・A・Z）"),
            Self::Number => write!(f, "path の数の形が違う"),
            Self::Fill => write!(
                f,
                "塗りの規則を読めない（読むのは属性の evenodd・nonzero だけ。style で書いた物・path ごとに違う物は読まない）"
            ),
            Self::Transform(t) => write!(f, "読めない変形 {t}（読めるのは path の scale(n) だけ）"),
            Self::Hidden(name) => write!(f, "見えない形を持ちうる tag <{name}> を読まない"),
            Self::TooMany => write!(f, "点が {MOST_POINTS} を越える"),
            Self::Flat => write!(f, "輪郭に広さが無い"),
        }
    }
}

/// SVG の字から、輪郭を読む。
pub fn outline(svg: &str) -> Result<Mark, Unread> {
    let svg = without_comments(svg);
    let root = tags(&svg, "svg").into_iter().next();
    let root_fill = root.and_then(|tag| attribute(tag, "fill-rule"));
    let mut seen_root = false;
    for (name, tag) in every_tag(&svg) {
        if HIDDEN.contains(&name) {
            return Err(Unread::Hidden(name.to_owned()));
        }
        if name != "path"
            && let Some(t) = attribute(tag, "transform")
        {
            return Err(Unread::Transform(t.to_owned()));
        }
        // style で書いた塗りの規則は属性より強いが読まないので、在れば読まない（形を変えない）。
        if name == "style" || attribute(tag, "style").is_some_and(|s| s.contains("fill-rule")) {
            return Err(Unread::Fill);
        }
        // 塗りの規則を読むのは、path と、いちばん外の svg だけ。ほかの tag（g・入れ子の svg）の規則は path へ受け継がれる
        // が読まないので、在れば読まない（書かない時の nonzero と取り違えない。review-26 の指摘 1）。
        let root_tag = name == "svg" && !std::mem::replace(&mut seen_root, true);
        if name != "path" && !root_tag && attribute(tag, "fill-rule").is_some() {
            return Err(Unread::Fill);
        }
    }
    let mut outlines = Vec::new();
    let mut any = false;
    let mut rule: Option<Fill> = None;
    for tag in tags(&svg, "path") {
        let Some(d) = attribute(tag, "d") else {
            continue;
        };
        any = true;
        let fill = match attribute(tag, "fill-rule").or(root_fill) {
            None | Some("nonzero") => Fill::NonZero,
            Some("evenodd") => Fill::EvenOdd,
            Some(_) => return Err(Unread::Fill),
        };
        // 規則の違う path を 1 つの規則で塗ると形が変わる。
        if rule.is_some_and(|r| r != fill) {
            return Err(Unread::Fill);
        }
        rule = Some(fill);
        let n = match attribute(tag, "transform") {
            Some(t) => scale(t).ok_or_else(|| Unread::Transform(t.to_owned()))?,
            None => 1.0,
        };
        // 倍率は path ごとに掛ける（倍率の違う path が並んでも、大きさの釣り合いを保つ）。
        let scaled = path(d)?
            .into_iter()
            .map(|line| line.into_iter().map(|[x, y]| [x * n, y * n]).collect());
        outlines.extend(scaled);
        if outlines.iter().map(Vec::len).sum::<usize>() > MOST_POINTS {
            return Err(Unread::TooMany);
        }
    }
    if !any {
        return Err(Unread::NoPath);
    }
    fit(outlines, rule.unwrap_or_default())
}

/// 中心を 0 に、長い辺の端を ±1 に揃え、y を上が正にする（同じ倍率の変形は、ここで消える）。
fn fit(outlines: Vec<Vec<[f32; 2]>>, fill: Fill) -> Result<Mark, Unread> {
    let all = || outlines.iter().flatten();
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in all() {
        for i in 0..2 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    // 極端な半径の弧などで有限でない点が出たら、読まない（min・max は NaN を飛ばすので、広さの守りを抜けるため。
    // review-26 の提案 2）。
    if all().flatten().any(|v| !v.is_finite()) {
        return Err(Unread::Number);
    }
    let half = (high[0] - low[0]).max(high[1] - low[1]) / 2.0;
    if !half.is_finite() || half <= 0.0 {
        return Err(Unread::Flat);
    }
    let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let round = |v: f32| (v * 10_000.0).round() / 10_000.0;
    Ok(Mark {
        outlines: outlines
            .into_iter()
            .map(|line| {
                line.into_iter()
                    .map(|p| {
                        [
                            round((p[0] - middle[0]) / half),
                            round((middle[1] - p[1]) / half),
                        ]
                    })
                    .collect()
            })
            .collect(),
        fill,
    })
}

/// `scale(n)`（同じ倍率）の n。ほかの変形は None。
fn scale(transform: &str) -> Option<f32> {
    let inner = transform.trim().strip_prefix("scale(")?.strip_suffix(')')?;
    let n: f32 = inner.trim().parse().ok()?;
    (n.is_finite() && n > 0.0).then_some(n)
}

/// 見える形でない path を持ちうる tag の名。
const HIDDEN: [&str; 6] = ["defs", "clipPath", "mask", "symbol", "pattern", "use"];

/// 開く tag の名と中身（`<?xml` や `</…>` や `<!…>` は除く）。
fn every_tag(svg: &str) -> Vec<(&str, &str)> {
    svg.match_indices('<')
        .map(|(at, _)| &svg[at + 1..])
        .filter(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()))
        .map(|rest| {
            let body = &rest[..rest.find('>').unwrap_or(rest.len())];
            let end = body
                .find(|c: char| c.is_whitespace() || c == '/')
                .unwrap_or(body.len());
            (&body[..end], &body[end..])
        })
        .collect()
}

/// `<!-- … -->` を落とす。
fn without_comments(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find("<!--") {
        out.push_str(&rest[..at]);
        rest = rest[at..]
            .find("-->")
            .map_or("", |end| &rest[at + end + 3..]);
    }
    out.push_str(rest);
    out
}

/// 名が `name` の開く tag の中身（`<name` から `>` まで）。
fn tags<'a>(svg: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    svg.match_indices(open.as_str())
        .map(|(at, _)| &svg[at + open.len()..])
        .filter(|rest| rest.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>'))
        .map(|rest| &rest[..rest.find('>').unwrap_or(rest.len())])
        .collect()
}

/// tag の中の属性 `name` の値（`"` か `'` で囲んだ物）。
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].trim_start();
        rest = &rest[at + name.len()..];
        if before.is_some_and(|c| !c.is_whitespace()) {
            continue;
        }
        let Some(value) = after.strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let quote = value.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let value = &value[1..];
        return value.find(quote).map(|end| &value[..end]);
    }
    None
}

/// path の `d` の字を、閉じた折れ線の組に。
fn path(d: &str) -> Result<Vec<Vec<[f32; 2]>>, Unread> {
    let mut tokens = Tokens { rest: d };
    let mut outlines: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut line: Vec<[f32; 2]> = Vec::new();
    let mut at = [0.0_f32; 2];
    let mut start = at;
    let mut command = None;
    // 前の C・S の 2 つ目の制御点（S が折り返す）。
    let mut control: Option<[f32; 2]> = None;
    let close = |line: &mut Vec<[f32; 2]>, outlines: &mut Vec<Vec<[f32; 2]>>| {
        if line.len() >= 3 {
            outlines.push(std::mem::take(line));
        } else {
            line.clear();
        }
    };
    loop {
        let c = match tokens.command() {
            Some(c) => c,
            None if tokens.done() => break,
            // 命令を書かずに数が続く時は、前の命令を繰り返す（M の後は L）。
            None => match command {
                Some('M') => 'L',
                Some('m') => 'l',
                Some(c) if !matches!(c, 'Z' | 'z') => c,
                _ => return Err(Unread::Number),
            },
        };
        let relative = c.is_ascii_lowercase();
        let base = if relative { at } else { [0.0, 0.0] };
        let upper = c.to_ascii_uppercase();
        // Z の後に M を挟まずに続く時は、始めの点から新しい輪郭を始める。
        if matches!(upper, 'L' | 'H' | 'V' | 'C' | 'S' | 'A') && line.is_empty() {
            line.push(at);
        }
        let mut next_control = None;
        match upper {
            'M' => {
                close(&mut line, &mut outlines);
                let [x, y] = tokens.numbers::<2>()?;
                at = [base[0] + x, base[1] + y];
                start = at;
                line.push(at);
            }
            'L' => {
                let [x, y] = tokens.numbers::<2>()?;
                at = [base[0] + x, base[1] + y];
                line.push(at);
            }
            'H' => {
                let [x] = tokens.numbers::<1>()?;
                at = [base[0] + x, at[1]];
                line.push(at);
            }
            'V' => {
                let [y] = tokens.numbers::<1>()?;
                at = [at[0], base[1] + y];
                line.push(at);
            }
            'C' => {
                let n = tokens.numbers::<6>()?;
                let p1 = [base[0] + n[0], base[1] + n[1]];
                let p2 = [base[0] + n[2], base[1] + n[3]];
                let p3 = [base[0] + n[4], base[1] + n[5]];
                cubic(&mut line, at, p1, p2, p3);
                next_control = Some(p2);
                at = p3;
            }
            'S' => {
                // 1 つ目の制御点は、前の C・S の 2 つ目を今の点で折り返した所（前が C・S でなければ今の点）。
                let p1 = control.map_or(at, |q| [2.0 * at[0] - q[0], 2.0 * at[1] - q[1]]);
                let n = tokens.numbers::<4>()?;
                let p2 = [base[0] + n[0], base[1] + n[1]];
                let p3 = [base[0] + n[2], base[1] + n[3]];
                cubic(&mut line, at, p1, p2, p3);
                next_control = Some(p2);
                at = p3;
            }
            'A' => {
                let [rx, ry, turn] = tokens.numbers::<3>()?;
                let large = tokens.flag()?;
                let sweep = tokens.flag()?;
                let [x, y] = tokens.numbers::<2>()?;
                let to = [base[0] + x, base[1] + y];
                arc(&mut line, at, [rx, ry], turn, large, sweep, to);
                at = to;
            }
            'Z' => {
                close(&mut line, &mut outlines);
                at = start;
            }
            _ => return Err(Unread::Command(c)),
        }
        if line.len() + outlines.iter().map(Vec::len).sum::<usize>() > MOST_POINTS {
            return Err(Unread::TooMany);
        }
        command = Some(c);
        control = next_control;
    }
    // Z で閉じていない輪郭も、塗る時は閉じる。
    close(&mut line, &mut outlines);
    Ok(outlines)
}

/// 3 次の曲線を [`BENDS`] に折って足す（始めの `from` は足さない）。
fn cubic(line: &mut Vec<[f32; 2]>, from: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2]) {
    for i in 1..=BENDS {
        let t = i as f32 / BENDS as f32;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        line.push([
            w[0] * from[0] + w[1] * p1[0] + w[2] * p2[0] + w[3] * p3[0],
            w[0] * from[1] + w[1] * p1[1] + w[2] * p2[1] + w[3] * p3[1],
        ]);
    }
}

/// 楕円の弧（SVG の A）を折って足す（始めの `from` は足さない）。中心は SVG の決まり（付録 B.2.4 の式）で求める。
/// 半径が 0 なら直線、端が同じ点なら何も描かない、半径が足りなければ端に届くまで広げる（どれも SVG の決まりのとおり）。
fn arc(
    line: &mut Vec<[f32; 2]>,
    from: [f32; 2],
    radii: [f32; 2],
    turn: f32,
    large: bool,
    sweep: bool,
    to: [f32; 2],
) {
    use std::f32::consts::PI;
    if from == to {
        return;
    }
    let (mut rx, mut ry) = (radii[0].abs(), radii[1].abs());
    if rx == 0.0 || ry == 0.0 {
        line.push(to);
        return;
    }
    let (sin, cos) = turn.to_radians().sin_cos();
    // 端の真ん中へずらし、楕円の軸に回した始めの点。
    let (hx, hy) = ((from[0] - to[0]) / 2.0, (from[1] - to[1]) / 2.0);
    let x1 = cos * hx + sin * hy;
    let y1 = -sin * hx + cos * hy;
    let grow = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if grow > 1.0 {
        rx *= grow.sqrt();
        ry *= grow.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let k = sign * (num / den).max(0.0).sqrt();
    let (cx1, cy1) = (k * rx * y1 / ry, -k * ry * x1 / rx);
    let center = [
        cos * cx1 - sin * cy1 + (from[0] + to[0]) / 2.0,
        sin * cx1 + cos * cy1 + (from[1] + to[1]) / 2.0,
    ];
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let (ux, uy) = ((x1 - cx1) / rx, (y1 - cy1) / ry);
    let (vx, vy) = ((-x1 - cx1) / rx, (-y1 - cy1) / ry);
    let start = angle(1.0, 0.0, ux, uy);
    let mut delta = angle(ux, uy, vx, vy);
    if !sweep && delta > 0.0 {
        delta -= 2.0 * PI;
    } else if sweep && delta < 0.0 {
        delta += 2.0 * PI;
    }
    let count = ((delta.abs() / PI) * BENDS as f32).ceil().max(1.0) as usize;
    for i in 1..count {
        let (s, c) = (start + delta * i as f32 / count as f32).sin_cos();
        line.push([
            center[0] + rx * c * cos - ry * s * sin,
            center[1] + rx * c * sin + ry * s * cos,
        ]);
    }
    // 終わりは、書いた端そのもの（折りの誤差を残さない）。
    line.push(to);
}

/// path の字を、命令と数に分ける。
struct Tokens<'a> {
    rest: &'a str,
}

impl Tokens<'_> {
    fn skip(&mut self) {
        self.rest = self
            .rest
            .trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }

    fn done(&mut self) -> bool {
        self.skip();
        self.rest.is_empty()
    }

    /// 次が英字なら、その命令。
    fn command(&mut self) -> Option<char> {
        self.skip();
        let c = self.rest.chars().next()?;
        // 数の指数（1e3）は数の中で読むので、ここに来る英字は命令。
        c.is_ascii_alphabetic().then(|| {
            self.rest = &self.rest[c.len_utf8()..];
            c
        })
    }

    fn number(&mut self) -> Result<f32, Unread> {
        self.skip();
        let bytes = self.rest.as_bytes();
        let mut end = 0;
        if matches!(bytes.first(), Some(b'+' | b'-')) {
            end += 1;
        }
        let mut dot = false;
        let mut digits = false;
        while let Some(&b) = bytes.get(end) {
            match b {
                b'0'..=b'9' => digits = true,
                // 2 つ目の点は、次の数の始め（`1.5.5` は 1.5 と .5）。
                b'.' if !dot => dot = true,
                _ => break,
            }
            end += 1;
        }
        if digits && matches!(bytes.get(end), Some(b'e' | b'E')) {
            let mut e = end + 1;
            if matches!(bytes.get(e), Some(b'+' | b'-')) {
                e += 1;
            }
            if bytes.get(e).is_some_and(u8::is_ascii_digit) {
                while bytes.get(e).is_some_and(u8::is_ascii_digit) {
                    e += 1;
                }
                end = e;
            }
        }
        if !digits {
            return Err(Unread::Number);
        }
        let n: f32 = self.rest[..end].parse().map_err(|_| Unread::Number)?;
        self.rest = &self.rest[end..];
        n.is_finite().then_some(n).ok_or(Unread::Number)
    }

    /// 弧の旗（0 か 1 の 1 字。`01` のように詰めて書ける）。
    fn flag(&mut self) -> Result<bool, Unread> {
        self.skip();
        let flag = match self.rest.as_bytes().first() {
            Some(b'0') => false,
            Some(b'1') => true,
            _ => return Err(Unread::Number),
        };
        self.rest = &self.rest[1..];
        Ok(flag)
    }

    fn numbers<const N: usize>(&mut self) -> Result<[f32; N], Unread> {
        let mut out = [0.0; N];
        for slot in &mut out {
            *slot = self.number()?;
        }
        Ok(out)
    }
}
