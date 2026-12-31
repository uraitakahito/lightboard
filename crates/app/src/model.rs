//! 現況の図に置くモデル（glTF の binary の形 `.glb`。server の `GET /api/model`）を読んで、描ける形にする。
//!
//! ブラウザに依らない純な Rust（native の試験で調べる）。読むのは `.glb` の中の byte（BIN の塊）だけで、外の file と
//! `data:` の URI を指す buffer・絵は読まない（画面は同じ口の物しか読まない。base64 を解く code も入れない）。限り
//! （[`Limits`]）を越えた部分・読めない部分は読まずに、訳を [`Model::skipped`] に残す。
//!
//! 今読むのは形（位置・面の向き・三角）だけ。材質・絵・骨・動きは、描く所を足す時に読む。描くのは
//! [`crate::scene::gpu`]、据えるのは [`crate::board::prop`]。
use std::collections::HashSet;

use bytemuck::{Pod, Zeroable};
use gltf::accessor::{DataType, Dimensions};
use gltf::mesh::{Mode, Semantic};

/// 読む限り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// `.glb` の大きさ（byte）。server の上限と同じ。
    pub bytes: usize,
    /// 三角の数（モデルの全体）。
    pub triangles: usize,
    /// 読む値の数（位置・面の向き・番号を合わせて。同じ mesh をいくつもの node が置くと、置くたびに数える）。
    /// 三角の数が限りの内でも、大きな mesh を何度も読み直して画面が止まらないための限り。
    pub values: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 8 * 1024 * 1024,
            triangles: 50_000,
            values: 8_000_000,
        }
    }
}

/// node の重なりの深さの限り（長い鎖の木で、呼び出しが深くなりすぎないため）。
const DEPTH: usize = 32;

/// 頂点 1 つ（位置と面の向き。モデルの場。glTF の決まりで、上が +Y・手前が +Z・単位は m）。この並びのまま GPU へ送る。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
}

/// 読んだモデル。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// 頂点（node の置き方を掛けた後。三角が使う物だけ）。
    pub vertices: Vec<Vertex>,
    /// 三角（頂点の番号 3 つずつ。表は反時計回り）。
    pub indices: Vec<u32>,
    /// 頂点を囲む箱の、小さい角と大きい角。
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// 読まなかった部分と訳（読んだ順。同じ訳は 1 度だけ）。
    pub skipped: Vec<Skipped>,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }
}

/// 読めない訳（モデルの全体）。
#[derive(Clone, Debug, PartialEq)]
pub enum Unread {
    /// [`Limits::bytes`] を越える（中は大きさ）。
    TooLarge(usize),
    /// `.glb` でない（頭が `glTF` の印でない。字の `.gltf` も読まない）。
    NotGlb,
    /// glTF として読めない（中は crate の言う訳。英語）。
    Broken(String),
    /// 描ける三角が 1 つも無い（中は、読まなかった部分と訳）。
    Empty(Vec<Skipped>),
}

/// 読まなかった部分と訳。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Skipped {
    /// 外の file か `data:` の URI を指す buffer（中は buffer の番号）。それを使う形は読まない。
    Buffer(usize),
    /// 外の file か `data:` の URI を指す絵（中は絵の番号）。
    Picture(usize),
    /// 三角でない形（点・線・帯・扇）。中は mesh の番号。
    Mode(usize),
    /// 位置が無い・値の形が違う・番号が頂点の外を指すなど、読めない形。中は mesh の番号。
    Shape(usize),
    /// 三角の数が限りを越えるので読まなかった形。中は mesh の番号。
    Triangles(usize),
    /// 読む値の数が限りを越えるので読まなかった形（同じ mesh を置く node が多すぎる、など）。中は mesh の番号。
    Values(usize),
    /// node の重なりが深すぎるので、その先を読まなかった。
    Depth,
    /// 2 度目に来た node（親が 2 つ以上在る・輪になっている）。中は node の番号。2 度目からは、その先を読まない。
    Again(usize),
}

/// 4 × 4 の行列（列が先。glTF と同じ並び）。
type Mat = [[f32; 4]; 4];

const UNIT: Mat = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `.glb` の byte を読む（既定の限り）。
pub fn read(bytes: &[u8]) -> Result<Model, Unread> {
    read_with(bytes, Limits::default())
}

/// `.glb` の byte を読む。
pub fn read_with(bytes: &[u8], limits: Limits) -> Result<Model, Unread> {
    if bytes.len() > limits.bytes {
        return Err(Unread::TooLarge(bytes.len()));
    }
    if !bytes.starts_with(b"glTF") {
        return Err(Unread::NotGlb);
    }
    // 頭の長さの欄（8〜12 byte）が頭（12 byte）より短い物は、crate に渡さない（crate は確かめずに 12 を引く）。
    let length = bytes.get(8..12).and_then(|b| b.try_into().ok());
    if length.map(u32::from_le_bytes).is_none_or(|n| n < 12) {
        return Err(Unread::Broken("the header is too short".to_owned()));
    }
    // 入口は byte の並びだけ（`gltf::import` は外の file を読みに行くので使わない）。
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| Unread::Broken(e.to_string()))?;
    let document = &gltf.document;
    let blob = gltf.blob.as_deref();
    let mut reading = Reading {
        blob,
        limits,
        model: Model::default(),
        seen: vec![false; document.nodes().len()],
        values: 0,
        skipped: HashSet::new(),
    };
    for buffer in document.buffers() {
        if !matches!(buffer.source(), gltf::buffer::Source::Bin) {
            reading.skip(Skipped::Buffer(buffer.index()));
        }
    }
    for image in document.images() {
        if matches!(image.source(), gltf::image::Source::Uri { .. }) {
            reading.skip(Skipped::Picture(image.index()));
        }
    }
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    if let Some(scene) = scene {
        for node in scene.nodes() {
            reading.node(&node, &UNIT, 0);
        }
    }
    let mut model = reading.model;
    if model.indices.is_empty() {
        return Err(Unread::Empty(model.skipped));
    }
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for vertex in &model.vertices {
        for axis in 0..3 {
            low[axis] = low[axis].min(vertex.position[axis]);
            high[axis] = high[axis].max(vertex.position[axis]);
        }
    }
    (model.low, model.high) = (low, high);
    Ok(model)
}

struct Reading<'a> {
    blob: Option<&'a [u8]>,
    limits: Limits,
    model: Model,
    /// たどった node（番号ごと）。
    seen: Vec<bool>,
    /// 読んだ値の数（[`Limits::values`]）。
    values: usize,
    /// 残した訳（同じ訳を 2 度残さないための控え。順は [`Model::skipped`] が持つ）。
    skipped: HashSet<Skipped>,
}

impl Reading<'_> {
    /// 読まなかった訳を残す（同じ訳は 1 度だけ）。
    fn skip(&mut self, why: Skipped) {
        if self.skipped.insert(why.clone()) {
            self.model.skipped.push(why);
        }
    }

    fn node(&mut self, node: &gltf::Node<'_>, parent: &Mat, depth: usize) {
        if depth > DEPTH {
            return self.skip(Skipped::Depth);
        }
        // node の親は 1 つまで、が glTF の決まり。2 度目に来た node はたどらない（輪でも、1 つの node をいくつもの親が指す
        // 木でも、たどる数が node の数を越えない）。
        match self.seen.get_mut(node.index()) {
            Some(seen) if !*seen => *seen = true,
            _ => return self.skip(Skipped::Again(node.index())),
        }
        let world = mul(parent, &node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                if let Err(why) = self.primitive(&primitive, &world, mesh.index()) {
                    self.skip(why);
                }
            }
        }
        for child in node.children() {
            self.node(&child, &world, depth + 1);
        }
    }

    /// 形 1 つを足す。読めなければ、何も足さずに訳を返す。
    fn primitive(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        world: &Mat,
        mesh: usize,
    ) -> Result<(), Skipped> {
        if primitive.mode() != Mode::Triangles {
            return Err(Skipped::Mode(mesh));
        }
        let shape = Skipped::Shape(mesh);
        let positions = primitive.get(&Semantic::Positions).ok_or(shape.clone())?;
        let normals = primitive.get(&Semantic::Normals);
        let indices = primitive.indices();
        // 値の形を先に見る（crate の読み手は、形が違っても byte をそのまま読む）。
        let vec3 = |a: &gltf::Accessor<'_>| {
            plain(a) && a.data_type() == DataType::F32 && a.dimensions() == Dimensions::Vec3
        };
        let whole = |a: &gltf::Accessor<'_>| {
            let kind = matches!(a.data_type(), DataType::U8 | DataType::U16 | DataType::U32);
            plain(a) && kind && a.dimensions() == Dimensions::Scalar
        };
        let fine = vec3(&positions)
            && normals
                .as_ref()
                .is_none_or(|n| vec3(n) && n.count() == positions.count())
            && indices.as_ref().is_none_or(whole);
        if !fine {
            return Err(shape);
        }
        // 数の限りは、読む前に accessor の数で見る（越える形を、置くたびに読み込まない）。
        let corners = indices.as_ref().map_or(positions.count(), |a| a.count());
        if !corners.is_multiple_of(3) {
            return Err(shape);
        }
        if self.model.triangles() + corners / 3 > self.limits.triangles {
            return Err(Skipped::Triangles(mesh));
        }
        let facings = normals.as_ref().map_or(0, |n| n.count());
        let values = self.values + positions.count() + facings + corners;
        if values > self.limits.values {
            return Err(Skipped::Values(mesh));
        }
        self.values = values;
        let blob = self.blob;
        let reader = primitive.reader(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => blob,
            gltf::buffer::Source::Uri(_) => None,
        });
        let points: Vec<[f32; 3]> = reader.read_positions().ok_or(shape.clone())?.collect();
        let order: Vec<u32> = match indices {
            Some(_) => reader
                .read_indices()
                .ok_or(shape.clone())?
                .into_u32()
                .collect(),
            None => (0..points.len() as u32).collect(),
        };
        if order.len() != corners || order.iter().any(|&i| i as usize >= points.len()) {
            return Err(shape);
        }
        // 数でない値は、node の置き方を掛けた後も見る（置き方の数が大きすぎると、掛けた後に無限大になる）。
        let finite = |p: &[f32; 3]| p.iter().chain(&place(world, *p)).all(|v| v.is_finite());
        if !points.iter().all(finite) {
            return Err(shape);
        }
        let facing = match normals {
            Some(_) => {
                let facing: Vec<[f32; 3]> = reader.read_normals().ok_or(shape.clone())?.collect();
                if facing.len() != points.len() || facing.iter().flatten().any(|v| !v.is_finite()) {
                    return Err(shape);
                }
                Some(facing)
            }
            None => None,
        };
        // 鏡に写す置き方（行列式が負）では、三角の回る向きを戻す。面の向きに掛ける余因子の行列は「行列式 × 逆の転置」なので、
        // 鏡の時は正負も返す（返さないと、面の向きが内を向く）。
        let turn = normal_matrix(world);
        let mirrored = det3(world) < 0.0;
        let sign = if mirrored { -1.0 } else { 1.0 };
        match facing {
            Some(facing) => {
                // 三角が使う頂点だけを足す（番号を付け直す）。使われない頂点は、頂点の数に入れない。
                const UNUSED: u32 = u32::MAX;
                let mut renumbered = vec![UNUSED; points.len()];
                for corner in order.as_chunks::<3>().0 {
                    let (b, c) = if mirrored {
                        (corner[2], corner[1])
                    } else {
                        (corner[1], corner[2])
                    };
                    for old in [corner[0], b, c].map(|i| i as usize) {
                        if renumbered[old] == UNUSED {
                            renumbered[old] = self.model.vertices.len() as u32;
                            let normal = apply3(&turn, facing[old]).map(|v| v * sign);
                            self.model.vertices.push(Vertex {
                                position: place(world, points[old]),
                                normal: unit(normal),
                            });
                        }
                        self.model.indices.push(renumbered[old]);
                    }
                }
            }
            // 面の向きが無い形は、glTF の決まりどおり平らな面で描く（三角ごとに頂点を分け、面の向きを計算する）。
            None => {
                for corner in order.as_chunks::<3>().0 {
                    let (b, c) = if mirrored {
                        (corner[2], corner[1])
                    } else {
                        (corner[1], corner[2])
                    };
                    let at = [corner[0], b, c].map(|i| place(world, points[i as usize]));
                    let normal = unit(cross(sub(at[1], at[0]), sub(at[2], at[0])));
                    let first = self.model.vertices.len() as u32;
                    for position in at {
                        self.model.vertices.push(Vertex { position, normal });
                    }
                    self.model.indices.extend([first, first + 1, first + 2]);
                }
            }
        }
        Ok(())
    }
}

/// 値が並んだ、普通の accessor か。数が 0 の物・まばらな物・byte の並びを持たない物は読まない。値の間（byteStride）が
/// 値 1 つより狭い物（crate の読み手が panic する）と、最後の値が byte の並びの外へ出る物も読まない。
fn plain(accessor: &gltf::Accessor<'_>) -> bool {
    let Some(view) = accessor.view() else {
        return false;
    };
    let (size, count) = (accessor.size(), accessor.count());
    let stride = view.stride().unwrap_or(size);
    if count == 0 || accessor.sparse().is_some() || stride < size {
        return false;
    }
    // 掛け算は、wasm32 の usize でも溢れないように見る。
    let end = (count - 1)
        .checked_mul(stride)
        .and_then(|n| n.checked_add(size))
        .and_then(|n| n.checked_add(accessor.offset()));
    end.is_some_and(|end| end <= view.length())
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut out = [[0.0; 4]; 4];
    for (column, out) in out.iter_mut().enumerate() {
        for (row, out) in out.iter_mut().enumerate() {
            *out = (0..4).map(|k| a[k][row] * b[column][k]).sum();
        }
    }
    out
}

fn place(m: &Mat, p: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[0][row] * p[0] + m[1][row] * p[1] + m[2][row] * p[2] + m[3][row])
}

fn apply3(m: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|row| m[0][row] * v[0] + m[1][row] * v[1] + m[2][row] * v[2])
}

fn det3(m: &Mat) -> f32 {
    let x = [m[0][0], m[0][1], m[0][2]];
    let y = [m[1][0], m[1][1], m[1][2]];
    let z = [m[2][0], m[2][1], m[2][2]];
    dot(x, cross(y, z))
}

/// 面の向きに掛ける行列（上の 3 × 3 の余因子の行列。伸び縮みが軸で違っても、面に垂直なまま）。
fn normal_matrix(m: &Mat) -> [[f32; 3]; 3] {
    let x = [m[0][0], m[0][1], m[0][2]];
    let y = [m[1][0], m[1][1], m[1][2]];
    let z = [m[2][0], m[2][1], m[2][2]];
    [cross(y, z), cross(z, x), cross(x, y)]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// 長さ 1 にする（長さの無い向きは、上向きにする）。
fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt();
    if length > 0.0 && length.is_finite() {
        v.map(|x| x / length)
    } else {
        [0.0, 1.0, 0.0]
    }
}
