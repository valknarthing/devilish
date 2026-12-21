"""Paints the textures of a fighter: every material gets its own colour, the details stay.

Used by tools/build_fighter.py for the list `paint` in a recipe of art/fighters/, for the body and
for each attachment. A layer is painted over the ones before it, where all of its conditions hold:

    {"to": "#8a6a30", "metal": [0.2, 0.4], "value": [0.5, 0.3], "bones": ["Head"]}

A condition is a ramp: 0 at the first number, 1 at the second, so [0.5, 0.3] means "dark". Four
numbers are two ramps, for a band.

    metal, rough        from the texture of the material, 0 to 1
    value, colour       brightness and saturation of the original texture, 0 to 1
    x, y, z             place on the model in rest pose, in metres (attachments: 0 to 1 of the size)
    hue                 [middle, width] in degrees
    bones               share of these bones, their names

`to` is the average colour of the painted parts. `contrast` (1) strengthens or softens the details,
`strength` (1) mixes with what is below, `polish` changes the roughness: 0.6 shines more. Without `to`
a layer only marks its place: `kind` is "cloth" (velvet), "skin" or "feather" (light shines through),
`glow` (0 to 1) lets the place shine by itself in the colour `shine` or `to`.

The original textures are almost flat: their engravings are only drawn. `relief` turns bright lines
into raised ones and darkens the cavities.
"""

import io

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

PLACES = "xyz"


def ramp(values, limits):
    if len(limits) == 4:
        return ramp(values, limits[:2]) * ramp(values, limits[2:])
    low, high = limits
    part = np.clip((values - low) / (high - low), 0, 1)
    return part * part * (3 - 2 * part)


def raster(uv, triangles, values, size):
    """Values of the vertices for every pixel of the texture; also a little beyond the edges."""
    out = np.zeros((size, size, values.shape[1]), np.float32)
    known = np.zeros((size, size), bool)
    corners = uv * size - 0.5
    for triangle in triangles:
        a, b, c = corners[triangle]
        low = np.maximum(np.floor(np.minimum(np.minimum(a, b), c)).astype(int) - 1, 0)
        high = np.minimum(np.ceil(np.maximum(np.maximum(a, b), c)).astype(int) + 2, size)
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9 or (high <= low).any():
            continue
        x, y = np.meshgrid(np.arange(low[0], high[0]), np.arange(low[1], high[1]))
        v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
        w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
        inside = (v >= -0.02) & (w >= -0.02) & (v + w <= 1.02)
        weights = np.stack([1 - v - w, v, w], -1)[inside]
        out[y[inside], x[inside]] = weights @ values[triangle]
        known[y[inside], x[inside]] = True
    # Islands grow outwards, so that filtering does not pull in unpainted pixels.
    nearest = distance_transform_edt(~known, return_distances=False, return_indices=True)
    return out[tuple(nearest)]


def features(colour, surface, places, shares):
    value = colour.max(-1)
    # JPEG keeps colours in coarse blocks: without the blur they would show as steps.
    colour = gaussian_filter(colour, (3, 3, 0))
    high, low = colour.max(-1), colour.min(-1)
    spread = np.maximum(high - low, 1e-6)
    r, g, b = np.moveaxis(colour, -1, 0)
    hue = np.where(high == r, (g - b) / spread % 6, np.where(high == g, (b - r) / spread + 2, (r - g) / spread + 4))
    found = {"metal": surface[..., 2], "rough": surface[..., 1], "value": value,
             "colour": (high - low) / np.maximum(high, 1e-6), "hue": hue * 60, "shares": shares}
    return found | {axis: places[..., i] for i, axis in enumerate(PLACES)}


def mask(layer, found):
    amount = np.full(found["value"].shape, float(layer.get("strength", 1)), np.float32)
    for name in ("metal", "rough", "value", "colour", *PLACES):
        if name in layer:
            amount *= ramp(found[name], layer[name])
    if "hue" in layer:
        middle, width = layer["hue"]
        away = np.abs((found["hue"] - middle + 180) % 360 - 180)
        amount *= ramp(away, [width, width * 0.7])
    if "bones" in layer:
        amount *= np.clip(sum(found["shares"][bone] for bone in layer["bones"]), 0, 1)
    return amount


def carve(light, metal, skin):
    """Slope of the surface along x and y, and how open every pixel lies, from the drawn details."""
    unit = light.shape[0] / 2048
    height = np.log(light + 0.06)
    fine, broad = gaussian_filter(height, 0.7 * unit), gaussian_filter(height, 7 * unit)
    raised = np.clip(fine - broad, -0.9, 0.9)
    # Faces stay smooth, metal is engraved.
    depth = (0.55 + 0.85 * metal) * (1 - 0.8 * skin)
    down, along = np.gradient(raised)
    slope = np.stack([along, down], -1) * (depth * 2.6 * unit)[..., None]
    limit = np.sqrt((slope ** 2).sum(-1, keepdims=True))
    slope /= np.maximum(1, limit / 0.9)
    wide = np.clip(gaussian_filter(np.minimum(fine - broad, 0), 1.5 * unit), -1, 0)
    return slope, np.clip(1 + 1.1 * wide * depth, 0.25, 1)


def jpeg(image, quality=92, size=None):
    picture = Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8))
    if size and size < picture.width:
        picture = picture.resize((size, size), Image.BOX)
    file = io.BytesIO()
    picture.save(file, "JPEG", quality=quality, subsampling=0)
    return file.getvalue()


def load(data, size):
    picture = Image.open(io.BytesIO(data)).convert("RGB")
    if picture.width != size:
        picture = picture.resize((size, size), Image.BOX if picture.width > size else Image.BICUBIC)
    return np.asarray(picture, np.float32) / 255


def paint(layers, files, size, uv, triangles, points, weights):
    """New JPEG files: relief, colours, surface, kinds of material and, if anything glows, the glow.

    `files` are the original relief, colours and surface. `weights` maps bones to vertex weights.
    The kinds are how open a pixel lies (red), cloth (green) and how much light shines through (blue).
    """
    relief, picture, rough = (load(data, size) for data in files)
    bones = sorted({bone for layer in layers for bone in layer.get("bones", [])})
    columns = [points] + [weights[bone][:, None] for bone in bones]
    values = raster(uv, triangles, np.hstack(columns).astype(np.float32), size)
    shares = {bone: values[..., 3 + i] for i, bone in enumerate(bones)}
    found = features(picture, rough, values[..., :3], shares)
    light = picture @ np.array([0.299, 0.587, 0.114], np.float32)
    out, rough = picture.copy(), rough.copy()
    cloth, skin, feather, metal = (np.zeros(light.shape, np.float32) for _ in range(4))
    metal += ramp(found["metal"], [0.15, 0.4])
    glow = np.zeros_like(out)
    for layer in layers:
        amount = mask(layer, found)
        chosen = amount > 0.5
        if not chosen.any():
            print(f"  nothing to paint for {layer}")
            continue
        if "kind" in layer:
            for name, map_ in (("cloth", cloth), ("skin", skin), ("feather", feather)):
                map_ += (float(name == layer["kind"]) - map_) * amount
        if "glow" in layer:
            shine = np.array(rgb(layer.get("shine", layer.get("to"))), np.float32)
            glow += (shine * layer["glow"] - glow) * amount[..., None]
        if "to" not in layer:
            continue
        middle = max(float(light[chosen].mean()), 0.02)
        to = np.array(rgb(layer["to"]), np.float32)
        detail = np.clip(light / middle, 0.05, 3.5) ** layer.get("contrast", 1.0)
        # Highlights lose a little colour instead of clipping.
        fresh = to * detail[..., None]
        over = np.clip(fresh.max(-1, keepdims=True) - 0.85, 0, None)
        fresh = np.clip(fresh, 0, 1) * (1 - 0.35 * np.clip(over, 0, 1)) + 0.35 * np.clip(over, 0, 1)
        out += (fresh - out) * amount[..., None]
        rough[..., 1] *= 1 + (layer.get("polish", 1.0) - 1) * amount
    slope, openness = carve(light, metal, skin)
    # Green points up in the picture, rows count downwards.
    normal = relief * 2 - 1
    normal[..., 0] -= slope[..., 0] * normal[..., 2]
    normal[..., 1] += slope[..., 1] * normal[..., 2]
    normal /= np.sqrt((normal ** 2).sum(-1, keepdims=True))
    kinds = np.stack([openness, cloth * (1 - metal), (0.35 * skin + feather) * (1 - metal)], -1)
    made = [jpeg(normal * 0.5 + 0.5), jpeg(out), jpeg(rough, size=2048), jpeg(kinds, 90, 2048)]
    return made + ([jpeg(glow, 92, 1024)] if glow.any() else [])


def rgb(text):
    return [int(text[i:i + 2], 16) / 255 for i in (1, 3, 5)]


def eye(iris, shine, size=512):
    """Colours, glow and surface of an eyeball seen from the front. `shine` 0 to 1."""
    y, x = (np.mgrid[:size, :size] + 0.5) / size * 2 - 1
    away, turn = np.hypot(x, y), np.arctan2(y, x)
    noise = np.random.default_rng(7)
    ray = sum(np.sin(turn * n + noise.uniform(0, 6.3)) / 3 for n in (17, 31, 44))
    white = np.array([0.50, 0.45, 0.42]) * (1 - 0.45 * ramp(away, [0.5, 1.0]))[..., None]
    white *= 1 - np.array([0.0, 0.25, 0.25]) * ramp(away, [0.6, 0.95])[..., None]
    fibre = np.array(rgb(iris)) * (0.85 + 0.3 * ray * ramp(away, [0.15, 0.4]))[..., None]
    fibre *= (0.95 - 0.8 * ramp(away, [0.26, 0.44]))[..., None]
    inside = ramp(away, [0.46, 0.42])[..., None]
    hole = ramp(away, [0.15, 0.19])[..., None]
    # The upper lid throws a shadow.
    white *= ramp(y, [-0.75, 0.05])[..., None] * 0.8 + 0.2
    colour = white * (1 - inside) + fibre * inside
    glow = fibre * inside * hole * shine
    surface = np.zeros_like(colour)
    surface[..., 1] = 0.12
    return jpeg(colour * hole), jpeg(glow), jpeg(surface, size=16)


def lid(picture, points, uv, eyes):
    """The colour of the skin around the eyes, as a tiny picture. `points` in metres."""
    image = np.asarray(Image.open(io.BytesIO(picture)).convert("RGB"), np.float32) / 255
    tones = []
    # Above lies the eye shadow, below the cheek.
    for low, high in ((0.004, 0.016), (-0.03, -0.014)):
        near = np.zeros(len(points), bool)
        for x, y in eyes["at"]:
            way = points - [x, y, 0]
            near |= (np.abs(way[:, 0]) < 0.014) & (way[:, 1] > low) & (way[:, 1] < high) & (points[:, 2] > 0)
        spots = (uv[near] % 1 * len(image)).astype(int).clip(0, len(image) - 1)
        tones.append(np.median(image[spots[:, 1], spots[:, 0]], axis=0))
    tone = 0.35 * tones[0] + 0.55 * tones[1]
    print("  lids", np.round(tone, 2).tolist())
    return jpeg(np.ones((16, 16, 3), np.float32) * tone, size=16)


def ember(tone, size=256):
    """A burning point in an empty socket."""
    y, x = (np.mgrid[:size, :size] + 0.5) / size * 2 - 1
    away = np.hypot(x, y)
    heat = ramp(away, [1.0, 0.0])[..., None]
    glow = np.array(rgb(tone)) * heat + np.array([1.0, 0.9, 0.7]) * ramp(away, [0.45, 0.1])[..., None]
    surface = np.zeros_like(glow)
    surface[..., 1] = 1
    return jpeg(glow * 0.1), jpeg(glow), jpeg(surface, size=16)
