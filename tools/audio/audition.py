#!/usr/bin/env python3
"""audition.py: one page to choose takes by ear.

    python3 -I tools/audio/audition.py OUT.html [--only cue,cue] [--kind music|sfx|voice|all]

Every cue shows the current sound of the game and the numbered new takes from art/audio/*/.
The audio is embedded, so the page plays anywhere, also on a phone. Tell the numbers of the
takes you like; they become `pick` in tools/audio/sounds.yaml.
"""
import base64
import html
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def option(name, default=None):
    a = sys.argv[1:]
    return a[a.index(name) + 1] if name in a else default


def mp3(path):
    """a small MP3 for the page"""
    out = subprocess.run(["ffmpeg", "-v", "error", "-i", str(path), "-ac", "2", "-b:a", "128k",
                          "-f", "mp3", "-"], check=True, capture_output=True).stdout
    return "data:audio/mpeg;base64," + base64.b64encode(out).decode()


def main():
    out = Path(sys.argv[1])
    only = set(option("--only", "").split(",")) - {""}
    kind = option("--kind", "all")
    groups = {}
    for folder in ("music", "sfx", "voice"):
        if kind not in ("all", folder):
            continue
        manifest = ROOT / "art/audio" / folder / "manifest.json"
        if not manifest.exists():
            continue
        for name, take in json.loads(manifest.read_text()).items():
            if (not only or take["cue"] in only) and (ROOT / "art/audio" / folder / name).exists():
                groups.setdefault(take["cue"], []).append((folder, name, take))
    rows = []
    for cue, takes in sorted(groups.items()):
        old = ROOT / "assets/audio" / f"{cue}.ogg"
        old = old if old.exists() else ROOT / "assets/audio" / f"{cue}_0.ogg"
        cells = []
        if old.exists():
            cells.append(f'<div class="take old"><b>now</b><audio controls preload="none" src="{mp3(old)}"></audio></div>')
        for number, (folder, name, take) in enumerate(takes, 1):
            label = f"{cue} {number}"
            note = html.escape(f"{take['model'].split('/')[-1]}, seed {take['seed']}, {take['seconds']:.0f} s")
            cells.append(f'<div class="take"><b>{label}</b> <small>{note}</small>'
                         f'<audio controls preload="none" src="{mp3(ROOT / "art/audio" / folder / name)}"></audio></div>')
        prompt = html.escape(takes[0][2]["prompt"])
        rows.append(f'<section><h2>{cue}</h2><p>{prompt}</p>{"".join(cells)}</section>')
    page = f"""<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1"><title>Devilish: audition</title>
<style>body{{background:#0b0a0c;color:#d9cdb4;font:16px/1.4 system-ui,sans-serif;max-width:900px;margin:auto;padding:1em}}
h1{{color:#b08a3e}}h2{{color:#ff4a1c;margin:.2em 0}}p{{color:#8d8372;font-size:13px}}section{{border-top:1px solid #3a2a22;padding:1em 0}}
.take{{display:flex;flex-wrap:wrap;align-items:center;gap:.6em;margin:.4em 0}}.take b{{min-width:9em}}.old b{{color:#8d8372}}
audio{{flex:1;min-width:260px}}small{{color:#8d8372}}</style></head><body>
<h1>Devilish: choose by ear</h1><p>Tell the names of the takes you like, for example "music_helheim 2". "now" is what the game plays today.</p>
{"".join(rows)}</body></html>"""
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(page)
    print(f"{out}: {len(groups)} cues, {sum(len(t) for t in groups.values())} takes, {out.stat().st_size // 1000} kB")


if __name__ == "__main__":
    main()
