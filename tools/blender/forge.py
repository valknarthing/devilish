"""Objects that are seen from close up in the Damnations: weapons, crystals, a clock, a window, candles.

Surfaces are painted with numpy, so nothing has to be downloaded for them. Models from other places
come through `load`. Random numbers come from `dice`, so that changes here do not move anything else.
"""
import math
import random
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Vector, kdtree

from kit import ROOT, bevel, boulder, build, join, lathe, place, plain, prism, scene

TAU = 2 * math.pi
dice = random.Random(23)

# Surfaces ------------------------------------------------------------------------------------


def clouds(size, rough=1.6, seed=0, stretch=(1, 1)):
    """Noise from 0 to 1 that repeats without a seam. `stretch` pulls it out along an axis."""
    rng = np.random.default_rng(seed)
    white = np.fft.fft2(rng.standard_normal((size, size)))
    y, x = np.meshgrid(np.fft.fftfreq(size) * size * stretch[1], np.fft.fftfreq(size) * size * stretch[0], indexing="ij")
    far = np.hypot(x, y)
    far[0, 0] = 1
    out = np.fft.ifft2(white * far ** -rough).real
    low, high = np.percentile(out, (1, 99))
    return np.clip((out - low) / (high - low), 0, 1)


def step(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, part):
    return np.asarray(a) * (1 - part[..., None]) + np.asarray(b) * part[..., None]


def picture(name, pixels, data=False):
    """An image from rows of colours, the lowest first."""
    height, width = pixels.shape[:2]
    full = np.ones((height, width, 4), np.float32)
    full[..., :3] = np.clip(pixels, 0, 1)
    image = bpy.data.images.new(name, width, height)
    if data:
        image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(full.ravel())
    image.filepath_raw = str(Path(bpy.app.tempdir) / f"{name}.png")
    image.file_format = "PNG"
    image.save()
    return image


def surface(name, colour, height=None, rough=0.5, metal=0.0, depth=2.0, glow=None, power=1.0):
    """A material from arrays: colour, height for the relief, roughness, metal and light."""
    shape = colour.shape[:2]
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    shader = tree.nodes["Principled BSDF"]

    def node(kind, pixels, data=False):
        out = tree.nodes.new("ShaderNodeTexImage")
        out.image = picture(f"{name}_{kind}", pixels, data)
        return out

    tree.links.new(node("color", colour).outputs["Color"], shader.inputs["Base Color"])
    packed = np.ones((*shape, 3))
    packed[..., 1], packed[..., 2] = rough, metal
    split = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(node("arm", packed, True).outputs["Color"], split.inputs["Color"])
    tree.links.new(split.outputs["Green"], shader.inputs["Roughness"])
    tree.links.new(split.outputs["Blue"], shader.inputs["Metallic"])
    if height is not None:
        dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * depth * shape[1] / 512
        dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * depth * shape[0] / 512
        long = np.sqrt(dx * dx + dy * dy + 1)
        bump = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(node("normal", np.stack([-dx / long, -dy / long, 1 / long], -1) * 0.5 + 0.5, True).outputs["Color"], bump.inputs["Color"])
        tree.links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    if glow is not None:
        tree.links.new(node("glow", glow).outputs["Color"], shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = power
    return mat


def worn(name, metal, dirt, amount=0.4, rough=0.35, seed=1, size=512):
    """Old metal: scratched, stained and pitted. `amount` of it is covered with `dirt`."""
    large, fine = clouds(size, 1.5, seed), clouds(size, 0.7, seed + 1)
    lines = clouds(size, 1.0, seed + 2, (0.06, 1))
    old = step(1.02 - amount, 1.2 - amount, 0.65 * large + 0.35 * fine)
    pits = step(0.72, 0.95, fine) * old
    colour = mix(np.asarray(metal) * (0.78 + 0.35 * lines[..., None]), np.asarray(dirt) * (0.6 + 0.7 * fine[..., None]), old * 0.92)
    return surface(name, colour, 0.25 * lines + 0.5 * large * old - 0.8 * pits + 0.2 * fine,
                   np.clip(rough * (0.75 + 0.5 * lines) + 0.42 * old, 0.05, 1), 1 - 0.75 * old, 2.2)


def gemstone(name, colour, light, power=1.0, seed=3, rough=0.13, depth=0.35, tinted=False):
    """Cloudy crystal, brighter at its root. For meshes whose texture runs from root to tip."""
    h, w = 512, 512
    up = np.linspace(0, 1, h)[:, None] * np.ones((1, w))
    veil, fine = clouds(w, 1.9, seed), clouds(w, 1.2, seed + 1, (1, 0.35))
    # Cracks inside catch the light.
    crack = step(0.030, 0.0, np.abs(clouds(w, 1.7, seed + 2) - 0.5)) * step(0.45, 0.8, veil)
    inner = np.clip((1 - up) ** 1.7 * 0.75 + 0.42 * veil * (1 - 0.5 * up) + 0.10, 0, 1)
    body = np.asarray(colour)[None, None] * (0.45 + 0.9 * veil[..., None] + 0.5 * crack[..., None])
    shine = np.asarray(light)[None, None] * (inner * (0.55 + 0.6 * fine) + 0.75 * crack)[..., None]
    mat = surface(name, body, 0.4 * veil + 0.08 * fine, rough + 0.1 * veil, 0.0, depth, shine, power)
    # Light that bounces off takes on some of the colour: otherwise flat sides turn white.
    if tinted:
        strong = max(light)
        mat.node_tree.nodes["Principled BSDF"].inputs["Specular Tint"].default_value = (*(0.12 + 0.88 * c / strong for c in light), 1)
    return mat


# Shapes --------------------------------------------------------------------------------------


def skin(name, rings, mat, closed=True, ends=True, uv=None, smooth=False, tile=0.5):
    """Joins rings of points with faces. `uv(ring, point)` places the texture."""
    n = len(rings[0])
    verts = [p for r in rings for p in r]
    span = n if closed else n - 1
    faces = [(k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i) for k in range(len(rings) - 1) for i in range(span)]
    if ends and closed:
        faces += [tuple(reversed(range(n))), tuple(range((len(rings) - 1) * n, len(rings) * n))]
    obj = build(name, verts, faces, mat, smooth=smooth, tile=tile, shift=Vector((dice.random(), dice.random())))
    if uv:
        layer = obj.data.uv_layers[0].data
        for number, poly in enumerate(obj.data.polygons):
            if number >= (len(rings) - 1) * span:
                continue
            k, i = divmod(number, span)
            for loop, (a, b) in zip(poly.loop_indices, ((k, i), (k, i + 1), (k + 1, i + 1), (k + 1, i))):
                layer[loop].uv = uv(a, b)
    return obj


def rod(name, points, radii, mat, sides=8, tile=0.5, smooth=True):
    """A pipe along a line, with a frame that does not twist."""
    points = [Vector(p) for p in points]
    ahead = (points[1] - points[0]).normalized()
    side = ahead.orthogonal().normalized()
    rings = []
    for k, p in enumerate(points):
        d = (points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)]).normalized()
        side = (side - d * side.dot(d)).normalized()
        up = d.cross(side)
        rings.append([p + (side * math.cos(TAU * i / sides) + up * math.sin(TAU * i / sides)) * radii[k] for i in range(sides)])
    return skin(name, rings, mat, smooth=smooth, tile=tile)


def curve(points, steps=6):
    """A smooth line through points."""
    p = [Vector(v) for v in points]
    p = [p[0] * 2 - p[1], *p, p[-1] * 2 - p[-2]]
    out = []
    for a, b, c, d in zip(p, p[1:], p[2:], p[3:]):
        for i in range(steps):
            t = i / steps
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    return [*out, p[-2]]


def plate(name, outline, depth, mat, edge=0.004, tile=0.5):
    """An outline in x and z, cut from a sheet that is `depth` thick."""
    if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1])) < 0:
        outline = outline[::-1]
    obj = prism(name, outline, -depth / 2, depth / 2, mat, tile=tile)
    obj.data.transform(Matrix.Rotation(math.pi / 2, 4, "X"))
    return bevel(obj, edge) if edge else obj


def turned(name, profile, mat, steps=48, **extra):
    """Like `lathe`, but its axis points at the fight, and a profile that ends away from it stays open."""
    obj = lathe(name, profile, mat, steps=steps, **extra)
    if profile[-1][0] > 0.001:
        mesh = bmesh.new()
        mesh.from_mesh(obj.data)
        mesh.verts.ensure_lookup_table()
        bmesh.ops.delete(mesh, geom=[mesh.verts[-1]], context="VERTS")
        mesh.to_mesh(obj.data)
        mesh.free()
    obj.data.transform(Matrix.Rotation(math.pi / 2, 4, "X"))
    return obj


# Models from files ---------------------------------------------------------------------------

_models = {}


def load(path, faces=2000, size=512, tint=(1, 1, 1), rough=1.0, metal=1.0, only=None, height=1.0, keep=None):
    """Returns a function that makes copies of a model: `height` metres tall, standing on the origin.

    `only` names the wanted part of the file, `keep(vertex)` drops the rest of the mesh.
    """
    key = (path, faces, tint, rough, only, height, keep)
    if key not in _models:
        before, old = set(bpy.data.objects), set(bpy.data.materials)
        bpy.ops.import_scene.gltf(filepath=str(ROOT / "art/raw" / path))
        new = set(bpy.data.objects) - before
        bpy.context.view_layer.update()
        parts = [o for o in new if o.type == "MESH" and (only is None or o.name.split(".")[0] == only)]
        for part in parts:
            world = part.matrix_world.copy()
            part.parent = None
            part.matrix_world = world
        obj = join(parts, "model") if len(parts) > 1 else parts[0]
        obj.data.transform(obj.matrix_world)
        obj.matrix_world = Matrix.Identity(4)
        if keep:
            mesh = bmesh.new()
            mesh.from_mesh(obj.data)
            low, high = min(v.co.z for v in mesh.verts), max(v.co.z for v in mesh.verts)
            bmesh.ops.delete(mesh, geom=[v for v in mesh.verts if not keep((v.co.z - low) / (high - low))], context="VERTS")
            mesh.to_mesh(obj.data)
            mesh.free()
        count = sum(len(p.vertices) - 2 for p in obj.data.polygons)
        if count > faces:
            obj.modifiers.new("less", "DECIMATE").ratio = faces / count
            bpy.context.view_layer.update()
            obj.data = bpy.data.meshes.new_from_object(obj.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            obj.modifiers.clear()
        points = np.array([v.co for v in obj.data.vertices])
        low, high = points.min(0), points.max(0)
        obj.data.transform(Matrix.Scale(height / (high[2] - low[2]), 4) @ Matrix.Translation((-(low[0] + high[0]) / 2, -(low[1] + high[1]) / 2, -low[2])))
        obj.data.uv_layers[0].name = "UVMap"
        for other in set(bpy.data.objects) - before - {obj}:
            bpy.data.objects.remove(other)
        for mat in set(bpy.data.materials) - old:
            adapt(mat, size, tint, rough, metal)
        scene.collection.objects.unlink(obj)
        _models[key] = obj

    def make():
        twin = _models[key].copy()
        twin.data = twin.data.copy()
        scene.collection.objects.link(twin)
        return twin

    return make


def adapt(mat, size, tint, rough, metal):
    """Smaller pictures, another colour, duller or more polished."""
    if not mat.use_nodes:
        return
    tree = mat.node_tree
    for node in list(tree.nodes):
        if node.type == "TEX_IMAGE" and node.image and max(node.image.size) > size:
            node.image.scale(size, size)
        if node.type == "BSDF_PRINCIPLED":
            def scaled(name, factor):
                socket = node.inputs[name]
                if factor == 1:
                    return
                if not socket.links:
                    socket.default_value *= factor
                    return
                math_node = tree.nodes.new("ShaderNodeMath")
                math_node.operation = "MULTIPLY"
                math_node.inputs[1].default_value = factor
                source = socket.links[0].from_socket
                tree.links.new(source, math_node.inputs[0])
                tree.links.new(math_node.outputs[0], socket)

            scaled("Roughness", rough)
            scaled("Metallic", metal)
            colour = node.inputs["Base Color"]
            if tint != (1, 1, 1) and colour.links:
                blend = tree.nodes.new("ShaderNodeMix")
                blend.data_type = "RGBA"
                blend.blend_type = "MULTIPLY"
                blend.inputs["Factor"].default_value = 1
                blend.inputs["B"].default_value = (*tint, 1)
                tree.links.new(colour.links[0].from_socket, blend.inputs["A"])
                tree.links.new(blend.outputs["Result"], colour)


# Weapons -------------------------------------------------------------------------------------


def blade(length, width, thick, mat, shape="straight", broken=False):
    """Points down from the origin, with ground edges and a groove."""
    rings, steps = [], 16
    end = 0.55 if broken else 1.0
    for k in range(steps + 1):
        s = end * k / steps
        if shape == "leaf":
            w = width / 2 * (0.35 + 0.65 * math.sin(min(1, s * 1.9) * math.pi / 2)) * (1 - max(0, s - 0.35) / 0.65) ** 0.9
        else:
            w = width / 2 * (1 - 0.3 * s) * (1 if s < 0.86 else max(0.0, 1 - ((s - 0.86) / 0.14) ** 1.5))
        w = max(w, 0.0008)
        t = thick / 2 * (1 - 0.45 * s) * min(1, w / (width * 0.2))
        groove = t * (0.4 if s < 0.68 and shape != "leaf" else 1.12)
        nick = 1 - (0.12 * dice.random() if dice.random() < 0.3 else 0)
        z = -length * s
        front = [(-w * nick, 0), (-0.6 * w, 0.62 * t), (-0.24 * w, t), (0, groove), (0.24 * w, t), (0.6 * w, 0.62 * t), (w, 0)]
        ring = [(x, -y) for x, y in front] + [(x, y) for x, y in reversed(front[1:-1])]
        jag = (lambda x: 0.05 * math.sin(x / width * 9) + 0.03 * math.cos(x / width * 23)) if broken and k == steps else (lambda x: 0)
        rings.append([Vector((x, y, z - jag(x))) for x, y in ring])
    return skin("blade", [r[::-1] for r in rings], mat, tile=0.6)


def grip(length, radius, mat, wire=None):
    """Leather wound around a handle, upwards from the origin."""
    turns = 9
    profile = [(radius * 0.8, 0)]
    for k in range(turns):
        z = length * (k + 0.5) / turns
        swell = 1 + 0.18 * math.sin(math.pi * (k + 0.5) / turns)
        profile += [(radius * swell * 0.86, z - length * 0.045), (radius * swell, z), (radius * swell * 0.86, z + length * 0.045)]
    parts = [lathe("grip", [*profile, (radius * 0.8, length)], mat, steps=12, tile=0.2)]
    if wire:
        parts += [lathe("wire", [(radius * 1.0, z - 0.004), (radius * 1.16, z), (radius * 1.0, z + 0.004)], wire, steps=12) for z in (length * 0.02, length * 0.98)]
    return join(parts, "grip")


GUARDS = {
    # Outline of the right half in x and z; the left half is its mirror image.
    "cross": [(0, -0.022), (0.05, -0.018), (0.125, -0.012), (0.15, -0.026), (0.165, 0.0), (0.15, 0.026), (0.125, 0.012), (0.05, 0.018), (0, 0.026)],
    "wing": [(0, -0.03), (0.05, -0.012), (0.10, 0.012), (0.17, 0.075), (0.155, 0.02), (0.185, 0.035), (0.15, -0.015), (0.16, -0.02), (0.10, -0.045), (0.05, -0.05), (0, -0.055)],
    "north": [(0, -0.028), (0.06, -0.026), (0.085, -0.02), (0.095, 0.0), (0.085, 0.02), (0.06, 0.026), (0, 0.03)],
    "thorn": [(0, -0.05), (0.03, -0.022), (0.10, -0.035), (0.175, -0.095), (0.135, -0.01), (0.15, 0.03), (0.095, 0.012), (0.03, 0.02), (0, 0.03)],
    "bar": [(0, -0.016), (0.13, -0.02), (0.14, 0.0), (0.13, 0.02), (0, 0.016)],
}
POMMELS = {
    "disc": [(0.0, 0), (0.014, 0.002), (0.034, 0.018), (0.036, 0.03), (0.034, 0.042), (0.012, 0.058), (0.0, 0.06)],
    "lobes": [(0.0, 0), (0.044, 0.004), (0.046, 0.016), (0.034, 0.03), (0.04, 0.036), (0.022, 0.054), (0.0, 0.058)],
    "gem": [(0.0, 0), (0.018, 0.002), (0.024, 0.012), (0.016, 0.02), (0.0, 0.022)],
}


def sword(style, length=1.05, width=0.055, broken=False):
    """Stands on its point, some centimetres deep, with the hilt on top."""
    half = [(x, z) for x, z in GUARDS[style["guard"]]]
    outline = half + [(-x, z) for x, z in reversed(half) if x > 0]
    long = 0.17 if length < 1.2 else 0.23
    parts = [blade(length, width, 0.013, style["steel"], broken=broken),
             plate("guard", outline, 0.034, style["fit"], 0.006),
             place(grip(long, 0.0145, style["grip"], style["fit"]), (0, 0, 0.022)),
             place(lathe("pommel", POMMELS[style["pommel"]], style["fit"], steps=16, tile=0.2), (0, 0, long + 0.02))]
    # A collar where the blade enters the guard.
    parts.append(plate("collar", [(-width * 0.55, -0.045), (0, -0.075), (width * 0.55, -0.045), (width * 0.5, 0), (-width * 0.5, 0)], 0.02, style["fit"], 0.003))
    if style.get("gem"):
        parts.append(place(crystal("stone", 0.05, 0.016, style["gem"]), (0, 0, long + 0.036)))
    if style.get("light") and not broken and dice.random() < 0.5:
        for side in (-1, 1):
            parts.append(plate("light", [(-0.004, -0.08), (0.004, -0.08), (0.002, -length * 0.62), (-0.002, -length * 0.62)], 0.001, style["light"], 0))
            parts[-1].data.transform(Matrix.Translation((0, side * 0.0036, 0)))
    whole = join(parts, "sword")
    if broken:
        # The hilt lies on the floor.
        return place(whole, (0, 0, 0.035), (math.pi / 2 + 0.03, 0, 0))
    return place(whole, (0, 0, length - 0.16))


def spear(style, length=2.1):
    line = curve([(0, 0, 0), (0.012, 0.006, length * 0.35), (-0.01, 0.0, length * 0.7), (0, 0, length)], 4)
    parts = [rod("shaft", line, [0.017 + 0.002 * math.sin(k * 1.9) for k in range(len(line))], style["wood"], 8, 0.8)]
    head = blade(0.3, 0.085, 0.022, style["steel"], "leaf")
    parts.append(place(head, (0, 0, length + 0.02), (math.pi, 0, 0)))
    parts.append(lathe("socket", [(0.0, length - 0.1), (0.022, length - 0.1), (0.024, length - 0.06), (0.018, length + 0.04), (0.0, length + 0.05)], style["fit"], steps=12))
    for k in range(5):
        z = length - 0.13 - 0.018 * k
        parts.append(lathe("cord", [(0.017, z - 0.008), (0.0235, z), (0.017, z + 0.008)], style["grip"], steps=10))
    if style.get("barbs"):
        for side in (-1, 1):
            parts.append(plate("barb", [(side * 0.01, length + 0.03), (side * 0.075, length - 0.075), (side * 0.045, length + 0.02), (side * 0.012, length + 0.09)], 0.012, style["steel"], 0.003))
    if style.get("feathers"):
        for k in range(3):
            parts.append(place(feather(0.24, style["feathers"]), (0.02, 0, length - 0.2), (math.pi, 0.25 * (k - 1), 0.5 * k)))
    return place(join(parts, "spear"), (0, 0, -0.15))


def feather(length, mat):
    outline = [(0, 0), (0.12, 0.25), (0.15, 0.55), (0.1, 0.85), (0, 1), (-0.08, 0.86), (-0.12, 0.6), (-0.06, 0.52), (-0.11, 0.42), (-0.08, 0.2)]
    return plate("feather", [(x * length, z * length) for x, z in outline], 0.002, mat, 0)


# Crystals ------------------------------------------------------------------------------------


def crystal(name, length, width, mat, sides=7, edge=0.05):
    """Uneven, with steps in its sides and a tip that is off the middle. Grows upwards."""
    corners = [(TAU * (i + dice.uniform(-0.22, 0.22)) / sides, dice.uniform(0.8, 1.14)) for i in range(sides)]
    notch = dice.uniform(0.3, 0.6)
    rings = []
    levels = [(0.62, 0.0), (1.0, 0.14), (0.97, notch), (0.88, notch + 0.02), (0.8, 0.77)]
    for level, (r, z) in enumerate(levels):
        slant = 0.09 if level == len(levels) - 1 else 0.012
        rings.append([Vector((r * k * width * math.cos(a), r * k * width * math.sin(a), length * (z + slant * math.sin(a * 2 + corners[0][0] * 9)))) for a, k in corners])
    tip = Vector((width * dice.uniform(-0.3, 0.3), width * dice.uniform(-0.3, 0.3), length))
    rings.append([tip + (p - Vector((0, 0, p.z))) * 0.05 for p in rings[-1]])

    def uv(k, i):
        at = rings[k][i % sides]
        return (i / sides * 2 + corners[0][1], min(1, max(0, at.z / length)) * 0.98)

    obj = skin(name, rings, mat, uv=uv)
    return bevel(obj, width * edge) if edge else obj


def jewel(size, mat):
    """A cut stone with a table and a pointed base."""
    n = 8
    levels = [(0.02, 0.0), (0.55, 0.38), (1.0, 0.72), (0.94, 0.8), (0.58, 1.0)]
    rings = [[Vector((r * size * math.cos(TAU * (i + 0.5 * (k % 2)) / n), r * size * math.sin(TAU * (i + 0.5 * (k % 2)) / n), z * size * 1.1)) for i in range(n)] for k, (r, z) in enumerate(levels)]
    return skin("jewel", rings, mat, uv=lambda k, i: (i / n, k / 5))


# Candles -------------------------------------------------------------------------------------


def candle(height, radius, wax, flame=None):
    """Melted at the top, with wax that ran down its side."""
    parts = [lathe("candle", [(radius * 1.25, 0), (radius * 1.05, 0.01), (radius, height * 0.6), (radius * 1.06, height * 0.96), (radius * 0.9, height), (radius * 0.55, height * 0.97), (0.0, height * 0.95)], wax, steps=12)]
    for _ in range(3):
        a, low = dice.random() * TAU, height * dice.uniform(0.25, 0.75)
        d = Vector((math.cos(a), math.sin(a), 0)) * radius * 0.98
        parts.append(rod("drip", [d + Vector((0, 0, height * 0.97)), d + Vector((0, 0, (height + low) / 2)), d + Vector((0, 0, low))], [radius * 0.2, radius * 0.17, radius * 0.3], wax, 6))
    if flame:
        parts.append(place(lathe("flame", [(0.0, 0), (radius * 0.32, radius * 0.55), (radius * 0.42, radius * 1.2), (radius * 0.24, radius * 2.4), (0.0, radius * 4.2)], flame, steps=8), (0, 0, height * 0.97)))
    return join(parts, "candle")


def chandelier(brass, wax, flame, glass):
    """Three tiers of curved arms with candles, pearls and drops. 3.1 m wide, its middle at the origin."""
    parts = [lathe("spindle", [(0.0, -0.52), (0.03, -0.47), (0.05, -0.44), (0.02, -0.41), (0.09, -0.36), (0.17, -0.24), (0.19, -0.14), (0.1, -0.04), (0.06, 0.02), (0.13, 0.07), (0.15, 0.14), (0.07, 0.2),
                                (0.055, 0.42), (0.12, 0.48), (0.2, 0.6), (0.17, 0.7), (0.07, 0.78), (0.05, 0.95), (0.12, 1.0), (0.14, 1.07), (0.07, 1.15), (0.045, 1.4), (0.09, 1.47), (0.05, 1.56), (0.03, 1.9)], brass, steps=24, tile=0.7)]

    def strand(a, b, sag, count):
        for k in range(1, count):
            t = k / count
            p = Vector(a).lerp(Vector(b), t) - Vector((0, 0, 4 * sag * t * (1 - t)))
            parts.append(place(lathe("pearl", [(0.0, -0.017), (0.013, -0.009), (0.017, 0), (0.013, 0.009), (0.0, 0.017)], glass, steps=6), p))

    for tier, (reach, z, count, foot) in enumerate(((1.5, 0.0, 12, -0.2), (1.0, 0.55, 8, 0.5), (0.52, 1.0, 5, 1.0))):
        ends = []
        for k in range(count):
            a = TAU * (k + 0.5 * (tier % 2)) / count
            d = Vector((math.cos(a), math.sin(a), 0))
            up = Vector((0, 0, 1))
            line = curve([d * 0.1 + up * (foot + 0.1), d * reach * 0.3 + up * (z + 0.05), d * reach * 0.55 + up * (z - 0.2), d * reach * 0.85 + up * (z - 0.2), d * reach + up * (z - 0.02)], 5)
            parts.append(rod("arm", line, [0.026 - 0.011 * i / len(line) for i in range(len(line))], brass, 8))
            # A scroll on the arm.
            scroll = [d * (reach * 0.52 + math.cos(t) * 0.1 * (1 - t / 9)) + up * (z - 0.05 + math.sin(t) * 0.1 * (1 - t / 9)) for t in (0.55 * i for i in range(14))]
            parts.append(rod("scroll", scroll, [0.012 * (1 - i / 18) for i in range(14)], brass, 6))
            end = d * reach + up * z
            ends.append(end)
            parts.append(place(lathe("pan", [(0.0, -0.05), (0.02, -0.045), (0.028, -0.02), (0.075, 0.0), (0.082, 0.018), (0.07, 0.012), (0.035, 0.008), (0.036, 0.06), (0.0, 0.06)], brass, steps=16, tile=0.3), end))
            parts.append(place(candle(dice.uniform(0.13, 0.25), 0.027, wax, flame), end + up * 0.05))
            for off, long in ((0.0, 0.2), (0.055, 0.1), (-0.055, 0.1)):
                side = Vector((-d.y, d.x, 0)) * off
                parts.append(place(crystal("drop", long, 0.02, glass, 6, 0), end + side - up * 0.05, (math.pi, 0, 0)))
        for a, b in zip(ends, ends[1:] + ends[:1]):
            strand(a, b, 0.13, 9)
        for end in ends[::2]:
            strand(end + Vector((0, 0, 0.02)), Vector((0, 0, z + 0.62)), 0.12, 14)
    return parts


# The clock of the Reaper ---------------------------------------------------------------------


def dial(name, size=1024):
    """Engraved brass and dark enamel, for a disc of radius 1 in a square texture."""
    axis = (np.arange(size) + 0.5) / size * 2 - 1
    x, y = np.meshgrid(axis, axis)
    r, a = np.hypot(x, y), np.arctan2(x, y)
    large, fine = clouds(size, 1.6, 31), clouds(size, 0.8, 32)
    enamel = np.zeros((size, size, 3)) + (0.09, 0.15, 0.13)
    brass = np.zeros((size, size, 3)) + (0.62, 0.49, 0.24)
    lines = 0.5 + 0.5 * np.cos(a * 72 + 1.6 * np.sin(r * 34))
    rays = 0.5 + 0.5 * np.cos(a * 12)
    ring = lambda at, wide: step(wide, wide * 0.6, np.abs(r - at))
    minute = step(0.06, 0.03, np.abs((a / TAU * 60 + 0.5) % 1 - 0.5)) * step(0.02, 0.012, np.abs(r - 0.945))
    five = step(0.09, 0.05, np.abs((a / TAU * 12 + 0.5) % 1 - 0.5) * (r / 0.93)) * step(0.034, 0.028, np.abs(r - 0.70))
    leaves = step(0.1, 0.0, np.abs(r - 0.40 - 0.13 * np.abs(np.sin(a * 6))) - 0.012 + 0.03 * np.sin(a * 24) ** 2)
    star = step(0.02, -0.02, r - (0.18 + 0.15 * rays ** 3))
    metal = np.clip(ring(0.985, 0.03) + ring(0.90, 0.012) + ring(0.66, 0.012) + ring(0.60, 0.006) + minute + five + 0.8 * leaves + star + ring(0.36, 0.008), 0, 1)
    old = step(0.5, 0.9, 0.6 * large + 0.4 * fine)
    colour = enamel * (0.55 + 0.5 * large[..., None] + 0.35 * (lines * step(0.86, 0.6, r) * step(0.4, 0.5, r))[..., None])
    colour = mix(colour, brass * (0.6 + 0.5 * fine[..., None]), metal)
    # Verdigris and soot.
    colour = mix(colour, np.zeros((size, size, 3)) + (0.10, 0.23, 0.18), old * 0.5)
    colour *= (0.72 + 0.28 * step(1.0, 0.75, r))[..., None]
    height = metal * 0.9 + 0.12 * lines * step(0.86, 0.6, r) * step(0.4, 0.5, r) + 0.2 * fine * old
    glow = (np.zeros((size, size, 3)) + (0.05, 0.42, 0.28)) * ((0.35 + 0.65 * step(0.2, 0.9, r)) * (1 - metal) * (0.4 + 0.6 * large))[..., None]
    return surface(name, colour, height, np.clip(0.42 - 0.1 * metal + 0.35 * old, 0.1, 1), metal * (1 - 0.6 * old), 3.0, glow, 0.35)


def disc(name, radius, mat, y=0.0):
    """A round sheet whose texture fills it once."""
    n = 96
    verts = [(0, y, 0)] + [(radius * math.cos(TAU * i / n), y, radius * math.sin(TAU * i / n)) for i in range(n)]
    obj = build(name, verts, [(0, i + 1, (i + 1) % n + 1) for i in range(n)], mat)
    for poly in obj.data.polygons:
        for loop in poly.loop_indices:
            co = obj.data.vertices[obj.data.loops[loop].vertex_index].co
            obj.data.uv_layers[0].data[loop].uv = (0.5 + co.x / radius / 2, 0.5 + co.z / radius / 2)
    return obj


def gear(name, radius, teeth, mat, dark, depth=0.3):
    """A toothed rim, curved spokes, a hub and rivets, turning around the y axis."""
    outer, inner = [], []
    for k in range(teeth):
        for part, r in ((0.0, 0.89), (0.2, 0.9), (0.3, 1.0), (0.62, 1.0), (0.72, 0.9)):
            a = TAU * (k + part) / teeth
            outer.append((radius * r * math.cos(a), radius * r * math.sin(a)))
            inner.append((radius * 0.72 * math.cos(a), radius * 0.72 * math.sin(a)))
    slim = [(x * 0.985, z * 0.985) for x, z in outer]
    rings = [[Vector((x, y, z)) for x, z in line] for y, line in ((-depth / 2, inner), (-depth / 2, slim), (-depth * 0.4, outer), (depth * 0.4, outer), (depth / 2, slim), (depth / 2, inner), (-depth / 2, inner))]
    parts = [skin("rim", rings, mat, ends=False, tile=0.9)]
    for r in (0.76, 0.85):
        parts.append(turned("bead", [(radius * (r - 0.012), depth * 0.5), (radius * r, depth * 0.56), (radius * (r + 0.012), depth * 0.5)], dark if r > 0.8 else mat, 48))
    for k in range(6):
        a = TAU * k / 6
        line = curve([(math.cos(a + t * 0.7) * radius * s, 0, math.sin(a + t * 0.7) * radius * s) for t, s in ((0, 0.12), (0.35, 0.36), (0.75, 0.56), (1.0, 0.74))], 4)
        spoke = rod("spoke", line, [radius * (0.075 - 0.02 * i / len(line)) for i in range(len(line))], mat, 8, 0.9)
        parts.append(spoke)
        rivet = turned("rivet", [(radius * 0.035, 0), (radius * 0.03, 0.03), (0.0, 0.045)], dark, 10)
        parts.append(place(rivet, (math.cos(a + 0.2) * radius * 0.805, -depth * 0.5, math.sin(a + 0.2) * radius * 0.805)))
    parts.append(turned("hub", [(0.0, -depth * 0.8), (radius * 0.2, -depth * 0.8), (radius * 0.24, -depth * 0.6), (radius * 0.17, -depth * 0.3), (radius * 0.2, 0), (radius * 0.17, depth * 0.3), (radius * 0.24, depth * 0.6), (radius * 0.2, depth * 0.9), (radius * 0.08, depth), (0.0, depth * 1.05)], dark, 24))
    return join(parts, name)


def hand(name, length, width, mat, dark):
    """A hand of the clock, pointing up from its pivot: a loop, a leaf and a long point."""
    parts = [plate("tail", [(-width * 0.35, 0), (-width * 0.9, -0.34), (0, -0.55), (width * 0.9, -0.34), (width * 0.35, 0)], 0.07, mat, 0.012)]
    parts.append(plate("stem", [(-width * 0.4, 0), (width * 0.4, 0), (width * 0.22, length * 0.5), (-width * 0.22, length * 0.5)], 0.07, mat, 0.012))
    middle = length * 0.56
    loop = [(math.cos(TAU * i / 24) * width * 1.25, 0, middle + math.sin(TAU * i / 24) * width * 1.5) for i in range(25)]
    parts.append(rod("loop", loop, [0.035] * 25, mat, 8))
    parts.append(plate("leaf", [(0, middle + width), (-width * 0.95, length * 0.74), (-width * 0.3, length * 0.78), (0, length), (width * 0.3, length * 0.78), (width * 0.95, length * 0.74)], 0.06, mat, 0.014))
    for side in (-1, 1):
        parts.append(rod("curl", [(side * (width * 0.3 + 0.13 * math.sin(t)), 0, length * 0.32 - 0.13 * math.cos(t) * (1 - t / 8)) for t in (0.45 * i for i in range(10))], [0.02 - 0.0015 * i for i in range(10)], mat, 6))
    parts.append(turned("boss", [(0.0, -0.09), (width * 0.9, -0.09), (width * 1.1, -0.02), (width * 0.95, 0.05), (width * 0.4, 0.08), (0.0, 0.1)], dark, 24))
    return join(parts, name)


def scythe(steel_name="BladeSteel", size=1024):
    """The surface of the pendulum's blade: `u` runs along it, `v` from its back to its edge."""
    v = np.linspace(0, 1, size // 2)[:, None] * np.ones((1, size))
    u = np.linspace(0, 1, size)[None, :] * np.ones((size // 2, 1))
    large, fine = clouds(size, 1.6, 41)[: size // 2], clouds(size, 0.8, 42)[: size // 2]
    lines = clouds(size, 0.9, 43, (1, 0.05))[: size // 2]
    ground = step(0.755, 0.775, v)
    # Two strands wound around each other between fine lines, with thorns, cut into the steel.
    turn = u * TAU * 11
    first, second = 0.35 + 0.065 * np.sin(turn), 0.35 - 0.065 * np.sin(turn)
    strand = lambda line, over: step(0.013, 0.008, np.abs(v - line)) * (1 - step(0.028, 0.018, np.abs(v - (second if line is first else first))) * (over < 0) * (np.abs(v - line) > 0.0))
    stem = np.maximum(strand(first, np.cos(turn)), strand(second, -np.cos(turn)))
    spot = (u * 22 + 0.5) % 1 - 0.5
    thorn = step(0.0, 0.004, 0.030 - np.abs(np.abs(v - 0.35) - 0.105) - np.abs(spot) * 0.09)
    frame = sum(step(0.0055, 0.003, np.abs(v - at)) for at in (0.2, 0.215, 0.485, 0.5, 0.60))
    cut = np.clip(stem + thorn + frame, 0, 1) * step(0.0, 0.03, u) * step(1.0, 0.97, u)
    rust = step(0.62, 0.9, 0.6 * large + 0.4 * fine) * (1 - ground * 0.7)
    run = clouds(size, 1.2, 44, (1, 0.12))[: size // 2]
    blood = step(0.52, 0.72, run * (0.45 + 0.75 * v)) * step(0.35, 0.7, v)
    colour = np.zeros((*u.shape, 3)) + (0.50, 0.52, 0.53)
    colour = colour * (0.52 + 0.14 * lines[..., None] + 0.22 * large[..., None] + 0.62 * ground[..., None])
    colour = mix(colour, np.zeros_like(colour) + (0.42, 0.31, 0.13), cut * 0.92)
    colour = mix(colour, np.zeros_like(colour) + (0.2, 0.13, 0.08), rust * 0.75)
    colour = mix(colour, np.zeros_like(colour) + (0.17, 0.012, 0.012), blood * 0.9)
    rough = np.clip(0.3 + 0.08 * lines - 0.12 * ground + 0.4 * rust + 0.3 * cut - 0.05 * blood, 0.1, 1)
    return surface(steel_name, colour, 0.06 * lines - 0.8 * cut + 0.25 * fine * rust, rough, np.clip(1 - 0.7 * rust - 0.85 * blood - 0.4 * cut, 0, 1), 2.4)


def pendulum(iron, brass, steel, skull):
    """The blade on its rod. The pivot is at the origin, the edge 7.75 m below."""
    n, parts = 56, []
    levels = [(0.0, 0.05), (0.03, 0.075), (0.18, 0.07), (0.2, 0.055), (0.76, 0.045), (1.0, 0.0)]
    rings = []
    for i in range(n + 1):
        a = math.pi * i / n
        outer = Vector((1.25 * math.cos(a), 0, -6.6 - 1.15 * math.sin(a)))
        inner = Vector((1.05 * math.cos(a), 0, -6.6 - 0.35 * math.sin(a) + 0.03))
        thin = 0.35 + 0.65 * math.sin(a) ** 0.6 if 0 < i < n else 0.35
        side = [inner.lerp(outer, t) + Vector((0, -y * thin, 0)) for t, y in levels]
        back = [inner.lerp(outer, t) + Vector((0, y * thin, 0)) for t, y in reversed(levels[:-1])]
        rings.append(side + back)
    order = [t for t, _ in levels] + [t for t, _ in reversed(levels[:-1])]
    parts.append(skin("edge", rings, steel, uv=lambda k, i: (k / n * 1.0, order[i % len(order)] * 0.995)))
    collars = [(0.045, 0.0)]
    for z in (-1.4, -2.8, -4.2, -5.6):
        collars += [(0.045, z + 0.1), (0.075, z + 0.06), (0.09, z), (0.075, z - 0.06), (0.045, z - 0.1)]
    parts.append(lathe("rod", [*collars, (0.05, -6.5), (0.0, -6.5)], iron, steps=12, tile=0.5))
    for z in (-1.4, -2.8, -4.2, -5.6):
        parts.append(lathe("band", [(0.09, z - 0.02), (0.1, z), (0.09, z + 0.02)], brass, steps=16))
    # The mount: scrolls on both sides of a skull of brass.
    parts.append(plate("mount", [(-0.13, -6.28), (0.13, -6.28), (0.2, -6.45), (0.46, -6.62), (0.3, -6.86), (0.12, -6.98), (0, -7.2), (-0.12, -6.98), (-0.3, -6.86), (-0.46, -6.62), (-0.2, -6.45)], 0.2, iron, 0.02))
    for side in (-1, 1):
        for y in (-0.11, 0.11):
            swirl = [Vector((side * (0.12 + 0.055 * t + 0.09 * math.sin(t * 1.4)), y, -6.36 - 0.055 * t - 0.09 * math.cos(t * 1.4))) for t in (0.3 * i for i in range(22))]
            parts.append(rod("scroll", swirl, [0.034 * (1 - i / 28) for i in range(22)], brass, 8))
        parts.append(place(crystal("spike", 0.42, 0.045, iron, 6), (side * 0.28, 0, -6.52), (0, side * 0.9, 0)))
    head = skull()
    parts.append(place(head, (0, -0.1, -6.94), (0.12, 0, 0)))
    parts.append(turned("halo", [(0.27, 0.0), (0.3, 0.04), (0.335, 0.05), (0.36, 0.02), (0.36, -0.02)], brass, 40))
    place(parts[-1], (0, -0.1, -6.72))
    return parts


# The rose window -----------------------------------------------------------------------------


def stained(name, size=1536, power=3.2):
    """Painted glass between lead lines, twelve times the same picture around the middle."""
    axis = (np.arange(size) + 0.5) / size * 2 - 1
    x, y = np.meshgrid(axis, axis)
    r, a = np.hypot(x, y), np.arctan2(x, y)
    sector = np.floor(a / TAU * 12 + 0.5)
    turn = np.abs(a - sector * TAU / 12)
    rng = np.random.default_rng(12)
    px, py = r * np.cos(turn), r * np.sin(turn)
    near, second, which = np.full(r.shape, 9.0), np.full(r.shape, 9.0), np.zeros(r.shape, int)
    seeds = []
    for band, count in ((0.08, 1), (0.16, 2), (0.27, 3), (0.38, 4), (0.5, 5), (0.61, 6), (0.72, 7), (0.83, 8), (0.94, 9)):
        for k in range(count):
            t = (k + rng.uniform(0.2, 0.8)) / count * TAU / 24
            q = band + rng.uniform(-0.035, 0.035)
            seeds.append((q * math.cos(t), q * math.sin(t), band))
    for number, (sx, sy, _) in enumerate(seeds):
        d = np.hypot(px - sx, py - sy)
        closer = d < near
        second = np.where(closer, near, np.minimum(second, d))
        which = np.where(closer, number, which)
        near = np.where(closer, d, near)
    ruby, amber, gold, violet, wine, bone = (np.array(c) for c in ((0.86, 0.05, 0.04), (0.95, 0.38, 0.06), (1.0, 0.66, 0.22), (0.5, 0.07, 0.46), (0.42, 0.015, 0.05), (1.0, 0.86, 0.62)))
    palette = []
    for _, _, band in seeds:
        choice = {0.08: [bone], 0.16: [gold, bone], 0.27: [amber, gold], 0.38: [ruby, amber], 0.5: [ruby, wine, ruby], 0.61: [wine, violet], 0.72: [violet, ruby], 0.83: [amber, ruby, violet], 0.94: [wine, ruby, gold]}[band]
        palette.append(choice[rng.integers(len(choice))] * rng.uniform(0.7, 1.1))
    glass = np.array(palette)[which]
    lead = step(0.011, 0.007, second - near)
    lead = np.maximum(lead, step(0.0075, 0.005, np.abs(turn - TAU / 24) * r))
    large, fine, run = clouds(size, 1.7, 51), clouds(size, 0.9, 52), clouds(size, 1.2, 53, (1, 0.15))
    # Brush strokes along the edges of every piece, streaks in the glass and a hundred years of dirt.
    shade = 0.5 + 0.5 * step(0.0, 0.05, second - near)
    paint = shade * (0.68 + 0.42 * fine) * (0.62 + 0.55 * large) * (0.72 + 0.4 * run)
    bright = 1.22 - 0.5 * r
    odd = 0.86 + 0.28 * np.random.default_rng(5).random(14)[(sector.astype(int) + 6) % 14]
    light = glass * (paint * bright * odd * (1 - lead))[..., None]
    base = mix(glass * 0.12, np.zeros((size, size, 3)) + (0.03, 0.03, 0.032), lead)
    return surface(name, base, 0.8 * lead + 0.3 * fine + 0.3 * large, 0.2 + 0.4 * lead, 0.5 * lead, 2.0, light, power)


def leaded(name, colours, seed, size=512, power=3.2):
    """Small pieces of coloured glass between lead lines. Repeats without a seam."""
    rng = np.random.default_rng(seed)
    axis = (np.arange(size) + 0.5) / size
    x, y = np.meshgrid(axis, axis)
    near, second, which = np.full(x.shape, 9.0), np.full(x.shape, 9.0), np.zeros(x.shape, int)
    points = [((i + 0.5 * (j % 2) + rng.uniform(-0.22, 0.22)) / 6, (j + rng.uniform(-0.2, 0.2)) / 9) for i in range(6) for j in range(9)]
    for number, (sx, sy) in enumerate(points):
        dx, dy = np.abs(x - sx) % 1, np.abs(y - sy) % 1
        d = np.hypot(np.minimum(dx, 1 - dx), np.minimum(dy, 1 - dy) * 0.8)
        closer = d < near
        second = np.where(closer, near, np.minimum(second, d))
        which = np.where(closer, number, which)
        near = np.where(closer, d, near)
    glass = np.array([np.asarray(colours[rng.integers(len(colours))]) * rng.uniform(0.6, 1.1) for _ in points])[which]
    lead = step(0.012, 0.007, second - near)
    large, fine, run = clouds(size, 1.7, seed), clouds(size, 0.9, seed + 1), clouds(size, 1.2, seed + 2, (1, 0.15))
    paint = (0.5 + 0.5 * step(0, 0.05, second - near)) * (0.7 + 0.4 * fine) * (0.55 + 0.6 * large) * (0.7 + 0.4 * run)
    return surface(name, mix(glass * 0.12, np.zeros((size, size, 3)) + 0.03, lead), 0.8 * lead + 0.3 * fine, 0.2 + 0.4 * lead, 0.5 * lead, 2.0, glass * (paint * (1 - lead))[..., None], power)


def rib(path, width, depth, mat):
    """Stone tracery along a line in x and z: a flat front with slanted sides."""
    points = [Vector((p[0], 0, p[1])) for p in path]
    loop = (points[0] - points[-1]).length < 1e-4
    rings = []
    for k, p in enumerate(points):
        ahead = points[(k + 1) % len(points) if not loop else (k + 1) % (len(points) - 1)] if loop or k + 1 < len(points) else p
        behind = points[k - 1 if k else (-2 if loop else 0)]
        d = (ahead - behind).normalized()
        side = Vector((d.z, 0, -d.x))
        section = ((-0.5, 0.35), (-0.5, -0.05), (-0.2, -0.5), (0.2, -0.5), (0.5, -0.05), (0.5, 0.35))
        rings.append([p + side * width * s + Vector((0, depth * y, 0)) for s, y in section])
    return skin("rib", [r[::-1] for r in rings], mat, ends=not loop, tile=1.2)


def rose(stone, glass, radius=3.9):
    """A window of three rings: petals, lancets and small round lights. In the plane y = 0."""
    parts = [disc("glass", radius, glass, 0.06)]
    circle = lambda r, n=72, cx=0.0, cz=0.0: [(cx + r * math.cos(TAU * i / n), cz + r * math.sin(TAU * i / n)) for i in range(n + 1)]
    polar = lambda r, a: (r * math.cos(a), r * math.sin(a))
    parts += [rib(circle(0.62, 36), 0.13, 0.34, stone), rib(circle(2.52), 0.17, 0.4, stone), rib(circle(radius - 0.05, 96), 0.44, 0.62, stone), rib(circle(radius - 0.36, 96), 0.09, 0.3, stone)]
    for k in range(12):
        a = TAU * k / 12
        half = TAU / 24
        # A pointed petal and the round light between two of them.
        line = [polar(0.66, a - half * 0.55), polar(1.1, a - half * 0.86), polar(1.6, a - half * 0.93), polar(2.05, a - half * 0.62), polar(2.44, a), polar(2.05, a + half * 0.62), polar(1.6, a + half * 0.93), polar(1.1, a + half * 0.86), polar(0.66, a + half * 0.55)]
        smooth = [(p.x, p.y) for part in (line[:5], line[4:]) for p in curve([(x, z, 0) for x, z in part], 4)]
        parts.append(rib(smooth, 0.085, 0.28, stone))
        x, z = polar(2.24, a + half)
        parts.append(rib(circle(0.155, 16, x, z), 0.055, 0.2, stone))
        for j in range(2):
            b = a + half * (j - 0.5)
            wide = half * 0.5
            lancet = [polar(2.58, b - wide), polar(3.0, b - wide * 0.96), polar(3.26, b - wide * 0.6), polar(3.44, b), polar(3.26, b + wide * 0.6), polar(3.0, b + wide * 0.96), polar(2.58, b + wide)]
            parts.append(rib([(p.x, p.y) for p in curve([(x, z, 0) for x, z in lancet], 3)], 0.075, 0.24, stone))
    # Six petals in the middle.
    for k in range(6):
        a = TAU * k / 6
        parts.append(rib(circle(0.19, 14, *polar(0.34, a)), 0.045, 0.18, stone))
    return parts


# Rubble --------------------------------------------------------------------------------------


def moulding(length, mat):
    """A broken piece of a cornice, about as high as a third of its length, lying on the floor."""
    profile = [(-0.5, 0), (0.5, 0), (0.5, 0.12), (0.42, 0.16), (0.42, 0.24), (0.3, 0.3), (0.16, 0.36), (0.1, 0.5), (0.02, 0.56), (0.02, 0.66), (-0.5, 0.66)]
    size, rings = length * 0.55, []
    cut = [dice.uniform(-1, 1) for _ in range(4)]
    for k in range(5):
        t = k / 4 - 0.5
        ring = []
        for y, z in profile:
            rough = (0.13 * (cut[0] * y + cut[1] * z) + 0.05 * math.sin(y * 13 + z * 17 + cut[2] * 5)) if k in (0, 4) else 0
            ring.append(Vector(((t + rough) * length, y * size, z * size)))
        rings.append(ring)
    return bevel(skin("moulding", rings, mat, tile=0.9), length * 0.012)


def splinter(size, mat):
    """A flat piece of broken glass."""
    n = dice.randint(3, 5)
    corners = sorted(dice.random() * TAU for _ in range(n))
    if max(b - a for a, b in zip(corners, corners[1:] + [corners[0] + TAU])) > math.pi:
        corners = [TAU * (i + dice.uniform(-0.3, 0.3)) / n for i in range(n)]
    outline = [(math.cos(a) * size * dice.uniform(0.5, 1), math.sin(a) * size * dice.uniform(0.5, 1)) for a in corners]
    return prism("splinter", outline, 0.0, 0.005, mat)


def tree(path, height, bark, tile=1.7):
    """The dead tree, wrapped in real bark, without twigs that float in the air."""
    obj = load(path, faces=60000, size=64, height=1.0)()
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    mesh.verts.ensure_lookup_table()
    bmesh.ops.remove_doubles(mesh, verts=mesh.verts, dist=0.0004)
    left, islands = set(mesh.verts), []
    while left:
        stack, island = [left.pop()], []
        while stack:
            v = stack.pop()
            island.append(v)
            for e in v.link_edges:
                other = e.other_vert(v)
                if other in left:
                    left.remove(other)
                    stack.append(other)
        islands.append(island)
    islands.sort(key=len, reverse=True)
    held, waiting = [islands[0]], islands[1:]
    grown = True
    while grown and waiting:
        grown = False
        count = sum(map(len, held))
        near = kdtree.KDTree(count)
        for i, v in enumerate(v for island in held for v in island):
            near.insert(v.co, i)
        near.balance()
        still = []
        for island in waiting:
            if min(near.find(v.co)[2] for v in island) < 0.012:
                held.append(island)
                grown = True
            else:
                still.append(island)
        waiting = still
    bmesh.ops.delete(mesh, geom=[v for island in waiting for v in island], context="VERTS")
    mesh.to_mesh(obj.data)
    mesh.free()
    obj.data.transform(Matrix.Scale(height, 4))
    # The wood is gnarled: a second, finer relief that the model does not have.
    from mathutils import noise
    for v in obj.data.vertices:
        thick = min(1.0, max(0.0, 1 - v.co.z / height * 1.4))
        v.co += v.normal * 0.10 * thick * (noise.fractal(Vector((v.co.x * 2.4, v.co.y * 2.4, v.co.z * 0.5)), 1.0, 2.0, 4))
    obj.data.materials.clear()
    obj.data.materials.append(bark)
    layer = obj.data.uv_layers[0].data
    for poly in obj.data.polygons:
        poly.material_index = 0
        poly.use_smooth = True
        n = [abs(c) for c in poly.normal]
        # Bark runs upwards wherever it can.
        n[2] *= 0.6
        drop = n.index(max(n))
        for loop in poly.loop_indices:
            co = obj.data.vertices[obj.data.loops[loop].vertex_index].co
            uv = [c for axis, c in enumerate(co) if axis != drop]
            layer[loop].uv = (uv[0] / tile, uv[1] / tile)
    print("tree:", len(waiting), "loose twigs removed")
    return obj


def stick(length, faces=350):
    """A real dry branch, lying down."""
    obj = load("props/dry_branches_medium_01/dry_branches_medium_01.gltf", faces, 512, (0.62, 0.56, 0.5), only=f"dry_branches_medium_01_{dice.choice('abc')}", height=0.1)()
    long = max(obj.dimensions)
    return place(obj, (0, 0, 0), (0, 0, dice.random() * TAU)) if not long else _scaled(obj, length / long)


def _scaled(obj, factor):
    obj.data.transform(Matrix.Scale(factor, 4))
    return place(obj, (0, 0, 0), (dice.uniform(-0.25, 0.25), dice.uniform(-0.25, 0.25), dice.random() * TAU))


def candelabra(height, flame):
    """The largest of three old candle holders, with light on every candle."""
    obj = load("props/brass_candleholders/brass_candleholders.gltf", 9000, 1024, (0.95, 0.8, 0.62), only="brass_candleholder_02", height=height)()
    tops = []
    for v in sorted((v.co for v in obj.data.vertices), key=lambda c: -c.z):
        if v.z > height * 0.72 and all((v.xy - o.xy).length > height * 0.06 for o in tops):
            tops.append(v.copy())
    parts = [obj]
    for top in tops:
        parts.append(place(lathe("flame", [(0.0, 0), (0.009, 0.012), (0.012, 0.03), (0.006, 0.058), (0.0, 0.095)], flame, steps=8), top - Vector((0, 0, 0.012))))
    return join(parts, "candelabra")
