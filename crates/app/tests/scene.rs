//! 3D の図を、窓なしで GPU に描いて見る。GPU の無い機械では、CPU で動く Vulkan（Mesa の lavapipe）で流れる。`SCENE_OUT` に path を渡すと、描いた絵を PPM で書く。
// 試験の道具なので、file を同期で書く。
#![allow(clippy::disallowed_methods)]
use std::pin::pin;
use std::sync::LazyLock;
use std::task::{Context, Poll, Waker};

use egui::{Color32, Pos2, Rect, vec2};
use lightboard_app::scene::gpu::Gpu;
use lightboard_app::scene::{
    Beam, Camera, Form, Frost, Ink, Mark, Scene, Sign, Solid, Spark, View,
};

const SIZE: [u32; 2] = [768, 512];
const CAMERA: Camera = Camera {
    target: [0.0; 3],
    yaw: 0.0,
    pitch: 0.0,
    distance: 500.0,
};

/// 窓なしの wgpu は、待たずに答える。
fn now<T>(future: impl Future<Output = T>) -> T {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("wgpu がすぐに答えない"),
    }
}

struct Picture {
    view: View,
    pixels: Vec<u8>,
}

impl Picture {
    fn at(&self, at: Pos2) -> [u8; 3] {
        let i = (at.y as usize * SIZE[0] as usize + at.x as usize) * 4;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]]
    }

    /// 図の中の `at` から、画面の右と下へ `by` ずらした画素の明るさ。
    fn light(&self, at: [f32; 3], by: [f32; 2]) -> u32 {
        let at = self.view.place(at).unwrap() + vec2(by[0], by[1]);
        self.at(at).into_iter().map(u32::from).sum()
    }
}

fn draw(scene: &Scene, camera: &Camera, time: f32) -> Picture {
    draw_under(scene, camera, time, &Frost::default())
}

struct Card {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

/// 試験はみな、この 1 つの device で描く（作るのは初めの 1 度だけ。process の終わりまで閉じない）。
///
/// 試験ごとに instance と device を作ると、並べて流れる試験が、Vulkan の loader の中の
/// instance と device の並びを同時に替えては読む。Vulkan-Loader の 1.4.344 までは、並びを替える側
/// （`vkEnumeratePhysicalDevices` が、物理の device の無い driver を外す所など）と、device から並びを引く側
/// （`vkSetDebugUtilsObjectNameEXT` などが通る `loader_get_icd_and_device`）が別の鍵を取るので、
/// 引く側が外された物を読み、process が SIGSEGV で止まる（1.4.345 の KhronosGroup/Vulkan-Loader#1866 で
/// 鍵が 1 つになった）。CI の Ubuntu 26.04 の loader は 1.4.341。device を 1 つにすれば、並びを替えるのは
/// 初めの 1 度だけになり、後の試験は読むだけになる。
static CARD: LazyLock<Card> = LazyLock::new(|| {
    let instance = wgpu::Instance::default();
    let adapter = now(instance.request_adapter(&Default::default())).expect("GPU が無い");
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let (device, queue) = now(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .unwrap();
    Card {
        adapter,
        device,
        queue,
    }
});

/// 図の上に板 `frost` を置いて描く。
fn draw_under(scene: &Scene, camera: &Camera, time: f32, frost: &Frost) -> Picture {
    let Card {
        adapter,
        device,
        queue,
    } = &*CARD;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let [width, height] = SIZE;
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32));
    let view = camera.view(rect);
    let mut gpu = Gpu::new(adapter, device, format);
    gpu.place(device, scene);
    let mut encoder = device.create_command_encoder(&Default::default());
    gpu.draw(device, queue, &mut encoder, &view, SIZE, time, frost);
    let onto = target.create_view(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &onto,
            resolve_target: None,
            depth_slice: None,
            ops: Default::default(),
        })],
        ..Default::default()
    });
    gpu.finish(&mut pass);
    drop(pass);
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &read,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    read.slice(..)
        .map_async(wgpu::MapMode::Read, Result::unwrap);
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let pixels = read.slice(..).get_mapped_range().unwrap().to_vec();
    if let Ok(out) = std::env::var("SCENE_OUT") {
        let rgb: Vec<u8> = pixels.chunks(4).flat_map(|p| &p[..3]).copied().collect();
        let head = format!("P6 {width} {height} 255\n").into_bytes();
        std::fs::write(out, [head, rgb].concat()).unwrap();
    }
    Picture { view, pixels }
}

fn ink(power: f32) -> Ink {
    Ink::new(Color32::from_rgb(120, 200, 255), 1.0, power)
}

fn beam(from: [f32; 3], to: [f32; 3], power: f32) -> Beam {
    Beam {
        from,
        to,
        radius: 4.0,
        dash: 0.0,
        ink: ink(power),
    }
}

#[test]
fn 物が_目の写しと同じ所に出て_明るい物は滲む() {
    let scene = Scene {
        beams: vec![
            beam([-150.0, 80.0, 0.0], [150.0, 80.0, 0.0], 3.0),
            beam([-150.0, -80.0, 0.0], [150.0, -80.0, 0.0], 0.2),
        ],
        solids: vec![(
            Form::Cube,
            Solid {
                at: [0.0, 0.0, 0.0],
                radius: 20.0,
                ink: ink(0.8),
            },
        )],
        marks: vec![Mark::new(Sign::Cross, [80.0, 0.0, 0.0], 12.0, ink(1.0))],
        sparks: vec![Spark {
            from: [-100.0, 0.0, 0.0],
            bend: [-80.0, 0.0, 0.0],
            to: [-60.0, 0.0, 0.0],
            phase: 0.5,
            speed: 0.0,
            radius: 8.0,
            ink: ink(2.0),
        }],
    };
    let picture = draw(&scene, &CAMERA, 0.0);
    let ground = picture.at(Pos2::new(3.0, 3.0));
    assert!(ground.iter().all(|c| *c < 24), "地が暗くない: {ground:?}");
    let ground: u32 = ground.into_iter().map(u32::from).sum();
    for at in [
        [0.0, 80.0, 0.0],
        [0.0, -80.0, 0.0],
        [0.0; 3],
        [80.0, 0.0, 0.0],
        [-80.0, 0.0, 0.0],
    ] {
        let light = picture.light(at, [0.0, 0.0]);
        assert!(light > ground + 60, "{at:?} に物が無い: {light}");
    }
    // 棒の外でも、明るい棒のまわりは、暗い棒のまわりより明るい。
    let glow = picture.light([0.0, 80.0, 0.0], [0.0, -14.0]);
    let dim = picture.light([0.0, -80.0, 0.0], [0.0, 14.0]);
    assert!(glow > dim + 30, "滲みが無い: {glow} と {dim}");
}

#[test]
fn 立体は_後ろの棒を隠し_手前の棒を隠さない() {
    let cube = |z| Scene {
        beams: vec![beam([0.0, -150.0, 0.0], [0.0, 150.0, 0.0], 3.0)],
        solids: vec![(
            Form::Cube,
            Solid {
                at: [0.0, 0.0, z],
                radius: 20.0,
                ink: ink(0.02),
            },
        )],
        ..Scene::default()
    };
    let [front, back] =
        [60.0, -60.0].map(|z| draw(&cube(z), &CAMERA, 0.0).light([0.0; 3], [0.0; 2]));
    assert!(
        back > front + 200,
        "手前に立体: {front}・後ろに立体: {back}"
    );
}

/// 画素の相対の明るさ（WCAG。描く先は gamma の形）。
fn luminance([r, g, b]: [u8; 3]) -> f32 {
    let channel = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

#[test]
fn 板の所は_後ろに明るい物が来ても_明るさの限りを越えない() {
    // 板の真ん中を、明るい太い棒が横切る。
    let bright = |power| Scene {
        beams: vec![Beam {
            radius: 30.0,
            ..beam([-300.0, 0.0, 0.0], [300.0, 0.0, 0.0], power)
        }],
        ..Scene::default()
    };
    let card = Rect::from_min_size(Pos2::new(40.0, 150.0), vec2(300.0, 200.0));
    // 揺らぎと 8 bit の丸めの分（sRGB の値の 1 段）だけは越えてよい: 明るさ `limit` の灰を、sRGB の値で `steps` 段ずらした灰の明るさ。
    let gray = |limit: f32, steps: f32| {
        let encoded = if limit <= 0.003_130_8 {
            limit * 12.92
        } else {
            1.055 * limit.powf(1.0 / 2.4) - 0.055
        };
        let value = (encoded * 255.0 + steps).clamp(0.0, 255.0).round() as u8;
        luminance([value; 3])
    };
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let glass = lightboard_app::theme::of(theme).glass;
        let (limit, floor) = (glass.limit, glass.light);
        let frost = Frost {
            rects: vec![card],
            round: 10.0,
            ground: glass.ground,
            opacity: glass.opacity,
            limit,
            floor,
        };
        let picture = draw_under(&bright(4.0), &CAMERA, 0.0, &frost);
        let inside = picture.view.place([-120.0, 0.0, 0.0]).unwrap();
        assert!(card.contains(inside), "{inside:?}");
        let light = luminance(picture.at(inside));
        if floor {
            assert!(light >= gray(limit, -1.0), "明るい組の板: {light}");
        } else {
            assert!(light <= gray(limit, 1.0), "暗い組の板: {light}");
        }
        // 板の外の同じ棒は、限りよりずっと明るい（棒が板の所でだけ抑えられている）。
        let outside = picture.view.place([120.0, 0.0, 0.0]).unwrap();
        assert!(!card.contains(outside));
        assert!(luminance(picture.at(outside)) > 0.2);
        // 板の所に明るい物が無ければ、地の色と混ぜたまま（暗い組では限りより暗い）。
        let quiet = draw_under(&Scene::default(), &CAMERA, 0.0, &frost);
        let light = luminance(quiet.at(card.center()));
        if !floor {
            assert!(
                light < limit * 0.8,
                "明るい物の無い所も限りまで明るい: {light}"
            );
        }
    }
}
