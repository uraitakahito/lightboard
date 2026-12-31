#!/usr/bin/env python3
# 置物の色の仕上げ（crates/app/src/scene/scene.wgsl の agx）の係数を、Blender の AgX の値に合わせて決める。
#   R=/Applications/Blender.app/Contents/Resources/5.3
#   "$R"/python/bin/python3.13 ci/agx.py "$R"/datafiles/colormanagement/config.ocio
# 答えは、Blender に付く OpenColorIO が出す、画面 sRGB・見え AgX の値。それに「行列 → log2 → 6 次の式 → 行列」を、差の 2 乗が
# いちばん小さくなるように合わせる（Blender が使う 3D の表は 2.7 MB あり、画面に配るには大きい）。出た係数を scene.wgsl に写す。
# Blender の AgX が替わったら流し直し、tests/scene.rs の Blender の値も取り直す。
# 要る物: numpy と PyOpenColorIO（どちらも Blender の Python に入っている）。数秒で終わる。
import sys

import numpy as np
import PyOpenColorIO as ocio

LOW, HIGH = -12.47393, 4.026069
rng = np.random.default_rng(1)
config = ocio.Config.CreateFromFile(sys.argv[1])
view = ocio.DisplayViewTransform(src="Linear Rec.709", display="sRGB", view="AgX")
processor = config.getProcessor(view).getDefaultCPUProcessor()


def blender(colors):
    out = np.ascontiguousarray(colors, dtype=np.float32).copy()
    processor.applyRGB(out)
    return out


def samples(count):
    """黒・暗い色・明るさ 2^-8〜2^4 の色。鮮やかさはまちまち。"""
    kind = rng.uniform(0, 1, (count, 1))
    dark = 2.0 ** rng.uniform(-16, -8, (count, 1))
    usual = 2.0 ** rng.uniform(-8, 4, (count, 1))
    level = np.where(kind < 0.03, 0, np.where(kind < 0.27, dark, usual))
    hue = rng.uniform(0, 1, (count, 3))
    hue /= hue.max(1, keepdims=True)
    deep = rng.uniform(0, 1, (count, 1))
    return level * (1 - deep + deep * hue)


def agx(q, colors):
    into, out, k = q[:9].reshape(3, 3), q[9:18].reshape(3, 3), q[18:]
    light = np.log2(np.maximum(colors @ into, 2.0**LOW))
    t = np.clip((light - LOW) / (HIGH - LOW), 0, 1)
    return np.clip(np.polyval(k[::-1], t) @ out, 0, 1)


def off(q, colors, wanted):
    return (agx(q, colors) - wanted).ravel()


# 始めの値: よく使われる AgX の近似（行列と、6 次の式）。
rec2020 = np.array([[0.6274, 0.0691, 0.0164], [0.3293, 0.9195, 0.0880], [0.0433, 0.0113, 0.8956]])
inset = np.array([[0.8566, 0.1373, 0.1119], [0.0951, 0.7612, 0.0768], [0.0483, 0.1014, 0.8113]])
into = rec2020 @ inset
out = np.linalg.inv(into) * 0.6 + np.eye(3) * 0.4
k = [-0.00232, 0.1191, 0.4298, -6.868, 31.96, -40.14, 15.5]
q = np.concatenate([into.ravel(), out.ravel(), k])
colors = samples(6000)
wanted = blender(colors)
rest = off(q, colors, wanted)
damp = 1e-3
# Levenberg–Marquardt。
for _ in range(300):
    slope = np.empty((rest.size, q.size))
    for i in range(q.size):
        step = np.zeros(q.size)
        step[i] = 1e-6 * max(1, abs(q[i]))
        slope[:, i] = (off(q + step, colors, wanted) - rest) / step[i]
    square, down = slope.T @ slope, slope.T @ rest
    before = rest @ rest
    for _ in range(12):
        to = q - np.linalg.solve(square + damp * np.diag(np.diag(square) + 1e-9), down)
        after = off(to, colors, wanted)
        if after @ after < before:
            q, rest, damp = to, after, max(damp / 3, 1e-12)
            break
        damp *= 4
    if before - rest @ rest < 1e-9 * before:
        break

fresh = samples(20000)
gap = np.abs(agx(q, fresh) - blender(fresh)) * 255
np.set_printoptions(precision=6, suppress=True)
print("行列 1（縦の列ごと）", q[:9].reshape(3, 3), sep="\n")
print("行列 2（縦の列ごと）", q[9:18].reshape(3, 3), sep="\n")
print("式の係数（0 次から）", q[18:], sep="\n")
print(f"別の色 20000 での差（255 段）: 2 乗の平均の根 {np.sqrt((gap**2).mean()):.2f}・いちばん大きい差 {gap.max():.1f}")
