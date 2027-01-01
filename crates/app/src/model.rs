//! 現況の図の看板のモデル（glTF の binary の形 `.glb`。server の `GET /api/sign-model`）を読んで、描ける形にする。
//!
//! ブラウザに依らない純な Rust（native の試験で調べる）。読むのは `.glb` の中の byte（BIN の塊）だけで、外の file と
//! `data:` の URI を指す buffer・絵は読まない（画面は同じ口の物しか読まない。base64 を解く code も入れない）。限り
//! （[`Limits`]）を越えた部分・読めない部分は読まずに、訳を [`Model::skipped`] に残す。
//!
//! 読むのは、形（位置・面の向き・絵の座標・三角）と、材質（地の色・金属と粗さ・凹凸・光る色・切り抜き）と、材質が使う絵の
//! byte と、骨と動き（[`pose`] が表に刻む）。絵を解くのはブラウザ（`crate::picture`）で、解いた画素は後から [`Model::decoded`] に
//! 渡す。描くのは [`crate::scene::gpu`]、据えるのは [`crate::board::prop`]。
mod pose;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use gltf::accessor::{DataType, Dimensions};
use gltf::material::AlphaMode;
use gltf::mesh::{Mode, Semantic};
use gltf::texture::WrappingMode;

pub use pose::Motion;
use pose::{Bone, Clip, Stood};

/// 読む限り。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// `.glb` の大きさ（byte）。server の上限と同じ。
    pub bytes: usize,
    /// 三角の数（モデルの全体）。
    pub triangles: usize,
    /// 読む値の数（位置・面の向き・絵の座標・番号を合わせて。同じ mesh をいくつもの node が置くと、置くたびに数える）。
    /// 三角の数が限りの内でも、大きな mesh を何度も読み直して画面が止まらないための限り。
    pub values: usize,
    /// 続けて描ける部分の数（材質が替わるごとに 1 つ）。
    pub parts: usize,
    /// 使う絵の数。
    pub pictures: usize,
    /// 骨の数（骨組みの骨と、骨組みの無い動く部品）。
    pub bones: usize,
    /// 動きの長さ（秒）。
    pub seconds: u32,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 8 * 1024 * 1024,
            triangles: 50_000,
            values: 8_000_000,
            parts: 256,
            pictures: 16,
            bones: 64,
            seconds: 10,
        }
    }
}

/// node の重なりの深さの限り（長い鎖の木で、呼び出しが深くなりすぎないため）。
const DEPTH: usize = 32;
/// 絵の 1 辺の限り（画素）。越える絵は、解く時にブラウザが縮める。
pub const SIDE: u32 = 1024;
/// 映り込みの絵のいちばん大きい段の、横と縦の画素の数と、段の数（作るのは `ci/surround.py`。粗さごとの段を、大きい順に並べた
/// RGB9E5 の byte だけの file）。
pub const SURROUND: [u32; 2] = [256, 128];
pub const SURROUND_LEVELS: u32 = 6;
/// 光る色の明るさの限り（大きすぎる値が、滲みで図の全体に広がらないため）。
const GLOW: f32 = 64.0;

/// 頂点 1 つ（位置・面の向き・絵の座標・骨。glTF の決まりで、上が +Y・手前が +Z・単位は m）。この並びのまま GPU へ送る。
///
/// 位置と面の向きは、骨（[`Motion`]）を掛ける前の物。動かない頂点は 0 番の骨だけを指し、モデルの場の値のまま。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// 絵の座標（左上が 0。絵を使わない形では 0）。
    pub uv: [f32; 2],
    /// 骨の番号と、その重み（65535 が 1。合わせて 1）。
    pub joints: [u8; 4],
    pub weights: [u16; 4],
}

/// 骨 1 本だけに付く頂点の重み（1 つめの骨。0 番の骨なら、動かない）。
pub const FIXED: [u16; 4] = [u16::MAX, 0, 0, 0];

/// 続けて描ける部分（同じ材質の三角の並び）。
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// [`Model::indices`] の、何番目から何個か。
    pub first: u32,
    pub count: u32,
    /// 材質（無ければ、置物の色 1 色で描く）。
    pub material: Option<Material>,
}

/// 材質（glTF の「金属と粗さ」の形）。色は線形。
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub base: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    /// 光る色（強さを掛けた後）。
    pub glow: [f32; 3],
    /// 切り抜きの境（地の色の濃さがこれより薄い所は描かない）。
    pub cutoff: Option<f32>,
    /// 凹凸の強さ。
    pub bump: f32,
    /// 地の色・金属と粗さ（緑が粗さ、青が金属）・凹凸・光る色の絵。
    pub paints: [Option<Paint>; 4],
}

/// 材質に貼る絵。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    /// [`Model::pictures`] の番号。
    pub picture: usize,
    /// 絵の外の座標の扱い（横と縦）。
    pub wrap: [Wrap; 2],
}

/// 絵の外の座標の扱い。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrap {
    /// 縁の色を延ばす。
    Edge,
    Mirror,
    Repeat,
}

/// 材質が使う絵。
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// glTF の絵の番号。
    pub image: usize,
    pub kind: Kind,
    /// `image/png` か `image/jpeg`（byte の頭で見分けた物）。
    pub media: &'static str,
    /// 解く前の byte（解いた後は空）。
    pub bytes: Arc<Vec<u8>>,
    /// 解いた画素（まだなら無い）。
    pub pixels: Option<Pixels>,
}

/// 絵の使い方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 値をそのまま使う（粗さ・凹凸）。
    Value,
    /// 色（sRGB）。濃さは見ない（glTF の決まり。切り抜かない材質では、透けた所も色のとおりに描く）。
    Color,
    /// 色と、切り抜きに使う濃さ。
    Cutout,
}

/// 解いた絵。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub size: [u32; 2],
    /// 赤・緑・青・濃さ（濃さは掛けていない）。左上から行ごとに。
    pub rgba: Vec<u8>,
}

/// 読んだモデル。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// 頂点（三角が使う物だけ）。
    pub vertices: Vec<Vertex>,
    /// 三角（頂点の番号 3 つずつ。表は反時計回り）。
    pub indices: Vec<u32>,
    /// 三角を、材質ごとに分けた並び（みな合わせると [`Model::indices`] の全部）。
    pub parts: Vec<Part>,
    pub pictures: Vec<Picture>,
    /// まわりの映り込みの絵（`.glb` には無い。[`Model::surrounded`] で足す。無ければ、まわりは一様に明るいとする）。
    pub surround: Option<Vec<u8>>,
    /// 骨ごとの姿の表。
    pub motion: Motion,
    /// 頂点を囲む箱（動く物は、始めのコマの姿）の、小さい角と大きい角。
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// 読まなかった部分と訳（読んだ順。同じ訳は 1 度だけ）。
    pub skipped: Vec<Skipped>,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// まわりの映り込みの絵が要る（材質の無い形だけなら、要らない）。
    pub fn reflects(&self) -> bool {
        self.parts.iter().any(|part| part.material.is_some())
    }

    /// まわりの映り込みの絵を受ける。大きさの合わない物は、GPU に送れないので使わない。
    pub fn surrounded(&mut self, body: Option<Vec<u8>>) {
        let [width, height] = SURROUND;
        let levels = (0..SURROUND_LEVELS).map(|level| (width >> level) * (height >> level));
        let bytes = levels.sum::<u32>() as usize * 4;
        self.surround = body.filter(|body| body.len() == bytes);
    }

    /// 解いた絵を受ける。解けなかった絵は、貼らずに訳を残す。
    pub fn decoded(&mut self, index: usize, pixels: Option<Pixels>) {
        let Some(picture) = self.pictures.get_mut(index) else {
            return;
        };
        picture.bytes = Arc::default();
        // 画素の数が大きさと合わない物は、GPU に送れない。
        picture.pixels = pixels.filter(|p| {
            let [width, height] = p.size.map(|n| n as usize);
            let fits = p.size.iter().all(|n| (1..=SIDE).contains(n));
            fits && p.rgba.len() == width * height * 4
        });
        if picture.pixels.is_some() {
            return;
        }
        let why = Skipped::Undecoded(picture.image);
        if !self.skipped.contains(&why) {
            self.skipped.push(why);
        }
        let materials = self.parts.iter_mut().filter_map(|p| p.material.as_mut());
        for paint in materials.flat_map(|m| &mut m.paints) {
            if paint.is_some_and(|p| p.picture == index) {
                *paint = None;
            }
        }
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
    /// 解けない絵（PNG でも JPEG でもない・壊れている・byte の並びの外を指す）。中は絵の番号。
    Undecoded(usize),
    /// 2 つ目からの絵の座標（UV）を使う絵。中は絵の番号。
    Coordinates(usize),
    /// 絵の座標を読めないので、絵を貼らなかった形。中は mesh の番号。
    Spread(usize),
    /// 絵の数が限りを越えるので使わなかった絵。中は絵の番号。
    Pictures(usize),
    /// 半透明の材質（切り抜きとして描く）。中は材質の番号。
    Blend(usize),
    /// 描き方を知らない拡張（中は名）。
    Extension(String),
    /// 三角でない形（点・線・帯・扇）。中は mesh の番号。
    Mode(usize),
    /// 位置が無い・値の形が違う・番号が頂点の外を指すなど、読めない形。中は mesh の番号。
    Shape(usize),
    /// 三角の数が限りを越えるので読まなかった形。中は mesh の番号。
    Triangles(usize),
    /// 読む値の数が限りを越えるので読まなかった形（同じ mesh を置く node が多すぎる、など）。中は mesh の番号。
    Values(usize),
    /// 材質の替わる所が多すぎるので読まなかった形。中は mesh の番号。
    Parts(usize),
    /// 骨組みか動きを使えない（形が違う・骨が多すぎる）ので、動かさずに描いた形。中は mesh の番号。
    Rig(usize),
    /// 動きの一部を読まなかった（形が違う・値が多すぎる・shape key）。
    Motion,
    /// 動きが 2 つ以上在り、初めの 1 つだけを使う。中は数。
    Motions(usize),
    /// 動きが長すぎるので、動かさない。
    Long,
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
        images: &document.as_json().images,
        views: document.views().collect(),
        model: Model::default(),
        at: vec![None; document.nodes().len()],
        order: Vec::new(),
        clip: Clip::default(),
        bones: Vec::new(),
        carried: HashMap::new(),
        rigs: HashMap::new(),
        values: 0,
        dress: None,
        skipped: HashSet::new(),
    };
    for buffer in document.buffers() {
        if !matches!(buffer.source(), gltf::buffer::Source::Bin) {
            reading.skip(Skipped::Buffer(buffer.index()));
        }
    }
    // 絵は JSON をじかに見る（crate の読み口 `Image::source` は、形の名の無い絵で panic する）。
    for (index, image) in reading.images.iter().enumerate() {
        if image.buffer_view.is_none() {
            reading.skip(Skipped::Picture(index));
        }
    }
    for name in document.extensions_used() {
        if name != "KHR_materials_emissive_strength" {
            reading.skip(Skipped::Extension(name.to_owned()));
        }
    }
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next());
    let (clip, why) = Clip::read(document, blob, &limits, &mut reading.values);
    reading.clip = clip;
    why.into_iter().for_each(|why| reading.skip(why));
    if let Some(scene) = scene {
        // 先にみなたどる（骨は、形より後に出てくることがある）。
        for node in scene.nodes() {
            reading.walk(node, None, 0);
        }
    }
    for at in 0..reading.order.len() {
        if let Some(mesh) = reading.order[at].node.mesh() {
            for primitive in mesh.primitives() {
                let bones = reading.bones.len();
                if let Err(why) = reading.primitive(&primitive, at, mesh.index()) {
                    reading.release(bones);
                    reading.skip(why);
                }
            }
        }
    }
    let mut motion = pose::table(&reading.order, &reading.bones, &reading.clip);
    if !motion.finite() {
        // 動きの値が溢れた。動かさずに描く。
        reading.skip(Skipped::Motion);
        motion = pose::table(&reading.order, &reading.bones, &Clip::default());
    }
    let mut model = reading.model;
    if model.indices.is_empty() {
        return Err(Unread::Empty(model.skipped));
    }
    if !motion.finite() {
        return Err(Unread::Broken("a pose is not finite".to_owned()));
    }
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for vertex in &model.vertices {
        let [x, y, z] = vertex.position;
        for axis in 0..3 {
            let bones = vertex.joints.into_iter().zip(vertex.weights);
            let posed: f32 = bones
                .filter(|&(_, weight)| weight > 0)
                .map(|(bone, weight)| {
                    let row = motion.first(bone)[axis];
                    let at = row[0] * x + row[1] * y + row[2] * z + row[3];
                    at * (f32::from(weight) / f32::from(u16::MAX))
                })
                .sum();
            low[axis] = low[axis].min(posed);
            high[axis] = high[axis].max(posed);
        }
    }
    // 頂点がみな有限でも、幅は溢れうる（置物の大きさを決められず、黙って消える）。
    if (0..3).any(|axis| !(high[axis] - low[axis]).is_finite()) {
        return Err(Unread::Broken("the bounds are too large".to_owned()));
    }
    (model.low, model.high, model.motion) = (low, high, motion);
    Ok(model)
}

struct Reading<'a> {
    blob: Option<&'a [u8]>,
    limits: Limits,
    images: &'a [gltf::json::Image],
    views: Vec<gltf::buffer::View<'a>>,
    model: Model,
    /// たどった node と、node の番号からその並びの番号への表。
    order: Vec<Stood<'a>>,
    at: Vec<Option<usize>>,
    clip: Clip,
    /// 骨（0 番の動かない骨は入れない）。
    bones: Vec<Bone>,
    /// 骨組みの無い動く node（並びの番号）の骨。
    carried: HashMap<usize, u8>,
    /// 骨組み（番号）ごとの骨。使えない物は無い。
    rigs: HashMap<usize, Option<Rig>>,
    /// 読んだ値の数（[`Limits::values`]）。
    values: usize,
    /// 終わりの部分の材質の番号と、絵の座標が在るか。
    dress: Option<(Option<usize>, bool)>,
    /// 残した訳（同じ訳を 2 度残さないための控え。順は [`Model::skipped`] が持つ）。
    skipped: HashSet<Skipped>,
}

/// 骨組みの骨。
#[derive(Clone, Copy)]
struct Rig {
    first: u8,
    count: usize,
    /// 骨が、形を鏡に写す。
    mirrored: bool,
}

/// 形 1 つの据え方。
struct Placing {
    /// 頂点に掛けておく置き方（動く形では、掛けずに骨へ任せる）。
    world: Mat,
    /// 描く時に鏡に写るので、三角の回る向きを返す。
    mirrored: bool,
    bone: u8,
}

impl<'a> Reading<'a> {
    /// 読まなかった訳を残す（同じ訳は 1 度だけ）。
    fn skip(&mut self, why: Skipped) {
        if self.skipped.insert(why.clone()) {
            self.model.skipped.push(why);
        }
    }

    fn walk(&mut self, node: gltf::Node<'a>, parent: Option<usize>, depth: usize) {
        if depth > DEPTH {
            return self.skip(Skipped::Depth);
        }
        // node の親は 1 つまで、が glTF の決まり。2 度目に来た node はたどらない（輪でも、1 つの node をいくつもの親が指す
        // 木でも、たどる数が node の数を越えない）。
        let at = self.order.len();
        match self.at.get_mut(node.index()) {
            Some(seen) if seen.is_none() => *seen = Some(at),
            _ => return self.skip(Skipped::Again(node.index())),
        }
        let local = self.clip.first(&node);
        let (world, moved) = parent.map_or((local, false), |parent| {
            let parent = &self.order[parent];
            (mul(&parent.world, &local), parent.moved)
        });
        self.order.push(Stood {
            node: node.clone(),
            parent,
            world,
            moved: moved || self.clip.moves(node.index()),
        });
        for child in node.children() {
            self.walk(child, Some(at), depth + 1);
        }
    }

    /// 形の骨組みの骨を用意する。骨組みが無い・使えないなら無い。
    fn rig(&mut self, at: usize) -> Option<Rig> {
        let skin = self.order[at].node.skin()?;
        let index = skin.index();
        if !self.rigs.contains_key(&index) {
            let rig = self.bones_of(&skin);
            self.rigs.insert(index, rig);
        }
        self.rigs[&index]
    }

    /// `count` 本より後に足した、骨組みの骨を返す（描かない形・骨組みを使わない形の分を、限りに数えない）。
    fn release(&mut self, count: usize) {
        self.bones.truncate(count);
        self.rigs
            .retain(|_, rig| rig.is_none_or(|rig| usize::from(rig.first) <= count));
    }

    fn bones_of(&mut self, skin: &gltf::Skin<'_>) -> Option<Rig> {
        let joints: Option<Vec<usize>> = skin
            .joints()
            .map(|joint| self.at.get(joint.index()).copied().flatten())
            .collect();
        let joints = joints?;
        let count = joints.len();
        if count == 0 || self.bones.len() + count > self.limits.bones {
            return None;
        }
        let before: Vec<Mat> = match skin.inverse_bind_matrices() {
            Some(a) => {
                let fine = plain(&a)
                    && a.data_type() == DataType::F32
                    && a.dimensions() == Dimensions::Mat4
                    && a.count() >= count;
                if !fine {
                    return None;
                }
                let blob = self.blob;
                let reader = skin.reader(|buffer| match buffer.source() {
                    gltf::buffer::Source::Bin => blob,
                    gltf::buffer::Source::Uri(_) => None,
                });
                reader.read_inverse_bind_matrices()?.take(count).collect()
            }
            None => vec![UNIT; count],
        };
        let finite = before.iter().flatten().flatten().all(|v| v.is_finite());
        if before.len() != count || !finite {
            return None;
        }
        let mirrored = det3(&mul(&self.order[joints[0]].world, &before[0])) < 0.0;
        let first = self.bones.len() as u8 + 1;
        let bones = joints.into_iter().zip(before);
        self.bones
            .extend(bones.map(|(at, before)| Bone { at, before }));
        Some(Rig {
            first,
            count,
            mirrored,
        })
    }

    /// 骨組みを使わない形の据え方。動く node の物は、node ごとに骨を 1 本使う。
    fn placing(&mut self, at: usize, mesh: usize) -> Placing {
        let (world, moved) = (self.order[at].world, self.order[at].moved);
        let mirrored = det3(&world) < 0.0;
        let bone = self.carried.get(&at).copied();
        if moved && bone.is_none() && self.bones.len() >= self.limits.bones {
            self.skip(Skipped::Rig(mesh));
        } else if moved {
            let bone = bone.unwrap_or_else(|| {
                self.bones.push(Bone { at, before: UNIT });
                let bone = self.bones.len() as u8;
                self.carried.insert(at, bone);
                bone
            });
            return Placing {
                world: UNIT,
                mirrored,
                bone,
            };
        }
        Placing {
            world,
            mirrored,
            bone: 0,
        }
    }

    /// 形 1 つを足す。読めなければ、何も足さずに訳を返す。
    fn primitive(
        &mut self,
        primitive: &gltf::Primitive<'_>,
        at: usize,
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
        // 絵の座標は、絵を使う材質（座標の組が 1 つめの物）の時だけ読む。座標の無い形と、座標を読めない形には、絵を貼らない。
        let from = primitive.material();
        let painted = textures(&from)
            .iter()
            .flatten()
            .any(|(coordinates, ..)| *coordinates == 0);
        let given = primitive.get(&Semantic::TexCoords(0)).filter(|_| painted);
        let vec2 = |a: &gltf::Accessor<'_>| {
            let kind = matches!(a.data_type(), DataType::F32 | DataType::U8 | DataType::U16);
            plain(a) && kind && a.dimensions() == Dimensions::Vec2
        };
        let spread = given
            .as_ref()
            .filter(|a| vec2(a) && a.count() == positions.count());
        // 骨の番号と重み（形が違えば、骨組みを使わずに据える）。
        let vec4 = |a: &gltf::Accessor<'_>, float: bool| {
            let kind = match a.data_type() {
                DataType::U8 | DataType::U16 => true,
                DataType::F32 => float,
                _ => false,
            };
            plain(a) && kind && a.dimensions() == Dimensions::Vec4 && a.count() == positions.count()
        };
        let bones = self.bones.len();
        let rig = self.rig(at);
        let held = rig.filter(|_| {
            let given = |semantic| primitive.get(&semantic);
            given(Semantic::Joints(0)).is_some_and(|a| vec4(&a, false))
                && given(Semantic::Weights(0)).is_some_and(|a| vec4(&a, true))
        });
        let holds = held.map_or(0, |_| 2 * positions.count());
        let facings = normals.as_ref().map_or(0, |n| n.count());
        let spreads = spread.map_or(0, |a| a.count());
        let values = self.values + positions.count() + facings + spreads + holds + corners;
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
        let holds = held.and_then(|rig| {
            let joints = reader.read_joints(0)?.into_u16();
            let weights = reader.read_weights(0)?.into_f32();
            let holds: Option<Vec<_>> = joints
                .zip(weights)
                .map(|(joints, weights)| hold(joints, weights, rig))
                .collect();
            holds.filter(|holds| holds.len() == points.len())
        });
        if holds.is_none() {
            self.release(bones);
        }
        let world = if holds.is_some() || self.order[at].moved {
            // 骨が据える形（溢れる動きは、表を刻んだ後に外す）。
            UNIT
        } else {
            self.order[at].world
        };
        // 数でない値は、node の置き方を掛けた後も見る（置き方の数が大きすぎると、掛けた後に無限大になる）。
        let finite = |p: &[f32; 3]| p.iter().chain(&place(&world, *p)).all(|v| v.is_finite());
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
        let uvs: Option<Vec<[f32; 2]>> = spread
            .and_then(|_| reader.read_tex_coords(0))
            .map(|read| read.into_f32().collect())
            .filter(|uvs: &Vec<[f32; 2]>| {
                uvs.len() == points.len() && uvs.iter().flatten().all(|v| v.is_finite())
            });
        let uv = |i: usize| uvs.as_ref().map_or([0.0; 2], |uvs| uvs[i]);
        // 続けて置く形の材質が同じなら、1 つの部分にまとめる。
        let dress = Some((from.index(), uvs.is_some()));
        let more = self.dress != dress;
        if more && self.model.parts.len() >= self.limits.parts {
            return Err(Skipped::Parts(mesh));
        }
        // ここから先は、断らない（部分と頂点を足す）。材質の絵と訳も、描く形の物だけを残す。
        if given.is_some() && uvs.is_none() {
            self.skip(Skipped::Spread(mesh));
        }
        if self.order[at].node.skin().is_some() && holds.is_none() {
            self.skip(Skipped::Rig(mesh));
        }
        let placing = match rig.filter(|_| holds.is_some()) {
            Some(rig) => Placing {
                world: UNIT,
                mirrored: rig.mirrored,
                bone: 0,
            },
            None => self.placing(at, mesh),
        };
        let world = &placing.world;
        let hold = |i: usize| match &holds {
            Some(holds) => holds[i],
            None => ([placing.bone, 0, 0, 0], FIXED),
        };
        let count = corners as u32;
        match self.model.parts.last_mut() {
            Some(last) if !more => last.count += count,
            _ => {
                let part = Part {
                    first: self.model.indices.len() as u32,
                    count,
                    material: self.material(&from, uvs.is_some()),
                };
                self.model.parts.push(part);
                self.dress = dress;
            }
        }
        // 鏡に写す置き方（行列式が負）では、三角の回る向きを戻す。面の向きに掛ける余因子の行列は「行列式 × 逆の転置」なので、
        // 鏡の時は正負も返す（返さないと、面の向きが内を向く）。骨が写す物は、面の向きを shader が返す。
        let turn = normal_matrix(world);
        let mirrored = placing.mirrored;
        let sign = if det3(world) < 0.0 { -1.0 } else { 1.0 };
        let flat = if mirrored { -sign } else { 1.0 };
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
                            let (joints, weights) = hold(old);
                            self.model.vertices.push(Vertex {
                                position: place(world, points[old]),
                                normal: unit(normal),
                                uv: uv(old),
                                joints,
                                weights,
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
                    let corners = [corner[0], b, c].map(|i| i as usize);
                    let at = corners.map(|i| place(world, points[i]));
                    let normal = cross(sub(at[1], at[0]), sub(at[2], at[0]));
                    let normal = unit(normal.map(|v| v * flat));
                    let first = self.model.vertices.len() as u32;
                    for (position, i) in at.into_iter().zip(corners) {
                        let (joints, weights) = hold(i);
                        self.model.vertices.push(Vertex {
                            position,
                            normal,
                            uv: uv(i),
                            joints,
                            weights,
                        });
                    }
                    self.model.indices.extend([first, first + 1, first + 2]);
                }
            }
        }
        Ok(())
    }

    /// 材質を読む。材質を書いていない形（glTF の既定の材質）なら無い。
    fn material(&mut self, from: &gltf::Material<'_>, spread: bool) -> Option<Material> {
        let index = from.index()?;
        let pbr = from.pbr_metallic_roughness();
        let part = |v: f32| v.clamp(0.0, 1.0);
        let cutoff = match from.alpha_mode() {
            AlphaMode::Opaque => None,
            AlphaMode::Mask => Some(from.alpha_cutoff().unwrap_or(0.5)),
            // 半透明は描かない（奥の物から順に描く道が無い）。半分より薄い所を切り抜く。
            AlphaMode::Blend => {
                self.skip(Skipped::Blend(index));
                Some(0.5)
            }
        };
        let strength = from.emissive_strength().unwrap_or(1.0).clamp(0.0, GLOW);
        let normal = from.normal_texture();
        let bump = normal.map_or(0.0, |n| n.scale().clamp(-8.0, 8.0));
        let mut paints = [None; 4];
        for (slot, used) in textures(from).into_iter().enumerate() {
            let Some((coordinates, image, wrap)) = used else {
                continue;
            };
            if coordinates != 0 {
                self.skip(Skipped::Coordinates(image));
                continue;
            }
            // 絵の座標の無い形には、絵を貼らない（どの頂点も同じ点を指してしまう）。
            if !spread {
                continue;
            }
            let kind = match slot {
                0 if cutoff.is_some() => Kind::Cutout,
                0 | 3 => Kind::Color,
                _ => Kind::Value,
            };
            paints[slot] = self
                .picture(image, kind)
                .map(|picture| Paint { picture, wrap });
        }
        Some(Material {
            base: pbr.base_color_factor().map(part),
            metallic: part(pbr.metallic_factor()),
            roughness: part(pbr.roughness_factor()),
            glow: from.emissive_factor().map(|v| part(v) * strength),
            cutoff,
            bump,
            paints,
        })
    }

    /// 絵の byte を取り出し、[`Model::pictures`] の番号を返す（同じ絵を同じ使い方でまた使う時は、前の番号）。
    fn picture(&mut self, image: usize, kind: Kind) -> Option<usize> {
        let same = |p: &Picture| p.image == image && p.kind == kind;
        if let Some(index) = self.model.pictures.iter().position(same) {
            return Some(index);
        }
        // 外を指す絵は、訳を残してある。
        let view = self.images.get(image)?.buffer_view.as_ref()?.value();
        let bytes = self.views.get(view).and_then(|view| {
            let inside = matches!(view.buffer().source(), gltf::buffer::Source::Bin);
            let end = view.offset().checked_add(view.length())?;
            self.blob
                .filter(|_| inside)
                .and_then(|b| b.get(view.offset()..end))
        });
        let Some((bytes, media)) = bytes.and_then(|b| Some((b, media(b)?))) else {
            self.skip(Skipped::Undecoded(image));
            return None;
        };
        if self.model.pictures.len() >= self.limits.pictures {
            self.skip(Skipped::Pictures(image));
            return None;
        }
        self.model.pictures.push(Picture {
            image,
            kind,
            media,
            bytes: Arc::new(bytes.to_vec()),
            pixels: None,
        });
        Some(self.model.pictures.len() - 1)
    }
}

/// 頂点 1 つの骨と重み。重みは合わせて 1 に揃える。骨組みに無い骨を指す・重みが決まらない物は無い。
fn hold(joints: [u16; 4], weights: [f32; 4], rig: Rig) -> Option<([u8; 4], [u16; 4])> {
    let whole: f32 = weights.iter().sum();
    let fine = weights.iter().all(|w| *w >= 0.0) && whole.is_finite() && whole > 0.0;
    let inside = |i: usize| weights[i] == 0.0 || usize::from(joints[i]) < rig.count;
    if !fine || !(0..4).all(inside) {
        return None;
    }
    let bone = |i: usize| match weights[i] {
        0.0 => 0,
        _ => rig.first + joints[i] as u8,
    };
    let weight = |w: f32| (w / whole * f32::from(u16::MAX)).round() as u16;
    Some((std::array::from_fn(bone), weights.map(weight)))
}

/// 材質が使う絵（並びは [`Material::paints`]）: 絵の座標の組の番号・絵の番号・絵の外の座標の扱い。
fn textures(from: &gltf::Material<'_>) -> [Option<(u32, usize, [Wrap; 2])>; 4] {
    let pbr = from.pbr_metallic_roughness();
    let place = |coordinates, texture: gltf::Texture<'_>| {
        let sampler = texture.sampler();
        let wraps = [sampler.wrap_s(), sampler.wrap_t()].map(|mode| match mode {
            WrappingMode::ClampToEdge => Wrap::Edge,
            WrappingMode::MirroredRepeat => Wrap::Mirror,
            WrappingMode::Repeat => Wrap::Repeat,
        });
        (coordinates, texture.source().index(), wraps)
    };
    let info = |i: gltf::texture::Info<'_>| place(i.tex_coord(), i.texture());
    let normal = from.normal_texture();
    [
        pbr.base_color_texture().map(info),
        pbr.metallic_roughness_texture().map(info),
        normal.map(|n| place(n.tex_coord(), n.texture())),
        from.emissive_texture().map(info),
    ]
}

/// 絵の形（glTF が決める 2 つだけ。書いてある名でなく、byte の頭で見分ける）。
fn media(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else {
        None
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
