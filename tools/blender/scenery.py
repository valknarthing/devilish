"""Larger scenery behind the fight: fire bowls, steps, the broken halo, lava falls and frozen waterfalls.

Random numbers come from `dice`, so that changes here do not move anything else in an arena.
"""
import math
import random

import numpy as np
from mathutils import Matrix, Vector, noise

import forge
from forge import clouds, crystal, curve, jewel, mix, rod, skin, step, surface, worn
from kit import boulder, build, join, lamp, lathe, place, scene

TAU = 2 * math.pi
dice = random.Random(41)


def aside(make, used=0):
    """Runs `make` without touching the numbers of the arena. `used` are thrown away afterwards."""
    state, forged = random.getstate(), forge.dice.getstate()
    out = make()
    random.setstate(state)
    forge.dice.setstate(forged)
    for _ in range(used):
        random.random()
    return out


# Fire bowls ----------------------------------------------------------------------------------

# What makes the bowls of an arena its own: iron, rust, trim and fire.
BOWLS = {
    "firmament": {"iron": (0.2, 0.17, 0.15), "dirt": (0.09, 0.05, 0.03), "trim": (0.8, 0.55, 0.24), "fire": (1.0, 0.25, 0.04)},
    "helheim": {"iron": (0.2, 0.23, 0.27), "dirt": (0.1, 0.13, 0.16), "trim": (0.5, 0.57, 0.64), "fire": (0.1, 0.62, 1.0)},
    "throne": {"iron": (0.17, 0.13, 0.14), "dirt": (0.08, 0.03, 0.03), "trim": (0.74, 0.47, 0.2), "fire": (1.0, 0.05, 0.08)},
    "ossuary": {"iron": (0.19, 0.19, 0.17), "dirt": (0.05, 0.11, 0.08), "trim": (0.56, 0.45, 0.22), "fire": (0.15, 1.0, 0.45)},
    "ninth": {"iron": (0.2, 0.14, 0.12), "dirt": (0.12, 0.045, 0.02), "trim": (0.6, 0.36, 0.14), "fire": (1.0, 0.2, 0.02)},
}


def coal(fire):
    """Black lumps with fire in their cracks."""
    size = 256
    rough, fine = clouds(size, 1.5, 71), clouds(size, 0.8, 72)
    split = step(0.09, 0.0, np.abs(clouds(size, 1.6, 73) - 0.5))
    heat = np.clip(split * 1.2 + step(0.62, 0.95, rough) * 0.8, 0, 1)
    ash = mix(np.array([0.02, 0.017, 0.016]) * (0.6 + fine[..., None]), (0.24, 0.22, 0.2), step(0.7, 1.0, fine) * (1 - heat))
    light = np.asarray(fire)[None, None] * heat[..., None] ** 1.3 + np.array([1.0, 0.8, 0.5]) * 0.25 * heat[..., None] ** 4
    return surface("Coal", ash, 0.6 * rough - 0.4 * split, 0.9, 0.0, 2.5, light, 7)


def bowl(kind):
    """A wrought tripod with a ribbed bowl. 1.46 m to its rim, the fire burns at the origin of the lamp."""
    style = BOWLS[kind]
    iron = worn("BowlIron", style["iron"], style["dirt"], 0.5, 0.42, 81)
    trim = worn("BowlTrim", style["trim"], [0.3 * c for c in style["trim"]], 0.4, 0.3, 84)
    parts = []
    # The bowl: hammered ribs outside, open and sooty inside.
    ribs, around = 14, 14 * 4
    outside = [(0.05, 1.10), (0.13, 1.115), (0.24, 1.155), (0.35, 1.225), (0.43, 1.31), (0.475, 1.395), (0.49, 1.435)]
    inside = [(0.455, 1.435), (0.42, 1.36), (0.3, 1.27), (0.0, 1.24)]
    rings = []
    for k, (r, z) in enumerate(outside + inside):
        swell = 0.05 * math.sin(math.pi * min(1, k / 6)) if k < len(outside) else 0
        rings.append([Vector((r * (1 + swell * abs(math.cos(ribs * a / 2)) ** 0.7) * math.cos(a), r * (1 + swell * abs(math.cos(ribs * a / 2)) ** 0.7) * math.sin(a), z))
                      for a in (TAU * i / around for i in range(around))])
    parts.append(skin("bowl", rings, iron, smooth=True, ends=False, tile=0.6))
    # A rolled rim with a twisted cord below it, and rivets.
    parts.append(lathe("rim", [(0.45, 1.43), (0.47, 1.47), (0.505, 1.485), (0.535, 1.47), (0.54, 1.44), (0.52, 1.415), (0.487, 1.41)], trim, steps=40, tile=0.5))
    cord = []
    for i in range(109):
        a = TAU * i / 108
        cord.append((Vector((math.cos(a), math.sin(a), 0)) * (0.482 + 0.008 * math.cos(a * 27)) + Vector((0, 0, 1.375 + 0.008 * math.sin(a * 27)))))
    parts.append(rod("cord", cord, [0.011] * len(cord), trim, 3, 0.4))
    for i in range(ribs):
        a = TAU * (i + 0.5) / ribs
        stud = lathe("stud", [(0.02, 0), (0.018, 0.009), (0.009, 0.016)], trim, steps=8)
        parts.append(place(stud, (0.44 * math.cos(a), 0.44 * math.sin(a), 1.32), (0, math.radians(118), a)))
    # Three legs that swing out, curl under the bowl and end in claws.
    for k in range(3):
        a = TAU * k / 3 + math.pi / 6
        line = curve([(0.36, 0, 1.24), (0.27, 0, 1.08), (0.1, 0, 0.84), (0.085, 0, 0.6), (0.17, 0, 0.36), (0.32, 0, 0.15), (0.4, 0, 0.045), (0.47, 0, 0.03)], 3)
        leg = rod("leg", line, [0.03 - 0.008 * math.sin(math.pi * i / (len(line) - 1)) for i in range(len(line))], iron, 6, 0.4)
        bits = [leg]
        scroll = curve([(0.12, 0, 0.72), (0.2, 0, 0.78), (0.27, 0, 0.7), (0.23, 0, 0.61), (0.17, 0, 0.65), (0.2, 0, 0.7)], 3)
        bits.append(rod("scroll", scroll, [0.016 * (1 - 0.5 * i / len(scroll)) for i in range(len(scroll))], iron, 4, 0.4))
        for turn in (-0.55, 0, 0.55):
            claw = curve([(0.43, 0, 0.05), (0.43 + 0.1 * math.cos(turn), 0.1 * math.sin(turn), 0.055), (0.43 + 0.17 * math.cos(turn), 0.17 * math.sin(turn), 0.004)], 4)
            bits.append(rod("claw", claw, [0.024 * (1 - 0.85 * i / (len(claw) - 1)) for i in range(len(claw))], trim, 4, 0.3))
        parts.append(place(join(bits, "leg"), (0, 0, 0), (0, 0, a)))
    # What holds the legs together: a knot, a ring and a drop that hangs from it.
    parts.append(lathe("knot", [(0.0, 0.47), (0.02, 0.5), (0.035, 0.54), (0.02, 0.57), (0.09, 0.6), (0.115, 0.64), (0.115, 0.69), (0.09, 0.73), (0.05, 0.76), (0.04, 0.9), (0.07, 1.0), (0.09, 1.1)], trim, steps=20, tile=0.4))
    hoop = [Vector((0.235 * math.cos(TAU * i / 40), 0.235 * math.sin(TAU * i / 40), 0.27)) for i in range(41)]
    parts.append(rod("hoop", hoop, [0.014] * 41, iron, 4, 0.4))
    # The crown.
    if kind == "firmament":
        for i in range(12):
            a, high = TAU * i / 12, 0.2 if i % 2 else 0.12
            ray = build("ray", [(-0.03, 0, 0), (0, -0.012, 0), (0.03, 0, 0), (0, 0.012, 0), (0, 0, high)], [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], trim, tile=0.4)
            parts.append(place(ray, (0.51 * math.cos(a), 0.51 * math.sin(a), 1.475), (0, 0, a + math.pi / 2)))
    elif kind == "helheim":
        for i in range(4):
            a = TAU * i / 4 + math.pi / 4
            line = curve([(0.5, 0, 1.44), (0.62, 0, 1.47), (0.71, 0, 1.58), (0.68, 0, 1.75), (0.61, 0, 1.84)], 5)
            horn = rod("horn", line, [0.036 * (1 - 0.93 * n / (len(line) - 1)) * (1 + 0.07 * (n % 2)) for n in range(len(line))], trim, 9, 0.4)
            parts.append(place(horn, (0, 0, 0), (0, 0, a)))
    elif kind == "throne":
        gem = forge.gemstone("BowlRuby", (0.42, 0.01, 0.03), (1.0, 0.02, 0.05), 1.3, 19)
        for i in range(8):
            a = TAU * i / 8 + math.pi / 8
            thorn = curve([(0.52, 0, 1.45), (0.6, 0, 1.5), (0.62, 0, 1.6), (0.585, 0, 1.68)], 4)
            parts.append(place(rod("thorn", thorn, [0.02 * (1 - 0.94 * n / (len(thorn) - 1)) for n in range(len(thorn))], iron, 6, 0.4), (0, 0, 0), (0, 0, a)))
            b = a + math.pi / 8
            parts.append(place(jewel(0.035, gem), (0.525 * math.cos(b), 0.525 * math.sin(b), 1.445), (0, math.pi / 2, b)))
    elif kind == "ossuary":
        for i in range(12):
            a, high = TAU * i / 12, 0.17 if i % 3 else 0.28
            tip = lathe("spike", [(0.016, 0), (0.022, 0.02), (0.012, 0.045), (0.02, 0.09), (0.0, high)], iron, steps=6)
            parts.append(place(tip, (0.51 * math.cos(a), 0.51 * math.sin(a), 1.475)))
    else:
        for i in range(6):
            a = TAU * i / 6 + math.pi / 6
            hook = curve([(0.5, 0, 1.42), (0.6, 0, 1.44), (0.66, 0, 1.36), (0.63, 0, 1.25), (0.56, 0, 1.24), (0.55, 0, 1.3)], 4)
            parts.append(place(rod("hook", hook, [0.017 * (1 - 0.7 * n / (len(hook) - 1)) for n in range(len(hook))], iron, 6, 0.4), (0, 0, 0), (0, 0, a)))
            spike = lathe("spike", [(0.02, 0), (0.024, 0.02), (0.0, 0.24)], trim, steps=6)
            parts.append(place(spike, (0.51 * math.cos(a), 0.51 * math.sin(a), 1.475)))
    # Real coals, heaped in the middle.
    burning = coal(style["fire"])
    parts.append(lathe("bed", [(0.44, 1.38), (0.25, 1.42), (0.02, 1.44)], burning, steps=20, tile=0.4))
    for i in range(38):
        a, d = i * 2.4, 0.4 * math.sqrt((i + 0.5) / 38)
        s = dice.uniform(0.035, 0.075)
        lump = boulder("coal", (s, s * dice.uniform(0.7, 1), s * dice.uniform(0.6, 0.9)), burning, detail=2 if i % 3 == 0 else 1, seed=i * 1.3, tile=0.25)
        parts.append(place(lump, (d * math.cos(a), d * math.sin(a), 1.455 + 0.07 * (1 - d / 0.4)), (dice.random() * 6, dice.random() * 6, 0)))
    return join(parts, "brazier")


_bowls = {}


def brazier(number, position, kind):
    """A fire bowl and the lamp above it. All of an arena share one mesh."""
    if kind not in _bowls:
        _bowls[kind] = bowl(kind)
        obj = _bowls[kind]
    else:
        obj = _bowls[kind].copy()
        scene.collection.objects.link(obj)
    obj.name = f"brazier_{number}"
    obj.matrix_world = Matrix.Translation(position) @ Matrix.Rotation(number * 0.7, 4, "Z")
    lamp(f"lamp_{number}", Vector(position) + Vector((0, 0, 1.6)))


def hoops(radius, low, high, mat):
    """The open rim of a round lamp: two rings with crossed bars and studs between them."""
    parts = []
    for z, thick in ((low, 0.024), (high, 0.018)):
        parts.append(rod("hoop", [(radius * math.cos(TAU * i / 48), radius * math.sin(TAU * i / 48), z) for i in range(49)], [thick] * 49, mat, 6, 0.4))
    for i in range(24):
        a, b = TAU * i / 24, TAU * (i + 1) / 24
        for start, end in ((a, b), (b, a)):
            parts.append(rod("bar", [(radius * math.cos(start), radius * math.sin(start), low), (radius * math.cos(end), radius * math.sin(end), high)], [0.008] * 2, mat, 4, 0.4))
    return parts


# Steps ---------------------------------------------------------------------------------------


def stairs(radius, count, rise, tread, stone, trim, position):
    """Hexagonal steps of hewn blocks with a moulded edge, worn in the middle, and a line of metal."""
    parts, corners, blocks, points = [], 6, 4, 6
    # How far a level lies behind the edge, and its height in parts of the rise.
    profile = [(0.075, 0.0), (0.075, 0.3), (0.075, 0.6), (0.04, 0.66), (0.012, 0.69), (0.0, 0.74), (0.0, 0.9), (0.02, 1.0)]
    for k in range(count):
        r = radius - tread * k
        side_length = r
        for c in range(corners):
            a, b = (Vector((r * math.cos(TAU * n / 6), r * math.sin(TAU * n / 6), 0)) for n in (c, c + 1))
            along, inwards = (b - a).normalized(), Vector((-(b - a).y, (b - a).x, 0)).normalized()
            cuts = [0.0] + sorted((n + dice.uniform(-0.18, 0.18)) / blocks for n in range(1, blocks)) + [1.0]
            for low, high in zip(cuts, cuts[1:]):
                sink, push, rings = dice.uniform(-0.006, 0.0), dice.uniform(-0.008, 0.008), []
                chips = [(dice.random(), dice.uniform(0.02, 0.05), dice.uniform(0.02, 0.06)) for _ in range(2)]
                gap = 0.004 / side_length
                for back, z in [*profile, (tread + 0.35, 1.0)]:
                    line = []
                    for n in range(points * 2 + 1):
                        t = low + gap + (high - low - 2 * gap) * n / (points * 2)
                        spot = a.lerp(b, t)
                        wear = 0.012 * noise.noise(Vector((spot.x * 3, spot.y * 3, k + z)))
                        # Feet have hollowed the front, blows have broken the edge.
                        hollow = 0.022 * math.exp(-((t - 0.5) / 0.2) ** 2) * (z > 0.9) * (0.4 if back > 0.1 else 1)
                        chip = sum(deep * max(0, 1 - abs((t - low) / (high - low) - at) / (wide * 4)) for at, wide, deep in chips) * (z > 0.65) * (back < 0.1)
                        # Mitred at the corners.
                        slant = back / math.sqrt(3)
                        shift = max(0, slant - t * side_length) - max(0, slant - (1 - t) * side_length)
                        line.append(spot + along * shift + inwards * (back + push + chip + (wear if 0.05 < z < 0.98 else 0)) + Vector((0, 0, rise * (k + z) + sink - hollow - chip * 0.6)))
                    rings.append(line)
                parts.append(skin("block", rings, stone, closed=False, ends=False, tile=1.3))
            inlay = [a.lerp(b, t) + inwards * 0.07 + Vector((0, 0, rise * (k + 0.3))) for t in (0.012, 0.988)]
            parts.append(rod("line", inlay, [0.011, 0.011], trim, 4, 0.5, smooth=False))
    return place(join(parts, "steps"), position)


# The halo ------------------------------------------------------------------------------------


def engraved(size=1024):
    """Gold with a scale, stars and circles. `u` runs along the ring, `v` across it."""
    h, w = size // 2, size
    v, u = np.meshgrid(np.linspace(0, 1, h), np.arange(w) / w, indexing="ij")
    line = lambda at, wide: step(wide, wide * 0.4, np.abs(v - at))
    cut = line(0.1, 0.012) + line(0.15, 0.006) + line(0.9, 0.012) + line(0.84, 0.006)
    # A scale, longer at every fifth stroke.
    for n, low in ((40, 0.76), (8, 0.68)):
        near = np.abs((u * n + 0.5) % 1 - 0.5) / n
        cut += step(0.0028, 0.001, near) * (v > low) * (v < 0.84)
    # Circles with stars of eight rays, and small moons between them.
    for n in range(4):
        x, y = (u - (n + 0.5) / 4 + 0.5) % 1 - 0.5, (v - 0.4) / 2
        d, a = np.hypot(x, y), np.arctan2(y, x)
        cut += step(0.004, 0.0015, np.abs(d - 0.1)) + step(0.003, 0.001, np.abs(d - 0.088))
        star = 0.03 + 0.052 * np.abs(np.cos(a * (4 if n % 2 else 2))) ** 6
        cut += step(0.006, -0.002, d - star) * 0.8
        x2 = (u - n / 4 + 0.5) % 1 - 0.5
        cut += step(0.004, -0.001, np.hypot(x2, y) - 0.026) * step(-0.001, 0.004, np.hypot(x2 - 0.012, y) - 0.022)
    cut = np.clip(cut, 0, 1)
    large, fine, lines = clouds(w, 1.6, 91)[:h], clouds(w, 0.8, 92)[:h], clouds(w, 1.0, 93, (0.08, 1))[:h]
    old = np.clip(step(0.5, 0.85, 0.7 * large + 0.3 * fine) * 0.75 + cut * 0.85, 0, 1)
    colour = mix(np.array([0.86, 0.6, 0.27]) * (0.75 + 0.35 * lines[..., None]), np.array([0.16, 0.08, 0.035]) * (0.6 + 0.8 * fine[..., None]), old)
    return surface("HaloGold", colour, 0.3 * large + 0.12 * lines - 0.9 * cut, np.clip(0.26 + 0.12 * lines + 0.4 * old, 0, 1), 1 - 0.6 * old, 2.6)


def halo_arc(start, end, gold, radius=10.5):
    """A piece of the ring: a moulded band with torn ends. In the plane y = 0, its middle at the origin."""
    steps = max(10, int((end - start) * 40))
    # Offset along the radius, depth, and where it lies on the picture.
    section = [(-0.5, 0.0, 0.0), (-0.47, -0.36, 0.03), (-0.36, -0.42, 0.08), (-0.32, -0.33, 0.12), (0.3, -0.38, 0.88), (0.34, -0.5, 0.92), (0.5, -0.46, 0.97), (0.58, 0.0, 1.0),
               (0.5, 0.46, 0.97), (0.34, 0.5, 0.92), (0.3, 0.38, 0.88), (-0.32, 0.33, 0.12), (-0.36, 0.42, 0.08), (-0.47, 0.36, 0.03)]
    torn = [[dice.uniform(-0.035, 0.035) for _ in section] for _ in range(2)]
    rings = []
    for i in range(steps + 1):
        a, line = start + (end - start) * i / steps, []
        for k, (r, depth, _) in enumerate(section):
            t = a + (torn[0][k] if i == 0 else torn[1][k] if i == steps else 0)
            dent = 0.05 * noise.noise(Vector((t * 5, r * 2, depth * 2)))
            line.append(Vector(((radius + r * 1.2 + dent) * math.cos(t), depth, (radius + r * 1.2 + dent) * math.sin(t))))
        rings.append(line)

    def uv(k, i):
        i %= len(section)
        return ((start + (end - start) * k / steps) * radius / 4.8, section[i][2])

    parts = [skin("arc", rings, gold, uv=uv)]
    # Rays like blades, each held by a collar with a round boss.
    count = max(1, int((end - start) / 0.26))
    for k in range(count):
        a = start + (end - start) * (k + 0.5) / count
        length, wide = (2.7, 0.27) if k % 2 == 0 else (1.35, 0.2)
        if dice.random() < 0.2:
            length *= 0.55
        d, t = Vector((math.cos(a), 0, math.sin(a))), Vector((-math.sin(a), 0, math.cos(a)))
        blade = []
        for level, (w, thick) in ((0, (0.7, 0.13)), (0.1, (1, 0.15)), (0.55, (0.62, 0.1)), (1, (0.02, 0.01))):
            at = d * (radius + 0.62 + length * level)
            blade.append([at + t * wide * w, at + Vector((0, -thick, 0)), at - t * wide * w, at + Vector((0, thick, 0))])
        parts.append(skin("ray", blade, gold, tile=2.4))
        collar = []
        for level, w in ((0, 1.25), (0.05, 1.4), (0.16, 1.4), (0.21, 1.2)):
            at = d * (radius + 0.6 + level)
            collar.append([at + t * wide * w * x + Vector((0, 0.24 * y, 0)) for x, y in ((1, 0.6), (0.6, 1), (-0.6, 1), (-1, 0.6), (-1, -0.6), (-0.6, -1), (0.6, -1), (1, -0.6))])
        parts.append(skin("collar", collar, gold, tile=2.4))
    return parts


# What runs down the rocks --------------------------------------------------------------------


class Rocks:
    """The rocks of an arena whose names begin with `names`, seen from the fight."""

    def __init__(self, static, names):
        self.all = [(o, o.matrix_world.copy(), o.matrix_world.inverted()) for o in static if o.name.startswith(names)]

    def front(self, x, z):
        hits = []
        for rock, place_, inverse in self.all:
            start, far = inverse @ Vector((x, 11, z)), inverse @ Vector((x, 60, z))
            found, at, _, _ = rock.ray_cast(start, (far - start).normalized())
            if found:
                hits.append((place_ @ at).y)
        return min(hits, default=None)


def molten(size=512):
    """Lava that flows along `v`: white in the middle, with a crust that tears at its banks."""
    v, u = np.meshgrid(np.arange(size) / size, np.linspace(0, 1, size), indexing="ij")
    drag, fine = clouds(size, 1.3, 101, (1, 0.22)), clouds(size, 1.1, 102, (1, 0.4))
    bank = np.abs(u - 0.5) * 2
    crust = step(0.45, 0.62, 0.62 * bank + 0.5 * drag + 0.18 * fine - 0.12)
    heat = np.clip((1 - crust) * (1.05 - 0.55 * bank ** 2) * (0.62 + 0.55 * drag), 0, 1)
    light = np.stack([np.clip(heat * 1.35, 0, 1), np.clip(heat ** 1.9 * 0.52, 0, 1), np.clip(heat ** 4 * 0.2, 0, 1)], -1)
    light[..., 0] += 0.16 * crust * step(0.5, 0.9, fine)
    dark = np.array([0.03, 0.02, 0.018]) * (0.5 + fine[..., None])
    return surface("LavaFall", dark, 0.8 * crust + 0.4 * drag, 0.85, 0.0, 2.2, light, 6.5)


def lava_falls(static, names, starts, end):
    """`starts` are (x, height, width). The streams cling to the rock, widen and split on their way."""
    rocks, mat, sides = Rocks(static, names), molten(), 6

    def stream(x, z, width, drift):
        rows, rate, seed, first = [], 0.27, dice.random() * 50, z
        while z > end:
            along = first - z
            x += rate * (0.55 * noise.noise(Vector((seed, along * 0.55, 0))) + drift)
            wide = width * min(1, 0.25 + along * 0.8) * (0.85 + 0.35 * noise.noise(Vector((seed, along * 1.2, 5))) + 0.03 * along)
            deep = [rocks.front(x + wide * (i / sides - 0.5) * 2, z) for i in range(sides + 1)]
            known = [y for y in deep if y is not None]
            if len(known) < sides // 2:
                break
            near = min(known)
            row = []
            for i, y in enumerate(deep):
                s = i / sides * 2 - 1
                # Over a step in the rock it falls freely.
                y = min(y if y is not None else near, near + 0.35)
                if rows:
                    y = min(y, rows[-1][i].y + 0.35)
                row.append(Vector((x + wide * s, y - 0.02 - 0.45 * wide * (1 - s * s), z)))
            rows.append(row)
            if width > 0.24 and along > 1.5 and dice.random() < 0.05:
                stream(x + wide * 0.5 * (1 if drift >= 0 else -1), z, width * 0.55, 0.5 * (1 if drift >= 0 else -1))
            z -= rate
        if len(rows) > 5:
            static.append(skin("fall", rows, mat, closed=False, ends=False, smooth=True, uv=lambda k, i: (0.03 + 0.94 * i / sides, seed - k * rate / (width * 7))))

    for x, z, width in starts:
        stream(x, z, width, 0.0)


def ice_falls(static, names, starts, end, mat):
    """`starts` are (x, height, width): frozen curtains of grown-together columns with a fringe of icicles."""
    rocks = Rocks(static, names)
    for x0, top, wide in starts:
        columns, rate, seed = max(16, int(wide / 0.055)), 0.3, dice.random() * 50
        rows = int((top - end) / rate)
        # Every column ends somewhere else; most reach the ground.
        length = [1.0 if noise.noise(Vector((i * 0.12, seed, 3))) > -0.12 else 0.5 + 0.5 * noise.noise(Vector((i * 0.3, seed, 9))) for i in range(columns + 1)]
        high = [1.6 * abs(noise.noise(Vector((i * 0.11, seed, 1)))) for i in range(columns + 1)]
        grid, before = [], [None] * (columns + 1)
        for k in range(rows + 1):
            line = []
            for i in range(columns + 1):
                s = i / columns * 2 - 1
                z = top - high[i] - (top - high[i] - end) * (k / rows) * length[i]
                x = x0 + wide / 2 * s * (0.8 + 0.25 * k / rows) + 0.05 * noise.noise(Vector((i * 0.6, z * 0.5, seed)))
                y = rocks.front(x, z)
                y = before[i] if y is None else y
                if y is None:
                    y = min((b for b in before if b is not None), default=15.0)
                if before[i] is not None:
                    y = min(y, before[i] + 0.05)
                before[i] = y
                # Ribs where water ran, thicker towards the ground, thin at both sides.
                bend = 0.9 * math.sin(i * 0.19 + seed) + 0.7 * noise.noise(Vector((i * 0.08, z * 0.35, seed)))
                rib = abs(math.sin(i * 0.55 + bend)) ** 0.7
                size = 0.55 + 0.75 * noise.noise(Vector((i * 0.13, z * 0.25, seed + 7)))
                knot = 0.5 + 0.5 * noise.noise(Vector((x * 3.0, z * 1.7, seed)))
                drip = 0.5 + 0.5 * noise.noise(Vector((x * 5.0, z * 0.9, seed + 3)))
                thick = (0.04 + 0.46 * rib * max(0.25, size) + 0.2 * knot * rib * (0.4 + k / rows) + 0.07 * drip) * (1 - s * s) ** 0.4
                if length[i] < 1:
                    thick *= 1 - (k / rows) ** 3
                line.append(Vector((x, y - thick, z)))
            grid.append(line)
        static.append(skin("fall", grid, mat, closed=False, ends=False, smooth=True, uv=lambda k, i, c=columns, r=rows, w=wide: (i / c * w * 0.7 + seed, 0.98 * (0.15 + 0.7 * k / r))))
        # Icicles on the upper edge and where a column ends in the air.
        for i in range(1, columns, 2):
            for at in ([rows // 7] if dice.random() < 0.5 else []) + ([rows] if length[i] < 1 else []):
                spot = grid[at][i]
                size = dice.uniform(0.35, 1.3)
                static.append(place(crystal("icicle", size, 0.028 + size * 0.03, mat, 6, 0), spot + Vector((0, -0.04, 0.12)), (math.pi, 0, dice.random() * 6)))
