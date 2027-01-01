//! 3D の図を、窓なしで GPU に描いて見る。GPU の無い機械では、CPU で動く Vulkan（Mesa の lavapipe）で流れる。`SCENE_OUT` に path を渡すと、描いた絵を PPM で書く。
// 試験の道具なので、file を同期で書く。
#![allow(clippy::disallowed_methods)]
use std::pin::pin;
use std::sync::{Arc, LazyLock};
use std::task::{Context, Poll, Waker};

use egui::{Color32, Pos2, Rect, vec2};
use lightboard_app::model::{
    FIXED, Kind, Material, Model, Motion, Paint, Part, Picture as Painting, Pixels, SURROUND,
    SURROUND_LEVELS, Vertex, Wrap,
};
use lightboard_app::scene::gpu::Gpu;
use lightboard_app::scene::{
    Beam, Camera, Form, Frost, Ground, Ink, Mark, Patch, Prop, Scene, Sign, Solid, Spark, View,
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
    gpu.place(device, queue, scene);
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
        patches: Vec::new(),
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
        prop: None,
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

/// 見下ろす目（床に寝た板の試験）。
const ABOVE: Camera = Camera {
    pitch: 0.7,
    ..CAMERA
};

fn floor(step: f32) -> Patch {
    Patch::new(Ground::Grid(step), [0.0; 3], 400.0, ink(1.0))
}

fn shadow(at: [f32; 3], radius: f32) -> Patch {
    Patch::new(
        Ground::Shadow(true),
        at,
        radius,
        Ink::new(Color32::BLACK, 1.0, 1.0),
    )
}

fn plate(at: [f32; 3], radius: f32) -> Patch {
    Patch::new(Ground::Plate, at, radius, ink(1.0))
}

#[test]
fn 床の格子は線の所で明るく_影は後ろに描いた床と板を暗くする() {
    let alone = Scene {
        patches: vec![floor(75.0), plate([150.0, 0.0, 0.0], 60.0)],
        ..Scene::default()
    };
    let lit = draw(&alone, &ABOVE, 0.0);
    // 格子の線の上（升の角）は、升の真ん中より明るい。
    let (line, cell) = (
        lit.light([-75.0, 0.0, 0.0], [0.0; 2]),
        lit.light([-37.5, 0.0, 37.5], [0.0; 2]),
    );
    assert!(line > cell + 30, "線: {line}・升の中: {cell}");
    assert!(cell > 0, "床の地が無い（影が見えない）");
    // 影は、先に描いた床と板の明るさを減らす。
    let mut shaded = alone.clone();
    shaded.patches.extend([
        shadow([-75.0, 0.0, 0.0], 40.0),
        shadow([150.0, 0.0, 0.0], 40.0),
    ]);
    let dark = draw(&shaded, &ABOVE, 0.0);
    for at in [[-75.0, 0.0, 0.0], [150.0, 0.0, 0.0]] {
        let (before, after) = (lit.light(at, [0.0; 2]), dark.light(at, [0.0; 2]));
        assert!(after + 30 < before, "{at:?} の影: {before} → {after}");
    }
}

#[test]
fn 立体は_自分の下の板と影で暗くならない() {
    let cube = Solid {
        at: [0.0; 3],
        radius: 20.0,
        ink: ink(0.4),
    };
    let bare = Scene {
        solids: vec![(Form::Cube, cube)],
        ..Scene::default()
    };
    let grounded = Scene {
        patches: vec![
            Patch::new(
                Ground::Plate,
                [0.0; 3],
                80.0,
                Ink::new(Color32::from_rgb(40, 60, 90), 1.0, 0.3),
            ),
            shadow([0.0; 3], 40.0),
        ],
        ..bare.clone()
    };
    // 浅く見下ろす目では、立体の前の面の下の方が、板の面より下に在る（板が立体より手前になる所）。
    let low = Camera {
        pitch: 0.3,
        ..CAMERA
    };
    let (bare, grounded) = (draw(&bare, &low, 0.0), draw(&grounded, &low, 0.0));
    for by in [[0.0, 14.0], [-6.0, 17.0], [6.0, 17.0]] {
        let (before, after) = (bare.light([0.0; 3], by), grounded.light([0.0; 3], by));
        assert!(before > 60, "立体が無い: {before}");
        assert!(
            after + 6 >= before,
            "{by:?}: 立体が暗くなった {before} → {after}"
        );
    }
}

/// 一辺 2 の立方体のモデル（真ん中が原点。面ごとに平らな向き）。
fn cube() -> Model {
    let mut model = Model {
        low: [-1.0; 3],
        high: [1.0; 3],
        ..Model::default()
    };
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            // 面の中の 2 つの軸（外から見て反時計回りになる順）。
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let corner = |a: f32, b: f32| {
                let mut position = [0.0; 3];
                position[axis] = side;
                position[u] = a * side;
                position[v] = b;
                let mut normal = [0.0; 3];
                normal[axis] = side;
                // 絵の座標は、手前の面で、左上が 0・右下が 1。
                Vertex {
                    position,
                    normal,
                    uv: [(a * side + 1.0) / 2.0, (1.0 - b) / 2.0],
                    joints: [0; 4],
                    weights: FIXED,
                }
            };
            let first = model.vertices.len() as u32;
            model.vertices.extend([
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ]);
            model.indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
    }
    model.parts.push(Part {
        first: 0,
        count: model.indices.len() as u32,
        material: None,
    });
    model
}

/// 真ん中が `[x, 0, z]` に来る、一辺 `size` の立方体の置物。
fn prop(x: f32, z: f32, size: f32, power: f32) -> Option<Prop> {
    Some(Prop {
        model: Arc::new(cube()),
        at: [x, -size / 2.0, z],
        size,
        ink: ink(power),
        phase: 0.0,
        turn: 0.0,
    })
}

#[test]
fn 置物は_据えた所に写り_後ろの棒を隠し_無ければ絵は変わらない() {
    let scene = |prop| Scene {
        beams: vec![beam([-100.0, -150.0, 0.0], [-100.0, 150.0, 0.0], 3.0)],
        solids: vec![(
            Form::Sphere,
            Solid {
                at: [150.0, 0.0, 0.0],
                radius: 20.0,
                ink: ink(0.3),
            },
        )],
        prop,
        ..Scene::default()
    };
    let bare = draw(&scene(None), &CAMERA, 0.0);
    let front = draw(&scene(prop(-100.0, 60.0, 40.0, 0.02)), &CAMERA, 0.0);
    let back = draw(&scene(prop(-100.0, -60.0, 40.0, 0.02)), &CAMERA, 0.0);
    let at = |picture: &Picture| picture.light([-100.0, 0.0, 0.0], [0.0; 2]);
    // 暗い置物が手前に在れば、明るい棒を隠す。後ろに在れば、隠さない。
    assert!(
        at(&back) > at(&front) + 200,
        "手前に置物: {}・後ろに置物: {}",
        at(&front),
        at(&back)
    );
    assert!(
        at(&back).abs_diff(at(&bare)) <= 6,
        "後ろの置物で、棒の明るさが変わった: {}・{}",
        at(&back),
        at(&bare)
    );
    // 置物の無い所（離れた立体）は、置物が在っても同じ。
    let away = |picture: &Picture| picture.light([150.0, 0.0, 0.0], [0.0; 2]);
    assert!(away(&front).abs_diff(away(&bare)) <= 6);
    // 明るい置物は、据えた所に写る。
    let ground = bare.light([0.0, 100.0, 0.0], [0.0; 2]);
    let lit = Scene {
        prop: prop(0.0, 0.0, 60.0, 0.6),
        ..Scene::default()
    };
    let lit = draw(&lit, &CAMERA, 0.0).light([0.0; 3], [0.0; 2]);
    assert!(lit > ground + 60, "置物が写らない: {lit}・地 {ground}");
}

#[test]
fn 置物は_立体と同じ側から照らされ_目を回すと向きが変わる() {
    let scene = Scene {
        solids: vec![(
            Form::Sphere,
            Solid {
                at: [150.0, 0.0, 0.0],
                radius: 30.0,
                ink: ink(0.3),
            },
        )],
        prop: prop(0.0, 0.0, 80.0, 0.3),
        ..Scene::default()
    };
    // 正面から: 置物の手前の面と、球の真ん中（どちらも目を向いた面）は、同じ明るさ。
    let picture = draw(&scene, &CAMERA, 0.0);
    let face = picture.at(picture.view.place([0.0, 0.0, 40.0]).unwrap());
    let ball = picture.at(picture.view.place([150.0, 0.0, 0.0]).unwrap());
    for (a, b) in face.into_iter().zip(ball) {
        assert!(a.abs_diff(b) <= 8, "面 {face:?}・球 {ball:?}");
    }
    // 右へ回って見ると、手前だった面（画面の左）と右の面（画面の右）が見える。光は画面の左上の手前からなので、左の面が明るい。
    let turned = Camera { yaw: 0.6, ..CAMERA };
    let picture = draw(&scene, &turned, 0.0);
    let [left, right] = [[0.0, 0.0, 40.0], [40.0, 0.0, 0.0]].map(|at| picture.light(at, [0.0; 2]));
    assert!(left > right + 30, "左の面 {left}・右の面 {right}");
    // 球は、目を回しても同じ明るさ（目に合わせて回る）。
    let ball_turned = picture.at(picture.view.place([150.0, 0.0, 0.0]).unwrap());
    for (a, b) in ball_turned.into_iter().zip(ball) {
        assert!(a.abs_diff(b) <= 8, "回した球 {ball_turned:?}・球 {ball:?}");
    }
}

#[test]
fn 置物は_回しを目の向きに合わせると_目を回しても正面の面が目を向く() {
    // 看板のモデル（board::prop）は、縦の軸の回しを目の向き（View::facing）に合わせ、正面（+z）を目へ向ける。
    // 光は画面に付いている（画面の左上の手前）ので、目と物を一緒に回せば、正面の面は正面から見た時と同じ明るさに写る。
    let turned = Camera { yaw: 0.6, ..CAMERA };
    let mut scene = Scene {
        prop: prop(0.0, 0.0, 80.0, 0.3),
        ..Scene::default()
    };
    let front = draw(&scene, &CAMERA, 0.0);
    let ahead = front.at(front.view.place([0.0, 0.0, 40.0]).unwrap());
    let seen = draw(&scene, &turned, 0.0).view;
    let facing = seen.facing();
    assert!(facing.abs() > 0.3, "目を回すと向きが変わる: {facing}");
    // 向きは目の方を指す（逆の向きなら、立方体は同じに写るので、奥行きで直に見る。review-2 の指摘 4）。
    let toward = [100.0 * facing.sin(), 0.0, 100.0 * facing.cos()];
    let away = [-toward[0], 0.0, -toward[2]];
    assert!(
        seen.depth(toward) + 100.0 < seen.depth(away),
        "目の方 {}・逆 {}",
        seen.depth(toward),
        seen.depth(away)
    );
    let center = [40.0 * facing.sin(), 0.0, 40.0 * facing.cos()];
    // 回さなければ、同じ所（回した正面の面の真ん中）は角の面で、正面と違う明るさに写る。
    let still = draw(&scene, &turned, 0.0);
    let edge = still.at(still.view.place(center).unwrap());
    if let Some(prop) = scene.prop.as_mut() {
        prop.turn = facing;
    }
    let picture = draw(&scene, &turned, 0.0);
    let face = picture.at(picture.view.place(center).unwrap());
    for (a, b) in face.into_iter().zip(ahead) {
        assert!(a.abs_diff(b) <= 8, "回した面 {face:?}・正面 {ahead:?}");
    }
    let far = |x: [u8; 3]| {
        x.into_iter()
            .zip(ahead)
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap_or(0)
    };
    assert!(
        far(edge) > far(face) + 8,
        "回さない角 {edge:?}・回した面 {face:?}・正面 {ahead:?}"
    );
}

/// つやの無い白。
const PAPER: Material = Material {
    base: [1.0; 4],
    metallic: 0.0,
    roughness: 1.0,
    glow: [0.0; 3],
    cutoff: None,
    bump: 1.0,
    paints: [None; 4],
};

/// `slot` 番目に、横 2 × 縦 1 の絵を貼る。
fn painted(material: Material, slot: usize, texels: [[u8; 4]; 2]) -> (Material, Vec<Painting>) {
    let mut material = material;
    material.paints[slot] = Some(Paint {
        picture: 0,
        wrap: [Wrap::Edge; 2],
    });
    let picture = Painting {
        image: 0,
        kind: match slot {
            0 if material.cutoff.is_some() => Kind::Cutout,
            0 | 3 => Kind::Color,
            _ => Kind::Value,
        },
        media: "image/png",
        bytes: Arc::default(),
        pixels: Some(Pixels {
            size: [2, 1],
            rgba: texels.concat(),
        }),
    };
    (material, vec![picture])
}

/// 図の真ん中に据えた、一辺 200 の立方体を正面から描く。
fn skinned(skin: (Material, Vec<Painting>)) -> Picture {
    skinned_in(skin, None)
}

/// まわりの映り込みの絵の中で描く。
fn skinned_in(
    (material, pictures): (Material, Vec<Painting>),
    surround: Option<Vec<u8>>,
) -> Picture {
    let mut model = cube();
    model.surrounded(surround);
    model.parts[0].material = Some(material);
    model.pictures = pictures;
    let scene = Scene {
        prop: Some(Prop {
            model: Arc::new(model),
            at: [0.0, -100.0, -100.0],
            size: 200.0,
            ink: ink(1.0),
            phase: 0.0,
            turn: 0.0,
        }),
        ..Scene::default()
    };
    draw(&scene, &CAMERA, 0.0)
}

/// 正面の面の、左の方と右の方の色。
fn halves(picture: &Picture) -> [[u8; 3]; 2] {
    [-70.0, 70.0].map(|x| picture.at(picture.view.place([x, 0.0, 0.0]).unwrap()))
}

#[test]
fn 材質の地の色と絵が_面に写る() {
    let red = Material {
        base: [0.4, 0.0, 0.0, 1.0],
        ..PAPER
    };
    for [r, g, b] in halves(&skinned((red, Vec::new()))) {
        assert!(r > g + 60 && r > b + 60, "赤でない: {r} {g} {b}");
    }
    // 左が赤・右が青の絵。
    let texels = [[160, 0, 0, 255], [0, 0, 160, 255]];
    let [left, right] = halves(&skinned(painted(PAPER, 0, texels)));
    assert!(left[0] > left[2] + 60, "左が赤でない: {left:?}");
    assert!(right[2] > right[0] + 60, "右が青でない: {right:?}");
}

#[test]
fn 薄い所は切り抜かれ_後ろの地が見える() {
    let cut = Material {
        cutoff: Some(0.5),
        ..PAPER
    };
    let texels = [[255, 255, 255, 255], [255, 255, 255, 0]];
    let sum = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    let [left, right] = halves(&skinned(painted(cut, 0, texels))).map(sum);
    // 切り抜いた所からは、奥の面（内側）も同じ所が切り抜かれているので、地が見える。
    assert!(left > right + 150, "左 {left}・右 {right}");
    // 境が無ければ、濃さは見ない。
    let [left, right] = halves(&skinned(painted(PAPER, 0, texels))).map(sum);
    assert!(left.abs_diff(right) <= 20, "左 {left}・右 {right}");
}

#[test]
fn 光る色は_まわりへ滲む() {
    let dark = Material {
        base: [0.0, 0.0, 0.0, 1.0],
        ..PAPER
    };
    let lamp = Material {
        glow: [4.0, 4.0, 4.0],
        ..dark.clone()
    };
    // 立方体の外（右の縁から少し離れた所）の明るさ。
    let out = |material| skinned((material, Vec::new())).light([118.0, 0.0, 0.0], [0.0; 2]);
    let (off, on) = (out(dark), out(lamp));
    assert!(on > off + 40, "光らない {off}・光る {on}");
}

#[test]
fn 凹凸の絵は_右を向くと暗く_上を向くと明るい() {
    // 光は、画面の左上の手前から。絵の赤は右、緑は上への傾き。まわりの光は、向きの差を埋めるので消す。
    let dark = surround(|_, _| false);
    let at = |texel: [u8; 4]| {
        let picture = skinned_in(painted(PAPER, 2, [texel; 2]), Some(dark.clone()));
        picture.light([30.0, 30.0, 0.0], [0.0; 2])
    };
    let flat = at([128, 128, 255, 255]);
    let (right, left) = (at([218, 128, 218, 255]), at([38, 128, 218, 255]));
    let (up, down) = (at([128, 218, 218, 255]), at([128, 38, 218, 255]));
    assert!(left > right + 40, "左 {left}・右 {right}");
    assert!(up > down + 40, "上 {up}・下 {down}");
    assert!(
        right < flat && down < flat,
        "平ら {flat}・右 {right}・下 {down}"
    );
}

#[test]
fn 裏から見える面では_凹凸も裏返る() {
    // 立方体を裏返す（面の回る向きと、面の向きを逆にする）。手前の面は、裏が見える。まわりの光は消す。
    let dark = surround(|_, _| false);
    let at = |texel: [u8; 4]| {
        let (material, pictures) = painted(PAPER, 2, [texel; 2]);
        let mut model = cube();
        model
            .indices
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|t| t.swap(1, 2));
        model
            .vertices
            .iter_mut()
            .for_each(|v| v.normal = v.normal.map(|n| -n));
        model.parts[0].material = Some(material);
        model.pictures = pictures;
        model.surrounded(Some(dark.clone()));
        let scene = Scene {
            prop: Some(Prop {
                model: Arc::new(model),
                at: [0.0, -100.0, -100.0],
                size: 200.0,
                ink: ink(1.0),
                phase: 0.0,
                turn: 0.0,
            }),
            ..Scene::default()
        };
        draw(&scene, &CAMERA, 0.0).light([30.0, 30.0, 0.0], [0.0; 2])
    };
    // 表で右へ傾く所は、裏から見ると左へ傾き、光を向く。
    let (right, left) = (at([218, 128, 218, 255]), at([38, 128, 218, 255]));
    assert!(right > left + 40, "左 {left}・右 {right}");
}

#[test]
fn 置物の色は_blender_の_agx_の値で写る() {
    // 光を返さない黒い金属を、線形の色で光らせる。右は、Blender が画面 sRGB・見え AgX で出す値（ci/agx.py と同じ道で取った）。
    let cases = [
        ([0.18, 0.18, 0.18], [118, 118, 118]),
        ([0.05, 0.05, 0.05], [58, 58, 58]),
        ([0.12, 0.03, 0.02], [92, 42, 30]),
        ([0.02, 0.1, 0.04], [34, 83, 50]),
        ([0.03, 0.05, 0.15], [39, 64, 107]),
    ];
    let dark = surround(|_, _| false);
    for (glow, wanted) in cases {
        let lamp = Material {
            base: [0.0, 0.0, 0.0, 1.0],
            metallic: 1.0,
            glow,
            ..PAPER
        };
        let [seen, _] = halves(&skinned_in((lamp, Vec::new()), Some(dark.clone())));
        // 地の色（ほぼ黒の青）が足されるので、暗い色ほど少し明るい。
        for (a, b) in seen.into_iter().zip::<[u8; 3]>(wanted) {
            assert!(
                a.abs_diff(b) <= 14,
                "{glow:?}: 描いた色 {seen:?}・Blender {wanted:?}"
            );
        }
    }
    // 滲む明るさ（Blender の値で 141 ほど）より上でも、Blender より暗くならず、白くは飛ばない。
    let lamp = Material {
        base: [0.0, 0.0, 0.0, 1.0],
        metallic: 1.0,
        glow: [0.5; 3],
        ..PAPER
    };
    let [seen, _] = halves(&skinned_in((lamp, Vec::new()), Some(dark)));
    assert!(
        seen.iter().all(|v| (170..=235).contains(v)),
        "描いた色 {seen:?}・Blender 170"
    );
}

#[test]
fn 粗さと金属の絵は_緑が粗さ_青が金属() {
    // 金属では、地の色に向きの光の当たる所（つやでない方）が無くなり、正面の面は暗くなる。
    let metal = Material {
        metallic: 1.0,
        ..PAPER
    };
    let texels = [[0, 255, 0, 255], [0, 255, 255, 255]];
    let sum = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    let [plain, metal] = halves(&skinned(painted(metal, 1, texels))).map(sum);
    assert!(plain > metal + 30, "金属でない {plain}・金属 {metal}");
}

/// まわりの映り込みの絵。向きの割合（横は真ん中が奥・縦は上から）が `lit` に当たる所だけ、明るさ 1 の白。
fn surround(lit: impl Fn(f32, f32) -> bool) -> Vec<u8> {
    // RGB9E5 の 1（仮数 256・指数 16 の 3 色）。
    const ONE: u32 = 256 | 256 << 9 | 256 << 18 | 16 << 27;
    let mut body = Vec::new();
    for level in 0..SURROUND_LEVELS {
        let [width, height] = SURROUND.map(|n| n >> level);
        for y in 0..height {
            for x in 0..width {
                let at = [(x, width), (y, height)].map(|(n, of)| (n as f32 + 0.5) / of as f32);
                let texel = if lit(at[0], at[1]) { ONE } else { 0 };
                body.extend(texel.to_le_bytes());
            }
        }
    }
    body
}

#[test]
fn 磨いた金属には_向きのとおりに_まわりが映る() {
    let mirror = Material {
        metallic: 1.0,
        roughness: 0.0,
        ..PAPER
    };
    let sum = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b);
    // 目を向いた面には、目の後ろ（図の手前。絵の横の両端）が映り、奥は映らない。
    let face = |lit: fn(f32, f32) -> bool| {
        halves(&skinned_in(
            (mirror.clone(), Vec::new()),
            Some(surround(lit)),
        ))
        .map(sum)
    };
    let front = face(|x, _| (x - 0.5).abs() > 0.25);
    let back = face(|x, _| (x - 0.5).abs() < 0.25);
    assert!(front[0] > back[0] + 60, "手前 {front:?}・奥 {back:?}");
    // 絵の横の継ぎ目（図の手前のちょうど真ん中）に、筋が出ない。
    assert!(front[0].abs_diff(front[1]) <= 6, "{front:?}");
    // 面を右へ 45 度傾けると右の、左へ傾けると左のまわりが映る（絵の横は、真ん中の右が図の右）。
    let texels = [[37, 128, 218, 255], [218, 128, 218, 255]];
    let bumped = painted(mirror.clone(), 2, texels);
    let [left, right] = halves(&skinned_in(bumped, Some(surround(|x, _| x > 0.5)))).map(sum);
    assert!(right > left + 60, "右だけ明るい: 左 {left}・右 {right}");
    // 上へ傾けると、上（絵の縦の始め）が映る。
    let up = painted(mirror, 2, [[128, 218, 218, 255]; 2]);
    let [sky, ground] = [surround(|_, y| y < 0.4), surround(|_, y| y > 0.6)]
        .map(|around| sum(halves(&skinned_in(up.clone(), Some(around)))[0]));
    assert!(sky > ground + 60, "上 {sky}・下 {ground}");
}

#[test]
fn 映り込みの絵が無ければ_まわりは一様に明るい() {
    let gray = Material {
        base: [0.5, 0.5, 0.5, 1.0],
        metallic: 0.5,
        roughness: 0.4,
        ..PAPER
    };
    let [none, _] = halves(&skinned((gray.clone(), Vec::new())));
    let white = surround(|_, _| true);
    let [white, _] = halves(&skinned_in((gray, Vec::new()), Some(white)));
    for (a, b) in none.into_iter().zip(white) {
        assert!(a.abs_diff(b) <= 2, "無い時 {none:?}・一様な白 {white:?}");
    }
}

#[test]
fn 置物は_時刻の姿で写り_面の向きも骨に付いて回る() {
    let bone = |rows: [[f32; 4]; 3], next: [[f32; 4]; 3], phase: f32| {
        let still = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        let mut model = cube();
        for vertex in &mut model.vertices {
            vertex.joints = [1, 0, 0, 0];
        }
        model.motion = Motion {
            bones: 2,
            frames: 2,
            length: 2.0,
            rows: [still, rows, still, next].concat(),
        };
        Scene {
            prop: Some(Prop {
                model: Arc::new(model),
                at: [0.0, -40.0, 0.0],
                size: 80.0,
                ink: ink(0.3),
                phase,
                turn: 0.0,
            }),
            ..Scene::default()
        }
    };
    let moved = |x: f32| {
        [
            [1.0, 0.0, 0.0, x],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]
    };
    let right = |phase| {
        let slide = bone(moved(0.0), moved(4.0), phase);
        draw(&slide, &CAMERA, 0.0).light([80.0, 0.0, 40.0], [0.0; 2])
    };
    // 始めは据えた所、4 分の 1 は 2 コマの真ん中（右へ 80）、半ばは右へ 160、終わりから始めへ混ざって戻る。
    let (start, middle, end, back) = (right(0.0), right(0.25), right(0.5), right(0.75));
    assert!(middle > start + 60, "右へ動かない: {start} → {middle}");
    assert!(middle > end + 60, "2 コマが混ざらない: {middle} → {end}");
    assert!(back > end + 60, "始めへ戻らない: {end} → {back}");
    // 90 度回しても立方体の形は同じ。面の向きも付いて回れば、手前の面の明るさは変わらない。
    let turned = [
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0, 0.0],
    ];
    let face = |rows| draw(&bone(rows, rows, 0.0), &CAMERA, 0.0).light([0.0, 0.0, 40.0], [0.0; 2]);
    assert!(face(turned).abs_diff(face(moved(0.0))) <= 6);
    // 奥行きを 0 につぶしても、数でない色は出ない（まわりへ広がらない）。
    let mut flat = moved(0.0);
    flat[2] = [0.0; 4];
    let far = |rows| draw(&bone(rows, rows, 0.0), &CAMERA, 0.0).light([200.0, 0.0, 0.0], [0.0; 2]);
    assert!(far(flat).abs_diff(far(moved(0.0))) <= 6);
}
