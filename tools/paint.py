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
`strength` (1) mixes with what is below, `polish` changes the roughness: 0.6 shines more.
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


def paint(layers, base, surface, uv, triangles, points, weights):
    """New JPEG files of the colours and of the surface. `weights` maps bones to vertex weights."""
    picture = np.asarray(Image.open(io.BytesIO(base)).convert("RGB"), np.float32) / 255
    rough = np.asarray(Image.open(io.BytesIO(surface)).convert("RGB"), np.float32) / 255
    bones = sorted({bone for layer in layers for bone in layer.get("bones", [])})
    columns = [points] + [weights[bone][:, None] for bone in bones]
    size = picture.shape[0]
    values = raster(uv, triangles, np.hstack(columns).astype(np.float32), size)
    shares = {bone: values[..., 3 + i] for i, bone in enumerate(bones)}
    found = features(picture, rough, values[..., :3], shares)
    light = picture @ np.array([0.299, 0.587, 0.114], np.float32)
    out, rough = picture.copy(), rough.copy()
    for layer in layers:
        amount = mask(layer, found)
        chosen = amount > 0.5
        if not chosen.any():
            print(f"  nothing to paint for {layer}")
            continue
        middle = max(float(light[chosen].mean()), 0.02)
        to = np.array([int(layer["to"][i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255
        detail = np.clip(light / middle, 0.05, 3.5) ** layer.get("contrast", 1.0)
        # Highlights lose a little colour instead of clipping.
        fresh = to * detail[..., None]
        over = np.clip(fresh.max(-1, keepdims=True) - 0.85, 0, None)
        fresh = np.clip(fresh, 0, 1) * (1 - 0.35 * np.clip(over, 0, 1)) + 0.35 * np.clip(over, 0, 1)
        out += (fresh - out) * amount[..., None]
        rough[..., 1] *= 1 + (layer.get("polish", 1.0) - 1) * amount
    files = []
    for image in (out, rough):
        file = io.BytesIO()
        Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype(np.uint8)).save(
            file, "JPEG", quality=93, subsampling=0)
        files.append(file.getvalue())
    return files
