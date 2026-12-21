"""Builds the arena "Shattered Firmament".

Usage: blender -b --factory-startup -P tools/blender/firmament.py -- OUT.glb
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).parent))
from clutter import dress
from kit import CENTRE, band, bevel, boulder, build, column, export, join, lamp, lathe, place, plain, prism, prop, textured

FLOOR = textured("Floor", "marble_01", (0.17, 0.165, 0.2), 0.62)
MARBLE = textured("Marble", "marble_rock_02", (0.30, 0.29, 0.33))
ROCK = textured("Rock", "dark_rock", (0.3, 0.27, 0.3))
GOLD = plain("Gold", (0.52, 0.33, 0.10), 1.0, 0.34)
IRON = plain("Iron", (0.035, 0.032, 0.036), 0.9, 0.5)
CRACK = plain("Crack", (0, 0, 0), 0, 1, (1.0, 0.25, 0.04), 7)


static = []

# The floor: rings of slabs around a medallion.
rings = [(1.3, 2.9, 8), (2.9, 4.7, 14), (4.7, 6.7, 20), (6.7, 8.9, 26), (8.9, 11.2, 32)]
medallion = [(1.28 * math.cos(a), 1.28 * math.sin(a)) for a in (2 * math.pi * i / 48 for i in range(48))]
static.append(place(bevel(prism("medallion", medallion, -0.5, 0, FLOOR), 0.015), CENTRE))
for number, (inner, outer, count) in enumerate(rings):
    for i in range(count):
        start = 2 * math.pi * (i + 0.5 * (number % 2)) / count
        end = start + 2 * math.pi / count
        edge = number == len(rings) - 1
        front = math.sin((start + end) / 2)
        if edge and random.random() < 0.22:
            continue
        rim = outer - (random.uniform(0, 0.9) if edge else 0.012)
        gap = 0.012 / inner
        steps = 5
        angles = [start + gap + (end - start - 2 * gap) * k / steps for k in range(steps + 1)]
        outline = [(inner + 0.012) * Vector((math.cos(a), math.sin(a))) for a in reversed(angles)]
        outline += [(rim + (random.uniform(-0.35, 0.2) if edge else 0)) * Vector((math.cos(a), math.sin(a))) for a in angles]
        slab = bevel(prism("slab", [tuple(p) for p in outline], -0.5, 0, FLOOR), 0.014)
        # Broken edge slabs sag, but never where somebody can stand.
        if edge and (front > 0.35 or front < -0.75) and random.random() < 0.6:
            middle = Vector((math.cos((start + end) / 2), math.sin((start + end) / 2), 0)) * inner
            slab.matrix_world = (Matrix.Translation(middle + Vector((0, 0, random.uniform(-0.35, -0.05))))
                                 @ Matrix.Rotation(random.uniform(0.03, 0.14), 4, Vector((-middle.y, middle.x, 0)).normalized())
                                 @ Matrix.Translation(-middle))
        else:
            slab.location.z = random.uniform(-0.012, 0)
        static.append(place(slab, CENTRE))


static += [band("inlay", r, w, GOLD, 0.004) for r, w in ((1.3, 0.09), (2.9, 0.05), (4.7, 0.12), (6.7, 0.05))]
# An eight-pointed star in the medallion and rays through the second ring.
star = []
for i in range(16):
    a = math.pi * i / 8
    r = (1.12 if i % 4 == 0 else 0.8) if i % 2 == 0 else 0.3
    star.append((r * math.cos(a), r * math.sin(a), 0.005))
static.append(place(build("star", star + [(0, 0, 0.005)], [(i, (i + 1) % 16, 16) for i in range(16)], GOLD), CENTRE))
for i in range(8):
    a = math.pi * i / 4 + math.pi / 8
    d, n = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
    ray = [d * 3.1 + n * 0.09, d * 4.5, d * 3.1 - n * 0.09, d * 2.95]
    static.append(place(build("ray", [v + Vector((0, 0, 0.005)) for v in ray], [(3, 2, 1, 0)], GOLD), CENTRE))

# Glowing cracks run outwards from the place where the star fell.
impact = Vector((0.8, 5.4, 0))


def crack(start, angle, length, width):
    points = [start.copy()]
    while length > 0:
        step = random.uniform(0.16, 0.5)
        angle += random.uniform(-0.55, 0.55)
        points.append(points[-1] + Vector((math.cos(angle), math.sin(angle), 0)) * step)
        length -= step
        if random.random() < 0.12 and width > 0.012:
            crack(points[-1], angle + random.choice((-1, 1)) * random.uniform(0.5, 1.0), length * 0.5, width * 0.6)
        if (points[-1] - CENTRE).length > 10:
            break
    verts, faces = [], []
    for i, p in enumerate(points):
        d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        n = Vector((-d.y, d.x, 0)) * width * (1 - i / len(points)) * random.uniform(0.5, 1.2)
        verts += [p - n + Vector((0, 0, 0.007)), p + n + Vector((0, 0, 0.007))]
    for i in range(len(points) - 1):
        faces.append((2 * i, 2 * i + 2, 2 * i + 3, 2 * i + 1))
    static.append(build("crack", verts, faces, CRACK))


for i in range(8):
    crack(impact, 2 * math.pi * i / 8 + random.uniform(-0.25, 0.25), random.uniform(3.5, 9), 0.028)

# The rock below.
under = boulder("under", (11.5, 11.5, 7), ROCK, detail=5, flat=True, seed=3.1)
static.append(place(under, CENTRE + Vector((0, 0, -1.45))))

# A half circle of columns.
heights = [2.1, None, 4.4, None, None, 3.2, None, 1.3]
for i, broken in enumerate(heights):
    a = math.radians(12 + 156 * i / 7)
    position = CENTRE + Vector((math.cos(a) * 9.4, math.sin(a) * 8.2, 0))
    static.append(place(column(f"column_{i}", MARBLE, GOLD, broken=broken), position, (0, 0, a)))


def architrave(i, j, tilt):
    ends = [CENTRE + Vector((math.cos(a) * 9.4, math.sin(a) * 8.2, 7.06)) for a in (math.radians(12 + 156 * k / 7) for k in (i, j))]
    span = ends[1] - ends[0]
    half = span.length / 2 + 0.5
    beam = [bevel(prism("beam", [(-half, -0.5), (half, -0.5), (half, 0.5), (-half, 0.5)], 0, 0.6, MARBLE), 0.03),
            prism("beam_gold", [(-half, -0.53), (half, -0.53), (half, 0.53), (-half, 0.53)], 0.22, 0.32, GOLD),
            bevel(prism("cornice", [(-half - 0.1, -0.66), (half + 0.1, -0.66), (half + 0.1, 0.66), (-half - 0.1, 0.66)], 0.6, 0.82, MARBLE), 0.04)]
    return place(join(beam, "architrave"), (ends[0] + ends[1]) / 2, (0, tilt, math.atan2(span.y, span.x)))


static.append(architrave(3, 4, 0))

# Rubble.
for i in range(46):
    a = random.uniform(0.1, math.pi - 0.1)
    d = random.uniform(5.6, 10.2)
    size = random.uniform(0.08, 0.42)
    stone = boulder("rubble", (size, size * 0.8, size * 0.7), MARBLE, detail=2, seed=i)
    static.append(place(stone, CENTRE + Vector((math.cos(a) * d, math.sin(a) * d * 0.9, size * 0.25)), (random.random() * 6, 0, random.random() * 6)))
fallen = lathe("fallen", [(0.46, 0), (0.45, 1.2), (0.43, 2.4), (0.43, 2.9)], MARBLE, steps=80, flute=0.11, top=2.6)
static.append(place(fallen, (-5.9, 6.6, 0.44), (math.pi / 2, 0, 1.1)))

# Fire bowls.
for number, (x, y) in enumerate(((-4.3, 4.6), (4.3, 4.6), (-8.3, 1.9), (8.3, 1.9))):
    bowl = [lathe("stand", [(0.34, 0), (0.3, 0.06), (0.07, 0.16), (0.055, 0.8), (0.09, 0.86), (0.055, 0.92), (0.07, 1.16)], IRON, steps=16),
            lathe("bowl", [(0.07, 1.14), (0.3, 1.2), (0.47, 1.4), (0.5, 1.46), (0.45, 1.45), (0.3, 1.33)], IRON, steps=24),
            lathe("rim", [(0.5, 1.43), (0.53, 1.46), (0.5, 1.49), (0.46, 1.46)], GOLD, steps=24),
            lathe("coals", [(0.44, 1.38), (0.3, 1.43), (0.1, 1.45)], CRACK, steps=12)]
    for k in range(4):
        a = math.pi * k / 2 + 0.4
        spike = prism("spike", [(-0.02, -0.05), (0.02, -0.05), (0, 0.06)], 0, 0.34, IRON)
        bowl.append(place(spike, (math.cos(a) * 0.5, math.sin(a) * 0.5, 1.42), (0, 0.25 * math.cos(a), a)))
    static.append(place(join(bowl, f"brazier_{number}"), (x, y, 0)))
    lamp(f"lamp_{number}", (x, y, 1.6))

# The mourning angel.
prop("angel", 6.6, (0, 7.6, 0))

dress("firmament", static)
join(static, "ground")

# The broken halo in the sky.
for number, (start, end) in enumerate(((0.2, 1.25), (1.4, 2.5), (2.7, 3.35), (3.75, 4.9), (5.0, 5.95))):
    verts, faces, parts = [], [], []
    steps = max(8, int((end - start) * 26))
    shape = [(-0.35, -0.3), (0.35, -0.42), (0.5, 0), (0.35, 0.42), (-0.35, 0.3)]
    for i in range(steps + 1):
        a = start + (end - start) * i / steps
        ragged = random.uniform(-0.03, 0.03) if i in (0, steps) else 0
        for r, depth in shape:
            rr = 10.5 + r * 1.2
            verts.append((rr * math.cos(a + ragged), depth, rr * math.sin(a + ragged)))
    n = len(shape)
    for i in range(steps):
        for k in range(n):
            m = (k + 1) % n
            faces.append((i * n + k, i * n + m, (i + 1) * n + m, (i + 1) * n + k))
    faces += [tuple(reversed(range(n))), tuple(range(steps * n, steps * n + n))]
    parts.append(build("arc", verts, faces, GOLD))
    count = max(1, int((end - start) / 0.26))
    for k in range(count):
        a = start + (end - start) * (k + 0.5) / count
        length = 2.6 if k % 2 == 0 else 1.2
        d, t = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), 0, math.cos(a)))
        base = d * 11.0
        spike = [base + t * 0.3, base + Vector((0, 0.16, 0)), base - t * 0.3, base - Vector((0, 0.16, 0)), base + d * length]
        parts.append(build("ray", spike, [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], GOLD))
    piece = join(parts, f"halo_{number}")
    middle = (start + end) / 2
    piece.location = Vector((math.cos(middle), 0, math.sin(middle))) * random.uniform(0.1, 1.0) + Vector((0, 25, 11.5))

# Islands drifting in the distance, and debris close by.
spots = [(-17, 19, 0.5, 4.2), (16, 23, 3.2, 5.2), (-28, 37, 6, 7), (30, 42, -1, 8), (-10, 46, -5, 6), (9, 33, -4.5, 3.6), (-21, 27, -5, 3.4)]
for number, (x, y, z, size) in enumerate(spots):
    parts = [boulder("island", (size, size * 0.8, size * 0.8), ROCK, detail=4, flat=True, seed=number * 1.7 + 9)]
    for k in range(1 + number % 3):
        a = 2.4 * k + number
        stump = column("ruin", MARBLE, GOLD, broken=None if k == 0 else random.uniform(1.4, 3.6))
        parts.append(place(stump, (math.cos(a) * size * 0.42, math.sin(a) * size * 0.3, size * 0.1), (random.uniform(-0.06, 0.06), random.uniform(-0.06, 0.06), a)))
    join(parts, f"float_island_{number}").location = (x, y, z)
for number in range(16):
    a = random.uniform(0.05, math.pi - 0.05)
    d = random.uniform(11.5, 16)
    size = random.uniform(0.2, 0.75)
    stone = boulder(f"float_stone_{number}", (size, size * 0.8, size * 0.75), MARBLE if number % 3 else ROCK, detail=3, seed=number + 40)
    stone.location = CENTRE + Vector((math.cos(a) * d, math.sin(a) * d, random.uniform(-1, 6.5)))
drum = lathe("float_drum", [(0.46, 0), (0.45, 0.8), (0.43, 1.7)], MARBLE, steps=80, flute=0.11, top=1.4)
drum.location, drum.rotation_euler = (6.6, 9.8, 4.6), (0.9, 0.5, 0.3)

export(sys.argv[-1])
