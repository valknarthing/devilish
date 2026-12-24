#!/usr/bin/env python3
"""Fills the marketing page in `site/` with the words, pictures and clips of the game.

    python3 -I tools/media/site.py [--version 0.10.0] [--no-video]

Writes `site/src/data/game.json` (fighters, arenas and lines in English and German, read from the
fighter files, `assets/stories.ron`, `assets/words/de.ron` and `crates/devilish_game/src/arena.rs`)
and `site/public/media/` (busts, arena pictures, logo, icons, screenshots and the clips named in
`[site]` of `tools/media/cuts.toml`). The clips come from the masters of `shoot.py` and the trailer
of `cut.py`, so run those first. The download links come from the GitHub release `vVERSION`, so publish
it first. Needs ffmpeg, ImageMagick and a logged-in `gh`.
"""

import argparse
import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import cut  # noqa: E402
import shoot  # noqa: E402
import stills  # noqa: E402

ASSETS = ROOT / "assets"
SITE = ROOT / "site"
ROSTER = ["lucifer", "hel", "lord", "queen", "marquis", "harpy", "reaper", "devil"]


def german():
    """English line to German line, from the words of the game."""
    pairs = re.findall(r'^\s*"((?:[^"\\]|\\.)*)":\s*"((?:[^"\\]|\\.)*)",?\s*$',
                       (ASSETS / "words" / "de.ron").read_text(), re.M)
    return dict(pairs)


def both(text, words, own=None):
    return {"en": text, "de": (own or words).get(text, text)}


def story_wish(stories, fighter):
    """What a fighter wants, from a file of stories."""
    block = re.search(rf'"{fighter}":\s*\((.*?)\n    \),', stories, re.S)
    found = block and re.search(r'wish:\s*"([^"]+)"', block.group(1))
    return found.group(1) if found else ""


def fighters(words):
    stories = (ASSETS / "stories.ron").read_text()
    stories_de = (ASSETS / "words" / "stories_de.ron").read_text()
    result = []
    for fighter in ROSTER:
        text = (ASSETS / "fighters" / f"{fighter}.ron").read_text()
        name = re.search(r'^\s*name:\s*"([^"]+)"', text, re.M).group(1)
        title = re.search(r'^\s*title:\s*"([^"]+)"', text, re.M).group(1)
        wish = story_wish(stories, fighter)
        wish_de = story_wish(stories_de, fighter) or wish
        damnations = re.search(r"damnations:\s*\[(.*?)\n    \]", text, re.S)
        names = re.findall(r'name:\s*"([^"]+)"', damnations.group(1)) if damnations else []
        result.append({
            "id": fighter,
            "name": both(name, words),
            "title": both(title, words),
            "wish": {"en": wish, "de": wish_de},
            "damnations": [both(n, words) for n in names],
        })
    return result


def arenas(words):
    source = (ROOT / "crates" / "devilish_game" / "src" / "arena.rs").read_text()
    found = re.findall(r'\("([a-z]+)", "([^"]+)", "([a-z]+)"\)', source)
    return [{"id": arena, "name": both(name, words), "home": owner} for arena, name, owner in found]


REPOSITORY = "valknarthing/devilish"
SYSTEMS = ("linux", "windows", "macos")


def downloads(version):
    """The files of the published GitHub release `vVERSION` for each system (`gh` must be logged in).

    One file per system since the releases moved to GitHub; older releases came in parts."""
    answer = subprocess.run(["gh", "release", "view", f"v{version}", "-R", REPOSITORY, "--json", "url,assets"],
                            check=True, capture_output=True, text=True)
    release = json.loads(answer.stdout)
    part = lambda name: int(m.group(1)) if (m := re.search(r"part(\d+)of", name)) else 0
    result = {"page": release["url"]}
    for system in SYSTEMS:
        files = sorted((a for a in release["assets"] if a["name"].startswith(f"devilish-{version}-{system}")),
                       key=lambda a: part(a["name"]))
        result[system] = [{"file": a["name"], "url": a["url"], "bytes": a["size"]} for a in files]
    return result


def magick(*args):
    subprocess.run(["magick", *map(str, args)], check=True)


def pictures(base, media, plan):
    (media / "fighters").mkdir(parents=True, exist_ok=True)
    (media / "arenas").mkdir(parents=True, exist_ok=True)
    (media / "shots").mkdir(parents=True, exist_ok=True)
    for fighter in ROSTER:
        magick(ASSETS / "ui" / "busts" / f"{fighter}.png", "-resize", "x900>", "-quality", "86",
               media / "fighters" / f"{fighter}.webp")
        magick(ASSETS / "ui" / "portraits" / f"{fighter}.png", "-resize", "256x256>", "-quality", "86",
               media / "fighters" / f"{fighter}_portrait.webp")
    for arena in (ASSETS / "ui" / "arenas").glob("*.png"):
        magick(arena, "-resize", "1280x>", "-quality", "84", media / "arenas" / f"{arena.stem}.webp")
    for name in plan.get("screens", []):
        found = sorted((base / "stills").glob(f"{name}*.png"))
        if not found:
            raise SystemExit(f"no screenshot {name}: run shoot.py first")
        magick(found[0], "-resize", "1920x1080", "-quality", "84", media / "shots" / f"{name}.webp")
        magick(found[0], "-resize", "960x540", "-quality", "80", media / "shots" / f"{name}_small.webp")
    with tempfile.TemporaryDirectory() as work:
        mark = stills.logo(pathlib.Path(work))
        magick(mark, "-resize", "1400x>", "-quality", "90", media / "logo.webp")
        magick(mark, "-resize", "1400x>", media / "logo.png")
        # The picture shown when the page is shared.
        key = sorted((base / "stills").glob(f"{plan.get('share', '')}*.png"))[0]
        stills.capsule(key, mark, (1200, 630), (0.62, "center"), media / "share.jpg")
    magick(ASSETS / "ui" / "icon.png", "-resize", "180x180", media / "icon-180.png")
    magick(ASSETS / "ui" / "icon.png", "-resize", "32x32", media / "icon-32.png")


def clips(base, media, plan, only=None, trailer=True):
    """Short silent loops (H.264 only: VP9 came out larger at the same look), and the trailer. A clip may set `width`, `fps` and
    `quality` (added to the compression: higher is smaller), for example the loop that starts with
    the page."""
    (media / "clips").mkdir(parents=True, exist_ok=True)
    work = pathlib.Path(tempfile.mkdtemp(prefix="devilish-site-", dir=ROOT / "target" / "media"))
    try:
        cutter = cut.Cutter(base, work)
        for clip in plan.get("clip", []):
            if only and clip["name"] not in only:
                continue
            joined = work / f"{clip['name']}.mp4"
            cutter.sequence(clip["parts"], (1920, 1080), "wide", joined)
            width, fps, extra = clip.get("width", 1280), clip.get("fps", 60), clip.get("quality", 0)
            picture = f"fps={fps},scale={width}:-2:flags=lanczos"
            out = media / "clips" / clip["name"]
            cut.ffmpeg("-i", joined, "-an", "-vf", picture, "-c:v", "libx264", "-preset", "slow",
                       "-crf", 25 + extra, "-pix_fmt", "yuv420p", "-movflags", "+faststart", f"{out}.mp4")
            cut.ffmpeg("-ss", "0.5", "-i", f"{out}.mp4", "-frames:v", "1", "-q:v", "4", f"{out}.jpg")
            print(f"site clip: {clip['name']}")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if not trailer:
        return
    for language in ("en", "de"):
        source = base / "trailer" / f"trailer_{language}_1080p.mp4"
        if not source.exists():
            raise SystemExit(f"no {source.name}: run cut.py trailer first")
        # 1080p at 30 pictures per second keeps the page light; the 4K trailer is for the stores.
        cut.ffmpeg("-i", source, "-vf", "fps=30", "-c:v", "libx264", "-preset", "slow", "-crf", "24",
                   "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart",
                   media / f"trailer_{language}.mp4")
    cut.ffmpeg("-ss", "6", "-i", media / "trailer_en.mp4", "-frames:v", "1", "-q:v", "3", media / "trailer.jpg")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", default=None)
    parser.add_argument("--no-video", action="store_true", help="only words and pictures")
    parser.add_argument("--only", help="remake only these clips, comma separated, and not the trailer")
    args = parser.parse_args()
    version = args.version or shoot.version()
    base = ROOT / "target" / "media" / version
    plan = tomllib.loads((TOOLS / "cuts.toml").read_text())["site"]
    words = german()
    data = {
        "version": shoot.version(),
        "tagline": both("Seven keys. Seven fools. One door.", words),
        "fighters": fighters(words),
        "arenas": arenas(words),
        "downloads": downloads(shoot.version()),
        "screens": plan.get("screens", []),
        "clips": [clip["name"] for clip in plan.get("clip", [])],
    }
    (SITE / "src" / "data").mkdir(parents=True, exist_ok=True)
    (SITE / "src" / "data" / "game.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    media = SITE / "public" / "media"
    pictures(base, media, plan)
    if not args.no_video:
        only = set(args.only.split(",")) if args.only else None
        clips(base, media, plan, only, trailer=only is None)
    print(f"site: data and media for {version} in {SITE}")


if __name__ == "__main__":
    main()
