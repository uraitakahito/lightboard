// 描いた絵の明るい所を滲ませ、明るさをまとめて、画面の枠へ写す。図の上に板が在れば、板の所だけ、ぼかした絵を地の色と混ぜ、
// 明るさに限りを付ける（板の上の字が、後ろに何が来ても読めるように）。

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@group(0) @binding(0) var smooth_: sampler;
@group(0) @binding(1) var from_: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;

struct Cover {
    // 板の枠（描く先の画素。左上と右下）。
    rects: array<vec4<f32>, 8>,
    // 地の色（線形）と濃さ。
    ground: vec4<f32>,
    // 板の数・角の丸み（画素）・明るさの限り・下の限りなら 1。
    more: vec4<f32>,
};

// 絵の全体を縮めて戻したぼかし（3 段を足した物）と、板の枠。
@group(1) @binding(0) var frost: texture_2d<f32>;
@group(1) @binding(1) var<uniform> cover: Cover;

// 相対の明るさ（WCAG。線形の色で）。
const LUMA = vec3<f32>(0.2126, 0.7152, 0.0722);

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

// 画素 `px` が、どれかの板の中に在る割合（縁の 1 画素で滑らかに替わる）。
fn covered(px: vec2<f32>) -> f32 {
    var most = 0.0;
    let count = u32(cover.more.x);
    let round = cover.more.y;
    for (var k = 0u; k < 8u; k++) {
        if k >= count {
            break;
        }
        let r = cover.rects[k];
        let half = (r.zw - r.xy) * 0.5;
        let q = abs(px - (r.xy + half)) - half + vec2<f32>(round);
        let far = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - round;
        most = max(most, clamp(0.5 - far, 0.0, 1.0));
    }
    return most;
}

fn finish(i: V) -> vec3<f32> {
    let away = length(i.uv - 0.5);
    // 地: ほぼ黒の青。真ん中が、わずかに明るい。
    let ground = mix(vec3<f32>(0.0022, 0.0034, 0.0075), vec3<f32>(0.0006, 0.0009, 0.0024), smoothstep(0.0, 0.8, away));
    let glowed = textureSampleLevel(glow, smooth_, i.uv, 0.0).rgb * 0.22;
    let light = textureSampleLevel(from_, smooth_, i.uv, 0.0).rgb + glowed;
    let seen = ground + 1.0 - exp(-light * 1.25);
    let on = covered(i.uv * vec2<f32>(textureDimensions(from_)));
    if on <= 0.0 {
        return seen;
    }
    let soft = textureSampleLevel(frost, smooth_, i.uv, 0.0).rgb / 3.0 + glowed;
    var glass = mix(ground + 1.0 - exp(-soft * 1.25), cover.ground.rgb, cover.ground.a);
    let bright = dot(glass, LUMA);
    let limit = cover.more.z;
    if cover.more.w > 0.5 {
        // 明るい組: 白へ寄せて、限りより暗くしない。
        if bright < limit {
            glass = mix(glass, vec3<f32>(1.0), (limit - bright) / max(1.0 - bright, 1e-4));
        }
    } else if bright > limit {
        // 暗い組: 色合いは残して、限りより明るくしない。
        glass = glass * (limit / bright);
    }
    return mix(seen, glass, on);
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
