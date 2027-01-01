// 図の物（床に寝た板・棒・立体・置物・札・粒）を、光の強さのまま自前の絵に描く。明るさのまとめと滲みは finish.wgsl。

struct U {
    clip: mat4x4<f32>,
    // 目の位置。w は時刻（秒）。
    eye: vec4<f32>,
    // 画面の右・上・手前の向き。右の w は、画面の点あたりの画素の数。上の w は、1 を越える明るさを描ける絵なら 1。
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // 絵の幅と高さ（画素）・奥行き 1 の所の長さ 1 の画素の数・描く手前の限り。
    size: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

fn linear(c: vec3<f32>) -> vec3<f32> {
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, c / 12.92, c < vec3<f32>(0.04045));
}

fn depth(at: vec3<f32>) -> f32 {
    return dot(u.eye.xyz - at, u.back.xyz);
}

// Rust の grow と同じ。
fn grow(at: vec3<f32>) -> f32 {
    return clamp(depth(at) / 700.0, 1.0, 2.5);
}

fn corner(v: u32) -> vec2<f32> {
    return vec2<f32>(f32(v & 1u), f32(v >> 1u)) * 2.0 - 1.0;
}

// ---- 床に寝た板 ----

struct Patch {
    @builtin(position) pos: vec4<f32>,
    // 板の中の位置（図の長さ。真ん中が 0）。
    @location(0) at: vec2<f32>,
    @location(1) ink: vec4<f32>,
    // 絵の番号・値・半分の広さ。
    @location(2) kind: vec3<f32>,
};

@vertex
fn patch_vs(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>, @location(1) kind: vec2<f32>,
            @location(2) color: vec4<f32>, @location(3) power: f32) -> Patch {
    // 立体の影は、立体と一緒に大きくなる（立体は遠いほど大きく描く。grow）。段の板の影は大きくしない。
    let r = select(at.w, at.w * grow(at.xyz), kind.x > 1.5 && kind.y > 0.5);
    let c = corner(v) * r;
    var out: Patch;
    out.pos = u.clip * vec4<f32>(at.x + c.x, at.y, at.z + c.y, 1.0);
    out.at = c;
    out.ink = vec4<f32>(linear(color.rgb) * power, color.a);
    out.kind = vec3<f32>(kind, r);
    return out;
}

@fragment
fn patch_fs(i: Patch) -> @location(0) vec4<f32> {
    // 真ん中からの離れ（縁が 1）。
    let d = length(i.at) / max(i.kind.z, 1e-4);
    // 格子の升の座標と、1 画素あたりの升の数。微分は、揃った流れの中でしか呼べないので、絵で分ける前に求める。
    let cell = i.at / max(i.kind.y, 1.0);
    let px = max(fwidth(cell), vec2<f32>(1e-4));
    var out = vec4<f32>(0.0);
    switch (i32(i.kind.x + 0.5)) {
        case 0: {
            // 線からの離れ（画素）。線は 1 画素ほどの太さ。
            let off = abs(fract(cell - 0.5) - 0.5) / px;
            let line = 1.0 - min(min(off.x, off.y), 1.0);
            // 升が画面で小さい遠くは、線を薄くしてちらつきを抑える。
            let fine = 1.0 - smoothstep(0.12, 0.35, max(px.x, px.y));
            let edge = 1.0 - smoothstep(0.45, 1.0, d);
            let a = (0.35 + 0.65 * line * fine) * edge * i.ink.a;
            // 光を足すだけ（下を隠さない）。
            out = vec4<f32>(i.ink.rgb * a, 0.0);
        }
        case 1: {
            let a = (1.0 - smoothstep(0.86, 1.0, d)) * i.ink.a;
            out = vec4<f32>(i.ink.rgb * a, a * 0.5);
        }
        default: {
            out = vec4<f32>(0.0, 0.0, 0.0, (1.0 - smoothstep(0.25, 1.0, d)) * i.ink.a);
        }
    }
    return out;
}

// ---- 棒 ----

struct Beam {
    @builtin(position) pos: vec4<f32>,
    // 芯からの離れと、棒の半分の太さ（画素）・始まりからの長さ・破線の 1 節。
    @location(0) shape: vec4<f32>,
    @location(1) ink: vec4<f32>,
};

@vertex
fn beam_vs(@builtin(vertex_index) v: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>,
           @location(2) color: vec4<f32>, @location(3) power: f32) -> Beam {
    var out: Beam;
    let near = u.size.w;
    let da = depth(a.xyz);
    let db = depth(b.xyz);
    if (max(da, db) < near) {
        out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        return out;
    }
    // 目の後ろへ抜ける分は、手前で切る。
    let ta = select(0.0, (near - da) / (db - da), da < near);
    let tb = select(1.0, (near - da) / (db - da), db < near);
    let p = u.clip * vec4<f32>(mix(a.xyz, b.xyz, ta), 1.0);
    let q = u.clip * vec4<f32>(mix(a.xyz, b.xyz, tb), 1.0);
    let half_size = u.size.xy * 0.5;
    let line = (q.xy / q.w - p.xy / p.w) * half_size;
    let long = length(line);
    let dir = select(vec2<f32>(1.0, 0.0), line / max(long, 1e-4), long > 1e-3);
    let c = corner(v);
    var at = select(p, q, c.x > 0.0);
    // 細い棒は、太さの代わりに濃さを落とす（遠くでちらつかない）。線（半径が 1 に満たない棒）は、寄っても太らせない。
    let r = min(a.w * u.size.z / at.w, select(60.0, 1.2, a.w < 1.0) * u.right.w);
    let wide = max(r, 0.7);
    let reach = wide + 1.0;
    // 短い棒も、点として見える長さにする。
    let stretch = max(1.2 - long, 0.0) * 0.5;
    let off = vec2<f32>(-dir.y, dir.x) * c.y * reach + dir * c.x * stretch;
    at = vec4<f32>(at.xy + off / half_size * at.w, at.zw);
    out.pos = at;
    out.shape = vec4<f32>(c.y * reach, wide, select(ta, tb, c.x > 0.0) * distance(a.xyz, b.xyz), b.w);
    // 目のすぐ前を横切る棒は、消していく。
    let away = smoothstep(near, near + 60.0, at.w);
    out.ink = vec4<f32>(linear(color.rgb) * power, color.a * min(r / 0.7, 1.0) * away);
    return out;
}

@fragment
fn beam_fs(i: Beam) -> @location(0) vec4<f32> {
    if (i.shape.w > 0.0 && fract(i.shape.z / i.shape.w) > 0.6) {
        discard;
    }
    let far = abs(i.shape.x);
    let cover = clamp(i.shape.y + 0.5 - far, 0.0, 1.0);
    let across = min(far / max(i.shape.y, 0.7), 1.0);
    // 管の丸み: 芯が明るく、縁が暗い。
    let lit = 0.45 + 0.75 * sqrt(1.0 - across * across);
    let a = i.ink.a * cover;
    // 重なりは、隠すより光を足す方に寄せる（描く順で見え方が変わりにくい）。
    return vec4<f32>(i.ink.rgb * lit * a, a * 0.6);
}

// ---- 立体 ----

struct Solid {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) ink: vec3<f32>,
};

@vertex
fn solid_vs(@location(0) corner: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) at: vec4<f32>,
            @location(3) color: vec4<f32>, @location(4) power: f32) -> Solid {
    // 形は、どこから見ても同じ向きを目に見せる。
    let p = corner * at.w * grow(at.xyz);
    var out: Solid;
    out.pos = u.clip * vec4<f32>(at.xyz + u.right.xyz * p.x + u.up.xyz * p.y + u.back.xyz * p.z, 1.0);
    out.normal = normal;
    out.ink = linear(color.rgb) * power * color.a;
    return out;
}

// 面の向き `n`（目の場: 画面の右・上・手前）の明るさ。光は、画面の左上の手前から当たる。
fn shade(n: vec3<f32>) -> f32 {
    let lit = max(dot(n, normalize(vec3<f32>(-0.45, 0.75, 0.55))), 0.0);
    // 縁の照り返し。
    let rim = pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0);
    return 0.22 + 0.95 * lit + 0.5 * rim;
}

@fragment
fn solid_fs(i: Solid) -> @location(0) vec4<f32> {
    return vec4<f32>(i.ink * shade(normalize(i.normal)), 1.0);
}

// ---- 置物（読んだモデル） ----

struct Skin {
    base: vec4<f32>,
    // 光る色と、切り抜きの境（0 なら切り抜かない）。
    glow: vec4<f32>,
    // 金属・粗さ・凹凸の強さ・材質が無ければ 1。
    more: vec4<f32>,
};
@group(1) @binding(0) var<uniform> skin: Skin;
@group(1) @binding(1) var base_map: texture_2d<f32>;
@group(1) @binding(2) var base_read: sampler;
// 緑が粗さ、青が金属。
@group(1) @binding(3) var rough_map: texture_2d<f32>;
@group(1) @binding(4) var rough_read: sampler;
@group(1) @binding(5) var bump_map: texture_2d<f32>;
@group(1) @binding(6) var bump_read: sampler;
@group(1) @binding(7) var glow_map: texture_2d<f32>;
@group(1) @binding(8) var glow_read: sampler;
// まわりの映り込み（図の座標の向きごとの明るさ。段は粗さ 0・0.2・…・1。無い時は一様な白）。
@group(1) @binding(9) var around_map: texture_2d<f32>;
@group(1) @binding(10) var around_read: sampler;
// 骨ごとの姿の表（横は骨ごとに 3 画素で行列の 3 行、縦は 1 回りを等しく刻んだコマ）。
@group(1) @binding(11) var poses: texture_2d<f32>;

struct Posed {
    @builtin(position) pos: vec4<f32>,
    // 面の向きと、目への向き（目の場: 画面の右・上・手前。目への向きの長さは、目までの距離）。
    @location(0) normal: vec3<f32>,
    @location(1) toward: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // 材質の無い形の色。
    @location(3) ink: vec3<f32>,
};

// 図の向きを、目の場（画面の右・上・手前）へ写す。
fn seen(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(v, u.right.xyz), dot(v, u.up.xyz), dot(v, u.back.xyz));
}

@vertex
fn model_vs(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(6) uv: vec2<f32>,
            @location(7) joints: vec4<u32>, @location(8) weights: vec4<f32>, @location(2) at: vec4<f32>, @location(3) pivot: vec4<f32>, @location(4) color: vec4<f32>,
            @location(5) power: f32, @location(9) turn: vec2<f32>) -> Posed {
    // 動きの割合に当たる 2 コマを混ぜた、骨の行列の 3 行。
    let count = textureDimensions(poses).y;
    let phase = fract(pivot.w) * f32(count);
    let now = min(u32(phase), count - 1u);
    let next = (now + 1u) % count;
    var rows = array<vec4<f32>, 3>();
    for (var k = 0u; k < 4u; k++) {
        if (weights[k] > 0.0) {
            for (var r = 0u; r < 3u; r++) {
                let from_ = textureLoad(poses, vec2<u32>(joints[k] * 3u + r, now), 0);
                let to = textureLoad(poses, vec2<u32>(joints[k] * 3u + r, next), 0);
                rows[r] += weights[k] * mix(from_, to, fract(phase));
            }
        }
    }
    let p = vec4<f32>(position, 1.0);
    let posed = vec3<f32>(dot(rows[0], p), dot(rows[1], p), dot(rows[2], p));
    // 面の向きには余因子の行列を掛ける。鏡に写す骨では、正負を戻す。
    let side = cross(rows[1].xyz, rows[2].xyz);
    let turned = vec3<f32>(dot(side, normal), dot(cross(rows[2].xyz, rows[0].xyz), normal),
        dot(cross(rows[0].xyz, rows[1].xyz), normal)) * select(1.0, -1.0, dot(rows[0].xyz, side) < 0.0);
    // 縦の軸のまわりに回して（turn は cos と sin。モデルの +z を (sin, cos) の向きへ）、図の座標に据える（立体と違い、遠くでも
    // 大きくしない）。
    let local = posed - pivot.xyz;
    let world = at.xyz + vec3<f32>(turn.x * local.x + turn.y * local.z, local.y, -turn.y * local.x + turn.x * local.z) * at.w;
    var out: Posed;
    out.pos = u.clip * vec4<f32>(world, 1.0);
    // 光は立体と同じく目の場で当てる。
    // 潰れた骨（伸び縮みが 0）では、向きが決まらないので、元の向きのまま。
    let bent = select(normal, normalize(turned), dot(turned, turned) > 1e-20);
    out.normal = seen(vec3<f32>(turn.x * bent.x + turn.y * bent.z, bent.y, -turn.y * bent.x + turn.x * bent.z));
    out.toward = seen(u.eye.xyz - world);
    out.uv = uv;
    out.ink = linear(color.rgb) * power * color.a;
    return out;
}

// 凹凸の絵の向き `bump` を、面の向き `n` のまわりに写す。絵の横と縦の向きは、隣の画素との差から求める（接線を file から
// 読まない）。`across`・`down` は、目の場の位置の、画面の横と縦の差。`du`・`dv` は、絵の座標の差。
fn bumped(n: vec3<f32>, bump: vec3<f32>, across: vec3<f32>, down: vec3<f32>, du: vec2<f32>, dv: vec2<f32>) -> vec3<f32> {
    let a = cross(down, n);
    let b = cross(n, across);
    // 画面の縦の差は、GPU の種類（WebGPU と WebGL）で正負が逆になる。面との向きで揃える。
    let turn = select(-1.0, 1.0, dot(cross(across, down), n) > 0.0);
    let t = (a * du.x + b * dv.x) * turn;
    // 絵の座標は下が +、凹凸の絵は上が + なので、縦は返す。
    let v = -(a * du.y + b * dv.y) * turn;
    let long = max(dot(t, t), dot(v, v));
    let mapped = (t * bump.x + v * bump.y) * inverseSqrt(max(long, 1e-30)) + n * bump.z;
    // 絵の座標が動かない所（向きが決まらない）では、面の向きのまま。
    return select(n, normalize(mapped), long > 1e-24 && dot(mapped, mapped) > 1e-12);
}

@fragment
fn model_fs(i: Posed, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // 絵を読むのと、隣との差を取るのは、枝分かれより先（枝の中では、隣の画素が同じ所を通るとは限らない）。
    let painted = textureSample(base_map, base_read, i.uv);
    let rough_metal = textureSample(rough_map, rough_read, i.uv);
    let bump = textureSample(bump_map, bump_read, i.uv).xyz * 2.0 - 1.0;
    let glow = textureSample(glow_map, glow_read, i.uv);
    let across = -dpdx(i.toward);
    let down = -dpdy(i.toward);
    let du = dpdx(i.uv);
    let dv = dpdy(i.uv);

    // 裏から見える面（閉じていない形）は、向きを返して照らす。長さの無い向きは、目を向いた面とする。
    let facing = select(-1.0, 1.0, front);
    let side = i.normal * facing;
    var n = select(vec3<f32>(0.0, 0.0, 1.0), normalize(side), dot(side, side) > 1e-12);
    // 材質の無い形は、立体と同じ照らし方の 1 色。
    if (skin.more.w > 0.5) {
        return vec4<f32>(i.ink * shade(n), 1.0);
    }
    let alpha = painted.a * skin.base.a;
    if (alpha < skin.glow.w) {
        discard;
    }
    if (skin.more.z != 0.0) {
        // 裏では、凹凸も面と一緒に返す。
        n = bumped(n, vec3<f32>(bump.xy * skin.more.z * facing, bump.z), across, down, du, dv);
    }
    // 切り抜く色の絵は、濃さを掛けた色で置いてある。ほかの色の絵の濃さは 1（scene/skin.rs）。
    let base = skin.base.rgb * painted.rgb / max(painted.a, 1e-3);
    let metal = skin.more.x * rough_metal.b;
    let rough = max(skin.more.y * rough_metal.g, 0.08);
    let light = skin.glow.rgb * glow.rgb;
    let seen = lit(n, normalize(i.toward), base, metal, rough) + light;
    // 1 を越える明るさを描けない絵では、まとめの逆が切れて色が変わるので、そのまま出す。
    return vec4<f32>(select(seen, shown(agx(seen)), u.up.w > 0.5), 1.0);
}

// Blender の既定の色の仕上げ（AgX）。線形の明るさから、画面の明るさ（線形）へ。係数は ci/agx.py が、Blender の値に合わせて
// 決めた物（差は 255 段の 1〜2。濃い原色では 30 ほどになる）。
fn agx(c: vec3<f32>) -> vec3<f32> {
    let into = mat3x3<f32>(
        0.790926, 0.089851, 0.039846,
        0.24651, 0.894321, 0.135014,
        0.055867, 0.120786, 0.924354,
    );
    let out = mat3x3<f32>(
        2.952568, -0.215952, -0.103615,
        -0.599276, 2.496633, -0.343542,
        -0.127583, -0.061168, 2.671066,
    );
    let low = -12.47393;
    let light = log2(max(into * c, vec3<f32>(1.7578e-4)));
    let t = clamp((light - low) / (4.026069 - low), vec3<f32>(0.0), vec3<f32>(1.0));
    let k = (((((16.265996 * t - 39.777088) * t + 26.649736) * t + 3.366054) * t - 8.754407) * t + 3.046344) * t - 0.330857;
    return linear(clamp(out * k, vec3<f32>(0.0), vec3<f32>(1.0)));
}

// 画面の明るさ `c` に見える、絵に描く明るさ（finish.wgsl の 1 − exp(−1.25 x) の逆）。上の限りの手前で切る。明るい所は、ほかの
// 光る物と同じく滲む。
fn shown(c: vec3<f32>) -> vec3<f32> {
    return -log(1.0 - min(c, vec3<f32>(0.98))) / 1.25;
}

// まわりの光の強さ。
const AROUND: f32 = 1.2;

// 目の場の向き `v` に見える、まわりの明るさ。並びは ci/surround.py の direction と同じ（横の真ん中が奥、上が天頂）。
fn around(v: vec3<f32>, rough: f32) -> vec3<f32> {
    let to = u.right.xyz * v.x + u.up.xyz * v.y + u.back.xyz * v.z;
    let turn = select(atan2(to.x, -to.z) / 6.2831853, 0.0, abs(to.x) + abs(to.z) < 1e-6);
    let at = vec2<f32>(turn + 0.5, acos(clamp(to.y, -1.0, 1.0)) / 3.1415927);
    // 光の点が小さく鋭い時に、明るさに限りを付ける（下の gloss と同じ訳）。
    return min(textureSampleLevel(around_map, around_read, at, rough * 5.0).rgb, vec3<f32>(8.0));
}

// 金属と粗さの材質の明るさ（目の場）。光の向きと強さは shade と同じ。つやは glTF の決まる式（GGX・Smith・Schlick）。
fn lit(n: vec3<f32>, v: vec3<f32>, base: vec3<f32>, metal: f32, rough: f32) -> vec3<f32> {
    let l = normalize(vec3<f32>(-0.45, 0.75, 0.55));
    let h = normalize(l + v);
    let nl = max(dot(n, l), 0.0);
    let nv = max(dot(n, v), 1e-3);
    let nh = max(dot(n, h), 0.0);
    let diffuse = base * (1.0 - metal);
    let mirror = mix(vec3<f32>(0.04), base, metal);
    let a = rough * rough;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let spread = a2 / (d * d);
    let hidden = 0.5 / max(nl * sqrt(nv * nv * (1.0 - a2) + a2) + nv * sqrt(nl * nl * (1.0 - a2) + a2), 1e-4);
    let edge = mirror + (1.0 - mirror) * pow(1.0 - clamp(dot(v, h), 0.0, 1.0), 5.0);
    // 光の点が小さく鋭い時に、明るさに限りを付ける（1 画素だけの強い光が、滲みでちらつかない）。
    let gloss = min(spread * hidden * edge * nl, vec3<f32>(6.0));
    // まわりの光。つやの分は、粗さと見る角度で返る割合（B. Karis の近似の式）を掛ける。
    let r = rough * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let k = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let back = mirror * (r.z - 1.04 * k) + r.w + 1.04 * k;
    // つやで返った分は、中へ入らない。
    let room = diffuse * (1.0 - back) * around(n, 1.0) + back * around(reflect(-v, n), rough);
    return AROUND * room + 0.95 * (diffuse * (1.0 - edge) * nl + gloss);
}

// ---- 札 ----

struct Mark {
    @builtin(position) pos: vec4<f32>,
    // 札の中の位置（半径が 1）。
    @location(0) at: vec2<f32>,
    @location(1) ink: vec4<f32>,
    // 絵の番号・値・1 画素の長さ。
    @location(2) kind: vec3<f32>,
};

const REACH: f32 = 2.2;

@vertex
fn mark_vs(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>, @location(1) shift: vec2<f32>,
           @location(2) kind: vec2<f32>, @location(3) color: vec4<f32>, @location(4) power: f32) -> Mark {
    // 形に付く札（輪と点）は、形と一緒に大きくなる。
    let scale = select(1.0, grow(at.xyz), kind.x > 0.5 && kind.x < 3.5);
    let c = corner(v) * REACH;
    let p = (shift + c * at.w) * scale;
    let world = at.xyz + u.right.xyz * p.x + u.up.xyz * p.y;
    var out: Mark;
    out.pos = u.clip * vec4<f32>(world, 1.0);
    // 奥行きだけは、札の半径の分、手前に在る事にする（同じ所の形に隠れず、ほかの物の前には出ない）。
    let front = u.clip * vec4<f32>(world + u.back.xyz * at.w * scale, 1.0);
    out.pos.z = max(front.z / max(front.w, u.size.w), 0.0) * out.pos.w;
    out.at = c;
    out.ink = vec4<f32>(linear(color.rgb) * power, color.a);
    out.kind = vec3<f32>(kind, out.pos.w / max(u.size.z * at.w * scale, 1e-4));
    return out;
}

fn band(d: f32, width: f32, px: f32) -> f32 {
    return clamp((width - abs(d)) / px + 0.5, 0.0, 1.0);
}

fn stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, width: f32, px: f32) -> f32 {
    let t = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
    return band(distance(p, mix(a, b, t)), width, px);
}

@fragment
fn mark_fs(i: Mark) -> @location(0) vec4<f32> {
    let p = i.at;
    let d = length(p);
    let px = i.kind.z;
    let time = u.eye.w;
    var rgb = i.ink.rgb;
    var a = 0.0;
    // 地を隠す割合（0 なら、光を足すだけ）。
    var solid = 0.0;
    switch (i32(i.kind.x + 0.5)) {
        case 0: {
            a = pow(max(1.0 - d / REACH, 0.0), 3.0);
        }
        case 1: {
            let t = fract(time * 0.45 + i.kind.y);
            a = band(d - 1.0, 0.06, px) + band(d - 1.0 - t * 1.1, 0.05, px) * (1.0 - t) * (1.0 - t);
        }
        case 2: {
            let turn = atan2(p.y, p.x) / 6.2831853 + time * 0.05;
            let gap = select(0.0, 1.0, fract(turn * 4.0) < 0.72);
            a = band(d - 1.0, 0.09, px) * gap + band(d - 1.28, 0.04, px);
        }
        case 3: {
            let n = i.kind.y;
            let slot = clamp(round(p.x / 0.5 + (n - 1.0) * 0.5), 0.0, n - 1.0);
            let center = (slot - (n - 1.0) * 0.5) * 0.5;
            a = clamp((0.17 - distance(p, vec2<f32>(center, 0.0))) / px + 0.5, 0.0, 1.0);
        }
        case 4: {
            // 横を向いても、線 1 本の幅は残す。
            let turn = cos(time * 1.6 + i.kind.y);
            let q = vec2<f32>(p.x / max(abs(turn), 0.08), p.y);
            let r = length(q);
            solid = clamp((1.0 - r) / px + 0.5, 0.0, 1.0);
            let rim = band(r - 0.9, 0.1, px) + band(r - 0.72, 0.03, px);
            let s = distance(q, vec2<f32>(0.0, sign(q.y) * 0.17));
            let bowl = band(s - 0.17, 0.055, px) * select(1.0, 0.0, q.x * sign(q.y) > 0.06 && abs(q.y) < 0.28);
            let sign_ink = min(bowl + stroke(q, vec2<f32>(0.0, -0.46), vec2<f32>(0.0, 0.46), 0.035, px), 1.0);
            // 回る時に、照り返しが横切る。
            let shine = pow(max(1.0 - abs(q.x + q.y * 0.4 - turn * 2.0), 0.0), 3.0);
            rgb = rgb * (0.62 + 0.3 * min(rim, 1.0) + 0.9 * shine) * (1.0 - 0.72 * sign_ink);
            a = solid;
        }
        case 5: {
            let lit = max(sin(time * 3.0 + i.kind.y), 0.0);
            let q = abs(p) / max(lit, 0.05);
            a = max(1.0 - (sqrt(q.x) + sqrt(q.y)), 0.0) * 2.0 + max(1.0 - length(q) * 4.0, 0.0);
            a = min(a, 1.0) * lit;
        }
        default: {
            let q = abs(p);
            a = stroke(q, vec2<f32>(0.0, 0.0), vec2<f32>(0.7, 0.7), 0.16, px);
            solid = a;
        }
    }
    a = min(a, 1.0) * i.ink.a;
    if (a <= 0.001) {
        discard;
    }
    return vec4<f32>(rgb * a, solid * i.ink.a);
}

// ---- 流れる粒 ----

struct Spark {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) ink: vec4<f32>,
};

@vertex
fn spark_vs(@builtin(vertex_index) v: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>,
            @location(2) c: vec4<f32>, @location(3) color: vec4<f32>, @location(4) power: f32) -> Spark {
    let t = fract(u.eye.w * c.w + a.w);
    let s = 1.0 - t;
    let at = s * s * a.xyz + 2.0 * s * t * b.xyz + t * t * c.xyz;
    let k = corner(v);
    var out: Spark;
    out.pos = u.clip * vec4<f32>(at, 1.0);
    let r = clamp(b.w * grow(at) * u.size.z / max(out.pos.w, 0.01), 1.2, 9.0 * u.right.w);
    out.pos = vec4<f32>(out.pos.xy + k * r / (u.size.xy * 0.5) * out.pos.w, out.pos.zw);
    out.at = k;
    // 両端で、点の中から現れて点の中へ消える。
    let ends = smoothstep(0.0, 0.06, t) * smoothstep(0.0, 0.06, s);
    out.ink = vec4<f32>(linear(color.rgb) * power, color.a * ends);
    return out;
}

@fragment
fn spark_fs(i: Spark) -> @location(0) vec4<f32> {
    let a = pow(max(1.0 - length(i.at), 0.0), 1.5) * i.ink.a;
    return vec4<f32>(i.ink.rgb * a, 0.0);
}
