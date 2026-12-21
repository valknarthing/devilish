"""Small things that make an arena look lived in, and silhouettes far away.

`dress(NAME, static)` adds them to an arena before its parts are joined. They have random numbers of
their own, so changes here do not move anything else. Nothing stands in front of the fight: everything
is at least 4 metres behind it or to the side of the fires, out of the way of the stage kills.
"""
import math
import random

from mathutils import Matrix, Vector

import forge
from forge import jewel, load, worn
from kit import boulder, build, join, lathe, place, plain, prism, textured

TAU = 2 * math.pi
dice = random.Random(11)


def around(low, high, y0=1.6, depth=0.95, spread=0.12):
    """A place in the half circle behind the fight."""
    a = dice.uniform(spread, math.pi - spread)
    d = dice.uniform(low, high)
    return math.cos(a) * d, y0 + math.sin(a) * d * depth


def block(name, size, mat, position=(0, 0, 0), turn=(0, 0, 0)):
    x, y, z = size[0] / 2, size[1] / 2, size[2]
    return place(prism(name, [(-x, -y), (x, -y), (x, y), (-x, y)], 0, z, mat), position, turn)


def pipe(name, points, radii, mat, sides=6):
    verts, faces = [], []
    points = [Vector(p) for p in points]
    for k, p in enumerate(points):
        d = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        a = d.cross(Vector((0.31, 0.95, 0.1))).normalized()
        b = d.cross(a)
        verts += [p + (a * math.cos(TAU * i / sides) + b * math.sin(TAU * i / sides)) * radii[k] for i in range(sides)]
    for k in range(len(points) - 1):
        faces += [(k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i) for i in range(sides)]
    faces += [tuple(reversed(range(sides))), tuple(range((len(points) - 1) * sides, len(points) * sides))]
    return build(name, verts, faces, mat, smooth=True)


def rubble(static, mat, count, low, high, size=(0.05, 0.4), y0=1.6):
    for i in range(count):
        # Many small stones, few large ones.
        s = size[0] + (size[1] - size[0]) * dice.random() ** 3
        x, y = around(low, high, y0)
        stone = boulder("rubble", (s, s * dice.uniform(0.6, 1), s * dice.uniform(0.45, 0.9)), mat, detail=2, seed=i * 0.7 + 100)
        static.append(place(stone, (x, y, s * 0.2), (0, 0, dice.random() * 6)))


def armoury(kind):
    """The weapons that lie about in an arena, as functions that make one."""
    pick, chance = dice.choice, dice.random
    red = {"rough": 0.9}

    def found(path, height, faces, tint=(1, 1, 1), rough=1.0, down=True, **extra):
        """A weapon from a file, stuck in the ground with its head or its point."""
        make = load(f"props/{path}/{path}.gltf", faces, 512, tint, rough, height=height, **extra)

        def one():
            thing = make()
            return place(thing, (0, 0, height - 0.12), (math.pi, 0, 0)) if down else thing
        return one

    if kind == "firmament":
        steel, gold = worn("AngelSteel", (0.74, 0.72, 0.68), (0.26, 0.17, 0.1), 0.3, 0.26, 61), worn("AngelGold", (0.86, 0.62, 0.28), (0.25, 0.13, 0.05), 0.4, 0.3, 64)
        style = dict(steel=steel, fit=gold, guard="wing", pommel="disc", grip=plain("PaleLeather", (0.2, 0.13, 0.09), 0, 0.6), wood=plain("Ash", (0.12, 0.07, 0.04), 0, 0.6),
                     light=plain("HolyLight", (0, 0, 0), 0, 1, (1.0, 0.62, 0.25), 4))
        long = [lambda: forge.sword(style, dice.uniform(1.0, 1.35), 0.06, chance() < 0.2)] * 5 + [lambda: forge.spear(style, dice.uniform(1.9, 2.5))] * 3
        flat = [found("kite_shield", 1.15, 1100, (0.9, 0.8, 0.68), down=False)]
    elif kind == "helheim":
        steel, iron = worn("NorthSteel", (0.5, 0.55, 0.6), (0.2, 0.23, 0.27), 0.45, 0.32, 71), worn("NorthIron", (0.3, 0.33, 0.37), (0.13, 0.12, 0.13), 0.5, 0.45, 74)
        style = dict(steel=steel, fit=iron, guard="north", pommel="lobes", grip=plain("DarkLeather", (0.05, 0.035, 0.03), 0, 0.7), wood=plain("Fir", (0.075, 0.06, 0.055), 0, 0.7))
        ice = plain("Rime", (0.5, 0.66, 0.78), 0.0, 0.16, (0.06, 0.2, 0.34), 0.25)

        def frozen(make):
            def one():
                parts = [make()]
                # Ice has crept up from the ground.
                for _ in range(5):
                    spike = forge.crystal("rime", dice.uniform(0.1, 0.32), dice.uniform(0.022, 0.05), ice, 6, 0)
                    parts.append(place(spike, (dice.uniform(-0.09, 0.09), dice.uniform(-0.09, 0.09), -0.02), (dice.uniform(-0.45, 0.45), dice.uniform(-0.45, 0.45), 0)))
                return join(parts, "frozen")
            return one

        long = [frozen(lambda: forge.sword(style, dice.uniform(0.85, 1.1), 0.075))] * 4 + [frozen(found("wooden_axe_03", 0.95, 1000, (0.6, 0.66, 0.74)))] * 3 + [frozen(lambda: forge.spear(style, dice.uniform(1.7, 2.3)))] * 2
        flat = [found("kite_shield", 1.05, 1100, (0.42, 0.55, 0.72), down=False)]
    elif kind == "throne":
        steel, gold = worn("BlackSteel", (0.2, 0.17, 0.19), (0.17, 0.03, 0.035), 0.35, 0.2, 81), worn("BloodGold", (0.8, 0.52, 0.22), (0.2, 0.06, 0.03), 0.4, 0.28, 84)
        ruby = forge.gemstone("SmallRuby", (0.4, 0.01, 0.03), (1.0, 0.03, 0.06), 1.6, 87)
        style = dict(steel=steel, fit=gold, guard="thorn", pommel="gem", gem=ruby, grip=plain("RedLeather", (0.14, 0.012, 0.018), 0, 0.5), wood=plain("Ebony", (0.022, 0.014, 0.016), 0, 0.35), barbs=True)
        long = [lambda: forge.sword(style, dice.uniform(1.05, 1.3), 0.042, chance() < 0.15)] * 4 + [lambda: forge.spear(style, dice.uniform(2.0, 2.6))] * 4 + [found("antique_estoc", 1.4, 1100, (0.62, 0.5, 0.52))]
        flat = [found("kite_shield", 1.1, 1100, (0.5, 0.2, 0.2), down=False)]
    elif kind == "aerie":
        steel = worn("RustySteel", (0.42, 0.4, 0.38), (0.24, 0.11, 0.05), 0.75, 0.45, 91)
        style = dict(steel=steel, fit=steel, guard="cross", pommel="disc", grip=plain("OldLeather", (0.08, 0.05, 0.035), 0, 0.8), wood=plain("GreyWood", (0.06, 0.05, 0.042), 0, 0.85), feathers=plain("Plume", (0.02, 0.2, 0.23), 0, 0.6))
        dull = (0.62, 0.5, 0.42)
        long = ([lambda: forge.sword(style, dice.uniform(0.85, 1.2), 0.06, chance() < 0.3)] * 3 + [lambda: forge.spear(style, dice.uniform(1.6, 2.4))] * 3
                + [found("ornate_war_hammer", 0.95, 1000, dull, 1.4), found("ornate_medieval_mace", 0.8, 1300, dull, 1.4), found("wooden_axe_03", 0.9, 1000, dull, 1.2), found("antique_estoc", 1.3, 1100, dull, 1.4)])
        flat = [found("kite_shield", 1.1, 1100, (0.6, 0.58, 0.55), down=False)]
    else:
        steel, iron = worn("BurntSteel", (0.32, 0.24, 0.21), (0.09, 0.05, 0.04), 0.6, 0.4, 95), worn("BlackIronFit", (0.16, 0.12, 0.11), (0.1, 0.04, 0.03), 0.5, 0.5, 98)
        style = dict(steel=steel, fit=iron, guard="bar", pommel="disc", grip=plain("Char", (0.02, 0.016, 0.015), 0, 0.9), wood=plain("BurntWood", (0.03, 0.022, 0.02), 0, 0.85))
        hot = plain("HotSteel", (0.05, 0.01, 0.0), 0.5, 0.6, (1.0, 0.2, 0.02), 5)

        def heated(make):
            def one():
                thing = make()
                if chance() < 0.4:
                    # The ground still heats what sticks in it.
                    ring = lathe("ember", [(0.0, 0.0), (0.06, 0.0), (0.045, 0.02), (0.0, 0.03)], hot, steps=9)
                    thing = join([thing, ring], "heated")
                return thing
            return one

        dark = (0.42, 0.33, 0.3)
        long = [heated(lambda: forge.sword(style, dice.uniform(1.0, 1.35), 0.068, chance() < 0.25))] * 4 + [heated(found("ornate_war_hammer", 1.05, 1000, dark, 1.2)), heated(found("ornate_medieval_mace", 0.9, 1300, dark, 1.2)), heated(found("wooden_axe_03", 1.0, 1000, dark))] + [lambda: forge.spear(style, dice.uniform(1.8, 2.4))] * 2
        flat = [found("kite_shield", 1.15, 1100, (0.42, 0.24, 0.2), down=False)]
    return long, flat


def weapons(static, kind, count, low, high, y0=1.6):
    """What is left of those who lost."""
    long, flat = armoury(kind)
    for i in range(count):
        x, y = around(low, high, y0)
        if i % 5 == 4:
            # A shield lies on its back or leans on a stone.
            thing = place(dice.choice(flat)(), (0, 0, 0), (-math.pi / 2 + dice.choice((0.03, 0.03, 0.75)), 0, 0))
            static.append(place(thing, (x, y, 0.1), (0, 0, dice.random() * 6)))
            continue
        thing = dice.choice(long)()
        lean = (dice.uniform(-0.38, 0.38), dice.uniform(-0.38, 0.38), dice.uniform(-0.9, 0.9))
        static.append(place(thing, (x, y, 0), lean))


def banner(static, cloth, metal, position, width=1.3, height=3.4, turn=0.0, stand=False):
    """Hangs from a pole, torn at its lower end."""
    x0, y0, z0 = position
    verts, faces = [], []
    ragged = [dice.uniform(0.0, 0.9) ** 2 for _ in range(11)]
    for k in range(13):
        t = k / 12
        for c in range(11):
            u = c / 10 - 0.5
            z = -height * t * (1 - 0.3 * ragged[c] * t)
            verts.append((u * width * (1 - 0.08 * math.sin(t * 3)), 0.07 * math.sin(c * 1.4 + 2.2 * t) * (0.3 + t), z))
    faces = [(k * 11 + c, (k + 1) * 11 + c, (k + 1) * 11 + c + 1, k * 11 + c + 1) for k in range(12) for c in range(10)]
    # Both sides are seen.
    back = [tuple(reversed(f)) for f in faces]
    parts = [build("banner", verts, faces, cloth, smooth=True, tile=1.2), build("banner", [(x, y + 0.012, z) for x, y, z in verts], back, cloth, smooth=True, tile=1.2),
             place(pipe("pole", [(-width * 0.6, 0, 0), (width * 0.6, 0, 0)], [0.03, 0.03], metal), (0, 0, 0.02))]
    if stand:
        parts.append(pipe("mast", [(0, 0.06, -z0), (0, 0.06, 0.4)], [0.045, 0.03], metal))
        parts.append(place(lathe("tip", [(0.05, 0), (0.08, 0.06), (0.0, 0.34)], metal, steps=8), (0, 0.06, 0.38)))
    static.append(place(join(parts, "banner"), (x0, y0, z0), (0, 0, turn)))


def skull(bone, dark=None, far=False):
    """A skull in the colour of the material `bone`; `far` ones have fewer faces."""
    colour = bone.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value
    tint = tuple(round(min(1.0, c * 1.75), 2) for c in colour[:3])
    if far:
        make = load("arenas/skull.glb", 360, 512, tint, height=0.25)
    elif dice.random() < 0.3:
        # Some have lost their jaw.
        make = load("arenas/skull.glb", 1200, 1024, tint, height=0.2, keep=jawless)
    else:
        make = load("arenas/skull.glb", 1500, 1024, tint, height=0.25)
    return make()


def jawless(height):
    return height > 0.29


def skulls(static, bone, dark, count, low, high, y0=1.6):
    for _ in range(count):
        x, y = around(low, high, y0)
        # They look at the fight.
        turn = math.atan2(x, -(y - 1.0)) + math.pi + dice.uniform(-0.7, 0.7)
        static.append(place(skull(bone, dark), (x, y, 0), (dice.uniform(-0.2, 0.3), dice.uniform(-0.4, 0.4), turn)))


def skull_heap(static, bone, dark, position, radius, count):
    for i in range(count):
        t = i / count
        a, r = i * 2.4, radius * math.sqrt(1 - t) * dice.uniform(0.8, 1.05)
        x, y = position[0] + math.cos(a) * r, position[1] + math.sin(a) * r * 0.7
        turn = math.atan2(x - position[0], -(y - position[1])) * 0.6
        static.append(place(skull(bone, dark, far=True), (x, y, position[2] + t * radius * 0.85), (dice.uniform(-0.3, 0.3), dice.uniform(-0.3, 0.3), turn + dice.uniform(-0.5, 0.5))))


def coffin(static, wood, metal, position, turn, open_by=0.35, scale=1.0):
    shape = [(-0.22, -0.95), (0.22, -0.95), (0.36, 0.45), (0.22, 0.95), (-0.22, 0.95), (-0.36, 0.45)]
    lid = [(x * 1.08, y * 1.04) for x, y in shape]
    cross = [block("bar", (0.07, 0.95, 0.02), metal, (0, 0.05, 0.07)), block("bar", (0.4, 0.07, 0.02), metal, (0, 0.28, 0.07))]
    top = place(join([prism("lid", lid, 0, 0.07, wood)] + cross, "lid"), (open_by, 0.08, 0.45), (0, 0.10 if open_by else 0, open_by * 0.35))
    whole = join([prism("box", shape, 0, 0.45, wood), top], "coffin")
    static.append(place(whole, position, (0, 0, turn)))


def tomb(static, stone, metal, position, turn):
    """A stone chest with a sleeping figure on its lid."""
    parts = [block("base", (1.1, 2.4, 0.18), stone), block("chest", (0.9, 2.2, 0.6), stone, (0, 0, 0.18)), block("lid", (1.08, 2.36, 0.12), stone, (0, 0, 0.78)),
             place(boulder("body", (0.25, 0.78, 0.17), stone, detail=3, seed=4.0), (0, -0.12, 0.95)), place(boulder("head", (0.12, 0.14, 0.13), stone, detail=3, seed=2.0), (0, 0.84, 1.0)),
             block("sword", (0.06, 1.1, 0.04), metal, (0, -0.1, 1.09)), block("guard", (0.32, 0.05, 0.04), metal, (0, 0.28, 1.09))]
    for k in range(4):
        for side in (-1, 1):
            parts.append(block("rib", (0.06, 0.1, 0.5), stone, (side * 0.47, -0.82 + k * 0.55, 0.22)))
    static.append(place(join(parts, "tomb"), position, (0, 0, turn)))


def book(leather, paper, opened=False):
    if opened:
        parts = [place(block("half", (0.2, 0.28, 0.02), leather, (side * 0.1, 0, 0)), (0, 0, 0.02), (0, -side * 0.12, 0)) for side in (-1, 1)]
        parts += [place(block("page", (0.18, 0.26, 0.025), paper, (side * 0.095, 0, 0.02)), (0, 0, 0.02), (0, -side * 0.12, 0)) for side in (-1, 1)]
    else:
        parts = [block("cover", (0.22, 0.3, 0.012), leather), block("pages", (0.2, 0.28, 0.045), paper, (0.004, 0, 0.012)), block("cover", (0.22, 0.3, 0.012), leather, (0, 0, 0.057))]
    return join(parts, "book")


def books(static, leather, paper, spots):
    for x, y, count in spots:
        for k in range(count):
            static.append(place(book(leather[k % len(leather)], paper), (x + dice.uniform(-0.03, 0.03), y + dice.uniform(-0.03, 0.03), k * 0.07), (0, 0, dice.uniform(-0.5, 0.5))))
        for _ in range(2):
            static.append(place(book(leather[0], paper, dice.random() < 0.6), (x + dice.uniform(-0.8, 0.8), y + dice.uniform(-0.5, 0.5), 0), (0, 0, dice.random() * 6)))


def bottle(glass):
    """Blown by hand, with a deep foot. Some have lost their neck."""
    whole = [(0.0, 0.02), (0.03, 0.004), (0.043, 0.0), (0.048, 0.012), (0.049, 0.09), (0.046, 0.15), (0.034, 0.185), (0.018, 0.21), (0.0145, 0.24), (0.0145, 0.29), (0.02, 0.293), (0.02, 0.303), (0.0145, 0.306), (0.0, 0.3)]
    if dice.random() < 0.3:
        return lathe("bottle", [*whole[:7], (0.026, 0.196), (0.02, 0.18), (0.0, 0.03)], glass, steps=18, top=0.19)
    return lathe("bottle", whole, glass, steps=18)


def goblet(metal=None):
    """One of three old cups."""
    kind = dice.choice(("brass_goblet_01", "brass_goblet_02", "brass_goblet_03"))
    return load("props/brass_goblets/brass_goblets.gltf", 900, 512, (0.95, 0.78, 0.58), only=kind, height=0.2)()


def mask(colour, trim):
    """A half mask with a nose, lying on its back."""
    verts, faces = [], []
    for j in range(9):
        for i in range(13):
            u, v = i / 6 - 1, j / 4 - 1
            edge = 1 - 0.18 * u * u
            nose = 0.045 * math.exp(-(u * 5) ** 2 - ((v + 0.5) * 2.5) ** 2)
            verts.append((u * 0.1, v * 0.055 * edge + 0.012 * abs(u), 0.055 * math.sqrt(max(0.0, 1 - 0.9 * u * u)) + nose))
    for j in range(8):
        for i in range(12):
            u, v = (i + 0.5) / 6 - 1, (j + 0.5) / 4 - 1
            if (abs(u) - 0.45) ** 2 / 0.05 + (v - 0.05) ** 2 / 0.08 < 1:
                continue
            faces.append((j * 13 + i, j * 13 + i + 1, (j + 1) * 13 + i + 1, (j + 1) * 13 + i))
    parts = [build("mask", verts, faces, colour, smooth=True)]
    for side in (-1, 1):
        parts.append(place(lathe("curl", [(0.012, 0), (0.0, 0.09)], trim, steps=6), (side * 0.085, 0.04, 0.02), (-1.3, side * 0.5, 0)))
    return join(parts, "mask")


def lantern(metal, flame):
    parts = [lathe("floor", [(0.0, 0), (0.11, 0), (0.11, 0.02), (0.0, 0.03)], metal, steps=6), lathe("roof", [(0.13, 0.3), (0.1, 0.34), (0.03, 0.42), (0.0, 0.43)], metal, steps=6),
             lathe("flame", [(0.01, 0.05), (0.03, 0.09), (0.018, 0.16), (0.0, 0.22)], flame, steps=8)]
    for k in range(6):
        a = TAU * k / 6
        parts.append(pipe("bar", [(math.cos(a) * 0.1, math.sin(a) * 0.1, 0.02), (math.cos(a) * 0.1, math.sin(a) * 0.1, 0.31)], [0.007, 0.007], metal, sides=4))
    return join(parts, "lantern")


def hanging(static, thing, metal, position, top):
    x, y, z = position
    static.append(place(thing, position))
    static.append(pipe("line", [(x, y, z + 0.42), (x, y, top)], [0.012, 0.012], metal, sides=4))


def cage(metal, bone, dark):
    """An iron cage; whoever sat in it is still there."""
    parts = [lathe("ring", [(0.42 * s, z), (0.45 * s, z + 0.02), (0.42 * s, z + 0.05), (0.39 * s, z + 0.02), (0.42 * s, z)], metal, steps=16) for z, s in ((0, 1), (0.7, 1.05), (1.35, 0.8))]
    parts.append(lathe("floor", [(0.0, 0), (0.42, 0.0), (0.42, 0.03), (0.0, 0.03)], metal, steps=16))
    for k in range(10):
        a = TAU * k / 10
        points = [(math.cos(a) * r, math.sin(a) * r, z) for r, z in ((0.42, 0.02), (0.44, 0.72), (0.34, 1.37), (0.03, 1.7))]
        parts.append(pipe("bar", points, [0.014] * 4, metal, sides=5))
    parts.append(place(skull(bone, dark), (0.08, -0.1, 0.04), (0.2, 0.2, 0.3)))
    for k in range(5):
        a = dice.random() * 3
        parts.append(place(pipe("bone", [(-0.2, 0, 0), (0.2, 0, 0)], [0.02, 0.016], bone, sides=5), (dice.uniform(-0.1, 0.1), dice.uniform(-0.1, 0.1), 0.06 + 0.03 * k), (0, 0.1, a)))
    return join(parts, "cage")


def tower(static, stone, glow, position, height, width, spire=1.0):
    """A far tower with lit windows."""
    ring = [(width * math.cos(TAU * k / 8), width * math.sin(TAU * k / 8)) for k in range(8)]
    wide = [(x * 1.2, y * 1.2) for x, y in ring]
    parts = [prism("body", ring, 0, height, stone), prism("crown", wide, height, height * 1.05, stone),
             lathe("spire", [(width * 1.05, height * 1.05), (width * 0.45, height * (1.05 + 0.22 * spire)), (0.0, height * (1.05 + 0.6 * spire))], stone, steps=8)]
    for k in range(4):
        x, y = wide[2 * k]
        parts.append(place(lathe("turret", [(width * 0.2, -height * 0.12), (width * 0.24, 0), (width * 0.24, height * 0.08), (0.0, height * 0.3 * spire + height * 0.08)], stone, steps=6), (x, y, height)))
    for k in range(int(height * 0.8)):
        x = dice.uniform(-0.55, 0.55) * width
        z = dice.uniform(0.3, 0.97) * height
        parts.append(block("window", (width * 0.05, 0.1, width * 0.17), glow, (x, -width * 0.96 + abs(x) * 0.3, z)))
    static.append(place(join(parts, "tower"), position, (0, 0, dice.uniform(-0.1, 0.1))))


def streams(static, mat, names, starts, end, flat=0.05, sides=7):
    """Lava or ice that runs down over the rocks called `names`, from (x, height), `width` thick."""
    rocks = [(o, o.matrix_world.inverted()) for o in static if o.name.startswith(names)]

    def surface(x, z):
        """The nearest rock behind the fight, seen from the front."""
        hits = []
        for rock, inverse in rocks:
            start, far = inverse @ Vector((x, 11, z)), inverse @ Vector((x, 60, z))
            found, at, _, _ = rock.ray_cast(start, (far - start).normalized())
            if found:
                hits.append((rock.matrix_world @ at).y)
        return min(hits, default=None)

    def flush(path, width):
        if len(path) > 3:
            radii = [width * (0.35 + 0.65 * k / len(path)) * dice.uniform(0.7, 1.3) for k in range(len(path))]
            radii[0] = width * 0.1
            static.append(pipe("fall", path, radii, mat, sides=sides))

    for x, z, width in starts:
        path = []
        while z > end:
            y = surface(x, z)
            # Where one rock ends and the next is far behind, the stream begins again.
            if path and (y is None or abs(y - path[-1][1]) > 0.9):
                flush(path, width)
                path = []
            if y is not None:
                path.append((x, y - flat, z))
            x += dice.uniform(-0.16, 0.16)
            z -= 0.3
        flush(path, width)


# ---------------------------------------------------------------------------------------------


def firmament(static):
    marble = textured("Debris", "marble_rock_02", (0.42, 0.36, 0.32), 0.9)
    steel = plain("OldSteel", (0.32, 0.3, 0.29), 1.0, 0.42)
    gold = plain("OldGold", (0.42, 0.27, 0.1), 1.0, 0.45)
    wood = plain("Shaft", (0.05, 0.03, 0.02), 0, 0.7)
    cloth = plain("Cloth", (0.2, 0.018, 0.012), 0, 0.85)
    rubble(static, marble, 130, 5.4, 10.2, (0.04, 0.34))
    # The swords of an army of angels.
    weapons(static, "firmament", 26, 5.6, 9.2)
    for x, y, turn in ((-7.9, 5.6, 0.35), (8.0, 5.9, -0.35), (-10.6, 8.4, 0.3), (10.9, 8.0, -0.3)):
        banner(static, cloth, gold, (x, y, dice.uniform(3.2, 4.2)), 1.2, dice.uniform(2.0, 2.8), turn, stand=True)


def helheim(static):
    wood = textured("Wreck", "bark_brown_02", (0.3, 0.3, 0.34))
    steel = plain("ColdSteel", (0.3, 0.34, 0.38), 1.0, 0.4)
    bone = plain("ColdBone", (0.42, 0.42, 0.42), 0, 0.6)
    dark = plain("Dark", (0.01, 0.01, 0.012), 0, 0.9)
    cloth = plain("Sail", (0.07, 0.1, 0.15), 0, 0.9)
    snow = textured("LooseSnow", "snow_02", (0.52, 0.62, 0.78), 0.9)
    light = plain("ColdLight", (0, 0, 0), 0, 1, (0.2, 0.6, 1.0), 5)
    stone = textured("FarStone", "dark_rock", (0.2, 0.25, 0.32))
    # Longships that brought the dead, crushed by the ice.
    for x0, y0, turn, length in ((-8.6, 7.8, 0.5, 6.2), (9.2, 9.0, -0.45, 7.0)):
        parts = []
        for k in range(10):
            t = k / 9 * 2 - 1
            w, h = 1.25 * (1 - 0.75 * t * t), 1.0 + 1.5 * t ** 4
            for side in (-1, 1):
                if dice.random() < 0.15:
                    continue
                cut = dice.uniform(0.6, 1.0)
                points = [(t * length / 2, side * w * math.sin(s * cut * 1.5), h * (1 - math.cos(s * cut * 1.5))) for s in (0, 0.25, 0.5, 0.75, 1)]
                parts.append(pipe("rib", points, [0.08, 0.07, 0.06, 0.05, 0.035], wood))
        for side in (-1, 1):
            for row in (0.45, 0.75):
                line = [(t * length / 2, side * 1.25 * (1 - 0.75 * t * t) * math.sin(row * 1.5) * 1.03, (1.0 + 1.5 * t ** 4) * (1 - math.cos(row * 1.5))) for t in (i / 6 - 1 for i in range(int(dice.uniform(8, 13))))]
                parts.append(pipe("plank", line, [0.075] * len(line), wood, sides=4))
        stem = [(length / 2 * (0.98 + 0.12 * math.sin(s * 2)), 0, 0.2 + 3.1 * s) for s in (0, 0.3, 0.6, 0.85, 1)]
        parts.append(pipe("stem", stem, [0.13, 0.12, 0.1, 0.09, 0.16], wood, sides=8))
        parts.append(pipe("mast", [(0, 0, 0), (0.3, 0.2, 3.6)], [0.1, 0.07], wood, sides=8))
        ship = place(join(parts, "ship"), (0, 0, -0.1), (0.22, 0, 0))
        static.append(place(ship, (x0, y0, 0.1), (0, 0, turn)))
        # The wind has filled them with snow.
        static.append(place(boulder("drift", (length * 0.4, 0.95, 0.5), snow, detail=3, seed=x0), (x0, y0, 0.1), (0, 0, turn)))
        banner(static, cloth, wood, (x0 + 0.3, y0 - 0.1, 3.4), 1.7, 2.0, turn * 0.4)
    weapons(static, "helheim", 22, 6.2, 9.4)
    skulls(static, bone, dark, 14, 6.0, 9.0)
    rubble(static, stone, 60, 5.9, 9.5, (0.05, 0.3))
    # Frozen waterfalls, with the light of the dead behind the ice.
    ice = forge.gemstone("OldIce", (0.28, 0.45, 0.56), (0.05, 0.2, 0.34), 0.4, 17)
    starts = [(side * (6.4 + 0.55 * k + dice.uniform(-0.2, 0.2)), dice.uniform(3.5, 9.5), dice.uniform(0.1, 0.34)) for side in (-1, 1) for k in range(12)]
    streams(static, ice, ("cliff",), starts, 0.0, 0.0, sides=6)
    for x, y, h, w in ((-17, 46, 19, 2.4), (-13, 50, 27, 3.0), (18, 44, 22, 2.6), (23, 50, 15, 2.2)):
        tower(static, stone, light, (x, y, 0), h, w, 1.3)


def cathedral(static):
    stone = textured("Tomb", "marble_01", (0.2, 0.16, 0.16), 0.8)
    gold = plain("OldGold", (0.42, 0.26, 0.1), 1.0, 0.42)
    iron = plain("BlackIron", (0.03, 0.027, 0.03), 0.9, 0.5)
    cloth = textured("Hanging", "velour_velvet", (0.42, 0.1, 0.09))
    paper = plain("Paper", (0.42, 0.34, 0.24), 0, 0.8)
    leather = [plain("Leather0", (0.1, 0.025, 0.02), 0, 0.5), plain("Leather1", (0.05, 0.035, 0.03), 0, 0.5)]
    flame = plain("LampFlame", (0, 0, 0), 0, 1, (1.0, 0.4, 0.1), 14)
    # The Lord's ancestors sleep between the piers.
    for side in (-1, 1):
        for y in (6.9, 11.5, 16.1):
            tomb(static, stone, gold, (side * 8.6, y, 0), side * 0.06)
        for y in (4.6, 9.2, 13.8):
            banner(static, cloth, gold, (side * 5.45, y - 0.2, 6.3), 1.15, 3.0, side * 0.25)
        for y in (6.9, 11.5):
            hanging(static, lantern(iron, flame), iron, (side * 6.6, y, 3.4), 8.0)
    books(static, leather, paper, ((-5.9, 4.5, 5), (6.1, 4.9, 3), (-2.6, 6.4, 2), (2.7, 7.0, 4), (-2.9, 9.8, 3)))
    rubble(static, stone, 110, 5.0, 10.5, (0.03, 0.22))
    for i in range(12):
        x, y = around(4.8, 8.0)
        static.append(place(goblet(gold), (x, y, 0.045), (math.pi / 2, 0, dice.random() * 6)))


def throne(static):
    stone = textured("Debris", "volcanic_rock_tiles", (0.26, 0.2, 0.22), 0.9)
    gold = plain("OldGold", (0.45, 0.28, 0.1), 1.0, 0.4)
    iron = plain("BlackIron", (0.03, 0.026, 0.03), 0.9, 0.45)
    steel = plain("RedSteel", (0.3, 0.2, 0.21), 1.0, 0.36)
    ruby = forge.gemstone("LooseRuby", (0.42, 0.01, 0.03), (1.0, 0.02, 0.05), 1.2, 6)
    bone = plain("PaleBone", (0.46, 0.38, 0.34), 0, 0.55)
    dark = plain("Dark", (0.01, 0.008, 0.01), 0, 0.9)
    flame = plain("LampFlame", (0, 0, 0), 0, 1, (1.0, 0.12, 0.1), 12)
    # Those who asked for mercy left their weapons and their heads.
    weapons(static, "throne", 24, 5.4, 8.6)
    skulls(static, bone, dark, 18, 5.4, 8.4)
    for x, y in ((-3.0, 8.0), (3.1, 7.9), (-5.6, 6.7), (5.7, 6.8)):
        skull_heap(static, bone, dark, (x, y, 0), 0.55, 24)
    rubble(static, stone, 70, 5.2, 9.5, (0.04, 0.3))
    for i in range(60):
        x, y = around(5.0, 9.0)
        s = dice.uniform(0.03, 0.12)
        static.append(place(jewel(s, ruby), (x, y, 0.4 * s), (dice.uniform(0.5, 1.3), 0, dice.random() * 6)))
    for side in (-1, 1):
        for x, y, z in ((5.4, 6.9, 4.4), (4.9, 10.2, 5.2)):
            hanging(static, lantern(iron, flame), iron, (side * x, y, z), 12)


def masquerade(static):
    gold = plain("OldGold", (0.42, 0.28, 0.12), 1.0, 0.42)
    glass = plain("Bottle", (0.02, 0.05, 0.03), 0.2, 0.12)
    white = plain("Porcelain", (0.62, 0.58, 0.54), 0, 0.3)
    black = plain("Lacquer", (0.03, 0.02, 0.035), 0, 0.25)
    violet = plain("Violet", (0.2, 0.05, 0.3), 0, 0.35)
    wood = textured("Table", "diagonal_parquet", (0.13, 0.08, 0.07))
    linen = plain("Linen", (0.36, 0.32, 0.33), 0, 0.85)
    velvet = textured("Drape", "velour_velvet", (0.34, 0.12, 0.38))
    # Tables with what the guests left behind.
    for x, y in ((-6.9, 6.0), (6.8, 5.6), (-5.6, 9.6), (5.8, 9.8), (-9.4, 4.4), (9.6, 4.8)):
        parts = [lathe("top", [(0.0, 0.8), (0.72, 0.8), (0.72, 0.76), (0.0, 0.75)], wood, steps=24), lathe("leg", [(0.32, 0), (0.28, 0.04), (0.06, 0.12), (0.05, 0.6), (0.12, 0.76)], wood, steps=12)]
        verts = []
        for ring, (r, z) in enumerate(((0.0, 0.812), (0.74, 0.81), (0.79, 0.6), (0.84, 0.3))):
            for i in range(48):
                a = TAU * i / 48
                fold = 1 + (0.07 * ring / 3 * math.sin(a * 12) if ring > 1 else 0)
                low = 0.16 * math.sin(a * 3 + x) if ring == 3 else 0
                verts.append((r * fold * math.cos(a), r * fold * math.sin(a), z + low))
        faces = [(r * 48 + i, (r + 1) * 48 + i, (r + 1) * 48 + (i + 1) % 48, r * 48 + (i + 1) % 48) for r in range(3) for i in range(48)]
        parts.append(build("linen", verts, faces, linen, smooth=True, tile=1.0))
        for _ in range(5):
            a, r = dice.random() * TAU, dice.uniform(0.15, 0.55)
            thing = bottle(glass) if dice.random() < 0.33 else goblet(gold)
            parts.append(place(thing, (math.cos(a) * r, math.sin(a) * r, 0.815)))
        static.append(place(join(parts, "table"), (x, y, 0), (0, 0, dice.random() * 6)))
    for i in range(16):
        x, y = around(5.0, 8.4, 1.5)
        static.append(place(mask((white, black, violet, gold)[i % 4], gold), (x, y, 0.01), (dice.uniform(-0.2, 0.3), dice.uniform(-0.3, 0.3), dice.uniform(-0.8, 0.8))))
    for i in range(14):
        x, y = around(5.0, 8.6, 1.5)
        thing = bottle(glass) if i % 2 else goblet(gold)
        static.append(place(thing, (x, y, 0.045), (math.pi / 2, 0, dice.random() * 6)))
    # Glass from the broken mirrors.
    shards = plain("Splinter", (0.5, 0.5, 0.6), 1.0, 0.05)
    for _ in range(110):
        x, y = around(4.9, 9.4, 1.5)
        static.append(place(forge.splinter(dice.uniform(0.02, 0.11), shards), (x, y, 0.004), (dice.uniform(-0.14, 0.14), dice.uniform(-0.14, 0.14), dice.random() * 6)))
    # Garlands sag from wall to wall.
    for y, z, sag in ((12.6, 7.4, 1.0), (10.4, 7.9, 1.3)):
        for span in range(3):
            x0 = -8.4 + 5.6 * span
            verts = []
            for i in range(25):
                t = i / 24
                drop = -sag * 4 * t * (1 - t)
                verts += [(x0 + 5.6 * t, y, z + drop), (x0 + 5.6 * t, y - 0.06 * math.sin(i * 1.3), z + drop - 0.32 - 0.14 * math.sin(math.pi * t))]
            faces = [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(24)]
            static.append(build("garland", verts, faces, velvet, smooth=True, tile=1.0))


def aerie(static):
    stone = textured("Ruin", "dark_rock", (0.3, 0.3, 0.33), 0.9)
    bone = plain("OldBone", (0.44, 0.39, 0.3), 0, 0.6)
    dark = plain("Dark", (0.01, 0.01, 0.012), 0, 0.9)
    steel = plain("RustySteel", (0.2, 0.16, 0.14), 0.9, 0.55)
    wood = textured("Shaft", "bark_brown_02", (0.16, 0.13, 0.11))
    cloth = plain("Rag", (0.02, 0.13, 0.15), 0, 0.9)
    quill = plain("Quill", (0.05, 0.22, 0.25), 0, 0.6)
    light = plain("FarLight", (0, 0, 0), 0, 1, (1.0, 0.55, 0.2), 4)
    # What the Harpy carried up here.
    skulls(static, bone, dark, 26, 4.9, 8.6, 1.8)
    skull_heap(static, bone, dark, (-4.4, 6.6, 0), 0.6, 26)
    skull_heap(static, bone, dark, (4.6, 7.0, 0), 0.7, 32)
    weapons(static, "aerie", 26, 4.9, 8.4, 1.8)
    for _ in range(60):
        x, y = around(4.8, 8.8, 1.8)
        s = dice.uniform(0.14, 0.34)
        shape = [(0, 0, 0), (s * 0.16, s * 0.35, 0.02), (0, s, 0.05), (-s * 0.16, s * 0.35, 0.02)]
        static.append(place(build("quill", shape, [(0, 1, 2, 3)], quill), (x, y, 0.02), (0, 0, dice.random() * 6)))
    for _ in range(34):
        x, y = around(4.9, 8.8, 1.8)
        static.append(place(forge.stick(dice.uniform(0.4, 1.5), 700), (x, y, 0.03)))
    for x, y, turn in ((-7.4, 5.4, 0.35), (7.6, 5.6, -0.3), (3.2, 8.6, 0.1)):
        banner(static, cloth, wood, (x, y, dice.uniform(2.4, 3.4)), 0.9, dice.uniform(1.4, 2.0), turn, stand=True)
    for x, y, z, h, w in ((-21, 56, -6, 24, 2.4), (-26, 62, -6, 18, 2.0), (15, 60, -6, 27, 2.5), (19, 66, -6, 20, 2.0), (17, 26, 12, 9, 1.5)):
        tower(static, stone, light, (x, y, z), h, w, 0.8)


def ossuary(static):
    wood = textured("Coffin", "bark_brown_02", (0.13, 0.11, 0.09))
    brass = plain("OldBrass", (0.34, 0.26, 0.11), 1.0, 0.45)
    iron = plain("BlackIron", (0.04, 0.042, 0.04), 0.9, 0.5)
    bone = plain("OldBone", (0.48, 0.42, 0.31), 0, 0.6)
    dark = plain("Dark", (0.01, 0.012, 0.01), 0, 0.9)
    flame = plain("LampFlame", (0, 0, 0), 0, 1, (0.25, 1.0, 0.55), 12)
    paper = plain("Paper", (0.36, 0.33, 0.24), 0, 0.8)
    leather = [plain("Leather0", (0.03, 0.05, 0.035), 0, 0.5), plain("Leather1", (0.06, 0.045, 0.03), 0, 0.5)]
    stone = textured("Debris", "medieval_blocks_02", (0.14, 0.145, 0.14))
    # Coffins that wait for their owners.
    for x, y, turn, gap in ((-7.6, 5.6, 0.5, 0.35), (7.5, 5.8, -0.6, 0.0), (-4.9, 8.4, 1.3, 0.4), (5.0, 8.6, -1.2, 0.3), (-9.6, 4.2, 0.1, 0.0), (9.8, 4.0, -0.2, 0.4)):
        coffin(static, wood, brass, (x, y, 0), turn, gap)
    for x, y, r, n in ((-5.7, 7.0, 0.7, 36), (5.8, 7.2, 0.8, 42), (-1.9, 10.0, 0.6, 26), (1.9, 10.2, 0.6, 26)):
        skull_heap(static, bone, dark, (x, y, 0), r, n)
    skulls(static, bone, dark, 22, 5.8, 9.0)
    # Ledgers with the hours of all who lived.
    books(static, leather, paper, ((-4.7, 6.2, 7), (4.8, 6.3, 6), (-7.9, 7.4, 5), (7.8, 7.7, 8)))
    for side in (-1, 1):
        for x, y, z in ((3.0, 8.0, 4.3), (5.6, 9.4, 5.2), (8.4, 6.4, 4.4)):
            hanging(static, lantern(iron, flame), iron, (side * x, y, z), 12)
    rubble(static, stone, 80, 5.6, 9.8, (0.04, 0.28))


def ninth(static):
    iron = plain("BlackIron", (0.05, 0.034, 0.03), 0.85, 0.55)
    steel = plain("BurntSteel", (0.22, 0.15, 0.12), 1.0, 0.45)
    bone = plain("BurntBone", (0.3, 0.22, 0.16), 0, 0.65)
    dark = plain("Dark", (0.012, 0.006, 0.005), 0, 0.9)
    rock = textured("FarRock", "dark_rock", (0.14, 0.1, 0.1))
    stone = textured("Debris", "volcanic_rock_tiles", (0.24, 0.18, 0.17), 0.9)
    ember = plain("Ember", (0, 0, 0), 0, 1, (1.0, 0.16, 0.015), 3.5)
    # Cages over the lava.
    for x, y, z in ((-7.0, 7.4, 2.6), (7.2, 7.0, 3.0), (-4.7, 10.6, 3.7), (4.9, 11.0, 3.2), (-10.4, 9.6, 4.2), (10.6, 9.0, 3.8)):
        static.append(place(cage(iron, bone, dark), (x, y, z), (0, 0, dice.random())))
        static.append(pipe("line", [(x, y, z + 1.68), (x, y, 13)], [0.022, 0.022], iron, sides=5))
    weapons(static, "ninth", 24, 5.4, 7.8)
    skulls(static, bone, dark, 26, 5.4, 7.9)
    for x, y in ((-3.4, 7.9), (3.4, 7.9), (-6.2, 5.6), (6.2, 5.6)):
        skull_heap(static, bone, dark, (x, y, 0), 0.6, 26)
    rubble(static, stone, 80, 5.2, 8.0, (0.04, 0.3))
    # Lava runs down the cliffs, and the Devil's city stands behind them.
    streams(static, ember, ("cliff", "under"), ((-9.6, 9, 0.13), (-12.6, 11.5, 0.2), (-15.2, 8, 0.12), (9.8, 10, 0.16), (13.0, 12.5, 0.22), (16.4, 9, 0.13), (-19, 13, 0.24), (20, 14, 0.24)), -1.2)
    for x, y, h, w in ((-9, 34, 22, 1.9), (9.5, 35, 25, 2.1), (-17, 42, 30, 2.8), (18, 43, 27, 2.6), (-27, 46, 22, 2.6), (28, 46, 24, 2.6)):
        tower(static, rock, ember, (x, y, -2), h, w, 1.4)


def dress(name, static):
    state = random.getstate()
    globals()[name](static)
    random.setstate(state)
