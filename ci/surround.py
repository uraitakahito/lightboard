#!/usr/bin/env python3
# 置物の映り込みの絵（crates/server/web-src/surround.bin）を、まわりを撮った絵から作る。
#   python3 ci/surround.py <studio_small_01_1k.hdr>
# 元は、Poly Haven の「Studio Small 01」（Greg Zaal。CC0。https://polyhaven.com/a/studio_small_01）の 1K の Radiance HDR
# （https://dl.polyhaven.org/file/ph-assets/HDRIs/hdr/1k/studio_small_01_1k.hdr。下の SHA256）。
# 出す物は、横 256 × 縦 128 から半分ずつ LEVELS 段の絵を、大きい順に並べた byte だけ（頭は無い）。どの段も、上から行ごとに、
# 横は方位（1 周）・縦は天頂から真下まで。1 画素は 4 byte で、GPU の形（RGB9E5。下位から赤 9・緑 9・青 9・指数 5 bit）のまま
# （little endian）なので、画面は解かずに GPU へ送る。
# 段ごとの粗さは 0・0.2・…・1。粗さの分だけ、GGX の山の形でぼかす（面の向き・目の向き・映る向きを同じと見る、よくある近似）。
# 粗さ 1 の段は、面の向きとの内積で重みを付けた平均に等しいので、つやでない面のまわりの光にも使う。
# 明るさは、粗さ 1 の段の平均が 1 になるように揃える（強さは shader が決める）。
# 要る物: Python 3（標準の物だけ）。10 秒ほどかかる。
import array
import hashlib
import math
import sys
from pathlib import Path

SHA256 = "a2d308672f077b0872686a439d76dc3ace91274380ae2e5f02c653c3ccbc8407"
WIDTH = 256
HEIGHT = 128
LEVELS = 6
SAMPLES = 512
# 裸の電球の強い光の限り（全体の平均の何倍か）。限らないと、ぼかした段に点のまだらが残る。
MOST = 60.0
OUT = Path(__file__).resolve().parent.parent / "crates/server/web-src/surround.bin"


def ng(message: str) -> None:
    print(f"NG: {message}", file=sys.stderr)
    sys.exit(1)


def read(data: bytes) -> tuple[int, int, list[array.array]]:
    """Radiance HDR（新しい RLE の行だけ）を、赤・緑・青の並びにする。"""
    head, at = data.split(b"\n\n", 1)[0], data.index(b"\n\n") + 2
    if not head.startswith(b"#?RADIANCE") or b"FORMAT=32-bit_rle_rgbe" not in head:
        ng("Radiance HDR でない")
    end = data.index(b"\n", at)
    _, height, _, width = data[at:end].split()
    width, height, at = int(width), int(height), end + 1
    planes = [array.array("f") for _ in range(3)]
    for _ in range(height):
        if data[at : at + 2] != b"\x02\x02" or data[at + 2] << 8 | data[at + 3] != width:
            ng("行の形が違う")
        at += 4
        parts = []
        for _ in range(4):
            row = bytearray()
            while len(row) < width:
                count = data[at]
                if count > 128:
                    row += data[at + 1 : at + 2] * (count - 128)
                    at += 2
                else:
                    row += data[at + 1 : at + 1 + count]
                    at += 1 + count
            parts.append(row)
        for plane, row in zip(planes, parts):
            plane.extend(math.ldexp(v, e - 136) if e else 0.0 for v, e in zip(row, parts[3]))
    return width, height, planes


def half(width: int, height: int, planes: list[array.array]) -> tuple[int, int, list[array.array]]:
    """半分に縮める（4 画素の平均）。"""
    out = []
    for p in planes:
        small = array.array("f")
        for y in range(0, height, 2):
            a, b = p[y * width : (y + 1) * width], p[(y + 1) * width : (y + 2) * width]
            small.extend((a[x] + a[x + 1] + b[x] + b[x + 1]) / 4 for x in range(0, width, 2))
        out.append(small)
    return width // 2, height // 2, out


def direction(x: float, y: float) -> tuple[float, float, float]:
    """絵の中の割合（横・縦）の向き。図の座標（右 +X・上 +Y・手前 +Z）で、横の真ん中が奥。"""
    turn, down = (x - 0.5) * math.tau, y * math.pi
    return math.sin(down) * math.sin(turn), math.cos(down), -math.sin(down) * math.cos(turn)


def lobe(rough: float, sizes: list[int]) -> list[tuple[float, float, float, int]]:
    """上（+Z）を向いた面の、映る向き（GGX の山に沿って選んだ SAMPLES 個）と、拾う絵の番号。重みは向きの Z。

    まばらに選んだ向きほど、広く縮めた絵から拾う（元の絵から拾うと、小さく強い光が点のまだらになる）。
    """
    a = rough * rough
    out = []
    for i in range(SAMPLES):
        turn = math.tau * ((i * 0.6180339887498949) % 1.0)
        v = (i + 0.5) / SAMPLES
        cos = math.sqrt((1 - v) / (1 + (a * a - 1) * v))
        sin = math.sqrt(1 - cos * cos)
        # 目が面の真上に在る時に、半分の向きで映る向き。
        z = 2 * cos * cos - 1
        if z <= 0:
            continue
        # この向き 1 つが受け持つ広さ（選ぶ割合の逆数）と、同じ広さの画素を持つ絵の横の数。
        ratio = (a / (cos * cos * (a * a - 1) + 1)) ** 2 / (4 * math.pi)
        across = math.sqrt(8 * math.pi * SAMPLES * ratio)
        at = next((k for k, size in enumerate(sizes) if size <= across), len(sizes) - 1)
        out.append((2 * cos * sin * math.cos(turn), 2 * cos * sin * math.sin(turn), z, at))
    return out


def blur(sources, width: int, height: int, rough: float) -> list[array.array]:
    rays = lobe(rough, [source[0] for source in sources])
    total = sum(ray[2] for ray in rays)
    out = [array.array("f") for _ in range(3)]
    for y in range(height):
        for x in range(width):
            nx, ny, nz = direction((x + 0.5) / width, (y + 0.5) / height)
            # 面の向きに直角な 2 つの向き。
            flat = math.hypot(nx, nz)
            tx, tz = nz / flat, -nx / flat
            bx, by, bz = ny * tz, nz * tx - nx * tz, -ny * tx
            r = g = b = 0.0
            for u, v, z, k in rays:
                w, h, (red, green, blue) = sources[k]
                dx = tx * u + bx * v + nx * z
                dy = by * v + ny * z
                dz = tz * u + bz * v + nz * z
                # まわりの 4 画素を、近さで混ぜて拾う（横はつながり、縦は端で止まる）。
                across = (math.atan2(dx, -dz) / math.tau + 0.5) * w - 0.5
                down = math.acos(max(-1.0, min(1.0, dy))) / math.pi * h - 0.5
                left, top = math.floor(across), math.floor(down)
                fx, fy = across - left, down - top
                for row, part in ((max(top, 0), 1 - fy), (min(top + 1, h - 1), fy)):
                    for column, share in ((left % w, 1 - fx), ((left + 1) % w, fx)):
                        i, weight = row * w + column, part * share * z
                        r += red[i] * weight
                        g += green[i] * weight
                        b += blue[i] * weight
            for plane, v in zip(out, (r, g, b)):
                plane.append(v / total)
    return out


def mean(width: int, height: int, planes: list[array.array]) -> float:
    """向きの広さで重みを付けた、明るさの平均。"""
    total = weight = 0.0
    for y in range(height):
        size = math.sin((y + 0.5) / height * math.pi)
        for x in range(width):
            i = y * width + x
            total += size * (0.2126 * planes[0][i] + 0.7152 * planes[1][i] + 0.0722 * planes[2][i])
            weight += size
    return total / weight


def pack(color: tuple[float, float, float]) -> bytes:
    """RGB9E5 の 4 byte。"""
    most = max(color)
    if most <= 0:
        return bytes(4)
    exponent = max(-16, math.floor(math.log2(most))) + 1
    if round(most / 2.0 ** (exponent - 9)) == 512:
        exponent += 1
    r, g, b = (round(v / 2.0 ** (exponent - 9)) for v in color)
    return (r | g << 9 | b << 18 | exponent + 15 << 27).to_bytes(4, "little")


def main() -> None:
    if len(sys.argv) != 2:
        ng("使い方: python3 ci/surround.py <studio_small_01_1k.hdr>")
    data = Path(sys.argv[1]).read_bytes()
    if hashlib.sha256(data).hexdigest() != SHA256:
        ng("元の絵が違う（SHA-256 が合わない）")
    width, height, planes = read(data)
    limit = MOST * mean(width, height, planes)
    planes = [array.array("f", (min(v, limit) for v in p)) for p in planes]
    sources = [(width, height, planes)]
    while sources[-1][0] > 8:
        sources.append(half(*sources[-1]))
    levels = [next(s[2] for s in sources if s[0] == WIDTH)]
    for level in range(1, LEVELS):
        rough = level / (LEVELS - 1)
        levels.append(blur(sources, WIDTH >> level, HEIGHT >> level, rough))
    last = LEVELS - 1
    scale = 1 / mean(WIDTH >> last, HEIGHT >> last, levels[last])
    out = b"".join(pack(tuple(v * scale for v in c)) for planes in levels for c in zip(*planes))
    OUT.write_bytes(out)
    print(f"ok: {OUT.name} {len(out)} byte（明るさを {scale:.4f} 倍して揃えた）")


main()
