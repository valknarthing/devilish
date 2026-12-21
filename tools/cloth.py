"""Finds the loose cloth of a fighter and hangs it on strands of bones.

Cloth is thin: closely behind its surface lies another one that looks the other way. Legs are not.
Every strand has three bones below the belt. The game moves them, see `crates/devilish_game/src/cloth.rs`.

A recipe says `"cloth": {"top": 0.98, "strands": [0, 60, -60, 180]}`: the height of the belt in metres and
the directions of the strands in degrees, 0 in front, 90 on the left side of the body. Optional:

    add, leave     boxes [x0, x1, y0, y1, z0, z1] that are cloth or not, whatever the surface says
    deep (0.06)    how far below the belt it moves freely, in metres
    hair           {"bone": "Head", "box": [...], "from": [x, y, z], "to": [x, y, z]}: one more strand
"""

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

BONES = 3


def weld(points, triangles):
    """The same surface without seams, and the number of the welded point for every vertex."""
    key = np.unique(np.round(points * 20000).astype(int), axis=0, return_inverse=True)[1].ravel()
    whole = np.zeros((key.max() + 1, 3))
    whole[key] = points
    return whole, key[triangles], key


def thickness(points, faces, reach=0.045):
    """Distance to the surface behind every point, up to `reach` metres."""
    a, b, c = (points[faces[:, k]] for k in range(3))
    normal = np.cross(b - a, c - a)
    area = np.linalg.norm(normal, axis=1) / 2
    normal /= np.maximum(2 * area[:, None], 1e-12)
    out = np.zeros_like(points)
    for k in range(3):
        np.add.at(out, faces[:, k], normal * area[:, None])
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    dice = np.random.default_rng(1)
    face = np.repeat(np.arange(len(faces)), np.maximum(2, (area / 3e-5).astype(int)))
    u, v = dice.random((2, len(face)))
    over = u + v > 1
    u[over], v[over] = 1 - u[over], 1 - v[over]
    spots = a[face] + u[:, None] * (b - a)[face] + v[:, None] * (c - a)[face]
    result = np.full(len(points), np.inf)
    for i, near in enumerate(cKDTree(spots).query_ball_point(points, reach)):
        way = spots[near] - points[i]
        depth = -(way @ out[i])
        aside = np.linalg.norm(way + depth[:, None] * out[i], axis=1)
        behind = (normal[face[near]] @ out[i] < -0.3) & (depth > 5e-4) & (aside < 0.35 * depth + 0.006)
        if behind.any():
            result[i] = depth[behind].min()
    return result


def boxed(points, box):
    low, high = np.array(box[::2]), np.array(box[1::2])
    return ((points >= low) & (points <= high)).all(1)


def ramp(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)


def find(points, faces, recipe, hips):
    """Share of cloth for every welded point."""
    top = recipe["top"]
    loose = (thickness(points, faces) < 0.045) & (points[:, 1] < top)
    # Only what hangs from the belt: no knee plates and no boots.
    edges = np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    kept = edges[loose[edges].all(1)]
    _, part = connected_components(coo_matrix((np.ones(len(kept)), kept.T), shape=(len(points),) * 2))
    size, height = np.bincount(part), np.full(part.max() + 1, -np.inf)
    np.maximum.at(height, part, points[:, 1])
    loose &= (size[part] > 25) & (height[part] > hips[1] - 0.28)
    for box in recipe.get("add", []):
        loose |= boxed(points, box)
    for box in recipe.get("leave", []):
        loose &= ~boxed(points, box)
    share = loose.astype(float)
    count = np.maximum(np.bincount(edges[:, 0], minlength=len(points)) + np.bincount(edges[:, 1], minlength=len(points)), 1)
    for _ in range(4):
        around = np.bincount(edges[:, 0], share[edges[:, 1]], len(points)) + np.bincount(edges[:, 1], share[edges[:, 0]], len(points))
        share = 0.5 * share + 0.5 * around / count
    return share


def strands(points, share, recipe, hips):
    """Four places from the belt to the hem for every strand, and the angle of every point."""
    angle = np.degrees(np.arctan2(points[:, 0] - hips[0], points[:, 2] - hips[2]))
    top, lines = recipe["top"], []
    for way in recipe["strands"]:
        off = np.abs((angle - way + 180) % 360 - 180)
        mine = (share > 0.5) & (off < 24)
        if mine.sum() < 8:
            raise SystemExit(f"no cloth in direction {way}")
        low = np.percentile(points[mine, 1], 3)
        heights, line = np.linspace(top, low, BONES + 1), []
        for height in heights:
            weight = np.exp(-((points[mine, 1] - height) / 0.05) ** 2) * np.exp(-(off[mine] / 14) ** 2) + 1e-9
            spot = (points[mine] * weight[:, None]).sum(0) / weight.sum()
            line.append([spot[0], height, spot[2]])
        # Straight, with a little of the real shape: folds must not bend the bones.
        line = np.array(line)
        lines.append(0.75 * np.linspace(line[0], line[-1], BONES + 1) + 0.25 * line)
    return np.array(lines), angle


def hang(points, triangles, joints, weights, recipe, first, hips):
    """New joints and weights for all vertices, and the strands as (bone, places).

    `points` are metres in rest pose, `first` is the number of the first new joint.
    """
    whole, faces, key = weld(points, triangles)
    share = find(whole, faces, recipe, hips)
    lines, angle = strands(whole, share, recipe, hips)
    count = first + BONES * (len(lines) + ("hair" in recipe))
    old = np.zeros((len(whole), count))
    order = np.unique(key, return_index=True)[1]
    for k in range(4):
        np.add.at(old, (key[order], joints[order, k]), weights[order, k])
    new = np.zeros_like(old)

    def follow(rows, number, line, amount):
        """Moves with the strand `number`, by the height between its ends."""
        spans = np.linalg.norm(np.diff(line, axis=0), axis=1)
        way = (line[-1] - line[0]) / np.linalg.norm(line[-1] - line[0])
        part = np.clip((whole[rows] - line[0]) @ way / (spans.sum()) * BONES - 0.5, 0, BONES - 1)
        low = np.minimum(part.astype(int), BONES - 2)
        np.add.at(new, (rows, first + number * BONES + low), (1 - part + low) * amount)
        np.add.at(new, (rows, first + number * BONES + low + 1), (part - low) * amount)

    ways = np.array(recipe["strands"], float)
    rows = np.where(share > 0.02)[0]
    off = np.abs((angle[rows, None] - ways + 180) % 360 - 180)
    near = np.argsort(off, axis=1)[:, :2]
    if len(ways) > 1:
        one, two = (np.take_along_axis(off, near[:, k:k + 1], 1)[:, 0] for k in (0, 1))
        # Neighbours share only the strip between them.
        mixed = ramp((one / np.maximum(one + two, 1e-6) - 0.2) / 0.6)
        for number in range(len(ways)):
            follow(rows, number, lines[number], np.where(near[:, 0] == number, 1 - mixed, 0) + np.where(near[:, 1] == number, mixed, 0))
    else:
        follow(rows, 0, lines[0], 1.0)
    amount = share * ramp((recipe["top"] - whole[:, 1]) / recipe.get("deep", 0.06))
    places = [("Hips", line) for line in lines]
    if "hair" in recipe:
        hair = recipe["hair"]
        line = np.linspace(hair["from"], hair["to"], BONES + 1)
        rows = np.where(boxed(whole, hair["box"]))[0]
        follow(rows, len(lines), line, 1.0)
        length = np.linalg.norm(line[-1] - line[0])
        along = (whole[rows] - line[0]) @ (line[-1] - line[0]) / length
        amount[rows] = ramp(along / hair.get("deep", 0.06))
        places.append((hair["bone"], line))
    full = old * (1 - amount[:, None]) + new * amount[:, None]
    best = np.argsort(-full, axis=1)[:, :4]
    value = np.take_along_axis(full, best, 1)
    value /= value.sum(1, keepdims=True)
    return best[key].astype("u1"), value[key].astype("<f4"), places, amount[key]
