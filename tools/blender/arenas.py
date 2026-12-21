"""Builds one of the seven later arenas.

Usage: blender -b --factory-startup -P tools/blender/arenas.py -- NAME OUT.glb
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector, noise

sys.path.insert(0, str(Path(__file__).parent))
from clutter import dress
from kit import (CENTRE, ROOT, band, bevel, boulder, build, copy, export, join, lamp, lathe, place, plain, prism, prop,
                 scene, textured)

TAU = 2 * math.pi


def ring(radius, steps, start=0.0, end=TAU):
    return [(radius * math.cos(start + (end - start) * i / steps), radius * math.sin(start + (end - start) * i / steps))
            for i in range(steps)]


def box(name, size, mat, position=(0, 0, 0), turn=(0, 0, 0), edge=0.0, **extra):
    """A block standing on `position`."""
    x, y, z = size[0] / 2, size[1] / 2, size[2]
    obj = prism(name, [(-x, -y), (x, -y), (x, y), (-x, y)], 0, z, mat, **extra)
    if edge:
        bevel(obj, edge)
    return place(obj, position, turn)


def ground(name, mat, low, high, height, steps=(90, 60), tile=3.0):
    """A landscape: `height(x, y)` in metres."""
    verts, faces = [], []
    for j in range(steps[1] + 1):
        for i in range(steps[0] + 1):
            x = low[0] + (high[0] - low[0]) * i / steps[0]
            y = low[1] + (high[1] - low[1]) * j / steps[1]
            verts.append((x, y, height(x, y)))
    w = steps[0] + 1
    for j in range(steps[1]):
        for i in range(steps[0]):
            faces.append((j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i))
    return build(name, verts, faces, mat, smooth=True, tile=tile)


def tube(name, points, radii, mat, sides=8, **extra):
    """A tapering pipe along a line."""
    verts, faces = [], []
    for k, p in enumerate(points):
        d = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        a = d.cross(Vector((0.31, 0.95, 0.1))).normalized()
        b = d.cross(a)
        verts += [p + (a * math.cos(TAU * i / sides) + b * math.sin(TAU * i / sides)) * radii[k] for i in range(sides)]
    for k in range(len(points) - 1):
        for i in range(sides):
            j = (i + 1) % sides
            faces.append((k * sides + i, k * sides + j, (k + 1) * sides + j, (k + 1) * sides + i))
    faces.append(tuple(reversed(range(sides))))
    faces.append(tuple(range((len(points) - 1) * sides, len(points) * sides)))
    return build(name, verts, faces, mat, smooth=True, **extra)


def crystal(name, length, width, mat, sides=6):
    """A pointed, faceted crystal growing upwards."""
    verts = []
    spin = random.random()
    for r, z in ((width * 0.75, 0), (width, length * 0.18), (width * 0.82, length * 0.74)):
        verts += [(r * math.cos(TAU * (i + spin) / sides), r * math.sin(TAU * (i + spin) / sides), z + random.uniform(-0.05, 0.05) * length) for i in range(sides)]
    verts.append((width * random.uniform(-0.2, 0.2), 0, length))
    faces = [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i) for k in range(2) for i in range(sides)]
    faces += [(2 * sides + i, 2 * sides + (i + 1) % sides, 3 * sides) for i in range(sides)]
    return build(name, verts, faces, mat)


def cluster(name, position, size, mat, count=9, lean=0.6):
    parts = []
    for i in range(count):
        a = TAU * i / count + random.uniform(-0.3, 0.3)
        tilt = 0.08 if i == 0 else random.uniform(0.25, lean + 0.25)
        length = size * (1.0 if i == 0 else random.uniform(0.35, 0.8))
        part = crystal("crystal", length, length * random.uniform(0.1, 0.16), mat)
        off = Vector((math.cos(a), math.sin(a), 0)) * size * 0.14 * (i > 0)
        axis = Vector((-math.sin(a), math.cos(a), 0))
        part.matrix_world = Matrix.Translation(off + Vector((0, 0, -0.05 * size))) @ Matrix.Rotation(tilt, 4, axis)
        parts.append(part)
    return place(join(parts, name), position)


def crack(points_from, angle, length, width, mat, out, z=0.012, limit=11.0):
    points = [Vector(points_from)]
    while length > 0:
        step = random.uniform(0.18, 0.5)
        angle += random.uniform(-0.55, 0.55)
        points.append(points[-1] + Vector((math.cos(angle), math.sin(angle), 0)) * step)
        length -= step
        if random.random() < 0.14 and width > 0.014:
            crack(points[-1], angle + random.choice((-1, 1)) * random.uniform(0.5, 1.0), length * 0.5, width * 0.6, mat, out, z, limit)
        if (points[-1] - CENTRE).length > limit:
            break
    verts, faces = [], []
    for i, p in enumerate(points):
        d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        n = Vector((-d.y, d.x, 0)) * width * (1 - i / len(points)) * random.uniform(0.5, 1.2)
        verts += [p - n + Vector((0, 0, z)), p + n + Vector((0, 0, z))]
    for i in range(len(points) - 1):
        faces.append((2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1))
    out.append(build("crack", verts, faces, mat))


def arch(name, span, spring, rise, depth, width, mat, pointed=True, steps=14):
    """An arch with its feet at x = +-span / 2, from height `spring` up."""
    half = span / 2

    def curve(r):
        points = []
        for i in range(steps + 1):
            t = i / steps
            if pointed:
                side = -1 if t < 0.5 else 1
                u = t * 2 if t < 0.5 else (1 - t) * 2
                points.append((side * (half + r) * (1 - math.sin(u * math.pi / 2) ** 1.6), spring + (rise + r) * math.sin(u * math.pi / 2) ** 0.85))
            else:
                a = math.pi * (1 - t)
                points.append(((half + r) * math.cos(a), spring + (rise + r) * math.sin(a)))
        return points

    inner, outer = curve(0), curve(width)
    verts = [(x, y, z) for y in (-depth / 2, depth / 2) for line in (inner, outer) for x, z in line]
    n = steps + 1
    faces = []
    for i in range(steps):
        a, b, c, d = i, n + i, 2 * n + i, 3 * n + i
        faces += [(a, a + 1, b + 1, b), (c, d, d + 1, c + 1), (b, b + 1, d + 1, d), (a, c, c + 1, a + 1)]
    return build(name, verts, faces, mat, smooth=False)


def brazier(number, position, iron, coals, rim):
    parts = [lathe("stand", [(0.34, 0), (0.3, 0.06), (0.07, 0.16), (0.055, 0.8), (0.09, 0.86), (0.055, 0.92), (0.07, 1.16)], iron, steps=16),
             lathe("bowl", [(0.07, 1.14), (0.3, 1.2), (0.47, 1.4), (0.5, 1.46), (0.45, 1.45), (0.3, 1.33)], iron, steps=24),
             lathe("rim", [(0.5, 1.43), (0.53, 1.46), (0.5, 1.49), (0.46, 1.46)], rim, steps=24),
             lathe("coals", [(0.44, 1.38), (0.3, 1.43), (0.1, 1.45)], coals, steps=12)]
    place(join(parts, "brazier"), position)
    lamp(f"lamp_{number}", Vector(position) + Vector((0, 0, 1.6)))


def chain(name, points, mat, link=0.22, thick=0.035):
    """Links along a line of points."""
    length = sum((b - a).length for a, b in zip(points, points[1:]))
    count = max(2, int(length / (link * 1.35)))
    parts, walked, segment = [], 0.0, 0
    starts = [0.0]
    for a, b in zip(points, points[1:]):
        starts.append(starts[-1] + (b - a).length)
    for i in range(count):
        s = length * (i + 0.5) / count
        while segment < len(points) - 2 and starts[segment + 1] < s:
            segment += 1
        a, b = points[segment], points[segment + 1]
        d = (b - a).normalized()
        p = a + d * (s - starts[segment])
        bpy.ops.mesh.primitive_torus_add(major_segments=12, minor_segments=6, major_radius=link / 2, minor_radius=thick)
        torus = bpy.context.object
        verts = [Vector((v.co.x * 1.5, v.co.y * 0.85, v.co.z)) for v in torus.data.vertices]
        faces = [tuple(f.vertices) for f in torus.data.polygons]
        bpy.data.objects.remove(torus)
        part = build("link", verts, faces, mat, smooth=True)
        turn = d.to_track_quat("X", "Z").to_matrix().to_4x4()
        part.matrix_world = Matrix.Translation(p) @ turn @ Matrix.Rotation(math.pi / 2 * (i % 2), 4, "X")
        parts.append(part)
    return join(parts, name)


def candles(position, count, spread, wax, flame, static):
    for _ in range(count):
        a, d = random.uniform(0, TAU), random.uniform(0, spread)
        h, r = random.uniform(0.08, 0.34), random.uniform(0.022, 0.045)
        base = Vector(position) + Vector((math.cos(a) * d, math.sin(a) * d, 0))
        static.append(place(lathe("candle", [(r * 1.5, 0), (r, 0.015), (r * 0.96, h), (r * 0.6, h + 0.004)], wax, steps=10), base))
        static.append(place(lathe("flame", [(0.004, 0), (0.016, 0.025), (0.01, 0.06), (0.002, 0.1)], flame, steps=8), base + Vector((0, 0, h + 0.01))))


def slabs(mat, radii, centre=CENTRE, gap=0.012, drop=0.012, sag=False):
    """Rings of stone slabs around a round plate."""
    out = [place(bevel(prism("plate", ring(radii[0] - 0.02, 48), -0.5, 0, mat), 0.015), centre)]
    for number, (inner, outer) in enumerate(zip(radii, radii[1:])):
        count = max(6, int(TAU * (inner + outer) / 2 / 1.75))
        for i in range(count):
            start = TAU * (i + 0.5 * (number % 2)) / count
            end = start + TAU / count
            g = gap / inner
            angles = [start + g + (end - start - 2 * g) * k / 4 for k in range(5)]
            outline = [((inner + gap) * math.cos(a), (inner + gap) * math.sin(a)) for a in reversed(angles)]
            outline += [((outer - gap) * math.cos(a), (outer - gap) * math.sin(a)) for a in angles]
            slab = bevel(prism("slab", outline, -0.5, 0, mat), 0.014)
            slab.location.z = random.uniform(-drop, 0)
            out.append(place(slab, centre))
    return out


def sway(x, y, scale=0.2, seed=0.0):
    return noise.fractal(Vector((x * scale + seed, y * scale, seed)), 1.0, 2.0, 5)


def rise(y, start, end):
    t = min(1.0, max(0.0, (y - start) / (end - start)))
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------------------------------------


def helheim():
    """A frozen shore in front of the gate of the dead."""
    stone = textured("Stone", "monastery_stone_floor", (0.16, 0.2, 0.25), 0.8)
    rock = textured("Rock", "dark_rock", (0.42, 0.5, 0.62))
    snow = textured("Snow", "snow_02", (0.52, 0.62, 0.78), 0.9)
    iron = plain("Iron", (0.03, 0.035, 0.042), 0.9, 0.5)
    silver = plain("Silver", (0.32, 0.38, 0.44), 1.0, 0.35)
    ice = plain("Ice", (0.16, 0.34, 0.46), 0.0, 0.08, (0.05, 0.22, 0.4), 0.35)
    rune = plain("Rune", (0, 0, 0), 0, 1, (0.1, 0.62, 1.0), 6)
    static = slabs(stone, (1.4, 3.0, 4.7, 6.4))
    static += [band("inlay", r, w, silver, 0.004) for r, w in ((1.4, 0.07), (4.7, 0.08))]
    for i in range(7):
        crack((-1.2, 3.8, 0), TAU * i / 7, random.uniform(2.5, 6), 0.02, rune, static, limit=6.2)

    def drift(x, y):
        d = math.hypot(x, (y - 2) * 1.05)
        return -0.16 + 0.2 * rise(d, 5.2, 7.2) + rise(abs(x), 8, 20) * 2.6 + rise(y, 13, 40) * 4 + 0.35 * rise(d, 5.5, 9) * sway(x, y, 0.35, 2)

    static.append(ground("snow", snow, (-34, -9), (34, 46), drift, (150, 120)))
    # Standing stones with runes on both sides of the way.
    for i, (x, y, h) in enumerate([(-6.6, 5.6, 3.4), (6.7, 5.2, 3.0), (-8.0, 8.6, 4.4), (8.2, 8.4, 4.8), (-10.5, 4.0, 2.6), (10.6, 4.6, 3.3)]):
        shape = boulder("menhir", (0.62, 0.42, h / 2), rock, detail=4, seed=i * 2.3 + 1)
        place(shape, (x, y, h / 2 - 0.35), (random.uniform(-0.08, 0.08), random.uniform(-0.1, 0.1), -0.25 * (1 if x > 0 else -1)))
        static.append(shape)
        for k in range(4):
            z = 0.75 + k * 0.42 * h / 3.4
            # A stave and one or two twigs, pointing at the fight.
            for (dx, dz, tilt, length) in ((0, 0, 0, 0.3), (0.06, 0.06, 0.8, 0.15), (0.06 * (-1) ** k, -0.06, -0.8 * (-1) ** k, 0.15)):
                mark = prism("rune", [(-0.017, 0), (0.017, 0), (0.017, 0.02), (-0.017, 0.02)], -length / 2, length / 2, rune)
                static.append(place(mark, (x + dx - 0.02 * (1 if x > 0 else -1), y - 0.47, z + dz), (0, tilt, 0)))
        static.append(place(boulder("cap", (0.5, 0.36, 0.12), snow, detail=2, seed=i), (x, y, h - 0.42)))
    # Ice: spikes out of the snow and a frozen fall on both sides of the gate.
    for i in range(16):
        side = -1 if i % 2 else 1
        static.append(cluster("ice", (side * random.uniform(5.6, 13), random.uniform(6.0, 14), 0), random.uniform(0.6, 2.0), ice, count=6, lean=0.4))
    for side in (-1, 1):
        for i in range(26):
            x = side * random.uniform(6.4, 13)
            h = random.uniform(1.2, 4.2)
            static.append(place(crystal("icicle", h, 0.07 + h * 0.03, ice, sides=5), (x, 14.2 + random.uniform(-0.5, 0.5), 9.2 + random.uniform(-0.6, 0.6)), (math.pi, 0, 0)))
        cliff = boulder("cliff", (6.5, 4.0, 7.5), rock, detail=5, seed=side * 3.0 + 8)
        static.append(place(cliff, (side * 11.8, 17.5, 3.4)))
    for i, (x, y, s) in enumerate([(-24, 40, 15), (-6, 60, 22), (15, 52, 18), (34, 44, 14), (-42, 52, 20)]):
        static.append(place(boulder("mountain", (s, s * 0.7, s * 1.1), snow if i % 2 else rock, detail=5, seed=i + 20), (x, y, -2)))
    for number, (x, y) in enumerate(((-4.4, 4.9), (4.4, 4.9), (-3.4, 10.0), (3.4, 10.0))):
        brazier(number, (x, y, 0.03), iron, rune, silver)
    dress("helheim", static)
    join(static, "ground")
    prop("helgate", 7.6, (0, 13.2, -0.1))
    for i in range(12):
        a = random.uniform(0.2, math.pi - 0.2)
        shard = crystal(f"float_shard_{i}", random.uniform(0.3, 0.9), random.uniform(0.07, 0.16), ice)
        shard.location = CENTRE + Vector((math.cos(a) * 9, math.sin(a) * 9, random.uniform(2.5, 6.5)))
        shard.rotation_euler = (random.random() * 3, random.random() * 3, 0)


def cathedral():
    """The nave of the Lord, seen towards the altar."""
    stone = textured("Stone", "medieval_blocks_02", (0.16, 0.13, 0.14))
    floor = textured("Floor", "monastery_stone_floor", (0.15, 0.12, 0.13), 0.6)
    carpet = textured("Carpet", "velour_velvet", (0.36, 0.14, 0.12))
    wood = textured("Wood", "bark_brown_02", (0.16, 0.1, 0.08))
    gold = plain("Gold", (0.45, 0.28, 0.1), 1.0, 0.38)
    iron = plain("Iron", (0.035, 0.03, 0.032), 0.9, 0.5)
    wax = plain("Wax", (0.62, 0.52, 0.38), 0, 0.5)
    flame = plain("Flame", (0, 0, 0), 0, 1, (1.0, 0.42, 0.1), 16)
    lead = plain("Lead", (0.02, 0.02, 0.022), 0.6, 0.6)
    panes = [plain(f"Glass{i}", (0, 0, 0), 0, 0.2, c, s) for i, (c, s) in enumerate((((1.0, 0.04, 0.03), 5.0), ((1.0, 0.24, 0.05), 5.0), ((0.5, 0.02, 0.1), 4.0), ((0.9, 0.55, 0.25), 4.0)))]
    static = []
    for i in range(-9, 10):
        for j in range(-4, 13):
            static.append(box("slab", (1.46, 1.46, 0.4), floor, (i * 1.5 + 0.75 * (j % 2), j * 1.5, -0.4 + random.uniform(-0.012, 0)), edge=0.014))
    static.append(box("carpet", (2.8, 18, 0.012), carpet, (0, 8, 0.001)))
    for side in (-1, 1):
        static.append(box("hem", (0.1, 18, 0.016), gold, (side * 1.32, 8, 0.001)))
    # Piers with shafts, arcades and the ribs of the vault.
    rows = (4.6, 9.2, 13.8, 18.4)
    for side in (-1, 1):
        for y in rows:
            x = side * 6.6
            parts = [prism("foot", ring(0.95, 8, math.pi / 8, TAU + math.pi / 8), 0, 0.5, stone),
                     prism("foot", ring(0.82, 8, math.pi / 8, TAU + math.pi / 8), 0.5, 0.68, stone),
                     lathe("core", [(0.52, 0.68), (0.52, 7.4)], stone, steps=16)]
            for k in range(8):
                a = TAU * k / 8
                shaft = lathe("shaft", [(0.15, 0.68), (0.19, 0.74), (0.13, 0.84), (0.13, 7.1), (0.17, 7.16), (0.2, 7.4)], stone, steps=10)
                parts.append(place(shaft, (math.cos(a) * 0.55, math.sin(a) * 0.55, 0)))
            parts.append(lathe("ring", [(0.74, 3.5), (0.8, 3.56), (0.74, 3.62)], gold, steps=24))
            parts.append(lathe("capital", [(0.7, 7.2), (0.78, 7.36), (1.0, 7.66), (1.04, 7.8)], stone, steps=16))
            static.append(place(join(parts, "pier"), (x, y, 0)))
            rib = arch("rib", 12.2, 7.7, 5.2, 0.5, 0.42, stone)
            if side > 0:
                static.append(place(rib, (0, y, 0)))
            else:
                bpy.data.objects.remove(rib)
        for y0, y1 in zip(rows, rows[1:]):
            static.append(place(arch("arcade", y1 - y0 - 1.5, 4.9, 2.5, 0.8, 0.5, stone), (side * 6.6, (y0 + y1) / 2, 0), (0, 0, math.pi / 2)))
            static.append(box("wall", (0.7, y1 - y0, 4.2), stone, (side * 6.9, (y0 + y1) / 2, 7.85)))
        # The outer wall with tall windows.
        x = side * 11.2
        static.append(box("outer", (0.6, 30, 2.2), stone, (x, 8, 0)))
        for k, y in enumerate((2.3, 6.9, 11.5, 16.1)):
            static.append(box("pier", (0.9, 1.7, 13), stone, (x, y - 2.3, 0)))
            static.append(box("pane", (0.04, 2.9, 4.4), panes[(k + (side > 0)) % 3], (x, y, 2.2)))
            for t in (-0.97, 0, 0.97):
                static.append(box("bar", (0.12, 0.09, 4.6), lead, (x - side * 0.04, y + t, 2.2)))
            for z in (3.0, 4.1, 5.2):
                static.append(box("bar", (0.12, 2.9, 0.07), lead, (x - side * 0.04, y, z)))
            static.append(place(arch("window", 2.9, 6.4, 2.0, 0.7, 0.35, stone), (x, y, 0), (0, 0, math.pi / 2)))
    # The end wall with the rose window.
    back = 21.5
    for side in (-1, 1):
        static.append(box("back", (4.4, 0.8, 14), stone, (side * 6.2, back, 0)))
    static.append(box("back", (8.2, 0.8, 4.3), stone, (0, back, 0)))
    static.append(box("back", (8.2, 0.8, 4), stone, (0, back, 12.3)))
    middle = Vector((0, back - 0.2, 8.3))

    def petal(inner, outer, start, end, mat, bulge=0.0):
        steps = 8
        line = [((inner) * math.cos(a), (inner) * math.sin(a)) for a in (start + (end - start) * i / steps for i in range(steps + 1))]
        far = [((outer + bulge * math.sin(math.pi * i / steps)) * math.cos(a), (outer + bulge * math.sin(math.pi * i / steps)) * math.sin(a)) for i, a in ((i, start + (end - start) * i / steps) for i in range(steps + 1))]
        verts = [(x, 0, z) for x, z in line + list(reversed(far))]
        static.append(place(build("petal", verts, [tuple(range(len(verts)))], mat), middle))

    for k in range(12):
        a = TAU * k / 12
        petal(0.75, 2.2, a + 0.05, a + TAU / 12 - 0.05, panes[k % 2], 0.25)
        petal(2.65, 3.55, a + 0.04, a + TAU / 12 - 0.04, panes[2 + k % 2], 0.12)
        spoke = box("spoke", (0.14, 0.3, 3.4), stone, (0, 0, 0.6))
        static.append(place(spoke, middle, (0, a, 0)))
    petal(0.0, 0.6, 0, TAU, panes[3])
    for r, w in ((0.68, 0.16), (2.5, 0.2), (3.85, 0.4)):
        verts, faces = [], []
        for i in range(64):
            a = TAU * i / 64
            for rr, y in ((r - w / 2, -0.25), (r + w / 2, -0.25), (r + w / 2, 0.2), (r - w / 2, 0.2)):
                verts.append((rr * math.cos(a), y, rr * math.sin(a)))
        for i in range(64):
            j = (i + 1) % 64
            faces += [(4 * i + k, 4 * i + (k + 1) % 4, 4 * j + (k + 1) % 4, 4 * j + k) for k in range(4)]
        static.append(place(build("tracery", verts, faces, stone), middle))
    # Steps, pews, candles.
    for k in range(3):
        static.append(box("step", (9.0 - k * 0.9, 6.6 - k * 0.9, 0.2), floor, (0, 14.4 + k * 0.1, 0.2 * k), edge=0.02))
    for side in (-1, 1):
        for row in range(3):
            y = 5.2 + row * 1.5
            x = side * 4.0
            tilt = random.uniform(-0.12, 0.12) + (0.5 if row == 1 and side > 0 else 0)
            parts = [box("seat", (2.6, 0.42, 0.07), wood, (0, 0, 0.46), edge=0.01), box("rest", (2.6, 0.07, 0.62), wood, (0, -0.24, 0.5), (0.12, 0, 0), edge=0.01)]
            parts += [box("end", (0.09, 0.6, 1.05), wood, (t * 1.3, -0.05, 0), edge=0.02) for t in (-1, 1)]
            static.append(place(join(parts, "pew"), (x, y, 0), (0, 0, tilt)))
    for x, y, n in ((-2.2, 4.2, 9), (2.3, 4.4, 9), (-5.4, 3.7, 8), (5.5, 3.6, 8), (-3.4, 12.2, 12), (3.4, 12.2, 12)):
        candles((x, y, 0), n, 0.42, wax, flame, static)
    for number, (x, y) in enumerate(((-2.25, 4.2), (2.3, 4.4), (-3.4, 12.2), (3.4, 12.2))):
        lamp(f"lamp_candle_{number}", (x, y, 0.5))
    dress("cathedral", static)
    join(static, "ground")
    prop("altar", 5.6, (0, 14.6, 0.6))
    # A chandelier of iron that swings.
    for number, (x, y, z) in enumerate(((0, 6.8, 6.2), (0, 11.4, 7.0))):
        parts = [lathe("hoop", [(1.1, 0), (1.16, 0.04), (1.1, 0.12), (1.04, 0.04), (1.1, 0)], iron, steps=32)]
        parts += [box("bar", (2.2, 0.06, 0.05), iron, (0, 0, 0.03), (0, 0, a)) for a in (0, math.pi / 2)]
        bits = []
        for k in range(12):
            a = TAU * k / 12
            bits.append(lathe("candle", [(0.05, 0.1), (0.035, 0.12), (0.034, 0.34), (0.01, 0.345)], wax, steps=8))
            bits[-1].location = (math.cos(a) * 1.1, math.sin(a) * 1.1, 0)
            bits.append(lathe("flame", [(0.004, 0.35), (0.02, 0.38), (0.012, 0.43), (0.002, 0.48)], flame, steps=8))
            bits[-1].location = (math.cos(a) * 1.1, math.sin(a) * 1.1, 0)
        for k in range(4):
            a = TAU * k / 4
            parts.append(tube("rod", [Vector((math.cos(a) * 1.1, math.sin(a) * 1.1, 0.1)), Vector((0, 0, 1.6))], [0.015, 0.015], iron, sides=5))
        parts.append(tube("rope", [Vector((0, 0, 1.6)), Vector((0, 0, 6))], [0.025, 0.025], iron, sides=6))
        whole = join(parts + bits, f"swing_chandelier_{number}")
        # The origin is where the rope is fixed.
        whole.data.transform(Matrix.Translation((0, 0, -6)))
        whole.matrix_world = Matrix.Translation((x, y, z + 6))


def throne():
    """The hall of the Queen: black stone, veins and forests of ruby."""
    floor = textured("Floor", "marble_01", (0.12, 0.1, 0.11), 0.45)
    stone = textured("Stone", "volcanic_rock_tiles", (0.34, 0.26, 0.28), 0.9)
    velvet = textured("Velvet", "velour_velvet", (0.5, 0.2, 0.16))
    gold = plain("Gold", (0.45, 0.28, 0.1), 1.0, 0.36)
    iron = plain("Iron", (0.03, 0.026, 0.03), 0.9, 0.45)
    ruby = plain("Ruby", (0.32, 0.006, 0.02), 0.1, 0.07, (0.9, 0.01, 0.04), 0.55)
    vein = plain("Vein", (0, 0, 0), 0, 0.3, (1.0, 0.02, 0.06), 5)
    static = []
    # Hexagons.
    size = 1.15
    for i in range(-11, 12):
        for j in range(-6, 12):
            x, y = i * size * 1.5, (j + 0.5 * (i % 2)) * size * math.sqrt(3)
            hexagon = prism("hex", ring(size * 0.985, 6), -0.4, 0, floor)
            static.append(place(bevel(hexagon, 0.02), (x, y, random.uniform(-0.014, 0))))
    for i in range(9):
        crack((0, 6.5, 0), math.pi + math.pi * (i + 0.5) / 9, random.uniform(4, 9), 0.024, vein, static, limit=12)
    for k in range(4):
        static.append(place(prism("step", ring(4.2 - k * 0.5, 6), 0.22 * k, 0.22 * (k + 1), floor), (0, 10.6, 0)))
    # Pillars: bundles of black hexagonal rods, broken off at different heights.
    for side in (-1, 1):
        for n, (x, y) in enumerate(((6.4, 4.6), (7.0, 8.6), (7.2, 12.8), (10.8, 6.2), (11.5, 11.0))):
            parts = []
            for a in range(7):
                off = Vector((0, 0, 0)) if a == 0 else Vector((math.cos(TAU * a / 6), math.sin(TAU * a / 6), 0)) * 0.62
                top = 11.5 if a == 0 else random.choice((2.2, 4.6, 7.4, 9.0, 11.5))
                rod = bevel(prism("rod", ring(0.35, 6, math.pi / 6, TAU + math.pi / 6), 0, top, stone, tile=1.4), 0.02)
                parts.append(place(rod, off))
            static.append(place(join(parts, "pillar"), (side * x, y, 0)))
            static.append(cluster("ruby", (side * (x - 0.9), y - 0.5, 0), random.uniform(1.0, 1.9), ruby, count=8))
            if n < 3:
                static.append(cluster("ruby", (side * (x - 0.3), y - 0.4, random.uniform(3.0, 4.6)), 0.8, ruby, count=6, lean=1.2))
    # The wall behind the throne is a forest of crystals.
    for i in range(26):
        a = math.pi * (i + 0.5) / 26
        d = random.uniform(7.2, 10.5)
        static.append(cluster("wall", (math.cos(a) * d * 1.35, 10.5 + math.sin(a) * d * 0.75, -0.2), random.uniform(3.5, 8.5), ruby, count=5, lean=0.25))
    for side in (-1, 1):
        for y in (4.6, 8.6, 12.8):
            # Banners hang between the pillars.
            x = side * 8.9
            verts, faces = [], []
            for k in range(13):
                for c in range(9):
                    z = 8.2 - 5.0 * k / 12 + (0.5 * abs(c - 4) / 4 - 0.4 if k == 12 else 0)
                    verts.append((x + (c - 4) * 0.2, y + 0.1 * math.sin(c * 1.5 + k * 0.2) + 1.4, z))
            for k in range(12):
                for c in range(8):
                    faces.append((k * 9 + c, (k + 1) * 9 + c, (k + 1) * 9 + c + 1, k * 9 + c + 1))
            static.append(build("banner", verts, faces, velvet, smooth=True))
            static.append(box("pole", (2.0, 0.06, 0.06), gold, (x, y + 1.4, 8.2)))
    for number, (x, y) in enumerate(((-4.2, 5.0), (4.2, 5.0), (-3.3, 9.0), (3.3, 9.0))):
        brazier(number, (x, y, 0), iron, vein, gold)
    dress("throne", static)
    join(static, "ground")
    prop("throne", 6.6, (0, 10.9, 0.88), metal=True)
    for i in range(22):
        a = random.uniform(0.1, math.pi - 0.1)
        d = random.uniform(7.5, 13)
        shard = crystal(f"float_stone_{i}", random.uniform(0.25, 0.9), random.uniform(0.06, 0.17), ruby)
        shard.location = CENTRE + Vector((math.cos(a) * d, math.sin(a) * d, random.uniform(2.6, 8)))
        shard.rotation_euler = (random.random() * 3, random.random() * 3, 0)


def masquerade():
    """The ballroom of the Marquis after a hundred years of rain."""
    parquet = textured("Parquet", "diagonal_parquet", (0.2, 0.14, 0.13), 0.55)
    paper = textured("Paper", "decrepit_wallpaper", (0.3, 0.2, 0.34))
    plaster = textured("Plaster", "marble_rock_02", (0.34, 0.3, 0.34))
    velvet = textured("Velvet", "velour_velvet", (0.3, 0.12, 0.34))
    gold = plain("Gold", (0.42, 0.28, 0.12), 1.0, 0.42)
    glass = plain("Mirror", (0.2, 0.2, 0.26), 1.0, 0.06)
    moon = plain("Moon", (0, 0, 0), 0, 1, (0.34, 0.3, 0.75), 1.6)
    wax = plain("Wax", (0.62, 0.52, 0.42), 0, 0.5)
    flame = plain("Flame", (0, 0, 0), 0, 1, (1.0, 0.46, 0.14), 16)
    static = [box("floor", (30, 24, 0.3), parquet, (0, 4, -0.3), tile=2.4)]
    for r, w in ((2.2, 0.06), (2.4, 0.03), (4.9, 0.06)):
        static.append(band("inlay", r, w, gold, 0.004, Vector((0, 1.4, 0))))
    for i in range(16):
        a = TAU * i / 16
        d, n = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        size = 2.1 if i % 2 == 0 else 1.2
        points = [d * size, d * 0.2 + n * 0.16, d * 0.1, d * 0.2 - n * 0.16]
        static.append(place(build("ray", [p + Vector((0, 0, 0.005)) for p in points], [(0, 1, 2, 3)], gold), (0, 1.4, 0)))

    def bay(position, turn, kind):
        """Four metres of wall: panel, arch, pilaster."""
        parts = [box("panel", (4.4, 0.3, 1.0), plaster, (0, 0.1, 0)), box("rail", (4.4, 0.42, 0.1), gold, (0, 0.06, 1.0), edge=0.02),
                 box("high", (4.4, 0.3, 3.6), paper, (0, 0.1, 6.4)),
                 box("left", (0.75, 0.3, 5.4), paper, (-1.82, 0.1, 1.0)), box("right", (0.75, 0.3, 5.4), paper, (1.82, 0.1, 1.0)),
                 arch("frame", 2.9, 4.6, 1.5, 0.46, 0.22, gold, pointed=False),
                 box("cornice", (4.4, 0.8, 0.34), plaster, (0, -0.1, 8.0), edge=0.04), box("cornice", (4.4, 0.6, 0.1), gold, (0, -0.1, 7.88))]
        for side in (-1, 1):
            parts.append(box("jamb", (0.22, 0.46, 3.6), gold, (side * 1.56, 0, 1.0)))
            # The corner between arch and wall.
            parts.append(box("corner", (0.5, 0.24, 1.0), paper, (side * 1.42, 0.12, 5.6)))
        parts.append(box("top", (2.4, 0.24, 0.5), paper, (0, 0.12, 6.1)))
        pilaster = [box("shaft", (0.56, 0.3, 6.4), plaster, (2.2, -0.12, 0.9), edge=0.03), box("foot", (0.74, 0.44, 0.9), plaster, (2.2, -0.12, 0), edge=0.04),
                    box("head", (0.76, 0.46, 0.5), gold, (2.2, -0.12, 7.3), edge=0.08)]
        parts += pilaster
        if kind == "mirror":
            # Cracked: a few shards are missing.
            for i in range(4):
                for j in range(6):
                    if random.random() > 0.16:
                        pane = box("pane", (0.7, 0.03, 0.82), glass, (-1.08 + i * 0.72, 0.16, 1.02 + j * 0.84), (random.uniform(-0.02, 0.02), 0, random.uniform(-0.02, 0.02)))
                        parts.append(pane)
            parts.append(box("behind", (3.0, 0.05, 5.2), paper, (0, 0.26, 1.0)))
        else:
            parts.append(box("night", (3.0, 0.03, 5.2), moon, (0, 0.5, 1.0)))
            parts += [box("bar", (0.06, 0.1, 5.1), gold, (x, 0.2, 1.0)) for x in (-0.72, 0, 0.72)]
            parts += [box("bar", (2.9, 0.1, 0.06), gold, (0, 0.2, z)) for z in (2.3, 3.6, 4.9)]
        for side in (-1, 1):
            # Torn curtains.
            if random.random() < 0.8:
                verts, faces = [], []
                low = random.uniform(0.1, 2.2)
                for k in range(11):
                    for c in range(9):
                        t = k / 10
                        spread = 0.9 - 0.45 * math.sin(t * math.pi * 0.8)
                        z = 6.2 - (6.2 - low) * t + (random.uniform(-0.5, 0.2) if k == 10 else 0)
                        verts.append((side * (1.6 - spread * c / 8), -0.36 + 0.09 * math.sin(c * 2.2), z))
                for k in range(10):
                    for c in range(8):
                        f = (k * 9 + c, (k + 1) * 9 + c, (k + 1) * 9 + c + 1, k * 9 + c + 1)
                        faces.append(f if side < 0 else tuple(reversed(f)))
                parts.append(build("curtain", verts, faces, velvet, smooth=True, tile=1.0))
        static.append(place(join(parts, "bay"), position, (0, 0, turn)))

    # Half an octagon of walls.
    for k, x in enumerate((-4.4, 0, 4.4)):
        bay((x, 14.0, 0), 0, "window")
    for side in (-1, 1):
        a = side * math.pi / 4
        for k in range(2):
            t = 2.2 + 4.4 * k
            bay((side * (6.6 + math.cos(a) * t), 14.0 - abs(math.sin(a)) * t, 0), -a, "mirror" if k == 0 else "window")
        for k in range(2):
            bay((side * 12.9, 5.6 - 4.4 * k, 0), -side * math.pi / 2, "mirror")
    # Fallen plaster, overturned chairs, masks in the dust.
    for i in range(44):
        a, d = random.uniform(0.15, math.pi - 0.15), random.uniform(5.2, 9.5)
        s = random.uniform(0.05, 0.26)
        static.append(place(boulder("rubble", (s, s * 0.8, s * 0.5), plaster, detail=2, seed=i), (math.cos(a) * d, 1.5 + math.sin(a) * d, s * 0.2), (0, 0, random.random() * 6)))
    for i, (x, y, tip) in enumerate(((-6.6, 4.4, 1.5), (6.4, 4.0, 0), (7.6, 6.6, -1.5), (-8.2, 7.2, 0))):
        parts = [box("seat", (0.5, 0.5, 0.1), velvet, (0, 0, 0.46), edge=0.03), box("back", (0.46, 0.06, 0.6), velvet, (0, 0.24, 0.6), edge=0.02),
                 box("frame", (0.56, 0.05, 0.08), gold, (0, 0.25, 1.18), edge=0.02)]
        parts += [box("leg", (0.05, 0.05, 0.48), gold, (a * 0.21, b * 0.21, 0), edge=0.01) for a in (-1, 1) for b in (-1, 1)]
        static.append(place(join(parts, "chair"), (x, y, 0.25 if tip else 0), (tip, 0, random.uniform(-1.4, 1.4))))
    spots = ((-4.6, 4.4), (4.6, 4.4), (-2.9, 9.2), (2.9, 9.2))
    for number, (x, y) in enumerate(spots):
        # Tall candelabra.
        parts = [lathe("stand", [(0.3, 0), (0.26, 0.05), (0.06, 0.16), (0.04, 0.6), (0.08, 0.7), (0.035, 0.8), (0.04, 1.5)], gold, steps=16)]
        for k in range(5):
            a = TAU * k / 5
            end = Vector((math.cos(a) * 0.3, math.sin(a) * 0.3, 1.55))
            parts.append(tube("arm", [Vector((0, 0, 1.25)), end * 0.7 + Vector((0, 0, 0.3)), end], [0.016] * 3, gold, sides=6))
            parts.append(place(lathe("candle", [(0.045, 0), (0.03, 0.02), (0.028, 0.24), (0.01, 0.245)], wax, steps=8), end))
            parts.append(place(lathe("flame", [(0.004, 0.25), (0.017, 0.28), (0.01, 0.32), (0.002, 0.37)], flame, steps=8), end))
        static.append(place(join(parts, "candelabra"), (x, y, 0)))
        lamp(f"lamp_candle_{number}", (x, y, 1.9))
    dress("masquerade", static)
    join(static, "ground")
    prop("dancers", 4.6, (0, 8.0, 0), turn=0.25)
    # The great chandelier. In a stage kill it falls.
    parts = []
    for r, z, n in ((1.5, 0.0, 14), (1.0, 0.55, 10), (0.5, 1.0, 6)):
        parts.append(lathe("hoop", [(r, z), (r + 0.06, z + 0.04), (r, z + 0.1), (r - 0.06, z + 0.04), (r, z)], gold, steps=40))
        for k in range(n):
            a = TAU * k / n
            p = Vector((math.cos(a) * r, math.sin(a) * r, z))
            parts.append(place(lathe("candle", [(0.06, 0.08), (0.034, 0.1), (0.03, 0.3), (0.01, 0.305)], wax, steps=8), p))
            parts.append(place(lathe("flame", [(0.004, 0.31), (0.019, 0.34), (0.011, 0.39), (0.002, 0.45)], flame, steps=8), p))
            drop = crystal("drop", 0.3, 0.035, glass, sides=5)
            parts.append(place(drop, p, (math.pi, 0, 0)))
        for k in range(6):
            a = TAU * k / 6
            parts.append(tube("rod", [Vector((math.cos(a) * r, math.sin(a) * r, z + 0.05)), Vector((0, 0, z + 0.75))], [0.014, 0.014], gold, sides=5))
    parts.append(lathe("spindle", [(0.02, -0.5), (0.12, -0.35), (0.05, -0.1), (0.14, 0.3), (0.06, 0.8), (0.12, 1.3), (0.04, 1.9)], gold, steps=16))
    for a, b in ((1.9, 6.0),):
        parts.append(tube("rope", [Vector((0, 0, a)), Vector((0, 0, b))], [0.02, 0.02], gold, sides=6))
    whole = join(parts, "swing_kill_chandelier")
    whole.data.transform(Matrix.Translation((0, 0, -6)))
    whole.matrix_world = Matrix.Translation((0, 3.2, 10.9))


def aerie():
    """A dead tree on the highest rock, full of nests."""
    rock = textured("Rock", "dark_rock", (0.3, 0.31, 0.34))
    bark = textured("Bark", "bark_brown_02", (0.2, 0.18, 0.17))
    bone = plain("Bone", (0.46, 0.4, 0.3), 0, 0.6)
    feather = plain("Feather", (0.05, 0.05, 0.06), 0, 0.8)
    static = []

    def top(x, y):
        d = math.hypot(x * 0.86, y - 2.5)
        cliff = -rise(d, 10.4, 12.5) * 14
        return -0.03 + cliff + 0.09 * sway(x, y, 0.5, 4) * rise(d, 3.2, 6) + 0.9 * rise(y, 6, 10) * max(0.0, 0.5 + sway(x, y, 0.3, 7))

    static.append(ground("top", rock, (-17, -12), (17, 18), top, (170, 150), tile=3.4))
    # A lighter ring, worn smooth by talons.
    for i in range(30):
        a = random.uniform(0.1, math.pi - 0.1)
        d = random.uniform(5.0, 9.0)
        s = random.uniform(0.1, 0.7)
        static.append(place(boulder("stone", (s, s * 0.8, s * 0.7), rock, detail=3, seed=i), (math.cos(a) * d * 1.1, 2 + math.sin(a) * d * 0.9, s * 0.2), (0, 0, random.random() * 6)))
    # The tree.
    tips = []

    def branch(start, direction, length, radius, depth):
        points, radii = [start], [radius]
        steps = 7 if depth > 2 else 5
        d = direction.normalized()
        for k in range(steps):
            d = (d + Vector((random.uniform(-0.3, 0.3), random.uniform(-0.22, 0.22), random.uniform(-0.12, 0.24)))).normalized()
            points.append(points[-1] + d * length / steps)
            radii.append(radius * (1 - 0.62 * (k + 1) / steps))
        static.append(tube("branch", points, radii, bark, sides=12 if depth > 2 else 6, tile=1.6))
        if depth == 0:
            tips.append(points[-1])
            return
        for k in range(3 if depth > 1 else 2):
            at = points[random.randint(max(1, steps // 2), steps)]
            side = Vector((random.uniform(-1, 1), random.uniform(-0.45, 0.45), random.uniform(0.0, 0.8)))
            branch(at, d * 0.5 + side, length * random.uniform(0.55, 0.75), radius * 0.42, depth - 1)

    branch(Vector((-0.6, 10.5, -0.6)), Vector((0.12, 0, 1)), 6.2, 0.95, 4)
    for side in (-1, 1):
        branch(Vector((-0.6, 10.4, 2.6)), Vector((side, -0.1, 0.45)), 5.2, 0.42, 3)
    for k in range(9):
        a = TAU * k / 9
        d = Vector((math.cos(a), math.sin(a), 0))
        points = [Vector((-0.6, 10.5, 0.9)) + d * 0.5, Vector((-0.6, 10.5, 0.35)) + d * 1.3, Vector((-0.6, 10.5, 0.1)) + d * 2.4, Vector((-0.6, 10.5, -0.3)) + d * 3.6]
        static.append(tube("root", points, [0.42, 0.3, 0.18, 0.06], bark, sides=8, tile=1.6))

    def nest(position, radius):
        for i in range(int(150 * radius)):
            a = random.uniform(0, TAU)
            layer = random.random()
            r = radius * (0.72 + 0.35 * layer)
            p = Vector(position) + Vector((math.cos(a) * r, math.sin(a) * r, radius * 0.55 * layer))
            d = Vector((-math.sin(a), math.cos(a), random.uniform(-0.3, 0.3))) + Vector((random.uniform(-0.4, 0.4), random.uniform(-0.4, 0.4), 0))
            d = d.normalized() * random.uniform(0.35, 0.8) * radius
            static.append(tube("twig", [p - d, p + d], [0.022, 0.012], bone if random.random() < 0.14 else bark, sides=4))

    nest((-5.9, 7.2, 0.1), 1.35)
    nest((6.4, 8.2, 0.15), 1.6)
    nest((1.9, 10.0, 4.6), 1.1)
    nest((-3.4, 10.2, 5.3), 0.9)
    for x, y, z, r in ((-5.9, 7.2, 0.25, 1.35), (6.4, 8.2, 0.3, 1.6)):
        for k in range(3):
            a = TAU * k / 3 + x
            egg = lathe("egg", [(0.02, 0), (0.17, 0.08), (0.22, 0.22), (0.16, 0.42), (0.03, 0.54)], bone, steps=16)
            static.append(place(egg, (x + math.cos(a) * r * 0.3, y + math.sin(a) * r * 0.3, z), (0.3 * math.cos(a), 0.4, a)))
    # Ribs of something large.
    for k in range(6):
        for side in (-1, 1):
            base = Vector((-9.2 + k * 0.62, 5.2 + side * 0.15, 0.0))
            points = [base + Vector((0, side * (0.75 * math.sin(t * 2.5)), 1.5 * math.sin(t * 1.9) * (1 - 0.1 * abs(k - 2)))) for t in (0, 0.25, 0.5, 0.75, 1.0)]
            static.append(tube("rib", points, [0.07, 0.065, 0.055, 0.04, 0.015], bone, sides=7))
    static.append(tube("spine", [Vector((-9.7, 5.2, 0.06)), Vector((-5.6, 5.2, 0.02))], [0.11, 0.06], bone, sides=8))
    # Neighbouring pinnacles.
    for i, (x, y, s, h) in enumerate([(-19, 22, 3.4, 17), (17, 26, 4.4, 22), (30, 40, 7, 26), (-33, 44, 8, 30), (-9, 48, 5, 20), (8, 58, 8, 24), (-15, 12, 1.5, 10), (16, 11, 1.7, 9)]):
        static.append(place(boulder("pinnacle", (s, s * 0.85, h), rock, detail=5, seed=i * 1.3 + 30), (x, y, -8)))
    # Flags of feathers.
    for tip in tips[::2]:
        for k in range(3):
            p = tip + Vector((random.uniform(-0.1, 0.1), 0, -0.1 * k))
            static.append(build("feather", [p, p + Vector((0.05, 0, -0.2)), p + Vector((0, 0.01, -0.5)), p + Vector((-0.05, 0, -0.2))], [(0, 1, 2, 3)], feather))
    dress("aerie", static)
    join(static, "ground")
    for i in range(14):
        a = random.uniform(0.05, math.pi - 0.05)
        s = random.uniform(0.15, 0.6)
        stone = boulder(f"float_stone_{i}", (s, s * 0.8, s * 0.7), rock, detail=3, seed=i + 60)
        stone.location = CENTRE + Vector((math.cos(a) * 14, math.sin(a) * 13, random.uniform(-2, 6)))


def ossuary():
    """A crypt of bones around the clock of the Reaper."""
    floor = textured("Floor", "medieval_blocks_02", (0.15, 0.15, 0.14), 0.85)
    wall = textured("Wall", "medieval_blocks_02", (0.12, 0.125, 0.12))
    dust = textured("Dust", "rocks_ground_05", (0.2, 0.2, 0.18))
    iron = plain("Iron", (0.04, 0.042, 0.04), 0.9, 0.5)
    brass = plain("Brass", (0.36, 0.27, 0.11), 1.0, 0.42)
    bone = plain("Bone", (0.5, 0.43, 0.31), 0, 0.6)
    ghost = plain("Ghost", (0, 0, 0), 0, 1, (0.1, 1.0, 0.55), 5)
    face = plain("Face", (0.03, 0.036, 0.034), 0.2, 0.5, (0.05, 0.35, 0.24), 0.25)
    wax = plain("Wax", (0.6, 0.55, 0.42), 0, 0.5)
    flame = plain("Flame", (0, 0, 0), 0, 1, (0.25, 1.0, 0.55), 12)
    static = slabs(floor, (1.2, 2.6, 4.2, 5.9, 7.7, 9.6))
    static += [band("inlay", r, w, brass, 0.004) for r, w in ((1.2, 0.08), (4.2, 0.1), (4.5, 0.03))]
    # The floor is a dial: twelve marks.
    for k in range(12):
        a = TAU * k / 12
        d, n = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        w = 0.1 if k % 3 == 0 else 0.045
        mark = [d * 3.1 - n * w, d * 4.1 - n * w, d * 4.1 + n * w, d * 3.1 + n * w]
        static.append(place(build("mark", [p + Vector((0, 0, 0.005)) for p in mark], [(0, 1, 2, 3)], brass), CENTRE))

    def heaps(x, y):
        d = math.hypot(x, y - 2)
        return -0.25 + rise(d, 8.2, 12) * (0.5 + 0.35 * sway(x, y, 0.7, 5))

    static.append(ground("dust", dust, (-17, -9), (17, 18), heaps, (100, 90)))
    # The round wall with niches.
    for k in range(15):
        a = math.pi * (k + 0.5) / 15
        p = CENTRE + Vector((math.cos(a) * 12.6, math.sin(a) * 11.6, 0))
        turn = a - math.pi / 2
        block = [box("wall", (2.9, 0.9, 12), wall, (0, 0.6, -0.3)), box("ledge", (2.9, 0.7, 0.2), wall, (0, 0.1, 2.5), edge=0.03)]
        block += [box("ledge", (2.9, 0.6, 0.2), wall, (0, 0.12, 5.2), edge=0.03)]
        static.append(place(join(block, "wall"), p, (0, 0, turn)))
    # Ribs of the dome.
    for k in range(7):
        a = math.pi * (k + 0.5) / 7
        points = []
        for t in range(9):
            b = math.pi / 2 * t / 8
            points.append(CENTRE + Vector((math.cos(a) * 12 * math.cos(b), math.sin(a) * 11 * math.cos(b), 5.5 + 6.5 * math.sin(b))))
        static.append(tube("rib", points, [0.34] * 9, wall, sides=6))
    for number, (x, y) in enumerate(((-3.9, 5.4), (3.9, 5.4), (-6.9, 7.6), (6.9, 7.6))):
        brazier(number, (x, y, 0), iron, ghost, brass)
    for x, y in ((-5.2, 4.5), (5.4, 4.4), (-2.4, 9.6), (2.6, 9.5), (-8.2, 4.0), (8.3, 4.2)):
        candles((x, y, 0), 10, 0.5, wax, flame, static)
    # Loose bones.
    for i in range(60):
        a, d = random.uniform(0.1, math.pi - 0.1), random.uniform(6.0, 10)
        length = random.uniform(0.16, 0.24)
        profile = [(0.01, 0), (0.035, 0.01), (0.03, 0.05), (0.017, 0.09), (0.016, length * 2 - 0.09), (0.03, length * 2 - 0.05), (0.035, length * 2 - 0.01), (0.01, length * 2)]
        static.append(place(lathe("bone", profile, bone, steps=8), CENTRE + Vector((math.cos(a) * d, math.sin(a) * d, 0.06)), (math.pi / 2, 0, random.random() * 6)))
    # The clock.
    middle = Vector((0, 12.0, 5.2))
    parts = []
    for r, w, depth in ((3.6, 0.5, 0.5), (2.55, 0.12, 0.3), (0.55, 0.3, 0.6)):
        verts, faces = [], []
        for i in range(96):
            a = TAU * i / 96
            for rr, y in ((r - w / 2, -depth / 2), (r + w / 2, -depth / 2), (r + w / 2, depth / 2), (r - w / 2, depth / 2)):
                verts.append((rr * math.cos(a), y, rr * math.sin(a)))
        for i in range(96):
            j = (i + 1) % 96
            faces += [(4 * i + k, 4 * i + (k + 1) % 4, 4 * j + (k + 1) % 4, 4 * j + k) for k in range(4)]
        parts.append(build("hoop", verts, faces, brass if r > 2 else iron))
    disc = [(3.45 * math.cos(TAU * i / 64), 0.1, 3.45 * math.sin(TAU * i / 64)) for i in range(64)]
    parts.append(build("dial", disc, [tuple(range(64))], face))
    strokes = {"I": [(0, 0)], "V": [(-0.11, 0.32), (0.11, -0.32)], "X": [(0, 0.5), (0, -0.5)]}
    numerals = ["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"]
    for hour, text in enumerate(numerals):
        a = -TAU * hour / 12
        widths = {"I": 0.17, "V": 0.4, "X": 0.4}
        x = -sum(widths[c] for c in text) / 2
        for c in text:
            x += widths[c] / 2
            for dx, tilt in strokes[c]:
                bar = box("numeral", (0.075, 0.07, 0.72), ghost, (0, -0.05, -0.36))
                parts.append(place(bar, (0, 0, 0), (0, -tilt, 0)))
                parts[-1].matrix_world = Matrix.Rotation(-a, 4, "Y") @ Matrix.Translation((x + dx, 0, 3.0)) @ parts[-1].matrix_world
            x += widths[c] / 2
    clock = join(parts, "clock")
    place(clock, middle)
    static.append(clock)
    dress("ossuary", static)
    join(static, "ground")

    def gear(name, radius, teeth, position, mat, depth=0.3):
        outline = []
        for k in range(teeth * 4):
            r = radius if k % 4 in (0, 1) else radius * 0.88
            outline.append((r * math.cos(TAU * k / teeth / 4), r * math.sin(TAU * k / teeth / 4)))
        body = [prism("teeth", outline, -depth / 2, depth / 2, mat)]
        for k in range(5):
            hole = box("spoke", (radius * 0.16, radius * 1.4, depth * 1.5), iron, (0, 0, -depth * 0.75), (0, 0, math.pi * k / 5))
            body.append(hole)
        body.append(lathe("hub", [(radius * 0.2, -depth), (radius * 0.24, 0), (radius * 0.2, depth)], iron, steps=20))
        obj = join(body, name)
        obj.data.transform(Matrix.Rotation(math.pi / 2, 4, "X"))
        obj.matrix_world = Matrix.Translation(position)

    gear("spin_gear_0", 1.5, 20, (-4.9, 12.5, 3.4), brass)
    gear("spin_gear_1", 1.0, 13, (-5.3, 12.6, 6.1), iron)
    gear("spin_gear_2", 1.7, 22, (5.2, 12.5, 6.9), brass)
    gear("spin_gear_3", 1.1, 14, (4.9, 12.6, 3.7), iron)
    for name, length, width in (("spin_hand_hour", 1.8, 0.2), ("spin_hand_minute", 2.7, 0.14)):
        verts = [(-width, 0, 0), (0, 0, -0.5), (width, 0, 0), (width * 0.5, 0, length * 0.6), (width * 1.4, 0, length * 0.7), (0, 0, length), (-width * 1.4, 0, length * 0.7), (-width * 0.5, 0, length * 0.6)]
        back = [(x, 0.08, z) for x, _, z in verts]
        n = len(verts)
        hand = build(name, verts + back, [tuple(range(n)), tuple(reversed(range(n, 2 * n)))] + [(i, n + i, n + (i + 1) % n, (i + 1) % n) for i in range(n)], bone)
        hand.matrix_world = Matrix.Translation(middle + Vector((0, -0.35 if "hour" in name else -0.48, 0)))
    # The pendulum is a blade. In a stage kill it comes closer.
    blade = []
    blade.append(tube("rod", [Vector((0, 0, 0)), Vector((0, 0, -7.2))], [0.05, 0.05], iron, sides=8))
    edge = [(1.25 * math.cos(a), 0, -6.6 - 1.15 * math.sin(a) * 1.0) for a in (math.pi * i / 24 for i in range(25))]
    crest = [(1.05 * math.cos(a), 0, -6.6 - 0.35 * math.sin(a)) for a in (math.pi * i / 24 for i in range(25))]
    verts = edge + [(x, -0.05, z) for x, _, z in crest] + [(x, 0.05, z) for x, _, z in crest]
    faces = []
    for i in range(24):
        faces += [(i, i + 1, 25 + i + 1, 25 + i), (i + 1, i, 50 + i, 50 + i + 1), (25 + i, 25 + i + 1, 50 + i + 1, 50 + i)]
    steel = plain("Steel", (0.42, 0.44, 0.43), 1.0, 0.24)
    blade.append(build("edge", verts, faces, steel))
    blade.append(place(lathe("boss", [(0.02, -0.16), (0.26, -0.1), (0.3, 0), (0.26, 0.1), (0.02, 0.16)], brass, steps=20), (0, 0, -6.75), (math.pi / 2, 0, 0)))
    whole = join(blade, "swing_kill_blade")
    whole.matrix_world = Matrix.Translation((0, 9.6, 11.0))
    first = prop("ossuary", 5.2, (0, 0, 0))
    for k, (x, y) in enumerate(((-6.3, 5.2), (6.3, 5.2), (-8.9, 8.0), (8.9, 8.0), (-3.1, 11.2), (3.1, 11.2))):
        copy(first, (x, y, -0.05), random.choice((0, 1)) * math.pi + math.atan2(-x, y) * -0.35, 1.0 if k < 4 else 0.9)
    bpy.data.objects.remove(first)


def ninth():
    """An island in the lava in front of the Devil's mouth."""
    floor = textured("Floor", "volcanic_rock_tiles", (0.3, 0.24, 0.23), 0.85)
    rock = textured("Rock", "dark_rock", (0.2, 0.16, 0.16))
    iron = plain("Iron", (0.05, 0.032, 0.026), 0.85, 0.6)
    gold = plain("Gold", (0.4, 0.22, 0.07), 1.0, 0.4)
    glow = plain("Glow", (0, 0, 0), 0, 1, (1.0, 0.2, 0.02), 9)
    lava = bpy.data.materials.new("Lava")
    lava.use_nodes = True
    size = 1024
    # Cells of black crust with fire between them. Repeats without a seam.
    import numpy as np
    rng = np.random.default_rng(5)
    cells = rng.random((70, 2))
    grid = np.stack(np.meshgrid(np.arange(size) / size, np.arange(size) / size), -1)
    wave = 0.012 * np.stack([np.sin(TAU * (3 * grid[..., 1] + np.sin(TAU * 2 * grid[..., 0]) * 0.3)), np.sin(TAU * (4 * grid[..., 0] + 0.3))], -1)
    near = np.full((2, size, size), 9.0)
    for c in cells:
        d = np.abs(grid + wave - c)
        d = np.minimum(d, 1 - d)
        d = np.hypot(d[..., 0], d[..., 1])
        second = np.minimum(near[1], np.maximum(near[0], d))
        near = np.stack([np.minimum(near[0], d), second])
    gap = np.clip((near[1] - near[0]) / 0.05, 0, 1)
    heat = (1 - gap) ** 2.2 + 0.035 * (1 - np.clip(near[0] / 0.08, 0, 1))
    pixels = np.ones((size, size, 4), np.float32)
    pixels[..., 0], pixels[..., 1], pixels[..., 2] = np.clip(heat * 1.3, 0, 1), np.clip(heat ** 1.7 * 0.62, 0, 1), np.clip(heat ** 3 * 0.2, 0, 1)
    image = bpy.data.images.new("lava", size, size)
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = str(Path(bpy.app.tempdir) / "lava.png")
    image.file_format = "PNG"
    image.save()
    tree = lava.node_tree
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = image
    shader = tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.012, 0.009, 0.009, 1)
    shader.inputs["Roughness"].default_value = 0.8
    tree.links.new(node.outputs["Color"], shader.inputs["Emission Color"])
    shader.inputs["Emission Strength"].default_value = 7

    static = slabs(floor, (1.5, 3.1, 4.8, 6.6, 8.4))
    # A pentagram, glowing through the joints.
    for k in range(5):
        a, b = (math.pi / 2 + TAU * (k * 2 + j) / 5 for j in (0, 2))
        p, q = (Vector((math.cos(t), math.sin(t), 0)) * 3.0 for t in (a, b))
        n = (q - p).normalized().cross(Vector((0, 0, 1))) * 0.035
        static.append(place(build("line", [v + Vector((0, 0, 0.006)) for v in (p - n, q - n, q + n, p + n)], [(3, 2, 1, 0)], glow), CENTRE))
    static += [band("ring", r, w, glow, 0.006) for r, w in ((3.06, 0.07), (4.8, 0.03))]
    for i in range(10):
        crack(CENTRE + Vector((math.cos(i) * 4.8, math.sin(i) * 4.8, 0)), i + random.uniform(-0.4, 0.4), random.uniform(1.5, 3.4), 0.03, glow, static, limit=8.3)
    under = boulder("under", (9.0, 9.0, 4), rock, detail=5, flat=True, seed=5.1)
    static.append(place(under, CENTRE + Vector((0, 0, -0.98))))
    # A causeway to the gate.
    for k in range(5):
        static.append(box("way", (3.4, 1.2, 0.5), floor, (random.uniform(-0.1, 0.1), 10.4 + k * 1.22, -0.5 + random.uniform(-0.05, 0.02)), (0, 0, random.uniform(-0.04, 0.04)), edge=0.02))
    # Needles and cliffs.
    for i in range(26):
        side = -1 if i % 2 else 1
        h = random.uniform(1.5, 7.5)
        x, y = side * random.uniform(7.6, 18), random.uniform(5.5, 24)
        static.append(place(boulder("needle", (h * 0.17, h * 0.15, h * 0.75), rock, detail=4, seed=i + 3), (x, y, h * 0.1), (random.uniform(-0.12, 0.12), random.uniform(-0.12, 0.12), 0)))
    for i, (x, y, s, h) in enumerate([(-15, 25, 7, 14), (15, 26, 8, 16), (-30, 36, 11, 20), (31, 38, 12, 22), (0, 46, 16, 20)]):
        static.append(place(boulder("cliff", (s, s * 0.7, h), rock, detail=5, seed=i + 50), (x, y, -2)))
    static.append(box("shelf", (13, 8, 1.4), rock, (0, 19.5, -1.4)))
    for number, (x, y) in enumerate(((-4.4, 4.8), (4.4, 4.8), (-2.6, 10.6), (2.6, 10.6))):
        brazier(number, (x, y, 0), iron, glow, gold)
    # Seven chains, one for every fighter who comes here. All are broken.
    for k in range(7):
        a = math.pi * (k + 0.5) / 7
        post = CENTRE + Vector((math.cos(a) * 7.7, math.sin(a) * 7.2, 0))
        static.append(place(lathe("ring", [(0.2, 0), (0.22, 0.08), (0.1, 0.2), (0.12, 0.62), (0.2, 0.7), (0.06, 0.8)], iron, steps=12), post))
        inward = (CENTRE - post).normalized()
        points = [post + Vector((0, 0, 0.55)), post + inward * 0.35 + Vector((0, 0, 0.12)), post + inward * 0.9 + Vector((0.1, 0, 0.05)), post + inward * 1.6 + Vector((-0.15, 0.1, 0.05))]
        static.append(chain("chain", points, iron))
    dress("ninth", static)
    join(static, "ground")
    prop("demon", 8.2, (0, 17.4, -0.1))
    sea = [(-60, -14, -1.15), (60, -14, -1.15), (60, 70, -1.15), (-60, 70, -1.15)]
    build("lava", sea, [(0, 1, 2, 3)], lava, tile=9.0)
    for i in range(16):
        a = random.uniform(0.05, math.pi - 0.05)
        s = random.uniform(0.15, 0.7)
        stone = boulder(f"float_stone_{i}", (s, s * 0.8, s * 0.7), rock, detail=3, seed=i + 80)
        stone.location = CENTRE + Vector((math.cos(a) * 12, math.sin(a) * 12, random.uniform(0, 7)))
    # Chains that hang from the dark.
    for number, (x, y) in enumerate(((-6.2, 8.6), (6.4, 8.2), (-9.6, 12), (9.4, 12.4))):
        whole = chain(f"swing_chain_{number}", [Vector((0, 0, 0)), Vector((0, 0, -random.uniform(6, 8)))], iron, link=0.36, thick=0.055)
        whole.matrix_world = Matrix.Translation((x, y, 12))


name, out = sys.argv[-2:]
{"helheim": helheim, "cathedral": cathedral, "throne": throne, "masquerade": masquerade, "aerie": aerie, "ossuary": ossuary, "ninth": ninth}[name]()
export(out)
