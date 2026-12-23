// 描いた絵の明るい所を滲ませ、明るさをまとめて、画面の枠へ写す。

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(0) var smooth_: sampler;
@group(0) @binding(1) var from_: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;

@vertex
fn full_vs(@builtin(vertex_index) v: u32) -> V {
    let at = vec2<f32>(f32((v << 1u) & 2u), f32(v & 2u));
    var out: V;
    out.pos = vec4<f32>(at * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(at.x, 1.0 - at.y);
    return out;
}

fn four(uv: vec2<f32>, reach: f32) -> vec3<f32> {
    let px = reach / vec2<f32>(textureDimensions(from_));
    return 0.25 * (textureSampleLevel(from_, smooth_, uv + px * vec2<f32>(-1.0, -1.0), 0.0).rgb
        + textureSampleLevel(from_, smooth_, uv + px * vec2<f32>(1.0, -1.0), 0.0).rgb
        + textureSampleLevel(from_, smooth_, uv + px * vec2<f32>(-1.0, 1.0), 0.0).rgb
        + textureSampleLevel(from_, smooth_, uv + px * vec2<f32>(1.0, 1.0), 0.0).rgb);
}

// 滲ませるのは、明るい所だけ。
@fragment
fn bright_fs(i: V) -> @location(0) vec4<f32> {
    let c = four(i.uv, 1.0);
    let top = max(max(c.r, c.g), c.b);
    return vec4<f32>(min(c * max(top - 0.25, 0.0) / max(top, 1e-4), vec3<f32>(8.0)), 1.0);
}

@fragment
fn down_fs(i: V) -> @location(0) vec4<f32> {
    return vec4<f32>(four(i.uv, 1.0), 1.0);
}

@fragment
fn up_fs(i: V) -> @location(0) vec4<f32> {
    let wide = four(i.uv, 1.0) + four(i.uv, 0.5);
    return vec4<f32>(wide * 0.5, 1.0);
}

fn finish(i: V) -> vec3<f32> {
    let away = length(i.uv - 0.5);
    // 地: ほぼ黒の青。真ん中が、わずかに明るい。
    let ground = mix(vec3<f32>(0.0022, 0.0034, 0.0075), vec3<f32>(0.0006, 0.0009, 0.0024), smoothstep(0.0, 0.8, away));
    let light = textureSampleLevel(from_, smooth_, i.uv, 0.0).rgb + textureSampleLevel(glow, smooth_, i.uv, 0.0).rgb * 0.22;
    return ground + 1.0 - exp(-light * 1.25);
}

fn gamma(c: vec3<f32>) -> vec3<f32> {
    let high = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, c * 12.92, c < vec3<f32>(0.0031308));
}

// 暗い地の濃淡に、段が見えないようにする細かい揺らぎ。
fn grain(at: vec2<f32>) -> f32 {
    return (fract(sin(dot(at, vec2<f32>(12.9898, 78.233))) * 43758.547) - 0.5) / 255.0;
}

// 写す先が gamma の形（egui の既定）の時。
@fragment
fn finish_gamma_fs(i: V) -> @location(0) vec4<f32> {
    return vec4<f32>(gamma(finish(i)) + grain(i.pos.xy), 1.0);
}

// 写す先が sRGB の形の時（GPU が gamma に戻す）。
@fragment
fn finish_linear_fs(i: V) -> @location(0) vec4<f32> {
    return vec4<f32>(finish(i), 1.0);
}
