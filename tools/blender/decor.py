"""Woven cloth, wood, the night behind the windows, and what lives in the background.

Everything is painted with numpy or built from a few faces. Random numbers come from `dice`, so that
changes here do not move anything else in an arena. The game moves objects by their names:
`fly_NUMBER_RADIUS` circles around its place (radius in decimetres), its children `wing_` beat, and
`pass_` dances past behind the windows.
"""
import math
import random

import bpy
import numpy as np
from mathutils import Matrix, Vector

import forge
from forge import clouds, mix, step, surface
from kit import build, join, place, plain, prop, scene

TAU = 2 * math.pi
dice = random.Random(57)

# Cloth ---------------------------------------------------------------------------------------


def soft(distance, edge=0.02):
    """1 inside of a shape, 0 outside, for a distance that is negative inside."""
    return step(edge, -edge, distance)


def segment(x, y, a, b, wide):
    """Distance to a line that tapers from `wide[0]` to `wide[1]`."""
    (ax, ay), (bx, by) = a, b
    dx, dy = bx - ax, by - ay
    t = np.clip(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy), 0, 1)
    return np.hypot(x - ax - dx * t, y - ay - dy * t) - (wide[0] + (wide[1] - wide[0]) * t)


def bat(x, y):
    a = np.abs(x)
    top = 0.12 + 0.75 * a * (1.05 - a) + 0.12 * np.maximum(0, a - 0.75)
    low = -0.12 - 0.34 * np.abs(np.sin(a * 1.5 * math.pi)) * (1.1 - a) + 0.45 * a * a
    wings = np.maximum(np.maximum(y - top, low - y), a - 1)
    body = np.hypot(x / 0.13, (y + 0.05) / 0.34) - 1
    ears = segment(a, y, (0.06, 0.24), (0.1, 0.46), (0.05, 0.0))
    return np.maximum(np.maximum(soft(wings), soft(body * 0.13)), soft(ears))


def crown(x, y):
    a = np.abs(x)
    out = soft(np.maximum(np.abs(y + 0.45) - 0.09, a - 0.78))
    for px, h in ((0, 0.62), (0.4, 0.36), (0.8, 0.12)):
        out = np.maximum(out, soft(segment(a, y, (px * 0.86, -0.36), (px * 1.1, h - 0.1), (0.15, 0.015))))
        out = np.maximum(out, soft(np.hypot(a - px * 1.1, y - h) - 0.075))
    return out


def talons(x, y):
    out = soft(np.hypot(x, (y - 0.5) / 0.8) - 0.24)
    for side in (-1, 0, 1):
        last = (side * 0.1, 0.4)
        for k in range(1, 9):
            t = k / 8
            point = (side * (0.1 + 0.75 * math.sin(t * 1.9)), 0.4 - 1.25 * t)
            out = np.maximum(out, soft(segment(x, y, last, point, (0.13 * (1.05 - t) + 0.015,) * 2)))
            last = point
    return out


def halo(x, y):
    r, a = np.hypot(x, y), np.arctan2(y, x)
    ring = soft(np.abs(r - 0.82) - 0.07) * (np.sin(a * 3 + 0.8) > -0.86)
    star = soft((r - 0.16 - 0.44 * np.abs(np.cos(a * 4)) ** 9) * 0.5)
    return np.maximum(ring, star)


def ship(x, y):
    hull = np.maximum(np.hypot(x / 0.95, (y - 0.12) / 0.75) - 1, y + 0.18 - 0.42 * x * x)
    sail = np.maximum(np.abs(x + 0.06 * np.cos(y * 4)) - 0.42, np.abs(y - 0.38) - 0.3)
    mast = segment(x, y, (0, -0.2), (0, 0.92), (0.035, 0.03))
    stripes = 1 - 0.8 * (np.abs((x * 3.4) % 1 - 0.5) < 0.16)
    return np.maximum(np.maximum(soft(hull * 0.6), soft(sail) * stripes), soft(mast))


def lattice(x, y, count):
    """A quiet pattern in the weave: diamonds with a flower in each. Repeats `count` times across."""
    u, v = x * count, y * count
    a, b = (u + v) % 1 - 0.5, (u - v) % 1 - 0.5
    lines = step(0.49, 0.5, np.maximum(np.abs(a), np.abs(b)) + 0.045)
    r, turn = np.hypot(a, b), np.arctan2(b, a)
    return np.maximum(lines, soft(r - 0.1 - 0.15 * np.abs(np.cos(turn * 2)), 0.03))


def woven(name, ground, thread, emblem=None, seed=1, wear=0.5, runner=False):
    """Cloth with a border and an emblem in metal thread, faded, stained and worn. 1 wide, 2 high."""
    h, w = 1024, 512
    v, u = np.meshgrid((np.arange(h) + 0.5) / h * 2, (np.arange(w) + 0.5) / w, indexing="ij")
    side = np.minimum(u, 1 - u)
    gold = np.maximum(soft(np.abs(side - 0.065) - 0.016, 0.004), soft(np.abs(side - 0.1) - 0.004, 0.003))
    # Teeth along the border.
    gold = np.maximum(gold, soft(np.maximum(np.abs((v * 10) % 1 - 0.5) * 0.1 - 0.03 + (side - 0.1) * 0.7, 0.1 - side), 0.004))
    if not runner:
        ends = np.minimum(v, 2 - v)
        gold = np.maximum(gold * (ends > 0.05), soft(np.abs(ends - 0.065) - 0.016, 0.004) * (side > 0.05))
    quiet = lattice(u, v, 5) * (side > 0.13)
    if emblem:
        places = (0.5, 1.5) if runner else (1.18,)
        for at in places:
            far = np.maximum(np.abs(u - 0.5), np.abs(v - at)) / 0.31
            mark = emblem((u - 0.5) / 0.29, (v - at) / 0.29)
            quiet = quiet * step(1.0, 1.12, far)
            gold = np.maximum(gold, mark * (far < 1.2))
    large, fine = clouds(h, 1.7, seed)[:, :w], clouds(h, 0.9, seed + 1)[:, :w]
    runs = clouds(h, 1.2, seed + 2, (1, 0.12))[:, :w]
    x, y = np.meshgrid(np.arange(w), np.arange(h))
    weave = 0.5 + 0.25 * np.sin(x * math.pi / 1.5) * np.sin(y * math.pi / 1.5) + 0.25 * fine
    old = np.clip(step(0.45, 0.9, 0.7 * large + 0.3 * runs) * wear * 1.5, 0, 1)
    # Thread comes off where the cloth is worn.
    gold = gold * step(0.95, 0.55, old + 0.35 * fine)
    ground, thread = np.asarray(ground), np.asarray(thread)
    body = ground * (0.62 + 0.45 * fine + 0.25 * runs)[..., None] * (1 + 0.55 * quiet)[..., None]
    faded = body.mean(-1, keepdims=True) * 0.55 + body * 0.3
    colour = mix(mix(body, faded, old * 0.8), thread * (0.7 + 0.5 * weave)[..., None], gold)
    return surface(name, colour, 0.22 * weave + 0.6 * gold + 0.12 * quiet + 0.25 * large,
                   np.clip(0.88 - 0.42 * gold - 0.12 * quiet, 0, 1), 0.75 * gold, 1.6)


def hang(obj, wide, low, high):
    """Fits the picture of a banner to a cloth that hangs in the plane y = 0."""
    layer = obj.data.uv_layers[0].data
    for loop in obj.data.loops:
        co = obj.data.vertices[loop.vertex_index].co
        layer[loop.index].uv = (co.x / wide + 0.5, (co.z - low) / (high - low))
    return obj


def runner(name, wide, start, end, mat):
    """A long carpet with folds. It lies flat where the fight takes place."""
    across, along = 28, int((end - start) * 9)
    verts = []
    for j in range(along + 1):
        y = start + (end - start) * j / along
        loose = min(1.0, max(0.0, (y - 2.2) / 1.6))
        for i in range(across + 1):
            t = i / across * 2 - 1
            fold = math.sin(y * 2.1 + t * 0.9) * math.sin(y * 0.73 + 1.0)
            z = 0.012 + loose * (0.026 * max(0.0, fold) ** 2 + 0.02 * abs(t) ** 6 * (0.5 + 0.5 * math.sin(y * 3.7 + 2 * t)))
            edge = loose * 0.05 * math.sin(y * 1.3 + (0 if t > 0 else 2)) * abs(t) ** 3
            verts.append((t * wide / 2 + edge, y, z))
    n = across + 1
    faces = [(j * n + i, j * n + i + 1, (j + 1) * n + i + 1, (j + 1) * n + i) for j in range(along) for i in range(across)]
    obj = build(name, verts, faces, mat, smooth=True)
    layer = obj.data.uv_layers[0].data
    for loop in obj.data.loops:
        k = loop.vertex_index
        layer[loop.index].uv = ((k % n) / across, verts[k][1] / (2 * wide))
    return obj


# Wood ----------------------------------------------------------------------------------------


def timber(name, tone, seed=5):
    """Old polished wood with its grain along `u`."""
    size = 1024
    grain, large, fine = clouds(size, 1.7, seed, (0.045, 1)), clouds(size, 1.8, seed + 1), clouds(size, 1.5, seed + 2, (0.05, 1))
    rings = 0.5 + 0.5 * np.sin((grain * 7 + large * 1.5) * TAU)
    split = step(0.8, 0.97, fine) * step(0.4, 0.7, large)
    colour = np.asarray(tone) * (0.45 + 0.5 * rings + 0.5 * fine)[..., None] * (1 - 0.75 * split)[..., None]
    return surface(name, colour, 0.3 * rings + 0.4 * fine - 0.8 * split, np.clip(0.36 + 0.2 * large + 0.3 * split, 0, 1), 0.0, 1.0)


def board(name, outline, low, high, mat):
    """An outline of (y, z), as thick as from x = `low` to `high`."""
    n = len(outline)
    verts = [(low, y, z) for y, z in outline] + [(high, y, z) for y, z in outline]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    return build(name, verts, faces, mat, tile=1.1)


def bar(size, mat, position, turn=(0, 0, 0)):
    from kit import bevel, prism
    x, y, z = size[0] / 2, size[1] / 2, size[2]
    return place(bevel(prism("bar", [(-x, -y), (x, -y), (x, y), (-x, y)], 0, z, mat, tile=1.1), 0.008), position, turn)


def pew(wood, gold, length=2.6):
    """A bench with a panelled back and carved ends. Its back is on the side of the viewer."""
    half = length / 2
    parts = [bar((length, 0.44, 0.05), wood, (0, 0.02, 0.44)), bar((length, 0.05, 0.1), wood, (0, 0.2, 0.34)),
             bar((length, 0.09, 0.07), wood, (0, -0.27, 1.0)), bar((length, 0.05, 0.1), wood, (0, -0.24, 0.42)),
             bar((length, 0.024, 0.5), wood, (0, -0.24, 0.51))]
    count = 5
    for k in range(count + 1):
        x = -half + 0.05 + (length - 0.1) * k / count
        parts.append(bar((0.07, 0.05, 0.5), wood, (x, -0.245, 0.51)))
        if k < count:
            # A pointed arch in every panel.
            c, w = x + (length - 0.1) / count / 2, (length - 0.1) / count / 2 - 0.06
            line = [(c - w, -0.262, 0.56), (c - w, -0.262, 0.78), (c - w * 0.6, -0.262, 0.89), (c, -0.262, 0.96), (c + w * 0.6, -0.262, 0.89), (c + w, -0.262, 0.78), (c + w, -0.262, 0.56)]
            parts.append(forge.rod("tracery", [Vector(p) for p in line], [0.013] * 7, wood, sides=5))
    end = [(-0.32, 0), (0.28, 0), (0.28, 0.06), (0.22, 0.1), (0.25, 0.4), (0.27, 0.56), (0.2, 0.64), (0.02, 0.68), (-0.1, 0.8), (-0.14, 1.02),
           (-0.12, 1.12), (-0.18, 1.18), (-0.16, 1.25), (-0.23, 1.38), (-0.3, 1.25), (-0.28, 1.18), (-0.34, 1.12), (-0.32, 0.9), (-0.31, 0.1), (-0.34, 0.06)]
    for side in (-1, 1):
        parts.append(board("end", end, side * half - 0.035, side * half + 0.035, wood))
        for z in (0.12, 0.62):
            parts.append(bar((0.085, 0.4, 0.018), gold, (side * half, -0.04, z)))
    return join(parts, "pew")


# The night behind the windows ------------------------------------------------------------------


def panorama(name="Night", width=1536, height=768):
    """A dead garden under the moon, with a ruined palace behind it."""
    v, u = np.meshgrid((np.arange(height) + 0.5) / height, (np.arange(width) + 0.5) / height, indexing="ij")
    large, fine = clouds(width, 1.75, 201)[:height], clouds(width, 1.2, 202, (0.35, 1))[:height]
    veil = step(0.35, 0.85, 0.7 * large + 0.3 * fine)
    moon = np.array([1.62, 0.72])
    far = np.hypot(u - moon[0], v - moon[1])
    glow = np.exp(-far * 3.2) * 0.8 + np.exp(-far * 11) * 0.7
    sky = np.array([0.035, 0.032, 0.085]) + np.array([0.13, 0.11, 0.25]) * (np.exp(-((v - 0.24) / 0.3) ** 2) * 1.5)[..., None]
    sky = sky + np.array([0.3, 0.28, 0.48]) * (glow * (0.35 + 0.75 * veil))[..., None] + np.array([0.05, 0.045, 0.09]) * veil[..., None]
    craters = 0.78 + 0.3 * clouds(width, 1.5, 203)[:height]
    sky = mix(sky, np.array([1.0, 0.95, 0.98]) * craters[..., None], step(0.082, 0.076, far) * (1 - 0.35 * veil))

    def ink(mask, tone, lift=0.0):
        nonlocal sky
        # Mist gathers near the ground.
        haze = np.exp(-np.maximum(v - 0.1, 0) * 7) * lift
        sky = mix(sky, np.asarray(tone) + np.array([0.11, 0.1, 0.19]) * haze[..., None], np.clip(mask, 0, 1))

    # The palace: a long wing, towers and broken roofs.
    ridge = np.full(width, 0.2)
    x = (np.arange(width) + 0.5) / height
    for at, wide, tall, roof in ((0.2, 0.05, 0.36, 0.1), (0.34, 0.13, 0.27, 0.05), (0.52, 0.035, 0.46, 0.14), (0.72, 0.17, 0.25, 0.04), (0.98, 0.05, 0.4, 0.12),
                                 (1.2, 0.12, 0.26, 0.05), (1.42, 0.03, 0.36, 0.13), (1.78, 0.045, 0.42, 0.12)):
        near = np.abs(x - at) / wide
        ridge = np.maximum(ridge, np.where(near < 1, tall + roof * (1 - near) * (wide < 0.06) + 0.012 * ((x * 60) % 1 > 0.5) * (wide > 0.06), 0))
    ridge -= 0.03 * np.maximum(0, clouds(width, 1.0, 204)[0] - 0.55)
    ink(step(0.002, -0.002, v - ridge), (0.03, 0.028, 0.06), 0.9)
    rng = np.random.default_rng(9)
    for _ in range(26):
        a, b = rng.uniform(0.1, 1.9), rng.uniform(0.17, 0.4)
        if b < ridge[min(width - 1, int(a * height))] - 0.03:
            lit = np.maximum(np.abs(u - a) - 0.0035, np.abs(v - b) - 0.008)
            sky = mix(sky, np.array([0.85, 0.5, 0.2]) * rng.uniform(0.4, 1.0), step(0.002, 0, lit))
    # Hills of hedges.
    hill = 0.15 + 0.035 * np.sin(x * 7) + 0.03 * clouds(width, 1.3, 205)[0]
    ink(step(0.004, -0.004, v - hill), (0.016, 0.016, 0.034), 0.6)

    def limb(x0, y0, angle, length, wide):
        if length < 0.012:
            return
        x1, y1 = x0 + math.cos(angle) * length, y0 + math.sin(angle) * length
        pad = wide + 0.004
        i0, i1 = (int(np.clip((q) * height, 0, width - 1)) for q in (min(x0, x1) - pad, max(x0, x1) + pad))
        j0, j1 = (int(np.clip((q) * height, 0, height - 1)) for q in (min(y0, y1) - pad, max(y0, y1) + pad))
        if i1 > i0 and j1 > j0:
            part = np.s_[j0:j1 + 1, i0:i1 + 1]
            d = segment(u[part], v[part], (x0, y0), (x1, y1), (wide, wide * 0.72))
            wood[part] = np.maximum(wood[part], step(0.0012, -0.0012, d))
        for _ in range(rng.integers(2, 4)):
            limb(x1, y1, angle + rng.uniform(-0.75, 0.75), length * rng.uniform(0.6, 0.86), wide * rng.uniform(0.5, 0.72))

    wood = np.zeros((height, width))
    for at, tall, wide in ((0.08, 0.2, 0.017), (0.62, 0.17, 0.013), (1.12, 0.15, 0.011), (1.36, 0.22, 0.018), (1.95, 0.19, 0.015)):
        limb(at, 0.03, math.pi / 2 + rng.uniform(-0.1, 0.1), tall, wide)
    ink(wood, (0.008, 0.008, 0.018), 0.35)
    # A fence of iron lances, and mist in front of it.
    fence = np.minimum(np.abs((u * 34) % 1 - 0.5) / 34 - 0.0018, np.abs(v - 0.1) - 0.003)
    ink(step(0.001, -0.001, np.maximum(fence, v - 0.128 - 0.006 * np.cos(u * 34 * TAU))), (0.006, 0.006, 0.014))
    mist = np.exp(-(v / 0.13) ** 2) * (0.35 + 0.6 * fine)
    sky = sky + np.array([0.13, 0.12, 0.23]) * mist[..., None]
    # Rain has left its dirt on the glass.
    dirt = 0.72 + 0.28 * clouds(width, 1.1, 206, (1, 0.12))[:height]
    return surface(name, np.zeros((height, width, 3)) + 0.004, None, 0.35, 0.0, 1.0, sky * dirt[..., None], 3.6)


def view(name, wide, low, high, y, night, start=0.0, end=1.0):
    """The panorama in the plane y, from u = `start` to `end`."""
    obj = build(name, [(-wide / 2, y, low), (wide / 2, y, low), (wide / 2, y, high), (-wide / 2, y, high)], [(0, 1, 2, 3)], night)
    for loop, uv in zip(obj.data.uv_layers[0].data, ((start, 0), (end, 0), (end, 1), (start, 1))):
        loop.uv = uv
    return obj


def ghosts(count, position, height):
    """Couples who still dance outside. Black shapes, made from the statue."""
    black = plain("Shade", (0.002, 0.002, 0.005), 0, 1)
    pair = prop("dancers", height, (0, 0, 0))
    pair.data.materials.clear()
    pair.data.materials.append(black)
    for poly in pair.data.polygons:
        poly.material_index = 0
    slim = pair.modifiers.new("slim", "DECIMATE")
    slim.ratio = min(1.0, 5000 / len(pair.data.polygons))
    with bpy.context.temp_override(object=pair, active_object=pair, selected_objects=[pair]):
        bpy.ops.object.modifier_apply(modifier="slim")
    pair.data.transform(pair.matrix_world)
    pair.matrix_world = Matrix.Identity(4)
    # Without the base of the statue.
    import bmesh
    shape = bmesh.new()
    shape.from_mesh(pair.data)
    bmesh.ops.bisect_plane(shape, geom=[*shape.verts, *shape.edges, *shape.faces], plane_co=(0, 0, height * 0.17), plane_no=(0, 0, 1), clear_inner=True)
    shape.to_mesh(pair.data)
    shape.free()
    for k in range(count):
        twin = pair.copy()
        twin.name = f"pass_couple_{k}"
        scene.collection.objects.link(twin)
        twin.location = position
    bpy.data.objects.remove(pair)


# What flies ------------------------------------------------------------------------------------

# Outlines of the right wing: (outwards, forwards) in half wing spans.
WINGS = {
    "raven": [(0, 0.16), (0.3, 0.25), (0.62, 0.2), (0.96, 0.05), (1.0, -0.04), (0.84, -0.02), (0.93, -0.16), (0.76, -0.1), (0.8, -0.26), (0.62, -0.17), (0.6, -0.31), (0.44, -0.24), (0.2, -0.3), (0, -0.26)],
    "bat": [(0, 0.12), (0.24, 0.26), (0.42, 0.34), (0.7, 0.27), (1.0, 0.02), (0.82, 0.0), (0.72, -0.26), (0.55, -0.12), (0.4, -0.36), (0.25, -0.16), (0.1, -0.3), (0, -0.16)],
}


def flyer(number, kind, position, radius, span, mat):
    """An animal that looks along +Y and circles around `position`."""
    half = span / 2
    length = 0.62 if kind == "raven" else 0.36
    rings = []
    for t, r in ((0.52, 0.004), (0.42, 0.03), (0.34, 0.062), (0.24, 0.05), (0.05, 0.085), (-0.18, 0.075), (-0.34, 0.03)):
        rings.append([Vector((math.cos(TAU * k / 8) * r * span, t * length * span, math.sin(TAU * k / 8) * r * span)) for k in range(8)])
    body = forge.skin("body", rings, mat, smooth=True)
    tail = [(-0.05, -0.3), (0.05, -0.3), (0.11, -0.56), (0, -0.6), (-0.11, -0.56)] if kind == "raven" else [(-0.03, -0.25), (0.03, -0.25), (0, -0.4)]
    parts = [body, build("tail", [(x * span, y * length * span * 1.1, 0) for x, y in tail], [tuple(range(len(tail)))], mat)]
    if kind == "bat":
        parts += [build("ear", [(s * 0.02 * span, 0.13 * span, 0.03 * span), (s * 0.06 * span, 0.12 * span, 0.03 * span), (s * 0.05 * span, 0.13 * span, 0.1 * span)], [(0, 1, 2)], mat) for s in (-1, 1)]
    whole = join(parts, f"fly_{number}_{int(radius * 10)}")
    whole.location = position
    outline = WINGS[kind]
    for side, name in ((1, "r"), (-1, "l")):
        # A ridge along the arm lets light and shadow play on the wing.
        verts = [(side * x * half, y * half, 0.03 * half * math.sin(x * math.pi)) for x, y in outline]
        faces = [tuple(range(len(verts)))[::side]]
        wing = build(f"wing_{name}_{number}", verts, faces, mat)
        wing.parent = whole
    return whole


def flock(kind, spots, mat, first=0):
    """`spots` are (x, y, z, radius, span)."""
    for k, (x, y, z, radius, span) in enumerate(spots):
        flyer(first + k, kind, (x, y, z), radius, span, mat)


def wisps(spots, colour, power=9.0, first=50):
    """Small lights that wander."""
    light = plain("Wisp", (0, 0, 0), 0, 1, colour, power)
    for k, (x, y, z, radius, size) in enumerate(spots):
        rings = [[Vector((math.cos(TAU * i / 8) * r * size, t * size, math.sin(TAU * i / 8) * r * size)) for i in range(8)]
                 for t, r in ((1.0, 0.1), (0.7, 0.72), (0.2, 0.95), (-0.5, 0.65), (-1.6, 0.25), (-2.8, 0.02))]
        obj = forge.skin("wisp", rings, light, smooth=True)
        obj.name = f"fly_{first + k}_{int(radius * 10)}"
        obj.location = (x, y, z)


# Far towers -----------------------------------------------------------------------------------


def tower(static, stone, glow, position, height, width, spire=1.0):
    """A far tower: eight sides, buttresses, battlements, turrets and rows of narrow windows."""
    from kit import lathe
    eight = lambda r, z: [Vector((r * math.cos(TAU * (k + 0.5) / 8), r * math.sin(TAU * (k + 0.5) / 8), z)) for k in range(8)]
    levels = [(1.12, 0), (1.06, 0.1), (1.0, 0.12)]
    for z in (0.36, 0.62, 0.84):
        r = 1.0 - 0.1 * z
        levels += [(r, z), (r + 0.06, z + 0.006), (r + 0.06, z + 0.014), (r - 0.02, z + 0.022)]
    levels += [(0.9, 0.93), (1.14, 0.975), (1.14, 1.0), (1.02, 1.0), (1.02, 0.985)]
    parts = [forge.skin("body", [eight(r * width, z * height) for r, z in levels], stone, tile=3.0)]
    for k in range(8):
        a = TAU * (k + 0.5) / 8
        out = Vector((math.cos(a), math.sin(a), 0))
        # A buttress at every corner, a merlon on every side.
        for low, high, deep in ((0, 0.4, 0.2), (0.4, 0.72, 0.12)):
            parts.append(place(block_of(width * deep * 2, width * 0.15, (high - low) * height, stone), out * width * 0.96 + Vector((0, 0, low * height)), (0, 0, a)))
        for shift in (-0.2, 0.2):
            b = TAU * k / 8 + shift
            parts.append(place(block_of(width * 0.12, width * 0.24, height * 0.035, stone), Vector((math.cos(b), math.sin(b), 0)) * width * 1.03 + Vector((0, 0, height)), (0, 0, TAU * k / 8)))
        if k % 2 == 0:
            tip = height * dice.uniform(0.16, 0.26) * spire
            turret = [(0.0, -height * 0.1), (width * 0.1, -height * 0.07), (width * 0.19, -height * 0.02), (width * 0.19, height * 0.07), (width * 0.24, height * 0.075), (width * 0.1, height * 0.075 + tip * 0.4), (0.0, height * 0.075 + tip)]
            parts.append(place(lathe("turret", turret, stone, steps=8), out * width * 1.08 + Vector((0, 0, height * 0.96))))
    roof = [(width * 0.95, height), (width * 0.98, height * 1.01), (width * 0.6, height * (1.01 + 0.17 * spire)), (width * 0.3, height * (1.01 + 0.4 * spire)), (width * 0.05, height * (1.01 + 0.68 * spire)), (0.0, height * (1.01 + 0.74 * spire))]
    parts.append(lathe("spire", roof, stone, steps=8))
    # Few windows are lit, floor by floor. Three sides can be seen.
    floors = max(3, int(height / 2.2))
    for floor in range(floors):
        z = height * (0.16 + 0.76 * floor / floors)
        for side in (-1, 0, 1):
            for shift in ((-0.13, 0.13) if side == 0 else (0,)):
                if dice.random() > 0.3:
                    continue
                a = -math.pi / 2 + side * TAU / 8
                face = (1.0 - 0.1 * z / height) * width * math.cos(TAU / 16) + 0.05
                w, h = width * 0.035, width * 0.15
                shape = [(-w, 0), (w, 0), (w, h), (w * 0.6, h + w), (0, h + w * 1.7), (-w * 0.6, h + w), (-w, h)]
                lit = build("window", [(x + shift * width, -face, q) for x, q in shape], [tuple(range(7))], glow)
                parts.append(place(lit, (0, 0, z), (0, 0, a + math.pi / 2)))
    static.append(place(join(parts, "tower"), position, (0, 0, dice.uniform(-0.1, 0.1))))


def block_of(x, y, z, mat):
    from kit import prism
    return prism("block", [(-x / 2, -y / 2), (x / 2, -y / 2), (x / 2, y / 2), (-x / 2, y / 2)], 0, z, mat, tile=3.0)


# Stone tracery and iron -----------------------------------------------------------------------


def blind_arcade(stone, x, y, z, count, wide, tall):
    """Pointed arches on slim shafts in front of a wall, with a small one inside of each and a trefoil above."""
    from kit import lathe
    parts = []
    pitch = wide / count

    def pointed(at, half, foot, rise, thick, depth):
        side = lambda s: [Vector((at + s * half * math.cos(t), depth, foot + rise * math.sin(t) ** 0.9)) for t in (k / 10 * math.pi / 2 for k in range(11))]
        line = side(-1) + side(1)[::-1][1:]
        return forge.rod("tracery", line, [thick] * len(line), stone, sides=6)

    for k in range(count + 1):
        at = x - wide / 2 + pitch * k
        shaft = [(0.1, 0), (0.12, 0.05), (0.085, 0.12), (0.055, 0.17), (0.055, tall * 0.56), (0.075, tall * 0.57), (0.06, tall * 0.59), (0.11, tall * 0.64), (0.12, tall * 0.665), (0.0, tall * 0.665)]
        parts.append(place(lathe("shaft", shaft, stone, steps=10), (at, y - 0.07, z)))
        if k == count:
            continue
        c = at + pitch / 2
        parts.append(pointed(c, pitch / 2, z + tall * 0.66, tall * 0.3, 0.06, y - 0.06))
        parts.append(pointed(c, pitch / 2 - 0.13, z + tall * 0.56, tall * 0.26, 0.035, y - 0.03))
        for n in range(3):
            a = math.pi / 2 + TAU * n / 3
            loop = [Vector((c + 0.09 * math.cos(a) + 0.075 * math.cos(TAU * i / 12), y - 0.03, z + tall * 0.87 + 0.09 * math.sin(a) + 0.075 * math.sin(TAU * i / 12))) for i in range(13)]
            parts.append(forge.rod("trefoil", loop, [0.02] * 13, stone, sides=5))
    for at, r in ((0, 0.09), (tall, 0.08), (tall + 0.12, 0.05)):
        parts.append(forge.rod("course", [Vector((x - wide / 2 - 0.1, y - 0.02, z + at)), Vector((x + wide / 2 + 0.1, y - 0.02, z + at))], [r, r], stone, sides=8))
    return parts


def gate_iron(gate, iron, half, levels, handle):
    """Iron bands with studs and two heavy rings on the wings of a gate. Follows its surface."""
    from kit import lathe
    bpy.context.view_layer.update()
    back = gate.matrix_world.inverted()

    def depth(x, z):
        start = back @ Vector((x, -30, z))
        hit, point, *_ = gate.ray_cast(start, (back.to_3x3() @ Vector((0, 1, 0))).normalized())
        return (gate.matrix_world @ point).y if hit else None

    parts = []
    for z in levels:
        for side in (-1, 1):
            xs = [side * (0.1 + (half - 0.1) * k / 14) for k in range(15)]
            ys = [depth(x, z) for x in xs]
            if None in ys:
                continue
            # The band lies on the boards and does not follow every groove.
            ys = [min(ys[max(0, k - 2):k + 3]) - 0.02 for k in range(15)]
            rings = []
            for k, (x, y) in enumerate(zip(xs, ys)):
                w = 0.15 * (1 - 0.35 * k / 14) + (0.09 if k in (2, 3) else 0)
                rings.append([Vector((x, y + 0.05, z - w)), Vector((x, y - 0.03, z - w)), Vector((x, y - 0.045, z)), Vector((x, y - 0.03, z + w)), Vector((x, y + 0.05, z + w))])
            parts.append(forge.skin("strap", rings if side > 0 else [r[::-1] for r in rings], iron, tile=1.2))
            for k in range(1, 15, 2):
                stud = lathe("stud", [(0.06, 0), (0.055, 0.025), (0.03, 0.05), (0.0, 0.06)], iron, steps=8)
                parts.append(place(stud, (xs[k], ys[k] - 0.035, z), (math.pi / 2, 0, 0)))
    for side in (-1, 1):
        x = side * 0.34
        y = min(d for d in (depth(x + dx, handle) for dx in (-0.1, 0, 0.1)) if d is not None) - 0.05
        parts.append(place(lathe("boss", [(0.2, 0), (0.2, 0.03), (0.13, 0.07), (0.07, 0.13), (0.0, 0.15)], iron, steps=16), (x, y + 0.03, handle), (math.pi / 2, 0, 0)))
        loop = [Vector((x + 0.24 * math.sin(TAU * i / 24), y - 0.1 + 0.03 * math.cos(TAU * i / 24), handle - 0.22 + 0.24 * math.cos(TAU * i / 24))) for i in range(25)]
        parts.append(forge.rod("ring", loop, [0.034 + 0.012 * math.sin(math.pi * i / 24) for i in range(25)], iron, sides=8))
    return join(parts, "gate_iron")


# Metal in the floor -----------------------------------------------------------------------------


def inlay(name, metal=(0.6, 0.4, 0.17), dirt=(0.07, 0.05, 0.035), amount=0.55, seed=301):
    """Old brass that many feet have rubbed: bright and scratched in some places, black in others."""
    size = 1024
    large, spots, lines = clouds(size, 1.9, seed), clouds(size, 1.6, seed + 1), clouds(size, 1.5, seed + 2, (0.05, 1))
    old = step(1.0 - amount, 1.3 - amount, 0.7 * large + 0.3 * spots)
    colour = mix(np.asarray(metal) * (0.8 + 0.3 * lines[..., None]), np.asarray(dirt) * (0.7 + 0.6 * spots[..., None]), old * 0.8)
    return surface(name, colour, 0.35 * large + 0.12 * lines, np.clip(0.28 + 0.12 * lines + 0.4 * old, 0, 1), 1 - 0.6 * old, 1.2)
