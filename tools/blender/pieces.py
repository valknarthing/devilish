"""Builds what flies around or grows in a Damnation: rubies, stones, flesh and ice, three of each.

Usage: blender -b --factory-startup -P tools/blender/pieces.py -- assets/models/pieces.glb

The game finds them by their number, see `Pieces` in fx.rs: meshes 0-2 are rubies, 3-5 stones,
6-8 flesh and 9-11 ice, and materials 0-3 in the same order. Crystals are 1 m high and stand on the
origin, the others are about 1 m wide around it.
"""
import json
import struct
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Vector, noise

sys.path.insert(0, str(Path(__file__).parent))
import forge
from kit import boulder, build, export, join, textured


def flesh(seed, mat):
    """A torn piece: soft, stretched, with strands."""
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=4, radius=0.5)
    ball = bpy.context.object
    stretch = Vector((1.15, 0.62, 0.72))
    verts = []
    for vertex in ball.data.vertices:
        p = vertex.co.copy()
        soft = noise.fractal(p * 2.6 + Vector((seed, 2 * seed, 0)), 1.0, 2.0, 3)
        strand = max(0.0, noise.noise(p * 5.5 + Vector((0, seed, seed)))) ** 2
        p *= 1 + 0.42 * soft + 1.5 * strand
        verts.append(Vector(a * b for a, b in zip(p, stretch)))
    faces = [tuple(poly.vertices) for poly in ball.data.polygons]
    bpy.data.objects.remove(ball)
    return build("flesh", verts, faces, mat, smooth=True, tile=1.0)


def meat():
    """Dark red with fibres, pale fat and wet spots."""
    size = 512
    large, fine = forge.clouds(size, 1.6, 7), forge.clouds(size, 0.9, 8)
    fibre = forge.clouds(size, 1.1, 9, (1, 0.12))
    fat = forge.step(0.68, 0.85, 0.7 * large + 0.3 * fine)
    colour = forge.mix(np.zeros((size, size, 3)) + (0.34, 0.025, 0.03), np.zeros((size, size, 3)) + (0.52, 0.08, 0.07), fibre)
    colour = forge.mix(colour, np.zeros((size, size, 3)) + (0.66, 0.42, 0.3), fat * 0.6)
    return forge.surface("Flesh", colour * (0.6 + 0.5 * fine[..., None]), 0.6 * fibre + 0.5 * large, 0.16 + 0.3 * fat + 0.12 * fine, 0.0, 2.2)


out = sys.argv[-1]
ruby = forge.gemstone("Ruby", (0.42, 0.01, 0.03), (1.0, 0.015, 0.05), 1.1)
stone = textured("Stone", "volcanic_rock_tiles", (0.42, 0.36, 0.35), 0.9)
ice = forge.gemstone("Ice", (0.2, 0.42, 0.6), (0.10, 0.36, 0.66), 0.75, 13, 0.06)
red = meat()
objects = []
for i in range(3):
    objects.append(forge.crystal(f"p{i:02}_ruby", 1.0, 0.064, ruby, 7 + i % 2, 0.06))
for i in range(3):
    objects.append(boulder(f"p{i + 3:02}_stone", (0.52, 0.42, 0.4), stone, detail=3, seed=i * 3.1 + 2))
for i in range(3):
    objects.append(flesh(i * 4.7 + 1, red))
    objects[-1].name = f"p{i + 6:02}_flesh"
for i in range(3):
    objects.append(forge.crystal(f"p{i + 9:02}_ice", 1.0, 0.075, ice, 6 + i % 2, 0.06))
for node in stone.node_tree.nodes:
    if node.type == "TEX_IMAGE":
        node.image.scale(512, 512)
export(out)
data = Path(out).read_bytes()
size = struct.unpack("<I", data[12:16])[0]
scene = json.loads(data[20:20 + size])
assert [m["name"] for m in scene["materials"]] == ["Ruby", "Stone", "Flesh", "Ice"], [m["name"] for m in scene["materials"]]
assert [m["name"][:3] for m in scene["meshes"]] == [f"p{i:02}" for i in range(12)], [m["name"] for m in scene["meshes"]]
