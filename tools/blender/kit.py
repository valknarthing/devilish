"""Building blocks for arenas. Importing this module empties the scene.

One unit is one metre. The fight happens along the X axis at Y = 0, the camera looks along +Y.
The game moves or lights objects by the beginning of their names: lamp_, float_, halo_, spin_,
swing_, kill_.
"""
import math
import random
import sys
from pathlib import Path

import bpy
from mathutils import Euler, Matrix, Vector, noise

ROOT = Path(__file__).resolve().parents[2]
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


def boulder(name, size, mat, detail=4, flat=False, seed=0.0, tile=3.0):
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
    return build(name, verts, faces, mat, tile=tile)


def column(name, stone, metal, height=6.4, broken=None):
    parts = [
        prism(name + "_plinth", [(-0.72, -0.72), (0.72, -0.72), (0.72, 0.72), (-0.72, 0.72)], 0, 0.3, stone),
        lathe(name + "_base", [(0.66, 0.3), (0.7, 0.36), (0.68, 0.44), (0.56, 0.5), (0.6, 0.56), (0.52, 0.62)], stone),
        lathe(name + "_band", [(0.535, 0.62), (0.545, 0.65), (0.535, 0.70), (0.50, 0.71)], metal),
    ]
    end = height if broken is None else broken + 0.5
    shaft = [(0.48 - 0.07 * i / 16, 0.68 + (end - 0.68) * i / 16) for i in range(17)]
    parts.append(lathe(name + "_shaft", shaft, stone, steps=80, flute=0.11, top=broken))
    if broken is None:
        z = height
        parts.append(lathe(name + "_neck", [(0.42, z - 0.1), (0.46, z - 0.05), (0.42, z)], metal))
        parts.append(lathe(name + "_capital", [(0.41, z), (0.46, z + 0.18), (0.68, z + 0.42), (0.7, z + 0.46)], stone))
        parts.append(prism(name + "_abacus", [(-0.76, -0.76), (0.76, -0.76), (0.76, 0.76), (-0.76, 0.76)], z + 0.46, z + 0.66, stone))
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
    obj.matrix_world = Matrix.LocRotScale(Vector(position), Euler(turn), None) @ obj.matrix_world
    return obj


def band(name, radius, width, mat, z, centre=None):
    steps = 160
    verts, faces = [], []
    for i in range(steps):
        a = 2 * math.pi * i / steps
        for r in (radius - width / 2, radius + width / 2):
            verts.append((r * math.cos(a), r * math.sin(a), z))
    for i in range(steps):
        j = (i + 1) % steps
        faces.append((2 * i, 2 * i + 1, 2 * j + 1, 2 * j))
    return place(build(name, verts, faces, mat, tile=0.9), CENTRE if centre is None else centre)


def lamp(name, position):
    """A place where the game lights a fire."""
    empty = bpy.data.objects.new(name, None)
    empty.location = position
    scene.collection.objects.link(empty)


def prop(name, height, position, metal=False, turn=0.0, size=2048):
    """Loads a generated model, `height` metres tall, standing on `position`."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / f"art/raw/arenas/{name}.glb"))
    new = set(bpy.data.objects) - before
    obj = next(o for o in new if o.type == "MESH")
    obj.parent = None
    bpy.context.view_layer.update()
    points = [obj.matrix_world @ v.co for v in obj.data.vertices]
    low, high = min(p.z for p in points), max(p.z for p in points)
    obj.matrix_world = (Matrix.Translation(position) @ Matrix.Rotation(turn, 4, "Z")
                        @ Matrix.Scale(height / (high - low), 4) @ Matrix.Translation((0, 0, -low)) @ obj.matrix_world)
    obj.name = name
    for other in new - {obj}:
        bpy.data.objects.remove(other)
    for material in obj.data.materials:
        for node in material.node_tree.nodes:
            if node.type == "BSDF_PRINCIPLED" and not metal:
                # Stone, not polished metal.
                for link in list(node.inputs["Metallic"].links):
                    material.node_tree.links.remove(link)
                node.inputs["Metallic"].default_value = 0
            if node.type == "TEX_IMAGE" and node.image and node.image.size[0] > size:
                node.image.scale(size, size)
    return obj


def copy(obj, position, turn=0.0, scale=1.0):
    """Another instance of an object at the origin, sharing its mesh."""
    twin = obj.copy()
    scene.collection.objects.link(twin)
    twin.matrix_world = Matrix.LocRotScale(Vector(position), Euler((0, 0, turn)), Vector((scale,) * 3)) @ obj.matrix_world
    return twin


def export(out):
    # Tangents need triangles.
    for obj in bpy.data.objects:
        if obj.type == "MESH":
            if obj.data.users == 1:
                obj.data.name = obj.name
            obj.modifiers.new("triangles", "TRIANGULATE")
    bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_yup=True, export_apply=True, export_tangents=True,
                              export_image_format="JPEG", export_image_quality=82, export_lights=False, export_cameras=False)
    faces = sum(len(o.data.loop_triangles) or len(o.data.polygons) for o in bpy.data.objects if o.type == "MESH")
    print(f"{out}: {len(bpy.data.objects)} objects, about {faces} faces")
