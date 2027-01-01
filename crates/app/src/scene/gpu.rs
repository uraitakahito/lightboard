//! 図を GPU で描く。窓やブラウザには依らず、描く先を渡されるだけ（試験は、窓なしで絵に描く）。
//!
//! 物は、画面の色より広い明るさを持てる自前の絵に描く（[`FORMAT`]。標本 4 つ・深さ付き）。その明るい所を半分ずつ縮めた絵に
//! ぼかして重ね、明るさをまとめて、描く先へ不透明で写す。描く先に透明や深さが在るかには依らない。
//!
//! 図の上に板（[`Frost`]）が在れば、絵の全体を 1/2・1/4・1/8 に縮めてから戻したぼかしの絵も作り、仕上げで板の所だけ、それを
//! 地の色と混ぜて、明るさに限りを付ける。
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt as _;

use super::skin;
use super::{Beam, Form, Frost, Ink, Mark, Patch, Prop, Scene, Solid, Spark, View};
use crate::model::{Model, Vertex};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// [`FORMAT`] に描けない GPU で使う形（明るさは 1 で切れ、滲みは弱くなる。置物の色の仕上げもしない）。
const PLAIN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// 滲みの段の数。
const LEVELS: usize = 6;
/// 板の所のぼかしの段の数（1/2 から）。
const FROSTS: usize = 3;
/// 1 度に描ける板の数。
const COVERS: usize = 8;

/// 仕上げに渡す、板の枠と地。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Cover {
    /// 板の枠（描く先の画素。左上と右下）。
    rects: [[f32; 4]; COVERS],
    /// 地の色（線形）と濃さ。
    ground: [f32; 4],
    /// 板の数・角の丸み（画素）・明るさの限り・下の限りなら 1。
    more: [f32; 4],
}

impl Cover {
    fn new(frost: &Frost, view: &View, size: [u32; 2]) -> Self {
        let rect = view.rect;
        let scale = [
            size[0] as f32 / rect.width().max(1.0),
            size[1] as f32 / rect.height().max(1.0),
        ];
        let mut rects = [[0.0; 4]; COVERS];
        let shown = frost.rects.iter().take(COVERS);
        for (onto, card) in rects.iter_mut().zip(shown) {
            let (min, max) = (card.min - rect.min, card.max - rect.min);
            *onto = [
                min.x * scale[0],
                min.y * scale[1],
                max.x * scale[0],
                max.y * scale[1],
            ];
        }
        let ground = egui::Rgba::from(frost.ground);
        Self {
            rects,
            ground: [ground.r(), ground.g(), ground.b(), frost.opacity],
            more: [
                frost.rects.len().min(COVERS) as f32,
                frost.round * scale[1],
                frost.limit,
                if frost.floor { 1.0 } else { 0.0 },
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Uniform {
    clip: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    back: [f32; 4],
    size: [f32; 4],
}

impl Uniform {
    fn new(view: &View, size: [u32; 2], time: f32, bright: bool) -> Self {
        let wide = |[x, y, z]: [f32; 3], w| [x, y, z, w];
        let [width, height] = size.map(|n| n as f32);
        // 画面の点あたりの画素の数。
        let scale = height / view.rect.height().max(1.0);
        Self {
            clip: view.matrix(),
            eye: wide(view.eye, time),
            right: wide(view.right, scale),
            up: wide(view.up, if bright { 1.0 } else { 0.0 }),
            back: wide(view.back, 0.0),
            size: [
                width,
                height,
                view.unit(View::NEAR) * View::NEAR * scale,
                View::NEAR,
            ],
        }
    }
}

/// 物の並びを置く buffer。
struct Rows {
    buffer: wgpu::Buffer,
    count: u32,
}

impl Rows {
    fn new<T: Pod>(device: &wgpu::Device, rows: &[T]) -> Option<Self> {
        (!rows.is_empty()).then(|| Self {
            buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("図の物"),
                contents: bytemuck::cast_slice(rows),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            count: u32::try_from(rows.len()).unwrap_or(u32::MAX),
        })
    }
}

#[derive(Default)]
struct Placed {
    patches: Option<Rows>,
    beams: Option<Rows>,
    solids: Vec<(Form, Rows)>,
    marks: Option<Rows>,
    sparks: Option<Rows>,
    /// 置物の据え方（1 行）。
    prop: Option<Rows>,
}

/// 置物の据え方（GPU へ送る 1 行）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Stand {
    /// 足もとの真ん中を置く所と、モデルの長さ 1 の図の長さ。
    at: [f32; 4],
    /// モデルの場の、足もとの真ん中と、動きの 1 回りの内の割合。
    pivot: [f32; 4],
    ink: Ink,
    /// 縦の軸のまわりの回しの cos と sin。
    turn: [f32; 2],
}

impl Stand {
    fn new(prop: &Prop) -> Self {
        let ([x, y, z], [px, py, pz]) = (prop.at, prop.pivot());
        Self {
            at: [x, y, z, prop.scale()],
            pivot: [px, py, pz, prop.phase],
            ink: prop.ink,
            turn: [prop.turn.cos(), prop.turn.sin()],
        }
    }
}

/// GPU に在る置物の形。
struct Shape {
    /// 送った物（同じ物なら、送り直さない）。
    of: Arc<Model>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// 部分ごとの、番号の範囲と材質の組。
    parts: Vec<(Range<u32>, wgpu::BindGroup)>,
}

impl Shape {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        skins: &wgpu::BindGroupLayout,
        model: &Arc<Model>,
    ) -> Self {
        let buffer = |contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("図の置物"),
                contents,
                usage,
            })
        };
        Self {
            of: model.clone(),
            vertices: buffer(
                bytemuck::cast_slice(&model.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                bytemuck::cast_slice(&model.indices),
                wgpu::BufferUsages::INDEX,
            ),
            parts: model
                .parts
                .iter()
                .map(|part| part.first..part.first + part.count)
                .zip(skin::groups(device, queue, skins, model))
                .collect(),
        }
    }
}

/// 枠の大きさに合わせた絵。
struct Pictures {
    size: [u32; 2],
    /// 標本 4 つの絵（標本 1 つの GPU では、`color` に直に描く）。
    many: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    color: wgpu::TextureView,
    /// 滲みの段（大きい順）と、滲みを作る時に読む組（`color`、続けて段を順に）。
    levels: Vec<wgpu::TextureView>,
    reads: Vec<wgpu::BindGroup>,
    /// 仕上げで読む組（`color` と、滲みの初めの段）。
    last: wgpu::BindGroup,
    /// 板の所のぼかしの段（大きい順）と、それを作る時に読む組（`color`、続けて段を順に）。
    frosts: Vec<wgpu::TextureView>,
    frost_reads: Vec<wgpu::BindGroup>,
    /// 仕上げで読む、板の組（ぼかしの初めの段と、板の枠）。
    cover: wgpu::BindGroup,
}

struct Pipelines {
    patch: wgpu::RenderPipeline,
    beam: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    model: wgpu::RenderPipeline,
    mark: wgpu::RenderPipeline,
    spark: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
}

pub struct Gpu {
    format: wgpu::TextureFormat,
    samples: u32,
    pipelines: Pipelines,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    read: wgpu::BindGroupLayout,
    /// 仕上げで読む、板の組の形と、板の枠を置く buffer。
    covering: wgpu::BindGroupLayout,
    cover: wgpu::Buffer,
    sampler: wgpu::Sampler,
    meshes: BTreeMap<Form, Rows>,
    /// 置物の材質の組の形。
    skins: wgpu::BindGroupLayout,
    /// 置物の形（置物が無くなったら手放す）。
    shape: Option<Shape>,
    placed: Placed,
    pictures: Option<Pictures>,
}

/// 並びの、何番目から置くか。
fn layout(
    stride: usize,
    step: wgpu::VertexStepMode,
    attributes: &[wgpu::VertexAttribute],
) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: stride as u64,
        step_mode: step,
        attributes,
    }
}

impl Gpu {
    /// `target` は、写す先の形。
    pub fn new(
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        target: wgpu::TextureFormat,
    ) -> Self {
        let can = |format: wgpu::TextureFormat| {
            let features = adapter.get_texture_format_features(format);
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            features
                .allowed_usages
                .contains(usage)
                .then_some(features.flags)
        };
        let (format, flags) = can(FORMAT).map_or_else(
            || {
                (
                    PLAIN,
                    can(PLAIN).unwrap_or(wgpu::TextureFormatFeatureFlags::empty()),
                )
            },
            |flags| (FORMAT, flags),
        );
        let many = flags.contains(
            wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
                | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE,
        );
        let samples = if many { 4 } else { 1 };

        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("図の目"),
            size: size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let eye = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("図の目"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let picture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let read = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("図の絵"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                picture(1),
                picture(2),
            ],
        });
        let covering = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("図の板"),
            entries: &[
                picture(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let cover = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("図の板"),
            size: size_of::<Cover>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("図の目"),
            layout: &eye,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let skins = skin::layout(device);
        let layouts = [&eye, &read, &covering, &skins];
        Self {
            format,
            samples,
            pipelines: Pipelines::new(device, layouts, format, samples, target),
            uniform,
            bind,
            read,
            covering,
            cover,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            meshes: Form::ALL
                .into_iter()
                .filter_map(|form| Some((form, Rows::new(device, &form.triangles())?)))
                .collect(),
            skins,
            shape: None,
            placed: Placed::default(),
            pictures: None,
        }
    }

    /// 図に置く物を替える。
    pub fn place(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        let of = |form| {
            let rows = scene.solids.iter().filter(|(f, _)| *f == form);
            let rows: Vec<Solid> = rows.map(|(_, solid)| *solid).collect();
            Some((form, Rows::new(device, &rows)?))
        };
        // 置物の形は大きいので、別の物に替わった時だけ送る（図の物は毎回作り直されるが、形は同じ物を指す）。
        let model = scene.prop.as_ref().map(|prop| &prop.model);
        let model = model.filter(|model| !model.indices.is_empty());
        let held = self.shape.as_ref().map(|shape| &shape.of);
        let same = match (model, held) {
            (Some(model), Some(held)) => Arc::ptr_eq(model, held),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.shape = model.map(|model| Shape::new(device, queue, &self.skins, model));
        }
        let stand = scene.prop.as_ref().map(Stand::new);
        self.placed = Placed {
            patches: Rows::new(device, &scene.patches),
            beams: Rows::new(device, &scene.beams),
            solids: Form::ALL.into_iter().filter_map(of).collect(),
            marks: Rows::new(device, &scene.marks),
            sparks: Rows::new(device, &scene.sparks),
            prop: Rows::new(device, stand.as_slice()),
        };
    }

    /// 自前の絵に描く。`size` は枠の画素の数、`time` は動きの時刻（秒）、`frost` は図の上の板。
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        size: [u32; 2],
        time: f32,
        frost: &Frost,
    ) {
        let size = size.map(|n| n.max(1));
        if self.pictures.as_ref().is_none_or(|p| p.size != size) {
            self.pictures = Some(self.pictures(device, size));
        }
        let Some(pictures) = &self.pictures else {
            return;
        };
        let uniform = Uniform::new(view, size, time, self.format == FORMAT);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let cover = Cover::new(frost, view, size);
        queue.write_buffer(&self.cover, 0, bytemuck::bytes_of(&cover));

        let (view, resolve_target) = match &pictures.many {
            Some(many) => (many, Some(&pictures.color)),
            None => (&pictures.color, None),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("図"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &pictures.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.bind, &[]);
        // 板は地の層: 立体より先に描き、深さを書かない（立体が、自分の影や板で暗くならない）。
        if let Some(rows) = &self.placed.patches {
            pass.set_pipeline(&self.pipelines.patch);
            pass.set_vertex_buffer(0, rows.buffer.slice(..));
            pass.draw(0..4, 0..rows.count);
        }
        pass.set_pipeline(&self.pipelines.solid);
        for (form, rows) in &self.placed.solids {
            if let Some(mesh) = self.meshes.get(form) {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                pass.set_vertex_buffer(1, rows.buffer.slice(..));
                pass.draw(0..mesh.count, 0..rows.count);
            }
        }
        // 置物は立体と同じ層（深さを書く。棒・札・粒は、置物の後ろに隠れる）。
        if let (Some(shape), Some(rows)) = (&self.shape, &self.placed.prop) {
            pass.set_pipeline(&self.pipelines.model);
            pass.set_vertex_buffer(0, shape.vertices.slice(..));
            pass.set_vertex_buffer(1, rows.buffer.slice(..));
            pass.set_index_buffer(shape.indices.slice(..), wgpu::IndexFormat::Uint32);
            for (part, skin) in &shape.parts {
                pass.set_bind_group(1, skin, &[]);
                pass.draw_indexed(part.clone(), 0, 0..rows.count);
            }
        }
        for (pipeline, rows) in [
            (&self.pipelines.beam, &self.placed.beams),
            (&self.pipelines.mark, &self.placed.marks),
            (&self.pipelines.spark, &self.placed.sparks),
        ] {
            if let Some(rows) = rows {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, rows.buffer.slice(..));
                pass.draw(0..4, 0..rows.count);
            }
        }
        drop(pass);

        // 明るい所を縮めながらぼかし、小さい段から順に、大きい段へ足し戻す。
        let mut step = |pipeline: &wgpu::RenderPipeline,
                        from: &wgpu::BindGroup,
                        to: &wgpu::TextureView,
                        load| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("図の滲み"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, from, &[]);
            pass.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let (levels, reads) = (&pictures.levels, &pictures.reads);
        step(&self.pipelines.bright, &reads[0], &levels[0], clear);
        for level in 1..levels.len() {
            step(&self.pipelines.down, &reads[level], &levels[level], clear);
        }
        for level in (1..levels.len()).rev() {
            let load = wgpu::LoadOp::Load;
            step(
                &self.pipelines.up,
                &reads[level + 1],
                &levels[level - 1],
                load,
            );
        }
        // 板の所のぼかし: 絵の全体を縮め、小さい段から足し戻す（仕上げで、足した段の数で割る）。板が無ければ作らない。
        if frost.rects.is_empty() {
            return;
        }
        let (frosts, reads) = (&pictures.frosts, &pictures.frost_reads);
        for level in 0..frosts.len() {
            step(&self.pipelines.down, &reads[level], &frosts[level], clear);
        }
        for level in (1..frosts.len()).rev() {
            let load = wgpu::LoadOp::Load;
            step(
                &self.pipelines.up,
                &reads[level + 1],
                &frosts[level - 1],
                load,
            );
        }
    }

    /// 描いた絵を、描く先へ写す（枠は、呼ぶ側が `set_viewport` で決める）。
    pub fn finish(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(pictures) = &self.pictures {
            pass.set_pipeline(&self.pipelines.finish);
            pass.set_bind_group(0, &pictures.last, &[]);
            pass.set_bind_group(1, &pictures.cover, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// 絵を手放す（図を出していない間、GPU の memory を持たない）。
    pub fn release(&mut self) {
        self.pictures = None;
    }

    fn pictures(&self, device: &wgpu::Device, size: [u32; 2]) -> Pictures {
        let make = |[width, height]: [u32; 2], format, sample_count, more| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("図の絵"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more,
                view_formats: &[],
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let none = wgpu::TextureUsages::empty();
        let color = make(size, self.format, 1, read);
        let levels: Vec<_> = (1..=LEVELS)
            .map(|level| size.map(|n| (n >> level).max(1)))
            .map(|size| make(size, self.format, 1, read))
            .collect();
        let bind = |from: &wgpu::TextureView, glow: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("図の絵"),
                layout: &self.read,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(from),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(glow),
                    },
                ],
            })
        };
        let frosts: Vec<_> = (1..=FROSTS)
            .map(|level| size.map(|n| (n >> level).max(1)))
            .map(|size| make(size, self.format, 1, read))
            .collect();
        let cover = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("図の板"),
            layout: &self.covering,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&frosts[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.cover.as_entire_binding(),
                },
            ],
        });
        Pictures {
            size,
            many: (self.samples > 1).then(|| make(size, self.format, self.samples, none)),
            depth: make(size, DEPTH, self.samples, none),
            reads: std::iter::once(&color)
                .chain(&levels)
                .map(|from| bind(from, from))
                .collect(),
            last: bind(&color, &levels[0]),
            frost_reads: std::iter::once(&color)
                .chain(&frosts)
                .map(|from| bind(from, from))
                .collect(),
            cover,
            frosts,
            color,
            levels,
        }
    }
}

impl Pipelines {
    fn new(
        device: &wgpu::Device,
        [eye, read, covering, skins]: [&wgpu::BindGroupLayout; 4],
        format: wgpu::TextureFormat,
        samples: u32,
        target: wgpu::TextureFormat,
    ) -> Self {
        let shader = |label, source: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let things = shader("図の物", include_str!("scene.wgsl"));
        let screen = shader("図の仕上げ", include_str!("finish.wgsl"));
        let layout_of = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("図"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let (eye, skinned, last) = (
            layout_of(&[Some(eye)]),
            layout_of(&[Some(eye), Some(skins)]),
            layout_of(&[Some(read), Some(covering)]),
        );
        let read = layout_of(&[Some(read)]);

        let thing = |name: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], solid: bool| {
            let add = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(if name == "model" { &skinned } else { &eye }),
                vertex: wgpu::VertexState {
                    module: &things,
                    entry_point: Some(&format!("{name}_vs")),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &things,
                    entry_point: Some(&format!("{name}_fs")),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: (!solid).then_some(add),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: if solid {
                        wgpu::PrimitiveTopology::TriangleList
                    } else {
                        wgpu::PrimitiveTopology::TriangleStrip
                    },
                    ..Default::default()
                },
                // 光る物は、立体の後ろに隠れるだけで、互いは隠さない。
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(solid),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
        };
        let full = |entry: &str, format, blend, layout: &wgpu::PipelineLayout| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &screen,
                    entry_point: Some("full_vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &screen,
                    entry_point: Some(entry),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let each = wgpu::VertexStepMode::Instance;
        let beam =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Float32];
        let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let solid = wgpu::vertex_attr_array![2 => Float32x4, 3 => Unorm8x4, 4 => Float32];
        let vertex = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 6 => Float32x2, 7 => Uint8x4, 8 => Unorm16x4];
        let stand = wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Unorm8x4, 5 => Float32, 9 => Float32x2];
        let mark = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x2, 3 => Unorm8x4, 4 => Float32];
        let spark = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Unorm8x4, 4 => Float32];
        let patch =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32];
        Self {
            patch: thing(
                "patch",
                &[Some(layout(size_of::<Patch>(), each, &patch))],
                false,
            ),
            beam: thing(
                "beam",
                &[Some(layout(size_of::<Beam>(), each, &beam))],
                false,
            ),
            solid: thing(
                "solid",
                &[
                    Some(layout(24, wgpu::VertexStepMode::Vertex, &corner)),
                    Some(layout(size_of::<Solid>(), each, &solid)),
                ],
                true,
            ),
            model: thing(
                "model",
                &[
                    Some(layout(
                        size_of::<Vertex>(),
                        wgpu::VertexStepMode::Vertex,
                        &vertex,
                    )),
                    Some(layout(size_of::<Stand>(), each, &stand)),
                ],
                true,
            ),
            mark: thing(
                "mark",
                &[Some(layout(size_of::<Mark>(), each, &mark))],
                false,
            ),
            spark: thing(
                "spark",
                &[Some(layout(size_of::<Spark>(), each, &spark))],
                false,
            ),
            bright: full("bright_fs", format, None, &read),
            down: full("down_fs", format, None, &read),
            up: full("up_fs", format, Some(add), &read),
            finish: full(
                if target.is_srgb() {
                    "finish_linear_fs"
                } else {
                    "finish_gamma_fs"
                },
                target,
                None,
                &last,
            ),
        }
    }
}
