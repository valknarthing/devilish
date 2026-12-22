#!/usr/bin/env python3
"""Makes the pictures for stores and social media from the screenshots of `shoot.py`.

    python3 -I tools/media/stills.py [--version 0.10.0]

Reads `target/media/VERSION/stills/*.png` (4K) and writes, in exact sizes, to
`target/media/VERSION/store/`:

    screens/    every screenshot at 1920x1080 (JPEG), for itch.io, Steam and the Gitea release
    steam/      header 920x430, small 462x174, main 1232x706, vertical 748x896,
                library 600x900, hero 3840x1240 (no logo), logo 1280x720 (transparent)
    itch/       cover 630x500, banner 960x240
    social/     profile 400x400 (the D), banner 1500x500

The background of the pictures with the logo is the screenshot named in `[art]` of
`shots.toml`. Needs ImageMagick 7 (`magick`).
"""

import argparse
import pathlib
import subprocess
import tempfile
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOLS = pathlib.Path(__file__).resolve().parent
UI = ROOT / "assets" / "ui"

# Name, size, place of the logo: (width as part of the picture, gravity), or None for no logo.
CAPSULES = [
    ("steam/header", (920, 430), (0.55, "center")),
    ("steam/small", (462, 174), (0.62, "center")),
    ("steam/main", (1232, 706), (0.5, "center")),
    ("steam/vertical", (748, 896), (0.85, "north")),
    ("steam/library", (600, 900), (0.85, "north")),
    ("steam/hero", (3840, 1240), None),
    ("itch/cover", (630, 500), (0.7, "north")),
    ("itch/banner", (960, 240), (0.38, "west")),
    ("social/banner", (1500, 500), (0.36, "west")),
]


def magick(*args):
    subprocess.run(["magick", *map(str, args)], check=True)


def logo(folder):
    """The whole logo, thorns and letters, on a transparent background, with a dark red halo so
    that the black letters stand out on dark scenes too."""
    plain = folder / "logo_plain.png"
    path = folder / "logo.png"
    magick(UI / "logo_thorns.png", UI / "logo_word.png", "-composite", "-trim", "+repage",
           "-bordercolor", "none", "-border", "60", plain)
    magick(plain, "(", "+clone", "-alpha", "extract", "-blur", "0x28", "-level", "0,55%",
           "-background", "#5a0a0c", "-alpha", "shape", ")", "+swap", "-compose", "over", "-composite",
           path)
    return path


def background(source, size, out):
    """Fills the size, cut from the middle, darker towards the edges so the logo stands out."""
    width, height = size
    magick(
        source, "-resize", f"{width}x{height}^", "-gravity", "center", "-extent", f"{width}x{height}",
        "(", "-size", f"{width}x{height}", "radial-gradient:white-gray35", ")",
        "-compose", "multiply", "-composite", out,
    )


def capsule(source, mark, size, place, out):
    with tempfile.TemporaryDirectory() as work:
        back = pathlib.Path(work) / "back.png"
        background(source, size, back)
        if place is None:
            magick(back, "-quality", "92", out)
            return
        part, gravity = place
        width, height = size
        logo_width = int(width * part)
        # Not higher than most of the picture.
        box = f"{logo_width}x{int(height * 0.8)}"
        margin = f"+{int(width * 0.04)}+{int(height * 0.06)}"
        magick(back, "(", mark, "-resize", box, ")", "-gravity", gravity, "-geometry", margin,
               "-composite", "-quality", "92", out)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", default=None)
    args = parser.parse_args()
    import shoot

    version = args.version or shoot.version()
    base = ROOT / "target" / "media" / version
    stills = sorted((base / "stills").glob("*.png"))
    if not stills:
        raise SystemExit(f"no screenshots in {base / 'stills'}: run shoot.py first")
    out = base / "store"
    for folder in ("screens", "steam", "itch", "social"):
        (out / folder).mkdir(parents=True, exist_ok=True)

    for still in stills:
        magick(still, "-resize", "1920x1080", "-quality", "92", out / "screens" / f"{still.stem}.jpg")

    plan = tomllib.loads((TOOLS / "shots.toml").read_text())
    wanted = plan.get("art", {}).get("key", "")
    key = next((s for s in stills if s.stem.startswith(wanted)), stills[0]) if wanted else stills[0]
    with tempfile.TemporaryDirectory() as work:
        mark = logo(pathlib.Path(work))
        for name, size, place in CAPSULES:
            capsule(key, mark, size, place, out / f"{name}.jpg")
        # Transparent logo for the library of Steam.
        magick(mark, "-resize", "1180x620", "-gravity", "center", "-background", "none",
               "-extent", "1280x720", out / "steam" / "logo.png")
    magick(UI / "icon.png", "-resize", "400x400", out / "social" / "profile.png")
    print(f"stills: {len(stills)} screenshots, key art from {key.name}, in {out}")


if __name__ == "__main__":
    import sys

    sys.path.insert(0, str(TOOLS))
    main()
