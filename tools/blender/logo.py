"""Renders the logo: the horned D as the first letter of "Devilish", forged in iron and gold.

    blender -b -P tools/blender/logo.py -- OUT.png [WIDTH] [sigil]

The shapes are the sigil of tools/build_ui.py and the font New Rocker. The word is extruded and
bevelled; faces pointing at the camera are blackened iron, edges and the sigil are worn gold,
and crevices glow like embers.
"""
import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
args = sys.argv[sys.argv.index("--") + 1:]
OUT = Path(args[0]).resolve()
WIDTH = int(args[1]) if len(args) > 1 else 2400

# The sigil of tools/build_ui.py, y pointing down, the letter 84 units high.
LETTER = ("M-26,-34 L10,-34 C42,-34 48,-12 48,6 C48,34 30,50 0,50 L-26,50 L-18,42 L-18,-26 Z"
          "M-2,-22 L-2,38 C20,38 30,24 30,6 C30,-12 22,-22 6,-22 Z")
HORNS = ("M-20,-32 C-44,-36 -50,-58 -38,-78 C-38,-58 -30,-48 -8,-44 Z"
         "M18,-33 C44,-34 58,-56 46,-80 C46,-60 34,-50 8,-45 Z")
SPIKE = "M-18,50 L-30,74 L-8,50 Z M-40,4 L-18,-4 L-18,12 Z"


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def subpaths(d):
    """M, L, C and Z only: lists of (point, handle in, handle out)"""
    tokens = re.findall(r"[MLCZ]|-?\d+(?:\.\d+)?", d)
    paths, current, i = [], None, 0

    def num():
        nonlocal i
        i += 1
        return float(tokens[i - 1])

    while i < len(tokens):
        op = tokens[i]
        i += 1
        if op == "M":
            current = [[(num(), num()), None, None]]
            paths.append(current)
        elif op == "L":
            current.append([(num(), num()), None, None])
        elif op == "C":
            a, b, c = (num(), num()), (num(), num()), (num(), num())
            current[-1][2] = a
            current.append([c, b, None])
        elif op == "Z":
            if len(current) > 1 and current[-1][0] == current[0][0]:
                last = current.pop()
                current[0][1] = last[1]
    return paths


def curve(name, d, scale, offset):
    data = bpy.data.curves.new(name, "CURVE")
    data.dimensions = "2D"
    data.fill_mode = "BOTH"
    tr = lambda p: Vector((p[0] * scale + offset[0], -p[1] * scale + offset[1], 0))
    for path in subpaths(d):
        spline = data.splines.new("BEZIER")
        spline.bezier_points.add(len(path) - 1)
        spline.use_cyclic_u = True
        for point, (co, hin, hout) in zip(spline.bezier_points, path):
            point.co = tr(co)
            point.handle_left_type = point.handle_right_type = "FREE"
            point.handle_left = tr(hin) if hin else tr(co)
            point.handle_right = tr(hout) if hout else tr(co)
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    return obj


def shape(obj, depth, bevel):
    obj.data.extrude = depth
    obj.data.bevel_depth = bevel
    obj.data.bevel_resolution = 4
    obj.data.resolution_u = 24


def materials(height):
    def node_material(name, build):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        out = nt.nodes.new("ShaderNodeOutputMaterial")
        nt.links.new(build(nt), out.inputs[0])
        return m

    def metal(nt, bands, rough, scratch):
        bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
        # Polished metal seen from the front: bright and dark bands across the height.
        where = nt.nodes.new("ShaderNodeTexCoord")
        split = nt.nodes.new("ShaderNodeSeparateXYZ")
        scale = nt.nodes.new("ShaderNodeMath")
        scale.operation = "DIVIDE"
        scale.inputs[1].default_value = height
        nt.links.new(where.outputs["Object"], split.inputs[0])
        nt.links.new(split.outputs["Y"], scale.inputs[0])
        ramp = nt.nodes.new("ShaderNodeValToRGB")
        elements = ramp.color_ramp.elements
        for _ in range(len(bands) - 2):
            elements.new(0.5)
        for element, (position, color) in zip(elements, bands):
            element.position, element.color = position, (*color, 1)
        nt.links.new(scale.outputs[0], ramp.inputs[0])
        nt.links.new(ramp.outputs[0], bsdf.inputs["Base Color"])
        bsdf.inputs["Metallic"].default_value = 1.0
        # Fine scratches: stretched noise that roughens and darkens the surface.
        tex = nt.nodes.new("ShaderNodeTexNoise")
        tex.inputs["Scale"].default_value = 60.0
        tex.inputs["Detail"].default_value = 12.0
        mapping = nt.nodes.new("ShaderNodeMapping")
        mapping.inputs["Scale"].default_value = (1.0, 18.0, 1.0)
        mapping.inputs["Rotation"].default_value = (0, 0, 0.5)
        coords = nt.nodes.new("ShaderNodeTexCoord")
        nt.links.new(coords.outputs["Object"], mapping.inputs[0])
        nt.links.new(mapping.outputs[0], tex.inputs["Vector"])
        ramp = nt.nodes.new("ShaderNodeMapRange")
        ramp.inputs["From Min"].default_value = 0.45
        ramp.inputs["From Max"].default_value = 0.75
        ramp.inputs["To Min"].default_value = rough
        ramp.inputs["To Max"].default_value = rough + scratch
        nt.links.new(tex.outputs["Fac"], ramp.inputs["Value"])
        nt.links.new(ramp.outputs[0], bsdf.inputs["Roughness"])
        # Embers in the crevices.
        ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
        ao.inside = False
        ao.inputs["Distance"].default_value = 0.08
        glow = nt.nodes.new("ShaderNodeMapRange")
        glow.inputs["From Min"].default_value = 0.75
        glow.inputs["From Max"].default_value = 0.35
        glow.inputs["To Min"].default_value = 0.0
        glow.inputs["To Max"].default_value = 2.2
        nt.links.new(ao.outputs["AO"], glow.inputs["Value"])
        bsdf.inputs["Emission Color"].default_value = (1.0, 0.18, 0.04, 1)
        nt.links.new(glow.outputs[0], bsdf.inputs["Emission Strength"])
        return bsdf.outputs[0]

    gold_bands = [(0.0, (0.25, 0.1, 0.02)), (0.12, (0.85, 0.55, 0.18)), (0.3, (1.0, 0.82, 0.45)),
                  (0.42, (0.35, 0.16, 0.03)), (0.55, (0.7, 0.42, 0.1)), (0.8, (1.0, 0.85, 0.5)),
                  (1.0, (0.45, 0.22, 0.05))]
    iron_bands = [(0.0, (0.06, 0.05, 0.05)), (0.18, (0.32, 0.3, 0.31)), (0.34, (0.55, 0.52, 0.52)),
                  (0.42, (0.08, 0.065, 0.065)), (0.62, (0.22, 0.2, 0.2)), (1.0, (0.05, 0.04, 0.04))]
    iron = node_material("iron", lambda nt: metal(nt, iron_bands, 0.35, 0.25))
    gold = node_material("gold", lambda nt: metal(nt, gold_bands, 0.25, 0.3))
    return iron, gold


def to_mesh(obj):
    bpy.context.view_layer.objects.active = obj
    for other in bpy.context.selected_objects:
        other.select_set(False)
    obj.select_set(True)
    bpy.ops.object.convert(target="MESH")
    return bpy.context.view_layer.objects.active


def paint(obj, front, edge):
    obj.data.materials.clear()
    obj.data.materials.append(front)
    obj.data.materials.append(edge)
    for poly in obj.data.polygons:
        poly.material_index = 0 if poly.normal.z > 0.995 else 1


def main():
    reset()
    scene = bpy.context.scene

    # The word without its first letter, baseline at y = 0.
    text = bpy.data.curves.new("word", "FONT")
    text.body = "evilish"
    text.font = bpy.data.fonts.load(str(ROOT / "assets/fonts/NewRocker-Regular.ttf"))
    text.size = 1.0
    text.space_character = 1.02
    word = bpy.data.objects.new("word", text)
    bpy.context.collection.objects.link(word)
    bpy.context.view_layer.update()
    # Cap height of New Rocker, measured from the lowercase "l".
    probe = bpy.data.curves.new("probe", "FONT")
    probe.body = "l"
    probe.font = text.font
    probe_obj = bpy.data.objects.new("probe", probe)
    bpy.context.collection.objects.link(probe_obj)
    bpy.context.view_layer.update()
    cap = max(v[1] for v in probe_obj.bound_box)
    bpy.data.objects.remove(probe_obj)

    # The bands of the metals follow the height of what is shown.
    iron, gold = materials(cap * (2.7 if "sigil" in args else 1.55))

    # The sigil as the D: its letter as tall as the "l", standing on the baseline.
    k = cap * 1.12 / 84
    base = (0.0, 50 * k)
    d_parts = [curve("D", LETTER, k, base), curve("horns", HORNS, k, base), curve("spike", SPIKE, k, base)]
    d_right = 48 * k
    word.location.x = d_right - 0.02 * cap

    sigil = "sigil" in args
    # A blade under the word, growing out of the spike of the D.
    end = word.location.x + max(v[0] for v in word.bound_box) * 1.0
    blade = (f"M-12,62 C10,66 {end / k * 0.45:.1f},58 {end / k:.1f},56 "
             f"C{end / k * 0.5:.1f},64 6,72 -16,70 Z")
    if sigil:
        # Only the D, for the icon.
        bpy.data.objects.remove(word)
    else:
        d_parts.append(curve("blade", blade, k, base))

    for obj in d_parts:
        shape(obj, 0.06 * cap, 0.018 * cap)
    text.extrude = 0.05 * cap
    text.bevel_depth = 0.022 * cap
    text.bevel_resolution = 4
    text.resolution_u = 24

    if sigil:
        # Steel letter with gold edges and gold horns: readable when small.
        meshes = [to_mesh(obj) for obj in d_parts]
        paint(meshes[0], iron, gold)
        for obj in meshes[1:]:
            paint(obj, gold, gold)
    else:
        meshes = [to_mesh(obj) for obj in [word] + d_parts]
        paint(meshes[0], iron, gold)
        for obj in meshes[1:]:
            paint(obj, gold, gold)

    # Frame everything.
    corners = [obj.matrix_world @ Vector(c) for obj in meshes for c in obj.bound_box]
    lo = Vector((min(c.x for c in corners), min(c.y for c in corners), 0))
    hi = Vector((max(c.x for c in corners), max(c.y for c in corners), 0))
    if sigil:
        # A square around the D.
        side = max(hi.x - lo.x, hi.y - lo.y)
        middle = (lo + hi) / 2
        lo, hi = middle - Vector((side / 2, side / 2, 0)), middle + Vector((side / 2, side / 2, 0))
    size = hi - lo
    margin = 0.06 * size.x
    cam_data = bpy.data.cameras.new("camera")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = size.x + 2 * margin
    cam = bpy.data.objects.new("camera", cam_data)
    cam.location = ((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, 10)
    bpy.context.collection.objects.link(cam)
    scene.camera = cam
    scene.render.resolution_x = WIDTH
    scene.render.resolution_y = int(WIDTH * (size.y + 2 * margin) / (size.x + 2 * margin))

    def light(name, kind, energy, place, color, size_=1.0):
        data = bpy.data.lights.new(name, kind)
        data.energy = energy
        data.color = color
        if kind == "AREA":
            data.size = size_
        obj = bpy.data.objects.new(name, data)
        obj.location = place
        direction = Vector(cam.location) - Vector(place)
        obj.rotation_euler = (-direction).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(obj)

    cx, cy = cam.location.x, cam.location.y
    w = size.x
    light("key", "AREA", 700 * w, (cx - 0.6 * w, cy + 0.8 * w, 1.2 * w), (1.0, 0.93, 0.82), 0.6 * w)
    light("ember", "AREA", 300 * w, (cx + 0.5 * w, cy - 0.6 * w, 0.5 * w), (1.0, 0.35, 0.12), 0.5 * w)
    light("rim", "AREA", 400 * w, (cx, cy + 0.2 * w, -0.4 * w), (0.9, 0.6, 0.4), w)

    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.03, 0.015, 0.01, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.5
    scene.world = world

    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 96
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Punchy"
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.filepath = str(OUT)
    bpy.ops.render.render(write_still=True)


main()
