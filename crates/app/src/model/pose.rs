//! モデルの動き: glTF の動き 1 つを、1 秒 30 コマの「骨ごとの姿の表」に刻む。
//!
//! 骨は、頂点を動かす行列 1 つ。glTF の骨組み（skin）の骨のほか、骨組みの無い部品の動き（node ごと回す、など）も 1 本の
//! 骨として扱う。表は 1 度だけ作り、描く時は、時刻に当たる 2 コマを GPU が混ぜる。
use gltf::accessor::{DataType, Dimensions};
use gltf::animation::{Interpolation, Property, util::ReadOutputs};

use super::{Limits, Mat, Skipped, UNIT, mul, plain};

/// 1 秒のコマの数。
const RATE: f32 = 30.0;

/// 動きの表。動きが無ければ 1 コマ。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motion {
    /// 骨の数。0 番は、動かない頂点が指す（いつも元のまま）。
    pub bones: u32,
    pub frames: u32,
    /// 1 回りの長さ（秒）。終わったら始めに戻る。
    pub length: f32,
    /// コマごと・骨ごとの行列の上の 3 行。
    pub rows: Vec<[f32; 4]>,
}

impl Motion {
    pub(super) fn finite(&self) -> bool {
        self.rows.iter().flatten().all(|v| v.is_finite())
    }

    /// 始めのコマの、骨 `bone` の行列の上の 3 行。
    pub(super) fn first(&self, bone: u8) -> &[[f32; 4]] {
        let at = usize::from(bone) * 3;
        &self.rows[at..at + 3]
    }
}

/// node の置き方の、動く 1 つ。
struct Track {
    node: usize,
    property: Property,
    interpolation: Interpolation,
    times: Vec<f32>,
    /// 時刻ごとの値（向きのほかは、終わりの 1 つを使わない）。CUBICSPLINE では、時刻ごとに 3 つ（入る傾き・値・出る傾き）。
    values: Vec<[f32; 4]>,
}

impl Track {
    /// 読む。形の違う物・時刻が並んでいない物・数でない値の在る物は読まない。
    fn read(channel: &gltf::animation::Channel<'_>, blob: Option<&[u8]>) -> Option<Self> {
        let sampler = channel.sampler();
        let (input, output) = (sampler.input(), sampler.output());
        let property = channel.target().property();
        let shape = match property {
            Property::Translation | Property::Scale => Dimensions::Vec3,
            Property::Rotation => Dimensions::Vec4,
            Property::MorphTargetWeights => return None,
        };
        let float = |a: &gltf::Accessor<'_>| plain(a) && a.data_type() == DataType::F32;
        let each = match sampler.interpolation() {
            Interpolation::CubicSpline => 3,
            Interpolation::Linear | Interpolation::Step => 1,
        };
        let fine = float(&input)
            && float(&output)
            && input.dimensions() == Dimensions::Scalar
            && output.dimensions() == shape
            && input.count().checked_mul(each) == Some(output.count());
        if !fine {
            return None;
        }
        let reader = channel.reader(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => blob,
            gltf::buffer::Source::Uri(_) => None,
        });
        let wide = |[x, y, z]: [f32; 3]| [x, y, z, 0.0];
        let times: Vec<f32> = reader.read_inputs()?.collect();
        let values: Vec<[f32; 4]> = match reader.read_outputs()? {
            ReadOutputs::Translations(values) | ReadOutputs::Scales(values) => {
                values.map(wide).collect()
            }
            ReadOutputs::Rotations(values) => values.into_f32().collect(),
            ReadOutputs::MorphTargetWeights(_) => return None,
        };
        let whole = times.len() == input.count()
            && values.len() == output.count()
            && times
                .iter()
                .chain(values.iter().flatten())
                .all(|v| v.is_finite())
            && times.windows(2).all(|pair| pair[0] < pair[1]);
        whole.then(|| Self {
            node: channel.target().node().index(),
            property,
            interpolation: sampler.interpolation(),
            times,
            values,
        })
    }

    /// 時刻 `time` の値。始めより前は始めの、終わりより後は終わりの値。
    fn at(&self, time: f32) -> [f32; 4] {
        let cubic = self.interpolation == Interpolation::CubicSpline;
        let value = |key: usize| self.values[if cubic { key * 3 + 1 } else { key }];
        let next = self.times.partition_point(|&t| t <= time);
        if next == 0 {
            return value(0);
        }
        let key = next - 1;
        if next == self.times.len() {
            return value(key);
        }
        let span = self.times[next] - self.times[key];
        let t = (time - self.times[key]) / span;
        let (from, to) = (value(key), value(next));
        match self.interpolation {
            Interpolation::Step => from,
            Interpolation::Linear if self.property == Property::Rotation => turn(from, to, t),
            Interpolation::Linear => std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t),
            Interpolation::CubicSpline => {
                let (out, into) = (self.values[key * 3 + 2], self.values[next * 3]);
                let (t2, t3) = (t * t, t * t * t);
                std::array::from_fn(|i| {
                    (2.0 * t3 - 3.0 * t2 + 1.0) * from[i]
                        + (t3 - 2.0 * t2 + t) * span * out[i]
                        + (3.0 * t2 - 2.0 * t3) * to[i]
                        + (t3 - t2) * span * into[i]
                })
            }
        }
    }
}

/// 向き（四元数）を、近い方の回り方で混ぜる。
fn turn(from: [f32; 4], to: [f32; 4], t: f32) -> [f32; 4] {
    let dot: f32 = (0..4).map(|i| from[i] * to[i]).sum();
    let (to, dot) = if dot < 0.0 {
        (to.map(|v| -v), -dot)
    } else {
        (to, dot)
    };
    let angle = dot.min(1.0).acos();
    let (a, b) = if angle < 1e-3 {
        (1.0 - t, t)
    } else {
        let whole = angle.sin();
        (((1.0 - t) * angle).sin() / whole, (t * angle).sin() / whole)
    };
    std::array::from_fn(|i| from[i] * a + to[i] * b)
}

/// 動き 1 つ。
#[derive(Default)]
pub(super) struct Clip {
    tracks: Vec<Track>,
    start: f32,
    length: f32,
}

impl Clip {
    /// 初めの動きを読む。`values` は、読んだ値の数（限りは、形と合わせて見る）。読まなかった訳も返す。
    pub(super) fn read(
        document: &gltf::Document,
        blob: Option<&[u8]>,
        limits: &Limits,
        values: &mut usize,
    ) -> (Self, Vec<Skipped>) {
        let mut skipped = Vec::new();
        let mut clip = Self::default();
        let count = document.animations().len();
        let Some(animation) = document.animations().next() else {
            return (clip, skipped);
        };
        if count > 1 {
            skipped.push(Skipped::Motions(count));
        }
        for channel in animation.channels() {
            let sampler = channel.sampler();
            let more = *values
                + sampler
                    .input()
                    .count()
                    .saturating_add(sampler.output().count());
            let track = (more <= limits.values).then(|| Track::read(&channel, blob));
            match track.flatten() {
                Some(track) => {
                    *values = more;
                    clip.tracks.push(track);
                }
                None => skipped.push(Skipped::Motion),
            }
        }
        // 始めは、いちばん早い時刻（書き出した動きが 0 秒から始まるとは限らず、0 から回すと、つなぎ目で止まって見える）。
        let first = clip.tracks.iter().map(|track| track.times[0]);
        let last = clip
            .tracks
            .iter()
            .map(|track| track.times[track.times.len() - 1]);
        let (start, end) = (
            first.fold(f32::INFINITY, f32::min),
            last.fold(f32::NEG_INFINITY, f32::max),
        );
        if clip.tracks.is_empty() {
            return (clip, skipped);
        }
        (clip.start, clip.length) = (start, end - start);
        if clip.length > limits.seconds as f32 {
            skipped.push(Skipped::Long);
            clip = Self::default();
        }
        (clip, skipped)
    }

    /// node を動かすか。
    pub(super) fn moves(&self, node: usize) -> bool {
        self.tracks.iter().any(|track| track.node == node)
    }

    /// 始めのコマの、node の置き方（親の物は掛けない）。
    pub(super) fn first(&self, node: &gltf::Node<'_>) -> Mat {
        let tracks = self.tracks.iter();
        let own: Vec<_> = tracks.filter(|t| t.node == node.index()).collect();
        local(&node.transform(), &own, self.start)
    }
}

/// たどった node 1 つ。
pub(super) struct Stood<'a> {
    pub node: gltf::Node<'a>,
    /// 親の、たどった並びの番号（親は、いつも子より先）。
    pub parent: Option<usize>,
    /// 始めのコマの置き方（親の物も掛けた後）。
    pub world: Mat,
    /// 自分か親が動く。
    pub moved: bool,
}

/// 骨: たどった node の置き方に、`before` を先に掛ける。
pub(super) struct Bone {
    pub at: usize,
    pub before: Mat,
}

/// 時刻 `time` の、node の置き方（`tracks` は、その node を動かす物）。
fn local(transform: &gltf::scene::Transform, tracks: &[&Track], time: f32) -> Mat {
    if tracks.is_empty() {
        return transform.clone().matrix();
    }
    let (mut place, mut rotation, mut scale) = transform.clone().decomposed();
    for track in tracks {
        let [x, y, z, w] = track.at(time);
        match track.property {
            Property::Translation => place = [x, y, z],
            Property::Rotation => rotation = [x, y, z, w],
            Property::Scale => scale = [x, y, z],
            Property::MorphTargetWeights => {}
        }
    }
    matrix(place, rotation, scale)
}

/// 動きを、表に刻む。
pub(super) fn table(order: &[Stood<'_>], bones: &[Bone], clip: &Clip) -> Motion {
    // 骨の置き方に要る node だけを計算する。
    let mut needed = vec![false; order.len()];
    for bone in bones {
        let mut at = Some(bone.at);
        while let Some(i) = at.filter(|&i| !needed[i]) {
            needed[i] = true;
            at = order[i].parent;
        }
    }
    // node ごとの、動かない時の置き方と、動く物。
    let locals: Vec<_> = order
        .iter()
        .zip(&needed)
        .enumerate()
        .filter(|(_, (_, needed))| **needed)
        .map(|(i, (stood, _))| {
            let index = stood.node.index();
            let tracks = clip.tracks.iter().filter(|track| track.node == index);
            (i, stood.node.transform(), tracks.collect::<Vec<_>>())
        })
        .collect();
    let frames = if bones.is_empty() {
        1
    } else {
        ((clip.length * RATE).ceil() as u32).max(1)
    };
    let mut rows = Vec::with_capacity(frames as usize * (bones.len() + 1) * 3);
    let mut worlds = vec![UNIT; order.len()];
    for frame in 0..frames {
        let time = clip.start + clip.length * frame as f32 / frames as f32;
        for (i, transform, tracks) in &locals {
            let local = local(transform, tracks, time);
            worlds[*i] = match order[*i].parent {
                Some(parent) => mul(&worlds[parent], &local),
                None => local,
            };
        }
        let row = |m: &Mat, r: usize| [m[0][r], m[1][r], m[2][r], m[3][r]];
        rows.extend((0..3).map(|r| row(&UNIT, r)));
        for bone in bones {
            let pose = mul(&worlds[bone.at], &bone.before);
            rows.extend((0..3).map(|r| row(&pose, r)));
        }
    }
    Motion {
        bones: bones.len() as u32 + 1,
        frames,
        length: if frames > 1 { clip.length } else { 0.0 },
        rows,
    }
}

/// 位置・向き（四元数。長さは揃える）・伸び縮みから、行列を作る。
fn matrix(place: [f32; 3], rotation: [f32; 4], scale: [f32; 3]) -> Mat {
    let long = rotation.iter().map(|v| v * v).sum::<f32>().sqrt();
    let [x, y, z, w] = if long > 0.0 {
        rotation.map(|v| v / long)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let axes = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    let column = |i: usize| {
        let [a, b, c] = axes[i].map(|v| v * scale[i]);
        [a, b, c, 0.0]
    };
    let [px, py, pz] = place;
    [column(0), column(1), column(2), [px, py, pz, 1.0]]
}
