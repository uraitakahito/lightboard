//! 置物の材質を GPU に置く: 絵（縮めた段つき）と、材質 1 つの値・絵・絵の読み方と、まわりの映り込みの絵と、骨ごとの姿の表の組。
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt as _;

use crate::model::{
    Kind, Material, Model, Motion, Paint, Part, Pixels, SURROUND, SURROUND_LEVELS, Wrap,
};

/// 絵と読み方の組の数（地の色・金属と粗さ・凹凸・光る色）。
const PAINTS: u32 = 4;

/// 姿の表の binding。
const POSES: u32 = 1 + (PAINTS + 1) * 2;

/// 材質の値（`scene.wgsl` の `Skin` と同じ並び）。
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Values {
    base: [f32; 4],
    /// 光る色と、切り抜きの境（0 なら切り抜かない）。
    glow: [f32; 4],
    /// 金属・粗さ・凹凸の強さ（0 なら絵を使わない）・材質が無ければ 1。
    more: [f32; 4],
}

impl Values {
    fn new(material: Option<&Material>) -> Self {
        let Some(material) = material else {
            return Self {
                base: [1.0; 4],
                glow: [0.0; 4],
                more: [0.0, 1.0, 0.0, 1.0],
            };
        };
        let [r, g, b] = material.glow;
        let bump = if material.paints[2].is_some() {
            material.bump
        } else {
            0.0
        };
        Self {
            base: material.base,
            glow: [r, g, b, material.cutoff.unwrap_or(0.0)],
            more: [material.metallic, material.roughness, bump, 0.0],
        }
    }
}

/// 材質の組の形。
pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let mut entries = vec![entry(
        0,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )];
    // 終わりの 1 組は、まわりの映り込みの絵。
    for paint in 0..=PAINTS {
        entries.push(entry(
            1 + paint * 2,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ));
        entries.push(entry(
            2 + paint * 2,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ));
    }
    entries.push(wgpu::BindGroupLayoutEntry {
        visibility: wgpu::ShaderStages::VERTEX,
        ..entry(
            POSES,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        )
    });
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("図の材質"),
        entries: &entries,
    })
}

/// 部分ごとの材質の組（並びは [`Model::parts`] と同じ）。
pub(super) fn groups(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    model: &Model,
) -> Vec<wgpu::BindGroup> {
    let pictures: Vec<Option<wgpu::TextureView>> = model
        .pictures
        .iter()
        .map(|p| Some(texture(device, queue, p.pixels.as_ref()?, p.kind)))
        .collect();
    // 絵の無い所に貼る白（掛けても値が変わらない）。
    let white = Pixels {
        size: [1, 1],
        rgba: vec![255; 4],
    };
    let white = texture(device, queue, &white, Kind::Value);
    let surround = model.surround.as_ref();
    let surround =
        surround.map_or_else(|| white.clone(), |body| self::surround(device, queue, body));
    let around = sampler(device, Some([Wrap::Repeat, Wrap::Edge]));
    let poses = poses(device, queue, &model.motion);
    let group = |part: &Part| {
        let material = part.material.as_ref();
        let values = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("図の材質"),
            contents: bytemuck::bytes_of(&Values::new(material)),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let paints: [Option<Paint>; PAINTS as usize] =
            material.map_or([None; PAINTS as usize], |m| m.paints);
        let samplers = paints.map(|paint| sampler(device, paint.map(|p| p.wrap)));
        let mut entries = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: values.as_entire_binding(),
        }];
        let views = paints.map(|paint| {
            let view = paint.and_then(|p| pictures.get(p.picture)?.as_ref());
            view.unwrap_or(&white)
        });
        let pairs = views.into_iter().zip(&samplers);
        for (slot, (view, sampler)) in pairs.chain([(&surround, &around)]).enumerate() {
            let binding = 1 + slot as u32 * 2;
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            });
            entries.push(wgpu::BindGroupEntry {
                binding: binding + 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            });
        }
        entries.push(wgpu::BindGroupEntry {
            binding: POSES,
            resource: wgpu::BindingResource::TextureView(&poses),
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("図の材質"),
            layout,
            entries: &entries,
        })
    };
    model.parts.iter().map(group).collect()
}

fn sampler(device: &wgpu::Device, wrap: Option<[Wrap; 2]>) -> wgpu::Sampler {
    let mode = |wrap| match wrap {
        Wrap::Edge => wgpu::AddressMode::ClampToEdge,
        Wrap::Mirror => wgpu::AddressMode::MirrorRepeat,
        Wrap::Repeat => wgpu::AddressMode::Repeat,
    };
    let [across, down] = wrap.unwrap_or([Wrap::Edge; 2]).map(mode);
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("図の材質"),
        address_mode_u: across,
        address_mode_v: down,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pixels: &Pixels,
    kind: Kind,
) -> wgpu::TextureView {
    let levels = levels(pixels, kind);
    let [width, height] = pixels.size;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("図の材質"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match kind {
                Kind::Value => wgpu::TextureFormat::Rgba8Unorm,
                Kind::Color | Kind::Cutout => wgpu::TextureFormat::Rgba8UnormSrgb,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &levels.concat(),
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// 骨ごとの姿の表（横は骨ごとに 3 画素で行列の 3 行、縦はコマ）。表が無ければ、動かない骨 1 つ。
fn poses(device: &wgpu::Device, queue: &wgpu::Queue, motion: &Motion) -> wgpu::TextureView {
    const STILL: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let (width, height, rows) = if motion.rows.is_empty() {
        (3, 1, STILL.as_slice())
    } else {
        (motion.bones * 3, motion.frames, motion.rows.as_slice())
    };
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("図の姿"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(rows),
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// まわりの映り込みの絵（byte の数は、[`Model::surrounded`] で確かめてある）。
fn surround(device: &wgpu::Device, queue: &wgpu::Queue, body: &[u8]) -> wgpu::TextureView {
    let [width, height] = SURROUND;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("図の映り込み"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: SURROUND_LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgb9e5Ufloat,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        body,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// 元の大きさから 1 × 1 まで、半分ずつ縮めた段（`TextureDescriptor` の段の大きさと同じく、端数は捨てる）。
///
/// 色は、線形の明るさで平均する。切り抜く色は、濃さを掛けて持つ（透けた所の色が、縁に混ざらない。shader が濃さで割る）。
/// 切り抜かない色は、濃さを 1 にして持つ。色でない絵は、値をそのまま平均する。
fn levels(pixels: &Pixels, kind: Kind) -> Vec<Vec<u8>> {
    let color = kind != Kind::Value;
    let light: Vec<f32> = (0..=255u8).map(|v| linear(f32::from(v) / 255.0)).collect();
    // 線形の明るさから sRGB の値への表。暗い所でも、隣との差が 1 より小さい細かさ。
    const STEPS: usize = 8192;
    let back: Vec<u8> = (0..=STEPS)
        .map(|n| (gamma(n as f32 / STEPS as f32) * 255.0).round() as u8)
        .collect();
    let read = |texel: &[u8; 4]| -> [f32; 4] {
        let a = match kind {
            Kind::Color => 1.0,
            Kind::Value | Kind::Cutout => f32::from(texel[3]) / 255.0,
        };
        let value = |i: usize| {
            if color {
                light[usize::from(texel[i])] * a
            } else {
                f32::from(texel[i]) / 255.0
            }
        };
        [value(0), value(1), value(2), a]
    };
    let write = |texel: &[f32; 4]| -> [u8; 4] {
        let plain = |v: f32| (v * 255.0).round() as u8;
        let value = |v: f32| {
            if color {
                back[((v * STEPS as f32).round() as usize).min(STEPS)]
            } else {
                plain(v)
            }
        };
        [
            value(texel[0]),
            value(texel[1]),
            value(texel[2]),
            plain(texel[3]),
        ]
    };
    let [mut width, mut height] = pixels.size.map(|n| n as usize);
    let mut texels: Vec<[f32; 4]> = pixels.rgba.as_chunks::<4>().0.iter().map(read).collect();
    let mut levels = vec![texels.iter().flat_map(write).collect::<Vec<u8>>()];
    while width > 1 || height > 1 {
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let mut half = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let at = |dx: usize, dy: usize| {
                    let (x, y) = ((x * 2 + dx).min(width - 1), (y * 2 + dy).min(height - 1));
                    texels[y * width + x]
                };
                let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                half.push(std::array::from_fn(|i| {
                    four.iter().map(|t| t[i]).sum::<f32>() / 4.0
                }));
            }
        }
        levels.push(half.iter().flat_map(write).collect());
        (texels, width, height) = (half, w, h);
    }
    levels
}

fn linear(v: f32) -> f32 {
    if v < 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn gamma(v: f32) -> f32 {
    if v < 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 縮めた段は_1_画素まで続き_色は線形で平均し_値はそのまま平均する() {
        // 白と黒の市松（4 × 2）。
        let rgba: Vec<u8> = (0..8)
            .flat_map(|i| {
                let v = if (i % 4 + i / 4) % 2 == 0 { 255 } else { 0 };
                [v, v, v, 255]
            })
            .collect();
        let pixels = Pixels { size: [4, 2], rgba };
        let color = levels(&pixels, Kind::Color);
        assert_eq!(
            color.iter().map(Vec::len).collect::<Vec<_>>(),
            [4 * 2 * 4, 2 * 4, 4]
        );
        // 元の大きさは、値が変わらない。
        assert_eq!(color[0], pixels.rgba);
        // 半分の明るさ（線形の 0.5）は、sRGB では 188。
        assert_eq!(color[2], [188, 188, 188, 255]);
        assert_eq!(levels(&pixels, Kind::Value)[2], [128, 128, 128, 255]);
    }

    #[test]
    fn 透けた所の色は_縮めた段に混ざらない() {
        // 濃い赤と、透けた緑。
        let pixels = Pixels {
            size: [2, 1],
            rgba: vec![255, 0, 0, 255, 0, 255, 0, 0],
        };
        let small = &levels(&pixels, Kind::Cutout)[1];
        assert_eq!(small[1], 0, "緑が混ざった: {small:?}");
        // 濃さを掛けた赤（線形の 0.5）と、半分の濃さ。
        assert_eq!((small[0], small[3]), (188, 128));
        // 切り抜かない材質では、濃さを見ない（透けた所も、色のとおり）。
        let plain = &levels(&pixels, Kind::Color);
        assert_eq!(plain[0], [255, 0, 0, 255, 0, 255, 0, 255]);
        assert_eq!(plain[1], [188, 188, 0, 255]);
    }

    #[test]
    fn どの値も_元の大きさでは変わらない() {
        let rgba: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v, 255]).collect();
        let pixels = Pixels {
            size: [256, 1],
            rgba,
        };
        for kind in [Kind::Value, Kind::Color, Kind::Cutout] {
            assert_eq!(levels(&pixels, kind)[0], pixels.rgba);
        }
    }
}
