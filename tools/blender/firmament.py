"""Builds the arena "Shattered Firmament".

Usage: blender -b --factory-startup -P tools/blender/firmament.py -- OUT.glb

One unit is one metre. The fight happens along the X axis at Y = 0, the camera looks along +Y.
Objects named float_*, halo_* and lamp_* are moved or lit by the game.
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector, noise

ROOT = Path(__file__).resolve().parents[2]
OUT = sys.argv[sys.argv.index("--") + 1]
CENTRE = Vector((0, 2, 0))
random.seed(7)
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def textured(name, texture, tint, roughness=1.0):
    """A material from a colour, normal and occlusion/roughness/metal map."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    shader = tree.nodes["Principled BSDF"]

    def image(kind, data):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str(ROOT / f"art/textures/{texture}_{kind}.jpg"))
        if data:
            node.image.colorspace_settings.name = "Non-Color"
        return node

    mix = tree.nodes.new("ShaderNodeMix")
    mix.data_type = "RGBA"
    mix.blend_type = "MULTIPLY"
    mix.inputs["Factor"].default_value = 1
    mix.inputs["B"].default_value = (*tint, 1)
    tree.links.new(image("color", False).outputs["Color"], mix.inputs["A"])
    tree.links.new(mix.outputs["Result"], shader.inputs["Base Color"])
    bump = tree.nodes.new("ShaderNodeNormalMap")
    tree.links.new(image("normal", True).outputs["Color"], bump.inputs["Color"])
    tree.links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    split = tree.nodes.new("ShaderNodeSeparateColor")
    tree.links.new(image("arm", True).outputs["Color"], split.inputs["Color"])
    scale = tree.nodes.new("ShaderNodeMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = roughness
    tree.links.new(split.outputs["Green"], scale.inputs[0])
    tree.links.new(scale.outputs["Value"], shader.inputs["Roughness"])
    return mat


def plain(name, color, metal, rough, glow=None, strength=0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Roughness"].default_value = rough
    if glow:
        shader.inputs["Emission Color"].default_value = (*glow, 1)
        shader.inputs["Emission Strength"].default_value = strength
    return mat


FLOOR = textured("Floor", "marble_01", (0.17, 0.165, 0.2), 0.62)
MARBLE = textured("Marble", "marble_rock_02", (0.30, 0.29, 0.33))
ROCK = textured("Rock", "dark_rock", (0.3, 0.27, 0.3))
GOLD = plain("Gold", (0.52, 0.33, 0.10), 1.0, 0.34)
IRON = plain("Iron", (0.035, 0.032, 0.036), 0.9, 0.5)
CRACK = plain("Crack", (0, 0, 0), 0, 1, (1.0, 0.25, 0.04), 7)


def build(name, verts, faces, mat, smooth=False, tile=2.0, shift=None):
    """A mesh with texture coordinates projected along the main axis of each face."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(v) for v in verts], [], faces)
    mesh.update()
    mesh.materials.append(mat)
    layer = mesh.uv_layers.new(name="UVMap")
    shift = shift or Vector((random.random(), random.random()))
    for poly in mesh.polygons:
        poly.use_smooth = smooth
        n = [abs(c) for c in poly.normal]
        drop = n.index(max(n))
        for loop in poly.loop_indices:
            co = mesh.vertices[mesh.loops[loop].vertex_index].co
            uv = [c for axis, c in enumerate(co) if axis != drop]
            layer.data[loop].uv = (uv[0] / tile + shift.x, uv[1] / tile + shift.y)
    obj = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(obj)
    return obj


def bevel(obj, width):
    mod = obj.modifiers.new("bevel", "BEVEL")
    mod.width = width
    mod.segments = 1
    mod.limit_method = "ANGLE"
    return obj


def prism(name, outline, bottom, top, mat, **extra):
    """Extrudes a counter-clockwise outline."""
    count = len(outline)
    verts = [(x, y, bottom) for x, y in outline] + [(x, y, top) for x, y in outline]
    faces = [tuple(range(count, 2 * count)), tuple(reversed(range(count)))]
    faces += [(i, (i + 1) % count, count + (i + 1) % count, count + i) for i in range(count)]
    return build(name, verts, faces, mat, **extra)


def lathe(name, profile, mat, steps=40, flute=0.0, top=None, **extra):
    """Turns a profile of (radius, height). `flute` carves grooves, `top` breaks the column off."""
    verts, faces = [], []
    for radius, height in profile:
        for i in range(steps):
            angle = 2 * math.pi * i / steps
            r = radius * (1 - flute * (0.5 + 0.5 * math.cos(angle * 20)))
            z = height
            if top is not None:
                edge = top + 0.45 * noise.noise(Vector((math.cos(angle) * 2, math.sin(angle) * 2, top)))
                z = min(z, edge)
            verts.append((r * math.cos(angle), r * math.sin(angle), z))
    for ring in range(len(profile) - 1):
        for i in range(steps):
            j = (i + 1) % steps
            a, b = ring * steps, (ring + 1) * steps
            faces.append((a + i, a + j, b + j, b + i))
    last = (len(profile) - 1) * steps
    verts.append((0, 0, (top - 0.2) if top is not None else profile[-1][1]))
    faces += [(last + i, last + (i + 1) % steps, len(verts) - 1) for i in range(steps)]
    return build(name, verts, faces, mat, smooth=True, **extra)


def boulder(name, size, mat, detail=4, flat=False, seed=0.0):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=detail, radius=1)
    ball = bpy.context.object
    verts = []
    for vertex in ball.data.vertices:
        p = vertex.co.copy()
        offset = Vector((seed, seed * 2, -seed))
        p *= 1 + 0.42 * noise.fractal(p * 1.4 + offset, 1.0, 2.0, 4)
        # Facets make it look split, not melted.
        p += p.normalized() * 0.16 * (noise.cell(p * 2.6 + offset) - 0.5)
        if flat and p.z > 0.12:
            p.z = 0.12 + (p.z - 0.12) * 0.06
        if flat and p.z < 0:
            p.z *= 1.5
            p.xy *= max(0.1, 1 + p.z * 0.42)
        verts.append(Vector(a * b for a, b in zip(p, size)))
    faces = [tuple(poly.vertices) for poly in ball.data.polygons]
    bpy.data.objects.remove(ball)
    return build(name, verts, faces, mat, tile=3.0)


def column(name, height=6.4, broken=None):
    parts = [
        prism(name + "_plinth", [(-0.72, -0.72), (0.72, -0.72), (0.72, 0.72), (-0.72, 0.72)], 0, 0.3, MARBLE),
        lathe(name + "_base", [(0.66, 0.3), (0.7, 0.36), (0.68, 0.44), (0.56, 0.5), (0.6, 0.56), (0.52, 0.62)], MARBLE),
        lathe(name + "_band", [(0.535, 0.62), (0.545, 0.65), (0.535, 0.70), (0.50, 0.71)], GOLD),
    ]
    end = height if broken is None else broken + 0.5
    shaft = [(0.48 - 0.07 * i / 16, 0.68 + (end - 0.68) * i / 16) for i in range(17)]
    parts.append(lathe(name + "_shaft", shaft, MARBLE, steps=80, flute=0.11, top=broken))
    if broken is None:
        z = height
        parts.append(lathe(name + "_neck", [(0.42, z - 0.1), (0.46, z - 0.05), (0.42, z)], GOLD))
        parts.append(lathe(name + "_capital", [(0.41, z), (0.46, z + 0.18), (0.68, z + 0.42), (0.7, z + 0.46)], MARBLE))
        parts.append(prism(name + "_abacus", [(-0.76, -0.76), (0.76, -0.76), (0.76, 0.76), (-0.76, 0.76)], z + 0.46, z + 0.66, MARBLE))
    return join(parts, name)


def join(parts, name):
    for part in parts:
        for mod in list(part.modifiers):
            with bpy.context.temp_override(object=part, active_object=part, selected_objects=[part]):
                bpy.ops.object.modifier_apply(modifier=mod.name)
    with bpy.context.temp_override(active_object=parts[0], object=parts[0], selected_editable_objects=parts, selected_objects=parts):
        bpy.ops.object.join()
    parts[0].name = name
    return parts[0]


def place(obj, position, turn=(0, 0, 0)):
    obj.matrix_world = Matrix.LocRotScale(Vector(position), __import__("mathutils").Euler(turn), None) @ obj.matrix_world
    return obj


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


def band(name, radius, width, mat, z):
    steps = 160
    verts, faces = [], []
    for i in range(steps):
        a = 2 * math.pi * i / steps
        for r in (radius - width / 2, radius + width / 2):
            verts.append((r * math.cos(a), r * math.sin(a), z))
    for i in range(steps):
        j = (i + 1) % steps
        faces.append((2 * i, 2 * i + 1, 2 * j + 1, 2 * j))
    return place(build(name, verts, faces, mat), CENTRE)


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
    static.append(place(column(f"column_{i}", broken=broken), position, (0, 0, a)))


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
    lamp = bpy.data.objects.new(f"lamp_{number}", None)
    lamp.location = (x, y, 1.6)
    scene.collection.objects.link(lamp)

# The mourning angel.
before = set(bpy.data.objects)
bpy.ops.import_scene.gltf(filepath=str(ROOT / "art/raw/arenas/angel.glb"))
angel = next(o for o in set(bpy.data.objects) - before if o.type == "MESH")
angel.parent = None
bpy.context.view_layer.update()
low = min((angel.matrix_world @ v.co).z for v in angel.data.vertices)
high = max((angel.matrix_world @ v.co).z for v in angel.data.vertices)
scale = 6.6 / (high - low)
angel.matrix_world = Matrix.Translation((0, 7.6, 0)) @ Matrix.Scale(scale, 4) @ Matrix.Translation((0, 0, -low)) @ angel.matrix_world
angel.name = "angel"
for material in angel.data.materials:
    for node in material.node_tree.nodes:
        if node.type == "BSDF_PRINCIPLED":
            # Stone, not polished metal.
            for link in list(node.inputs["Metallic"].links):
                material.node_tree.links.remove(link)
            node.inputs["Metallic"].default_value = 0
for image in {n.image for m in angel.data.materials for n in m.node_tree.nodes if n.type == "TEX_IMAGE" and n.image}:
    image.scale(2048, 2048)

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
        stump = column("ruin", broken=None if k == 0 else random.uniform(1.4, 3.6))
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

# Tangents need triangles.
for obj in bpy.data.objects:
    if obj.type == "MESH":
        obj.data.name = obj.name
        obj.modifiers.new("triangles", "TRIANGULATE")
bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_yup=True, export_apply=True, export_tangents=True,
                          export_image_format="JPEG", export_image_quality=88, export_lights=False, export_cameras=False)
faces = sum(len(o.data.loop_triangles) or len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH")
print(f"{OUT}: {len(bpy.data.objects)} objects, about {faces} faces")
