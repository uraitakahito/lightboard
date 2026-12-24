#!/usr/bin/env python3
# GitHub の印（白の Invertocat）を、画面が描く濃さの絵（crates/app/assets/github-mark.alpha）にする。
#   python3 ci/github-mark.py <GitHub_Invertocat_White.svg>
# 元は、GitHub が配る logo の zip（https://brand.github.com/GitHub_Logos.zip。下の ZIP_SHA256）の中の
# GitHub Logos/SVG/GitHub_Invertocat_White.svg（下の SVG_SHA256）。形は描き直さず、その path をそのまま塗る。
# 出す物は SIZE × SIZE の濃さ（0〜255、左上から行ごと）だけで、色は持たない（画面が白で描く）。印の縦横の比は変えず、
# 長い辺（横）を SIZE に合わせ、縦は真ん中に置く。1 画素を 8 × 8 の点で数えて塗る（縁を滑らかにするだけで、ぼかしは付けない）。
# SIZE は、画面の印 12 点を、いちばん高い倍率 3 で描く大きさ（描く時に縮める）。
# 印は GitHub の商標で、lightboard の license は及ばない（NOTICE）。使い方は GitHub の logo の決まりに従う。
# 要る物: Python 3（標準の物だけ）。
import hashlib
import re
import sys
from pathlib import Path

ZIP_SHA256 = "05273b4e3255e68c82fabe1343c42fc4f8233c38f67a785422959f6d2c47bbcf"
SVG_SHA256 = "ccd84c89b1056345608fc3489357f8acc7397e49a3cdc2d418b6c8016911d47b"
SIZE = 36
SAMPLES = 8
OUT = Path(__file__).resolve().parent.parent / "crates/app/assets/github-mark.alpha"


def ng(message: str) -> None:
    print(f"NG: {message}", file=sys.stderr)
    sys.exit(1)


def polygons(d: str) -> list[list[tuple[float, float]]]:
    """path の字（M・L・C・Z の絶対の命令だけ）を、折れ線の輪にする。曲線は 32 に割る。"""
    tokens = re.findall(r"[MLCZ]|-?\d*\.?\d+(?:e-?\d+)?", d)
    rings: list[list[tuple[float, float]]] = []
    ring: list[tuple[float, float]] = []
    at = (0.0, 0.0)
    i = 0
    command = ""

    def number() -> float:
        nonlocal i
        value = float(tokens[i])
        i += 1
        return value

    while i < len(tokens):
        if tokens[i] in "MLCZ":
            command = tokens[i]
            i += 1
        if command == "M":
            if ring:
                rings.append(ring)
            at = (number(), number())
            ring = [at]
            command = "L"
        elif command == "L":
            at = (number(), number())
            ring.append(at)
        elif command == "C":
            c1 = (number(), number())
            c2 = (number(), number())
            end = (number(), number())
            for n in range(1, 33):
                t = n / 32
                s = 1 - t
                x = s**3 * at[0] + 3 * s * s * t * c1[0] + 3 * s * t * t * c2[0] + t**3 * end[0]
                y = s**3 * at[1] + 3 * s * s * t * c1[1] + 3 * s * t * t * c2[1] + t**3 * end[1]
                ring.append((x, y))
            at = end
        elif command == "Z":
            if ring:
                rings.append(ring)
            ring = []
        else:
            ng(f"読めない path の命令: {tokens[i]}")
    if ring:
        rings.append(ring)
    return rings


def winding(rings: list[list[tuple[float, float]]], x: float, y: float) -> int:
    """点 (x, y) のまわりの巻き数（0 でなければ中）。"""
    total = 0
    for ring in rings:
        for (x0, y0), (x1, y1) in zip(ring, ring[1:] + ring[:1]):
            if y0 <= y < y1 or y1 <= y < y0:
                cross = x0 + (y - y0) / (y1 - y0) * (x1 - x0)
                if cross > x:
                    total += 1 if y1 > y0 else -1
    return total


def main() -> None:
    if len(sys.argv) != 2:
        ng("使い方: python3 ci/github-mark.py <GitHub_Invertocat_White.svg>")
    svg = Path(sys.argv[1]).read_bytes()
    got = hashlib.sha256(svg).hexdigest()
    if got != SVG_SHA256:
        ng(f"元の SVG の digest が違う（{got}）。GitHub の配る zip の物か、版が替わっていないかを見る")
    text = svg.decode()
    box = re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', text)
    paths = re.findall(r'<path d="([^"]+)" fill="white"', text)
    if not box or len(paths) != 1:
        ng("SVG の形が思っていた物と違う（viewBox と、白の path 1 つ）")
    width, height = float(box.group(1)), float(box.group(2))
    rings = polygons(paths[0])
    scale = SIZE / max(width, height)
    top = (SIZE - height * scale) / 2
    left = (SIZE - width * scale) / 2
    alpha = bytearray()
    for py in range(SIZE):
        for px in range(SIZE):
            inside = 0
            for sy in range(SAMPLES):
                for sx in range(SAMPLES):
                    x = (px + (sx + 0.5) / SAMPLES - left) / scale
                    y = (py + (sy + 0.5) / SAMPLES - top) / scale
                    inside += winding(rings, x, y) != 0
            alpha.append(round(255 * inside / SAMPLES**2))
    OUT.write_bytes(bytes(alpha))
    print(f"書いた: {OUT}（{SIZE}×{SIZE}・sha256 {hashlib.sha256(alpha).hexdigest()}）")


main()
