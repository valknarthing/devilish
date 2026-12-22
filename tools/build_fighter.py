#!/usr/bin/env python3
"""Builds the runtime model of a fighter from raw Meshy downloads.

    python3 tools/build_fighter.py art/fighters/lucifer.json assets/models/lucifer.glb

Needs numpy, scipy and Pillow. The recipe (JSON) names the rigged body, the clips and the attachments:

- Clips made for another rig are retargeted. Rotations are transferred in world space, after
  turning the limbs of the rest pose into the rest pose of the source rig.
- Horizontal drift is removed from clips, because the simulation moves the fighter.
- Open hands are bent into fists, because the rig has no finger bones.
- Attachments become children of bones. They can be mirrored. With `joints` they get a chain of
  bones of their own and can bend, like a tail.
- Textures are painted, get relief and are stored as JPEG, see tools/paint.py.
- Loose cloth and hair get strands of bones that the game swings (`cloth`), see tools/cloth.py.
- Uneven eyes are replaced with round ones (`eyes`).
- With `mouth`, the head gets shapes for expressions, see tools/face.py.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

import cloth
import face as faces
from paint import ember, eye, lid, paint

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "art" / "raw"
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
LIMBS = [("Arm", "ForeArm"), ("ForeArm", "Hand"), ("UpLeg", "Leg"), ("Leg", "Foot")]


class Glb:
    """A binary glTF file, read only."""

    def __init__(self, path):
        data = Path(path).read_bytes()
        size = struct.unpack("<I", data[12:16])[0]
        self.json = json.loads(data[20 : 20 + size])
        self.bin = data[28 + size :]

    def view(self, index):
        view = self.json["bufferViews"][index]
        start = view.get("byteOffset", 0)
        return self.bin[start : start + view["byteLength"]]

    def array(self, index):
        acc = self.json["accessors"][index]
        view = self.json["bufferViews"][acc["bufferView"]]
        width, dtype = WIDTH[acc["type"]], np.dtype(TYPES[acc["componentType"]])
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        stride = view.get("byteStride", 0) or width * dtype.itemsize
        shape = (acc["count"], width)
        return np.ndarray(shape, dtype, self.bin, start, (stride, dtype.itemsize)).copy()


class Writer:
    """Collects the parts of a new file."""

    def __init__(self):
        self.json = {
            "asset": {"version": "2.0", "generator": "devilish build_fighter"},
            "scene": 0, "nodes": [], "meshes": [], "materials": [], "textures": [], "images": [],
            "samplers": [{"magFilter": 9729, "minFilter": 9987}],
            "accessors": [], "bufferViews": [], "animations": [],
        }
        self.bin = bytearray()

    def view(self, data):
        self.bin += b"\0" * (-len(self.bin) % 4)
        self.json["bufferViews"].append(
            {"buffer": 0, "byteOffset": len(self.bin), "byteLength": len(data)})
        self.bin += data
        return len(self.json["bufferViews"]) - 1

    def array(self, array, limits=False):
        array = np.ascontiguousarray(array)
        code = next(c for c, t in TYPES.items() if np.dtype(t) == array.dtype)
        kind = next(k for k, w in WIDTH.items() if w == array.shape[1])
        acc = {"bufferView": self.view(array.tobytes()), "componentType": code,
               "count": len(array), "type": kind}
        if limits:
            acc["min"], acc["max"] = array.min(0).tolist(), array.max(0).tolist()
        self.json["accessors"].append(acc)
        return len(self.json["accessors"]) - 1

    def texture(self, data):
        """Stores a JPEG file and returns the number of its texture."""
        self.json["images"].append({"bufferView": self.view(data), "mimeType": "image/jpeg"})
        self.json["textures"].append({"source": len(self.json["images"]) - 1, "sampler": 0})
        return len(self.json["textures"]) - 1

    def material(self, name, files):
        """Adds a material: relief, colours, surface, kinds of material and glow. The kinds take the
        place of the occlusion: red means the same there, the game reads green and blue as well."""
        relief, colours, surface, kinds, glow = (*files, *[None] * (5 - len(files)))
        material = {"name": name, "doubleSided": True, "pbrMetallicRoughness": {
            "baseColorTexture": {"index": self.texture(colours)},
            "metallicRoughnessTexture": {"index": self.texture(surface)}}}
        if relief:
            material["normalTexture"] = {"index": self.texture(relief)}
        if kinds:
            material["occlusionTexture"] = {"index": self.texture(kinds)}
        if glow:
            material["emissiveTexture"] = {"index": self.texture(glow)}
            material["emissiveFactor"] = [0.4, 0.4, 0.4]
        self.json["materials"].append(material)
        return len(self.json["materials"]) - 1

    def save(self, path):
        self.json = {k: v for k, v in self.json.items() if v != []}
        self.bin += b"\0" * (-len(self.bin) % 4)
        self.json["buffers"] = [{"byteLength": len(self.bin)}]
        text = json.dumps(self.json, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        total = 28 + len(text) + len(self.bin)
        Path(path).write_bytes(
            struct.pack("<4sIII4s", b"glTF", 2, total, len(text), b"JSON") + text
            + struct.pack("<I4s", len(self.bin), b"BIN\0") + self.bin)


def matrices(q):
    x, y, z, w = np.moveaxis(np.asarray(q, float), -1, 0)
    rows = [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w),
            2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w),
            2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]
    return np.stack(rows, -1).reshape(np.shape(q)[:-1] + (3, 3))


def quaternions(m):
    """Rotation matrices (n, 3, 3) to quaternions without sign flips between frames."""
    out = np.empty((len(m), 4))
    for i, r in enumerate(m):
        k = np.array([
            [r[0, 0] - r[1, 1] - r[2, 2], 0, 0, 0],
            [r[0, 1] + r[1, 0], r[1, 1] - r[0, 0] - r[2, 2], 0, 0],
            [r[0, 2] + r[2, 0], r[1, 2] + r[2, 1], r[2, 2] - r[0, 0] - r[1, 1], 0],
            [r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1], np.trace(r)]]) / 3
        q = np.linalg.eigh(k)[1][:, -1]
        out[i] = -q if i and q @ out[i - 1] < 0 else q
    return out


def arc(a, b):
    """Shortest rotation from direction a to direction b."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v = np.cross(a, b)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + a @ b)


class Skeleton:
    """Bones below the hips with their rest pose, in centimetres."""

    def __init__(self, glb):
        nodes = glb.json["nodes"]
        self.parent, self.rot, self.pos = {}, {}, {}

        def walk(index, parent):
            node = nodes[index]
            name = node["name"]
            self.parent[name] = parent
            self.rot[name] = matrices(node.get("rotation", [0, 0, 0, 1]))
            self.pos[name] = np.array(node.get("translation", [0, 0, 0]), float)
            for child in node.get("children", []):
                walk(child, name)

        walk(next(i for i, n in enumerate(nodes) if n.get("name") == "Hips"), None)
        self.world, self.place = self.pose({}, self.pos["Hips"][None])

    def pose(self, rotations, hips):
        """World rotations and positions for local rotations per frame."""
        world, place = {}, {}
        for name, parent in self.parent.items():
            local = rotations.get(name, np.broadcast_to(self.rot[name], (len(hips), 3, 3)))
            if parent is None:
                world[name], place[name] = local, hips
            else:
                world[name] = world[parent] @ local
                place[name] = place[parent] + world[parent] @ self.pos[name]
        return world, place


def retarget(source, target, rotations, hips):
    """Transfers a clip from one skeleton to another."""
    align = {name: np.eye(3) for name in target.parent}
    for side in ("Left", "Right"):
        for bone, child in LIMBS:
            bone, child = side + bone, side + child
            align[bone] = arc(target.place[child][0] - target.place[bone][0],
                              source.place[child][0] - source.place[bone][0])
        align[side + "Hand"] = align[side + "ForeArm"]
    moved, _ = source.pose(rotations, hips)
    world = {n: moved[n] @ source.world[n][0].T @ align[n] @ target.world[n][0]
             for n in target.parent}
    local = {n: world[n] if p is None else np.swapaxes(world[p], -1, -2) @ world[n]
             for n, p in target.parent.items()}
    return local, hips * target.pos["Hips"][1] / source.pos["Hips"][1]


def read_clip(glb, number):
    animation = glb.json["animations"][number]
    rotations, hips, times = {}, None, None
    for channel in animation["channels"]:
        name = glb.json["nodes"][channel["target"]["node"]].get("name")
        sampler = animation["samplers"][channel["sampler"]]
        values = glb.array(sampler["output"])
        if channel["target"]["path"] == "rotation":
            rotations[name] = values
        elif name == "Hips" and channel["target"]["path"] == "translation":
            hips, times = values.astype(float), glb.array(sampler["input"])[:, 0]
    count = len(times)
    # Constant channels may hold fewer keys.
    full = {n: matrices(v if len(v) == count else np.repeat(v[:1], count, 0))
            for n, v in rotations.items()}
    return times, full, hips


def fist(points, normals, weights, side, skeleton, grip):
    """Bends the fingers around a bar of radius `grip` (cm). Returns the centre and axis of it."""
    wrist = skeleton.place[side + "Hand"][0]
    along = wrist - skeleton.place[side + "ForeArm"][0]
    along /= np.linalg.norm(along)
    hand = weights > 0.5
    local = points[hand] - wrist
    reach = local @ along
    length = np.percentile(reach, 99.5)
    knuckles = length * 0.47
    fingers = local[reach > knuckles]
    flat = fingers - np.outer(fingers @ along, along)
    flat = flat - flat.mean(0)
    # The fingers lie next to each other along the axis of the bar.
    axis = np.linalg.svd(flat, full_matrices=False)[2][0]
    down = np.cross(axis, along)
    inward = np.array([-np.sign(wrist[0]), -2.0, 0.0])
    if down @ inward < 0:
        axis, down = -axis, -down
    level = np.median(fingers @ down)
    radius = grip + np.percentile(fingers @ down, 90) - level
    centre = wrist + along * knuckles + down * (level + radius)
    everything = points - wrist
    s = everything @ along - knuckles
    move = hand & (s > 0)
    angle = np.minimum(s[move] / radius, 3.6)
    depth = radius - (everything[move] @ down - level)
    side_part = np.outer((points[move] - centre) @ axis, axis)
    sin, cos = np.sin(angle)[:, None], np.cos(angle)[:, None]
    points[move] = centre + side_part + depth[:, None] * (sin * along - cos * down)
    n = normals[move]
    na, nd, nx = (n @ along)[:, None], (n @ down)[:, None], np.outer(n @ axis, axis)
    normals[move] = nx + na * (cos * along + sin * down) + nd * (-sin * along + cos * down)
    return centre, axis


def smooth(points, normals, area):
    """Presses unwanted geometry at the back of the head onto an ellipsoid, all in cm."""
    centre, radii = np.array(area["centre"], float), np.array(area["radii"], float)
    local = (points - centre) / radii
    flat = (local[:, :2] ** 2).sum(1)
    low, high = area["y"]
    chosen = ((flat < 0.98) & (local[:, 2] < 0) & (np.abs(points[:, 0] - centre[0]) < area["x"])
              & (points[:, 1] > low) & (points[:, 1] < high))
    surface = -np.sqrt(1 - flat[chosen])
    # Only what sticks out moves, and everything there gets the normal of the skull.
    points[chosen, 2] = np.maximum(points[chosen, 2], centre[2] + surface * radii[2])
    direction = np.column_stack([local[chosen, :2], surface]) / radii
    normals[chosen] = direction / np.linalg.norm(direction, axis=1)[:, None]


def cut(points, triangles, inside):
    """Splits triangles into two sets and returns the edges where they meet, seen from the first."""
    _, weld = np.unique(np.round(points, 3), axis=0, return_inverse=True)
    weld = weld.reshape(-1)
    edges = {}
    for side in (0, 1):
        for a, b, c in triangles[inside == bool(side)]:
            for u, v in ((a, b), (b, c), (c, a)):
                key = (min(weld[u], weld[v]), max(weld[u], weld[v]))
                edges.setdefault(key, ([], []))[side].append((u, v))
    return [found[1][0] for found in edges.values() if found[0] and found[1]]


def cap(points, edges, outward):
    """A shallow cone that closes a wound. Returns points, normals and triangles."""
    ring = np.array([points[i] for edge in edges for i in edge])
    middle = ring.mean(0) + outward * 0.8
    corners = np.concatenate([np.stack([points[u], points[v], middle]) for u, v in edges])
    faces = np.arange(len(corners)).reshape(-1, 3)
    for face in faces:
        a, b, c = corners[face]
        if np.cross(b - a, c - a) @ outward < 0:
            face[:] = face[::-1]
    return corners, np.tile(outward, (len(corners), 1)), faces


def add_mesh(out, source, material, points, normals, mirror=False, skin=None, indices=None):
    """`skin` are the joints and weights of all vertices."""
    primitive = source.json["meshes"][0]["primitives"][0]
    if indices is None:
        indices = source.array(primitive["indices"])
    indices = indices.reshape(-1, 1).astype("<u4")
    if mirror:
        points, normals = points * [-1, 1, 1], normals * [-1, 1, 1]
        indices = indices.reshape(-1, 3)[:, ::-1].reshape(-1, 1)
    attributes = {
        "POSITION": out.array(points.astype("<f4"), True),
        "NORMAL": out.array(normals.astype("<f4")),
        "TEXCOORD_0": out.array(source.array(primitive["attributes"]["TEXCOORD_0"])),
    }
    if skin:
        attributes["JOINTS_0"], attributes["WEIGHTS_0"] = map(out.array, skin)
    out.json["meshes"].append({"primitives": [
        {"attributes": attributes, "indices": out.array(indices), "material": material}]})
    return len(out.json["meshes"]) - 1


def add_chain(out, nodes, index_of, skeleton, armature, part, source, material, points, normals):
    """Hangs a bendable part on a bone. It runs down from its origin through `joints` bones."""
    count, spot = part["joints"], part["spots"][0]
    length = -points[:, 1].min() / count
    # Every vertex follows the two nearest bones.
    along = np.clip(-points[:, 1] / length - 0.5, 0, count - 1)
    first = np.minimum(along.astype(int), count - 2)
    share = along - first
    joints, weights = np.zeros((len(points), 4), "u1"), np.zeros((len(points), 4), "<f4")
    joints[:, 0], joints[:, 1] = first, first + 1
    weights[:, 0], weights[:, 1] = 1 - share, share
    mesh = add_mesh(out, source, material, points, normals)
    attributes = out.json["meshes"][mesh]["primitives"][0]["attributes"]
    attributes["JOINTS_0"], attributes["WEIGHTS_0"] = out.array(joints), out.array(weights)
    world = skeleton.world[spot["bone"]][0]
    turn = matrices(np.array(spot.get("turn", [0, 0, 0, 1]), float))
    parent, chain = nodes[index_of[spot["bone"]]], []
    for i in range(count):
        nodes.append({"name": f"{spot['name']}{i}", "translation": [0, -length, 0]})
        if i == 0:
            nodes[-1].update(translation=(world.T @ np.array(spot["offset"], float)).tolist(),
                             rotation=quaternions((world.T @ turn)[None])[0].tolist())
        parent.setdefault("children", []).append(len(nodes) - 1)
        parent = nodes[-1]
        chain.append(len(nodes) - 1)
    binds = np.tile(np.eye(4), (count, 1, 1))
    binds[:, 3, 1] = np.arange(count) * length  # glTF stores columns
    out.json["skins"].append({"joints": chain,
                              "inverseBindMatrices": out.array(binds.reshape(-1, 16).astype("<f4"))})
    nodes.append({"name": spot["name"], "mesh": mesh, "skin": len(out.json["skins"]) - 1})
    armature.setdefault("children", []).append(len(nodes) - 1)


def add_cloth(out, body, nodes, index_of, skeleton, skin, points, triangles, joints, weights, recipe):
    """Bones for loose cloth, see tools/cloth.py. Returns joints and weights with them."""
    joints, weights, strands, _ = cloth.hang(
        points / 100, triangles, joints, weights, recipe, len(skin["joints"]), skeleton.place["Hips"][0] / 100)
    binds = body.array(body.json["skins"][0]["inverseBindMatrices"]).reshape(-1, 4, 4)
    more = []
    for number, (bone, line) in enumerate(strands):
        parent, world = nodes[index_of[bone]], skeleton.world[bone][0]
        bind = binds[skin["joints"].index(index_of[bone])]
        # The last place has no bone, but the game wants to know where the hem is.
        for step, place in enumerate(line * 100):
            local = world.T @ (place - skeleton.place[bone][0])
            nodes.append({"name": f"Cloth{number}_{step}", "translation": local.tolist()})
            parent.setdefault("children", []).append(len(nodes) - 1)
            if step < cloth.BONES:
                skin["joints"].append(len(nodes) - 1)
                away = np.eye(4)
                away[3, :3] = -local  # glTF stores columns
                more.append(bind @ away)
    skin["inverseBindMatrices"] = out.array(np.vstack([binds, more]).reshape(-1, 16).astype("<f4"))
    return joints, weights


def painted(layers, source, points, weights, size):
    """The textures of a mesh in new colours, see tools/paint.py."""
    primitive = source.json["meshes"][0]["primitives"][0]
    uv = source.array(primitive["attributes"]["TEXCOORD_0"]).astype(float)
    triangles = source.array(primitive["indices"]).reshape(-1, 3)
    material = source.json["materials"][primitive["material"]]
    pbr = material["pbrMetallicRoughness"]
    files = []
    for slot in (material["normalTexture"], pbr["baseColorTexture"], pbr["metallicRoughnessTexture"]):
        image = source.json["images"][source.json["textures"][slot["index"]]["source"]]
        files.append(source.view(image["bufferView"]))
    return paint(layers, files, size, uv, triangles, points, weights)


def depth_at(points, triangles, x, y):
    """The foremost surface at a place of the face."""
    corners = points[triangles]
    a, b, c = corners[:, 0], corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]
    px, py = x - a[:, 0], y - a[:, 1]
    area = b[:, 0] * c[:, 1] - b[:, 1] * c[:, 0]
    area = np.where(np.abs(area) < 1e-9, np.inf, area)
    v, w = (px * c[:, 1] - py * c[:, 0]) / area, (b[:, 0] * py - b[:, 1] * px) / area
    hit = (v >= 0) & (w >= 0) & (v + w <= 1) & np.isfinite(area)
    return (a[:, 2] + v * b[:, 2] + w * c[:, 2])[hit].max()


def eyeballs(points, triangles, eyes):
    """Round eyes for the uneven ones of the model, which are pushed back. Works in centimetres."""
    radius = eyes["radius"] / 10
    wide, high = (side / 10 for side in eyes.get("open", [14, 7]))
    rings, spokes = 12, 28
    angle = np.linspace(0, np.pi / 2, rings + 1)[:, None]
    turn = np.linspace(0, 2 * np.pi, spokes, endpoint=False)[None]
    ball = np.stack([np.sin(angle) * np.cos(turn), np.sin(angle) * np.sin(turn),
                     np.cos(angle) * np.ones_like(turn)], -1).reshape(-1, 3)
    faces = []
    for i in range(rings):
        for k in range(spokes):
            a, b = i * spokes + k, i * spokes + (k + 1) % spokes
            faces += [[a, a + spokes, b + spokes], [a, b + spokes, b]]
    parts = []
    for x, y in eyes["at"]:
        x, y = x * 100, y * 100
        near = [depth_at(points, triangles, x + dx, y + dy) for dx in (-0.4, 0, 0.4) for dy in (-0.2, 0.2)]
        front = np.median(near) + eyes.get("forward", 1.0) / 10
        middle = np.array([x, y, front - radius])
        parts.append(ball * radius + middle)
        flat = np.hypot((points[:, 0] - x) / wide, (points[:, 1] - y) / high)
        height = np.sqrt(np.clip(radius ** 2 - (points[:, 0] - x) ** 2 - (points[:, 1] - y) ** 2, 0, None))
        level = points[:, 2] - (middle[2] + height)
        points[(flat < 1) & (np.abs(level) < 0.45), 2] -= 0.7
    shape = np.vstack(parts)
    index = np.vstack([np.array(faces) + n * len(ball) for n in range(len(parts))])
    uv = np.vstack([ball[:, :2] * [0.5, -0.5] + 0.5] * len(parts))
    return shape, np.vstack([ball] * len(parts)), uv, index


def build(recipe_path, target):
    recipe = json.loads(Path(recipe_path).read_text())
    size = recipe.get("texture_size", 4096)
    body = Glb(RAW / recipe["body"])
    skeleton = Skeleton(body)
    out = Writer()
    nodes = out.json["nodes"] = json.loads(json.dumps(body.json["nodes"]))
    out.json["scenes"] = body.json["scenes"]
    out.json["skins"] = json.loads(json.dumps(body.json["skins"]))
    skin = out.json["skins"][0]
    skin["inverseBindMatrices"] = out.array(body.array(skin["inverseBindMatrices"]))
    index_of = {node.get("name"): i for i, node in enumerate(nodes)}

    primitive = body.json["meshes"][0]["primitives"][0]
    attributes = primitive["attributes"]
    points, normals = (body.array(attributes[a]).astype(float) for a in ("POSITION", "NORMAL"))
    joints, weights = body.array(attributes["JOINTS_0"]), body.array(attributes["WEIGHTS_0"])
    # Vertices may be stored in metres or centimetres. Work in centimetres like the bones.
    unit = 100.0 if np.ptp(points[:, 1]) < 10 else 1.0
    points *= unit
    if "smooth" in recipe:
        smooth(points, normals, recipe["smooth"])
    grips = {}
    for side, grip in recipe.get("fists", {}).items():
        bone = skin["joints"].index(index_of[side + "Hand"])
        grips[side] = fist(points, normals, (weights * (joints == bone)).sum(1), side, skeleton, grip)
    mesh_node = next(n for n in nodes if "mesh" in n)
    names = [nodes[joint].get("name") for joint in skin["joints"]]
    shares = {name: (weights * (joints == i)).sum(1) for i, name in enumerate(names)}
    pictures = painted(recipe["paint"], body, points / 100, shares, size)
    surface = out.material("Body", pictures)
    triangles = body.array(primitive["indices"]).reshape(-1, 3)
    eyes = eyeballs(points, triangles, recipe["eyes"]) if "eyes" in recipe else None
    head_bones = [skin["joints"].index(index_of[b]) for b in ("Head", "head_end", "headfront")]
    on_head = (weights * np.isin(joints, head_bones)).sum(1) > 0.5
    inside = on_head[triangles].sum(1) >= 2
    follow = (joints, weights)
    if "cloth" in recipe:
        follow = add_cloth(out, body, nodes, index_of, skeleton, skin, points, triangles, joints, weights,
                           recipe["cloth"])
    mesh_node["mesh"] = add_mesh(out, body, surface, points / unit, normals, skin=follow,
                                 indices=triangles[~inside])
    armature = next(n for n in nodes if index_of["char1"] in n.get("children", []))
    out.json["materials"].append({"name": "Flesh", "doubleSided": True, "pbrMetallicRoughness": {
        "baseColorFactor": [0.16, 0.004, 0.006, 1], "metallicFactor": 0, "roughnessFactor": 0.25}})
    flesh = len(out.json["materials"]) - 1
    wound = cut(points, triangles, inside)
    if eyes:
        tone, shine = recipe["eyes"]["iris"], recipe["eyes"].get("glow", 0.5)
        colours, glow, wet = ember(tone) if recipe["eyes"].get("ember") else eye(tone, shine)
        # The colour of the lids takes the place of the kinds. The game closes them, see fighter.wesl.
        uv = body.array(primitive["attributes"]["TEXCOORD_0"])
        lids = None if recipe["eyes"].get("ember") else lid(pictures[1], points / 100, uv, recipe["eyes"])
        gaze = out.material("Eyes", [None, colours, wet, lids, glow])
    head = skeleton.place["Head"][0]
    up = np.array([0, 1.0, 0])

    def add_cap(outward, offset, bone):
        """Closes the wound. With a bone it moves with the skeleton, else it is rigid."""
        p, n, f = cap(points, wound, outward)
        attributes = {"POSITION": out.array(((p - offset) / (unit if bone else 1)).astype("<f4"), True),
                      "NORMAL": out.array(n.astype("<f4"))}
        if bone:
            number = skin["joints"].index(index_of[bone])
            attributes["JOINTS_0"] = out.array(np.tile([number, 0, 0, 0], (len(p), 1)).astype("u1"))
            attributes["WEIGHTS_0"] = out.array(np.tile([1, 0, 0, 0], (len(p), 1)).astype("<f4"))
        return {"attributes": attributes, "indices": out.array(f.reshape(-1, 1).astype("<u4")),
                "material": flesh}

    def add_eyes(offset, scale, bone):
        """The eyes, moving with the skeleton or rigid, like the caps."""
        p, n, uv, f = eyes
        attributes = {"POSITION": out.array(((p - offset) / scale).astype("<f4"), True),
                      "NORMAL": out.array(n.astype("<f4")), "TEXCOORD_0": out.array(uv.astype("<f4"))}
        if bone:
            number = skin["joints"].index(index_of[bone])
            attributes["JOINTS_0"] = out.array(np.tile([number, 0, 0, 0], (len(p), 1)).astype("u1"))
            attributes["WEIGHTS_0"] = out.array(np.tile([1, 0, 0, 0], (len(p), 1)).astype("<f4"))
        return {"attributes": attributes, "indices": out.array(f.reshape(-1, 1).astype("<u4")),
                "material": gaze}

    def add_node(name, mesh, parent, **extra):
        nodes.append({"name": name, **({} if mesh is None else {"mesh": mesh}), **extra})
        parent.setdefault("children", []).append(len(nodes) - 1)

    # The head has only its own vertices, so that its shapes stay small.
    head_triangles = triangles[inside]
    used = np.unique(head_triangles)
    number = np.full(len(points), -1)
    number[used] = np.arange(len(used))
    head_indices = number[head_triangles]
    uv = body.array(primitive["attributes"]["TEXCOORD_0"])
    shapes = None
    if "mouth" in recipe:
        offsets = faces.shapes(points, normals, used, recipe)
        turns = faces.normal_offsets(points[used], head_indices, offsets)
        shapes = list(zip(offsets, turns))

    def add_head(offset, scale, skin):
        """The skin of the head, with its shapes."""
        attributes = {"POSITION": out.array(((points[used] - offset) / scale).astype("<f4"), True),
                      "NORMAL": out.array(normals[used].astype("<f4")),
                      "TEXCOORD_0": out.array(uv[used])}
        if skin:
            attributes["JOINTS_0"], attributes["WEIGHTS_0"] = (out.array(a[used]) for a in follow)
        head = {"attributes": attributes, "material": surface,
                "indices": out.array(head_indices.reshape(-1, 1).astype("<u4"))}
        if shapes:
            head["targets"] = [{"POSITION": out.array((move / scale).astype("<f4"), True),
                                "NORMAL": out.array(turn.astype("<f4"))} for move, turn in shapes]
        out.json["meshes"].append({"primitives": [head]})
        mesh = len(out.json["meshes"]) - 1
        if shapes:
            out.json["meshes"][mesh]["weights"] = [0.0] * len(shapes)
            out.json["meshes"][mesh]["extras"] = {"targetNames": faces.NAMES}
        return mesh

    def still(primitive):
        """Parts of the head that keep their shape: eyes and caps get empty shapes."""
        if shapes:
            count = out.json["accessors"][primitive["attributes"]["POSITION"]]["count"]
            zero = out.array(np.zeros((count, 3), "<f4"), True)
            primitive["targets"] = [{"POSITION": zero, "NORMAL": zero} for _ in shapes]
        return primitive

    # The head on the shoulders, the stump below it, and a loose head that is hidden at first.
    face = add_head(np.zeros(3), unit, True)
    if eyes:
        out.json["meshes"][face]["primitives"].append(still(add_eyes(np.zeros(3), unit, "Head")))
    add_node("Head_on", face, armature, skin=0)
    out.json["meshes"].append({"primitives": [add_cap(up, np.zeros(3), "neck")]})
    add_node("Stump", len(out.json["meshes"]) - 1, armature, skin=0)
    middle = points[used].mean(0)
    loose = add_head(middle, 1, False)
    out.json["meshes"][loose]["primitives"].append(still(add_cap(-up, middle, None)))
    if eyes:
        out.json["meshes"][loose]["primitives"].append(still(add_eyes(middle, 1, None)))
    world = skeleton.world["Head"][0]
    add_node("Head_loose", loose, nodes[index_of["Head"]],
             translation=(world.T @ (middle - head)).tolist(),
             rotation=quaternions(world.T[None])[0].tolist())
    if "mouth" in recipe:
        # Between the eyes and the mouth: where a close-up of the face looks.
        (mx, my), level = recipe["mouth"]["at"], recipe["eyes"]["at"][0][1]
        sight = np.array([mx * 100, (my + level) * 50, middle[2]])
        add_node("Face", None, nodes[index_of["Head"]], translation=(world.T @ (sight - head)).tolist())

    for part in recipe.get("attachments", []):
        source = Glb(RAW / part["file"])
        attributes = source.json["meshes"][0]["primitives"][0]["attributes"]
        points, normals = (source.array(attributes[a]).astype(float) for a in ("POSITION", "NORMAL"))
        low = points.min(0)
        material = out.material(Path(part["file"]).stem.title(), painted(
            part.get("paint", []), source, (points - low) / np.ptp(points, axis=0), {},
            part.get("texture_size", 2048)))
        points -= part["origin"]
        points *= 100.0 * part["height"] / np.ptp(points[:, 1])
        if "joints" in part:
            add_chain(out, nodes, index_of, skeleton, armature, part, source, material, points, normals)
            continue
        for spot in part["spots"]:
            mesh = add_mesh(out, source, material, points, normals, spot.get("mirror", False))
            bone = spot["bone"]
            if "grip" in spot:
                place, axis = grips[spot["grip"]]
                # Meshes point up. The weapon leaves the fist on the side of the thumb.
                axis = axis if axis[2] > 0 else -axis
                roll = np.radians(spot.get("roll", 0)) / 2
                turn = arc(np.array([0, 1.0, 0]), axis) @ matrices([0, np.sin(roll), 0, np.cos(roll)])
            else:
                # Offset from the bone and turn in the rest pose of the body.
                place = skeleton.place[bone][0] + np.array(spot["offset"], float)
                turn = matrices(spot.get("turn", [0, 0, 0, 1]))
            world = skeleton.world[bone][0]
            nodes.append({
                "name": spot["name"], "mesh": mesh,
                "translation": (world.T @ (place - skeleton.place[bone][0])).tolist(),
                "rotation": quaternions((world.T @ turn)[None])[0].tolist()})
            nodes[index_of[bone]].setdefault("children", []).append(len(nodes) - 1)

    files = {}
    clips = recipe["clips"]
    if isinstance(clips, str):
        # A library next to the recipe, shared by all fighters.
        clips = json.loads((Path(recipe_path).parent / clips).read_text())
    for name, clip in clips.items():
        for path in (clip["file"], clip["rig"]):
            if path not in files:
                files[path] = Glb(RAW / path)
        times, rotations, hips = read_clip(files[clip["file"]], clip.get("index", 0))
        if clip["rig"] != recipe["body"]:
            rotations, hips = retarget(Skeleton(files[clip["rig"]]), skeleton, rotations, hips)
        keep = (times >= clip.get("from", 0) - 1e-4) & (times <= clip.get("to", 1e9) + 1e-4)
        times, hips = times[keep] - times[keep][0], hips[keep]
        for axis in (0, 2):
            drift = np.linspace(0, hips[-1, axis] - hips[0, axis], len(hips))
            sway = hips[:, axis] - hips[0, axis] - drift
            hips[:, axis] = skeleton.pos["Hips"][axis] + sway * clip.get("sway", 1.0)
        if clip.get("grounded"):
            hips[:, 1] = np.minimum(hips[:, 1], skeleton.pos["Hips"][1])
        stamp = out.array(times[:, None].astype("<f4"), True)
        channels, samplers = [], []

        def channel(bone, path, values):
            samplers.append({"input": stamp, "output": out.array(values.astype("<f4"))})
            channels.append({"sampler": len(samplers) - 1,
                             "target": {"node": index_of[bone], "path": path}})

        channel("Hips", "translation", hips)
        for bone, values in rotations.items():
            if bone in skeleton.parent:
                channel(bone, "rotation", quaternions(values[keep]))
        out.json["animations"].append({"name": name, "channels": channels, "samplers": samplers})
        print(f"  {name:10} {times[-1]:.2f} s")
    out.save(target)
    print(f"{target}: {Path(target).stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    build(sys.argv[1], sys.argv[2])
