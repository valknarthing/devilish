"""Expressions for a fighter's face: shapes the game blends to show what a fighter feels.

The heads have no face bones. These shapes bend the head mesh around a few landmarks instead:
the eyes (`eyes.at` in the recipe) and the mouth (`mouth.at`, the middle of the line where the
lips meet, and `wide`, half its width in millimetres), measured in a front view like the eyes
(`VIEW_PORTRAIT=0 VIEW_FOCUS=0,HEIGHT,0.16`). `strength` scales every shape. Everything works in centimetres, +y up and +z ahead.

Each shape is a list of offsets, one per vertex, written as a glTF morph target. `face.rs` in the
game knows them by name. `_L` is the side of the eye at -x.
"""

import numpy as np

NAMES = ["brow_down_L", "brow_down_R", "brow_up_L", "brow_up_R", "squint_L", "squint_R",
         "sneer_L", "sneer_R", "smile", "grimace", "jaw"]


def smooth(edge0, edge1, x):
    t = np.clip((x - edge0) / (edge1 - edge0), 0, 1)
    return t * t * (3 - 2 * t)


def shapes(points, normals, used, recipe):
    """Offsets of every shape for the vertices `used`, in the order of `NAMES`."""
    p = points[used]
    x, y, z = p[:, 0], p[:, 1], p[:, 2]
    # Vertices at the same place (seams of the texture) must move together, or the skin tears.
    _, place = np.unique(np.round(p, 4), axis=0, return_inverse=True)
    place = place.ravel()

    def together(values):
        total = np.zeros((place.max() + 1, *values.shape[1:]))
        np.add.at(total, place, values)
        count = np.bincount(place, minlength=len(total)).reshape(-1, *[1] * (values.ndim - 1))
        return (total / count)[place]

    # Only the face: what looks ahead, not the hair behind or the ears.
    facing = together(normals[used][:, 2])
    ahead = smooth(-0.1, 0.4, facing)
    eyes = [(ex * 100, ey * 100) for ex, ey in recipe["eyes"]["at"]]
    radius = recipe["eyes"].get("radius", 12) / 10
    mouth = recipe["mouth"]
    mx, my = (v * 100 for v in mouth["at"])
    wide = mouth.get("wide", 25) / 10
    chin = my - mouth.get("chin", 36) / 10
    middle = (eyes[0][0] + eyes[1][0]) / 2

    def bump(cx, cy, rx, ry):
        reach = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2
        return np.clip(1 - reach, 0, 1) ** 2 * ahead

    def move(weight, offset):
        return weight[:, None] * np.asarray(offset, float)[None]

    out = {}
    for name, (ex, ey) in zip("LR", sorted(eyes)):
        side = -1.0 if ex < middle else 1.0
        # 1 at the nose, 0 at the outer end of the brow.
        inner = np.clip(0.5 - side * (x - ex) / 2.4, 0, 1)
        # Keeps the skin over the eye where it is: the lids are painted on the eyeball.
        above = smooth(ey + 0.7 * radius, ey + 1.1 * radius, y)
        brow = bump(ex, ey + 1.35, 2.3, 1.3) * above
        out[f"brow_down_{name}"] = move(brow * (0.5 + 0.7 * inner), (-side * 0.18, -0.5, 0.08))
        out[f"brow_up_{name}"] = move(brow * (0.6 + 0.6 * inner), (0, 0.5, 0))
        below = smooth(ey - 0.8 * radius, ey - 1.2 * radius, y)
        out[f"squint_{name}"] = move(bump(ex, ey - 1.7, 2.0, 1.0) * below, (0, 0.3, 0.08))
        upper = smooth(my, my + 0.25, y)
        lip = bump(mx + side * wide * 0.45, my + 0.9, 1.1, 1.0) * upper
        out[f"sneer_{name}"] = move(lip, (side * 0.06, 0.4, 0.05))

    smile = np.zeros((len(p), 3))
    grimace = np.zeros((len(p), 3))
    for side in (-1.0, 1.0):
        corner = bump(mx + side * wide, my + 0.1, 1.3, 1.2)
        cheek = bump(mx + side * wide * 1.2, my + 1.5, 1.4, 1.2)
        smile += move(corner, (side * 0.3, 0.4, -0.15)) + move(cheek, (0, 0.2, 0.06))
        grimace += move(bump(mx + side * wide, my, 1.4, 1.2), (side * 0.28, -0.4, 0))
    grimace += move(bump(mx, my - 0.6, 1.8, 0.6), (0, 0.08, -0.05))
    out["smile"], out["grimace"] = smile, grimace

    # The jaw turns down around a point behind the mouth, below the ears.
    near = bump(mx, my, wide, 1.0) > 0.3
    front = np.median(z[near]) if near.any() else z.max()
    pivot = np.array([mx, my + 1.0, front - 7.0])
    angle = np.radians(10.0)
    below = smooth(my + 0.05, my - 0.25, y)
    across = 1 - smooth(4.5, 6.5, np.abs(x - mx))
    neck = smooth(chin - 2.0, chin - 0.5, y)
    weight = below * across * neck * smooth(-0.6, 0.2, facing)
    dy, dz = y - pivot[1], z - pivot[2]
    turned = np.stack([np.zeros_like(y),
                       dy * np.cos(angle) - dz * np.sin(angle) - dy,
                       dy * np.sin(angle) + dz * np.cos(angle) - dz], 1)
    out["jaw"] = turned * weight[:, None]
    # Big or furrowed faces need more to show.
    strength = mouth.get("strength", 1.0)
    return [together(out[name]) * strength for name in NAMES]


def vertex_normals(points, triangles):
    """Smooth normals from the triangles, weighted by their area."""
    a, b, c = (points[triangles[:, i]] for i in range(3))
    face = np.cross(b - a, c - a)
    normals = np.zeros_like(points)
    for i in range(3):
        np.add.at(normals, triangles[:, i], face)
    length = np.linalg.norm(normals, axis=1, keepdims=True)
    return normals / np.maximum(length, 1e-9)


def normal_offsets(points, triangles, offsets):
    """How much the normals turn under each shape."""
    base = vertex_normals(points, triangles)
    out = []
    for offset in offsets:
        turned = vertex_normals(points + offset, triangles) - base
        turned[np.linalg.norm(turned, axis=1) < 1e-5] = 0
        out.append(turned)
    return out
