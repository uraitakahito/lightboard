//! 図を GPU で描く。窓やブラウザには依らず、描く先を渡されるだけ（試験は、窓なしで絵に描く）。
//!
//! 物は、画面の色より広い明るさを持てる自前の絵に描く（[`FORMAT`]。標本 4 つ・深さ付き）。その明るい所を半分ずつ縮めた絵に
//! ぼかして重ね、明るさをまとめて、描く先へ不透明で写す。描く先に透明や深さが在るかには依らない。
use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt as _;

use super::{Beam, Form, Mark, Scene, Solid, Spark, View};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// [`FORMAT`] に描けない GPU で使う形（明るさは 1 で切れ、滲みは弱くなる）。
const PLAIN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
/// 滲みの段の数。
const LEVELS: usize = 6;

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
    fn new(view: &View, size: [u32; 2], time: f32) -> Self {
        let wide = |[x, y, z]: [f32; 3], w| [x, y, z, w];
        let [width, height] = size.map(|n| n as f32);
        // 画面の点あたりの画素の数。
        let scale = height / view.rect.height().max(1.0);
        Self {
            clip: view.matrix(),
            eye: wide(view.eye, time),
            right: wide(view.right, scale),
            up: wide(view.up, 0.0),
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
    beams: Option<Rows>,
    solids: Vec<(Form, Rows)>,
    marks: Option<Rows>,
    sparks: Option<Rows>,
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
}

struct Pipelines {
    beam: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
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
    sampler: wgpu::Sampler,
    meshes: BTreeMap<Form, Rows>,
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
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("図の目"),
            layout: &eye,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            format,
            samples,
            pipelines: Pipelines::new(device, [&eye, &read], format, samples, target),
            uniform,
            bind,
            read,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            meshes: Form::ALL
                .into_iter()
                .filter_map(|form| Some((form, Rows::new(device, &form.triangles())?)))
                .collect(),
            placed: Placed::default(),
            pictures: None,
        }
    }

    /// 図に置く物を替える。
    pub fn place(&mut self, device: &wgpu::Device, scene: &Scene) {
        let of = |form| {
            let rows = scene.solids.iter().filter(|(f, _)| *f == form);
            let rows: Vec<Solid> = rows.map(|(_, solid)| *solid).collect();
            Some((form, Rows::new(device, &rows)?))
        };
        self.placed = Placed {
            beams: Rows::new(device, &scene.beams),
            solids: Form::ALL.into_iter().filter_map(of).collect(),
            marks: Rows::new(device, &scene.marks),
            sparks: Rows::new(device, &scene.sparks),
        };
    }

    /// 自前の絵に描く。`size` は枠の画素の数、`time` は動きの時刻（秒）。
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        size: [u32; 2],
        time: f32,
    ) {
        let size = size.map(|n| n.max(1));
        if self.pictures.as_ref().is_none_or(|p| p.size != size) {
            self.pictures = Some(self.pictures(device, size));
        }
        let Some(pictures) = &self.pictures else {
            return;
        };
        let uniform = Uniform::new(view, size, time);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));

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
        pass.set_pipeline(&self.pipelines.solid);
        for (form, rows) in &self.placed.solids {
            if let Some(mesh) = self.meshes.get(form) {
                pass.set_vertex_buffer(0, mesh.buffer.slice(..));
                pass.set_vertex_buffer(1, rows.buffer.slice(..));
                pass.draw(0..mesh.count, 0..rows.count);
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
        let mut step = |pipeline: &wgpu::RenderPipeline, from: usize, to: usize, load| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("図の滲み"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &pictures.levels[to],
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
            pass.set_bind_group(0, &pictures.reads[from], &[]);
            pass.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        step(&self.pipelines.bright, 0, 0, clear);
        for level in 1..pictures.levels.len() {
            step(&self.pipelines.down, level, level, clear);
        }
        for level in (1..pictures.levels.len()).rev() {
            step(&self.pipelines.up, level + 1, level - 1, wgpu::LoadOp::Load);
        }
    }

    /// 描いた絵を、描く先へ写す（枠は、呼ぶ側が `set_viewport` で決める）。
    pub fn finish(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(pictures) = &self.pictures {
            pass.set_pipeline(&self.pipelines.finish);
            pass.set_bind_group(0, &pictures.last, &[]);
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
        Pictures {
            size,
            many: (self.samples > 1).then(|| make(size, self.format, self.samples, none)),
            depth: make(size, DEPTH, self.samples, none),
            reads: std::iter::once(&color)
                .chain(&levels)
                .map(|from| bind(from, from))
                .collect(),
            last: bind(&color, &levels[0]),
            color,
            levels,
        }
    }
}

impl Pipelines {
    fn new(
        device: &wgpu::Device,
        [eye, read]: [&wgpu::BindGroupLayout; 2],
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
        let layout_of = |group| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("図"),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let (eye, read) = (layout_of(eye), layout_of(read));

        let thing = |name: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], solid: bool| {
            let add = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&eye),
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
        let full = |entry: &str, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&read),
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
        let mark = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x2, 3 => Unorm8x4, 4 => Float32];
        let spark = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Unorm8x4, 4 => Float32];
        Self {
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
            bright: full("bright_fs", format, None),
            down: full("down_fs", format, None),
            up: full("up_fs", format, Some(add)),
            finish: full(
                if target.is_srgb() {
                    "finish_linear_fs"
                } else {
                    "finish_gamma_fs"
                },
                target,
                None,
            ),
        }
    }
}
