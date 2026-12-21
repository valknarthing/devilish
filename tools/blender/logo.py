"""Renders the layers of the logo: "Devilish" in black iron, grown over with thorns.

    blender -b -P tools/blender/logo.py -- OUT.png WIDTH LAYER [square]

LAYER is `thorns` or `word`, or for the icon `crown` and `letter`, the D of the word alone. The field is 1000 units wide with
0,0 in the middle and y pointing down; 720 units high for the screen, or as high as wide with
`square`. All layers of one field fit on top of each other. The word is set in New Rocker.
"""
import math
import random
import re
import sys
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.kdtree import KDTree
import numpy as np

ROOT = Path(__file__).resolve().parents[2]
args = sys.argv[sys.argv.index("--") + 1:]
OUT, WIDTH, LAYER = Path(args[0]).resolve(), int(args[1]), args[2]
SQUARE = "square" in args or LAYER in ("crown", "letter")
# Thorns are shorter on the wide field.
TALL = 1.0 if SQUARE else 0.72
U = 1 / 300                                                # field units to Blender units
FONT = str(ROOT / "assets/fonts/NewRocker-Regular.ttf")
GLOW = (1.0, 0.02, 0.01)
# Black iron, blood red and the bright red of the edges: base colours from the bottom to the top.
IRON = [(0, (.011, .011, .012)), (.2, (.023, .023, .025)), (.4, (.041, .041, .045)), (.47, (.007, .007, .007)),
        (.7, (.023, .023, .025)), (1, (.039, .039, .043))]
BLOOD = [(0, (.217, .006, .006)), (.2, (.465, .014, .012)), (.4, (.837, .024, .022)), (.47, (.136, .004, .004)),
         (.7, (.465, .014, .012)), (1, (.806, .023, .021))]
CRIMSON = [(0, (.332, .011, .009)), (.3, (.76, .024, .02)), (.45, (1, .035, .029)), (.55, (.43, .014, .011)), (1, (1, .035, .029))]
METALS = dict(iron=(IRON, .3), blood=(BLOOD, .28), crimson=(CRIMSON, .22))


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


def mirror(d):
    """the same path on the other side"""
    out, x = [], True
    for t in re.findall(r"[MLCZ]|-?\d+(?:\.\d+)?", d):
        if t in "MLCZ":
            out.append(t)
            x = True
        else:
            out.append(f"{-float(t):.2f}" if x else t)
            x = not x
    return " ".join(out)


def both(d):
    return [d, mirror(d)]


def thorn(x, y, tx, ty, w, bend=0.0):
    """a curved spike from x,y to the point tx,ty"""
    dx, dy = tx - x, ty - y
    n = math.hypot(dx, dy)
    nx, ny = -dy / n, dx / n
    mx, my = x + dx * .5 + nx * bend, y + dy * .5 + ny * bend
    return (f"M{x + nx * w:.1f},{y + ny * w:.1f} C{mx + nx * w * .7:.1f},{my + ny * w * .7:.1f} "
            f"{mx + nx * w * .3:.1f},{my + ny * w * .3:.1f} {tx:.1f},{ty:.1f} "
            f"C{mx - nx * w * .3:.1f},{my - ny * w * .3:.1f} {mx - nx * w * .7:.1f},{my - ny * w * .7:.1f} "
            f"{x - nx * w:.1f},{y - ny * w:.1f} Z")


def metal(name, lo, hi, glow):
    """bands from lo to hi (Blender y), scratches, and a glow in the crevices"""
    bands, rough = METALS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    new, link = nt.nodes.new, nt.links.new
    out, bsdf = new("ShaderNodeOutputMaterial"), new("ShaderNodeBsdfPrincipled")
    link(bsdf.outputs[0], out.inputs[0])
    geo, split, span = new("ShaderNodeNewGeometry"), new("ShaderNodeSeparateXYZ"), new("ShaderNodeMapRange")
    link(geo.outputs["Position"], split.inputs[0])
    link(split.outputs["Y"], span.inputs["Value"])
    span.inputs["From Min"].default_value, span.inputs["From Max"].default_value = lo, hi
    ramp = new("ShaderNodeValToRGB")
    while len(ramp.color_ramp.elements) < len(bands):
        ramp.color_ramp.elements.new(.5)
    for e, (p, c) in zip(ramp.color_ramp.elements, bands):
        e.position, e.color = p, (*c, 1)
    link(span.outputs[0], ramp.inputs[0])
    link(ramp.outputs[0], bsdf.inputs["Base Color"])
    bsdf.inputs["Metallic"].default_value = 1.0
    tex, mp, sc = new("ShaderNodeTexNoise"), new("ShaderNodeMapRange"), new("ShaderNodeMapping")
    sc.inputs["Scale"].default_value = (1, 14, 1)
    sc.inputs["Rotation"].default_value = (0, 0, .5)
    link(geo.outputs["Position"], sc.inputs[0])
    link(sc.outputs[0], tex.inputs["Vector"])
    tex.inputs["Scale"].default_value, tex.inputs["Detail"].default_value = 22, 10
    mp.inputs["From Min"].default_value, mp.inputs["From Max"].default_value = .42, .72
    mp.inputs["To Min"].default_value, mp.inputs["To Max"].default_value = rough, rough + .28
    link(tex.outputs["Fac"], mp.inputs["Value"])
    link(mp.outputs[0], bsdf.inputs["Roughness"])
    # Hammered dents.
    dent, bump = new("ShaderNodeTexVoronoi"), new("ShaderNodeBump")
    dent.feature = "SMOOTH_F1"
    dent.inputs["Scale"].default_value = 9
    bump.inputs["Strength"].default_value = .22
    link(geo.outputs["Position"], dent.inputs["Vector"])
    link(dent.outputs["Distance"], bump.inputs["Height"])
    link(bump.outputs[0], bsdf.inputs["Normal"])
    ao, g = new("ShaderNodeAmbientOcclusion"), new("ShaderNodeMapRange")
    ao.inputs["Distance"].default_value = .1
    g.inputs["From Min"].default_value, g.inputs["From Max"].default_value = .75, .35
    g.inputs["To Max"].default_value = 1.6
    link(ao.outputs["AO"], g.inputs["Value"])
    bsdf.inputs["Emission Color"].default_value = (*glow, 1)
    link(g.outputs[0], bsdf.inputs["Emission Strength"])
    return m


def letters(body, width, x, y, tall=1.0, slant=0.0, arch=0.0, stretch=None):
    """one mesh per letter: baseline at y, centred on x; `stretch(t)` scales the height across the word"""
    made, pen = [], 0.0
    for ch in body:
        t = bpy.data.curves.new(ch, "FONT")
        t.body, t.font, t.size = ch, bpy.data.fonts.load(FONT, check_existing=True), 1.0
        o = bpy.data.objects.new(ch, t)
        bpy.context.collection.objects.link(o)
        bpy.context.view_layer.update()
        lo, hi = min(v[0] for v in o.bound_box), max(v[0] for v in o.bound_box)
        o["at"] = pen - lo
        pen += hi - lo + .035
        made.append(o)
    k = width * U / (pen - .035)
    objs = []
    for o in made:
        t = o.data
        t.extrude, t.bevel_depth, t.bevel_resolution, t.resolution_u = 16 * U / k, 5 * U / k, 3, 16
        at = o["at"]
        o = to_mesh(o)
        for v in o.data.vertices:
            px, py = (v.co.x + at) * k, v.co.y * k * tall
            f = px / (width * U)
            if stretch:
                py *= stretch(f)
            py += arch * U * (1 - (2 * f - 1) ** 2)
            v.co.x = px - width * U / 2 + x * U + py * slant
            v.co.y = py - y * U
            v.co.z *= k
        o.data.update()
        objs.append(o)
    return objs


def shapes(paths, depth=14, bevel=5, z=0.0):
    objs = []
    for d in paths:
        o = curve("s", d, U, (0, 0))
        shape(o, depth * U, bevel * U)
        o = to_mesh(o)
        o.location.z = z * U
        objs.append(o)
    return objs


def round_(paths, high, wide, z=0.0, cell=3.0):
    """a shape with a swollen top: `high` units, reached `wide` units from the edge"""
    objs = shapes(paths, 10, 3, z)
    for d in paths:
        loops = []
        for path in subpaths(d):
            loop, n = [], len(path)
            for i, (a, _, out) in enumerate(path):
                b, into, _ = path[(i + 1) % n]
                c1, c2 = out or a, into or b
                steps = 24 if out or into else max(2, int(math.dist(a, b) / 4))
                for t in (j / steps for j in range(steps)):
                    u = 1 - t
                    loop.append([u ** 3 * a[q] + 3 * u * u * t * c1[q] + 3 * u * t * t * c2[q] + t ** 3 * b[q] for q in (0, 1)])
            loops.append(np.array(loop))
        edge = np.concatenate(loops)
        tree = KDTree(len(edge))
        for i, q in enumerate(edge):
            tree.insert((*q, 0), i)
        tree.balance()
        x0, y0 = edge.min(0)
        nx, ny = ((edge.max(0) - (x0, y0)) / cell).astype(int) + 2
        gx, gy = np.meshgrid(x0 + np.arange(nx) * cell, y0 + np.arange(ny) * cell)
        inside = np.zeros(gx.shape, bool)
        for loop in loops:
            for a, b in zip(loop, np.roll(loop, -1, 0)):
                if a[1] != b[1]:
                    inside ^= ((a[1] > gy) != (b[1] > gy)) & (gx < (b[0] - a[0]) * (gy - a[1]) / (b[1] - a[1]) + a[0])
        verts, index = [], -np.ones(gx.shape, int)
        for j, i in zip(*np.nonzero(inside)):
            index[j, i] = len(verts)
            q = min(1, tree.find((gx[j, i], gy[j, i], 0))[2] / wide)
            verts.append((gx[j, i] * U, -gy[j, i] * U, (12.5 + z + high * math.sqrt(1 - (1 - q) ** 2)) * U))
        a, b, c, e = index[:-1, :-1], index[1:, :-1], index[1:, 1:], index[:-1, 1:]
        ok = (a >= 0) & (b >= 0) & (c >= 0) & (e >= 0)
        mesh = bpy.data.meshes.new("round")
        mesh.from_pydata(verts, [], np.stack([a[ok], b[ok], c[ok], e[ok]], 1).tolist())
        o = bpy.data.objects.new("round", mesh)
        bpy.context.collection.objects.link(o)
        smooth = o.modifiers.new("smooth", "SMOOTH")
        smooth.iterations, smooth.factor = 6, .5
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        o["round"] = True
        objs.append(o)
    return objs


def root(rng, x, y, tx, ty, w, bend, forks):
    """a thorn with smaller thorns on its sides"""
    out = [thorn(x, y, tx, ty, w, bend)]
    n = math.hypot(tx - x, ty - y)
    nx, ny = -(ty - y) / n, (tx - x) / n
    for i in range(forks):
        t = .3 + .5 * (i + rng.random() * .5) / max(1, forks)
        sway = 3 * t * (1 - t) * bend * .98
        px, py = x + (tx - x) * t + nx * sway, y + (ty - y) * t + ny * sway
        way = 1 if (i % 2) else -1
        reach = n * rng.uniform(.2, .32)
        qx, qy = px + nx * way * reach * .75 + (tx - x) / n * reach * .8, py + ny * way * reach * .75 + (ty - y) / n * reach * .8
        if abs(qx) < 488 and abs(qy) < 484 * TALL:
            out.append(thorn(px, py, qx, qy, w * (1 - t) * .85 + 2, -way * reach * .22))
    return out


def spiky(paths, z=0):
    """ridged thorns, each a little higher than the one before"""
    return [o for i, d in enumerate(paths) for o in round_([d], 15, 13, z + i * .35, 2.5)]


def thorns():
    """the same on both sides, grown like roots"""
    up, down = [], []
    rng = random.Random(6)
    for x, tx, ty, w, b, f in ((400, 436, -462, 34, 62, 3), (356, 300, -366, 22, -46, 2), (286, 372, -258, 16, 30, 1), (222, 196, -300, 19, -34, 2),
                               (150, 206, -214, 13, 18, 1), (96, 74, -286, 16, -22, 1), (34, 60, -190, 10, 8, 0)):
        for d in root(rng, x, -30, tx, ty * TALL, w, b * TALL, f):
            up += both(d)
    for x, tx, ty, w, b, f in ((404, 432, 380, 32, -58, 3), (352, 300, 300, 20, 40, 2), (280, 330, 214, 14, -20, 1), (208, 168, 392, 22, 44, 3),
                               (132, 170, 236, 13, -16, 1), (76, 48, 330, 17, 22, 1)):
        for d in root(rng, x, 40, tx, ty * TALL, w, b * TALL, f):
            down += both(d)
    down.append(thorn(0, 40, 0, 488 * TALL, 30))
    down += both(thorn(6, 300 * TALL, 62, 360 * TALL, 9, -10)) + both(thorn(8, 200 * TALL, 78, 250 * TALL, 10, -12))
    up.append(thorn(0, -30, 0, -384 * TALL, 20))
    up += both(thorn(4, -220 * TALL, 46, -284 * TALL, 7, 8))
    up += both(thorn(420, -20, 494, -120, 16, 20))
    down += both(thorn(420, 40, 494, 150, 15, -20))
    return up + down


def crown():
    """thorns of the icon"""
    rng = random.Random(9)
    grown = [d for x, tx, ty, w, b in ((-105, -245, -410, 34, -60), (-60, -84, -430, 26, -16), (40, 90, -430, 24, 16), (105, 265, -380, 30, 60))
             for d in root(rng, x, -180, tx, ty, w, b, 2)]
    grown += [d for x, tx, ty, w, b in ((-105, -240, 405, 32, 60), (-50, -60, 425, 30, 10), (60, 110, 415, 24, -16), (105, 270, 360, 28, -60))
              for d in root(rng, x, 200, tx, ty, w, b, 2)]
    return grown


def drawing():
    """groups of front metal, edge metal and objects"""
    if LAYER == "thorns":
        return [("blood", "blood", spiky(thorns()))]
    if LAYER == "word":
        # Tall at both ends, low in the middle.
        side = lambda f: .82 + .5 * abs(2 * f - 1) ** 1.6
        return [("iron", "crimson", letters("Devilish", 930, 0, 112 if SQUARE else 104, 1.2, stretch=side))]
    if LAYER == "crown":
        return [("blood", "blood", spiky(crown()))]
    # The D as it stands in the logo: taller on its left side.
    side = lambda f: .82 + .5 * abs(.38 * f - 1) ** 1.6
    return [("iron", "crimson", letters("D", 390, 0, 262, 1.02, stretch=side))]


def main():
    reset()
    scene = bpy.context.scene
    for front, edge, objs in drawing():
        ys = [(o.matrix_world @ v.co).y for o in objs for v in o.data.vertices]
        a, b = metal(front, min(ys), max(ys), GLOW), metal(edge, min(ys), max(ys), GLOW)
        for o in objs:
            paint(o, a, b)
            if o.get("round"):
                o.data.polygons.foreach_set("material_index", [0] * len(o.data.polygons))
    data = bpy.data.cameras.new("camera")
    data.type, data.ortho_scale = "ORTHO", 1000 * U
    cam = bpy.data.objects.new("camera", data)
    cam.location = (0, 0, 10)
    bpy.context.collection.objects.link(cam)
    scene.camera = cam

    def light(energy, place, color, size):
        lamp = bpy.data.lights.new("l", "AREA")
        lamp.energy, lamp.color, lamp.size = energy, color, size
        o = bpy.data.objects.new("l", lamp)
        o.location = place
        o.rotation_euler = Vector(place).to_track_quat("Z", "Y").to_euler()
        bpy.context.collection.objects.link(o)

    light(1100, (-2.2, 3, 4), (1, .98, .96), 2.2)
    light(500, (2.4, -2.6, 2.2), (1, .06, .04), 1.8)
    light(260, (2.6, 2.4, 3), (.7, .8, 1), 1.2)
    world = bpy.data.worlds.new("w")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (.05, .045, .05, 1)
    scene.world = world
    r = scene.render
    r.resolution_x, r.resolution_y = WIDTH, WIDTH if SQUARE else WIDTH * 72 // 100
    r.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", 64, True
    r.film_transparent = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Punchy"
    r.image_settings.file_format, r.image_settings.color_mode = "PNG", "RGBA"
    r.filepath = str(OUT)
    bpy.ops.render.render(write_still=True)


main()
