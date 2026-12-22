#!/usr/bin/env python3
"""Cuts the masters of `shoot.py` into the finished videos of `tools/media/cuts.toml`.

    python3 -I tools/media/cut.py [web] [gifs] [social] [trailer] [sheet] [--lang en,de]

Without a part name it makes all of them, into `target/media/VERSION/`:

    web/       every master at 1920x1080, H.264, for uploads and the contact sheet
    gifs/      short loops for the README, at most 5 MB each
    social/    vertical (1080x1920) and square (1080x1080) clips with logo and title
    trailer/   the trailer at 3840x2160 and 1920x1080, with music, cut on the beat
    index.html a contact sheet with all pictures and videos

Needs ffmpeg and numpy.
"""

import argparse
import pathlib
import shutil
import subprocess
import sys
import tempfile
import tomllib

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import shoot  # noqa: E402

FONT = ROOT / "assets" / "fonts" / "NewRocker-Regular.ttf"
BONE = "0xEDE3D0"
GIF_LIMIT = 5 * 1024 * 1024


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], check=True)


def duration(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0",
                          str(path)], check=True, capture_output=True, text=True).stdout
    return float(out)


def text_filter(text, size, y, start, length):
    """A title that fades in and out, in the house font, with a soft shadow."""
    if not text:
        return ""
    escaped = text.replace("\\", "\\\\").replace(":", "\\:").replace("'", "\u2019")
    fade = 0.35
    alpha = (f"if(lt(t,{start}),0,if(lt(t,{start + fade}),(t-{start})/{fade},"
             f"if(lt(t,{start + length - fade}),1,max(0,({start + length}-t)/{fade}))))")
    return (f",drawtext=fontfile='{FONT}':text='{escaped}':fontsize={size}:fontcolor={BONE}"
            f":shadowcolor=black@0.8:shadowx=3:shadowy=3:x=(w-text_w)/2:y={y}:alpha='{alpha}'")


def logo_file(work):
    """The logo with its halo, as on the store pictures."""
    path = work / "logo.png"
    if not path.exists():
        import stills

        stills.logo(work)
    return path


class Cutter:
    def __init__(self, base, work):
        self.base = base
        self.masters = base / "masters"
        self.work = work

    def master(self, take):
        path = self.masters / f"{take}.mp4"
        if not path.exists():
            raise SystemExit(f"no master {path.name}: film it with shoot.py first")
        return path

    def segment(self, part, size, form, out, title=None, language="en", audio="plain"):
        """One part of a sequence, at its final size, with the sound of its take."""
        take, start, seconds = part["take"], part.get("start", 0.0), part["seconds"]
        speed = part.get("speed", 1.0)
        width, height = size
        if form == "wide":
            picture = f"[0:v]scale={width}:{height}:flags=lanczos,setsar=1"
        elif form == "square":
            picture = f"[0:v]crop=ih:ih,scale={width}:{height}:flags=lanczos,setsar=1"
        else:  # vertical: the middle of the scene in front of a blurred copy, room for logo and title
            inner = int(width * 4 / 3)
            picture = (f"[0:v]split[a][b];[a]scale=-2:{height},crop={width}:{height},boxblur=24:2,"
                       f"eq=brightness=-0.18[bg];[b]crop=ih*3/4:ih,scale={width}:{inner}:flags=lanczos[fg];"
                       f"[bg][fg]overlay=0:{int(height * 0.19)},setsar=1")
        if speed != 1.0:
            picture += f",setpts=PTS/{speed}"
        length = seconds / speed
        if title:
            words = title.get(language, title.get("en", ""))
            y = f"h*0.80" if form != "vertical" else f"h*0.86"
            picture += text_filter(words, int(height * (0.075 if form == "wide" else 0.05)), y, 0.2, length - 0.4)
        picture += f",fps=60,format=yuv420p[v]"
        plain = self.masters / f"{take}.plain.wav"
        # Older takes have only the sound with music.
        sound = plain if audio == "plain" and plain.exists() else self.master(take)
        audio_filter = f"[1:a]atrim=start={start}:duration={seconds},asetpts=PTS-STARTPTS"
        if speed != 1.0:
            audio_filter += f",atempo={max(0.5, speed)}"
        audio_filter += f",apad,atrim=duration={length},aresample=48000[a]"
        ffmpeg("-ss", start, "-t", seconds, "-i", self.master(take), "-i", sound,
               "-filter_complex", f"{picture};{audio_filter}", "-map", "[v]", "-map", "[a]",
               "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-c:a", "pcm_s16le", out)
        return length

    def sequence(self, parts, size, form, out, music=None, language="en", logo=False, tail=None):
        """Parts one after the other, with music under the sounds of the game."""
        pieces, lengths = [], []
        for index, part in enumerate(parts):
            piece = self.work / f"{out.stem}_{index:02d}.mkv"
            lengths.append(self.segment(part, size, form, piece, part.get("title"), language))
            pieces.append(piece)
        if tail:
            piece = self.work / f"{out.stem}_tail.mkv"
            lengths.append(self.end_card(size, tail, piece, language))
            pieces.append(piece)
        listing = self.work / f"{out.stem}.txt"
        listing.write_text("".join(f"file '{p}'\n" for p in pieces))
        joined = self.work / f"{out.stem}_joined.mkv"
        ffmpeg("-f", "concat", "-safe", "0", "-i", listing, "-c", "copy", joined)
        total = sum(lengths)
        inputs = ["-i", joined]
        video = "[0:v]null"
        if logo:
            width, height = size
            inputs += ["-i", logo_file(self.work)]
            video = (f"[1:v]scale={int(width * 0.62)}:-1[logo];[0:v][logo]overlay=(W-w)/2:{int(height * 0.025)}")
        video += "[v]"
        if music:
            inputs += ["-stream_loop", "-1", "-i", ROOT / "assets" / "audio" / f"{music}.ogg"]
            music_index = len([i for i in inputs if i == "-i"]) - 1
            audio = (f"[0:a]volume=0.8[game];[{music_index}:a]atrim=duration={total},"
                     f"afade=t=in:d=0.5,afade=t=out:st={max(total - 2.5, 0)}:d=2.5,volume=0.9[bed];"
                     f"[bed][game]sidechaincompress=threshold=0.08:ratio=3:attack=5:release=250[ducked];"
                     f"[ducked][game]amix=inputs=2:normalize=0,loudnorm=I=-14:TP=-1.5:LRA=11[a]")
        else:
            audio = "[0:a]loudnorm=I=-14:TP=-1.5:LRA=11[a]"
        ffmpeg(*inputs, "-filter_complex", f"{video};{audio}", "-map", "[v]", "-map", "[a]",
               "-t", total, "-c:v", "libx264", "-preset", "slow", "-crf", "17", "-pix_fmt", "yuv420p",
               "-c:a", "aac", "-b:a", "256k", "-ar", "48000", "-movflags", "+faststart", out)

    def end_card(self, size, tail, out, language):
        """The logo on black and a line of text, with silence under it."""
        width, height = size
        seconds = tail.get("seconds", 4.0)
        words = tail.get("text", {}).get(language, "")
        picture = (f"[1:v]scale={int(width * 0.55)}:-1,format=rgba,fade=t=in:st=0.2:d=0.8:alpha=1[logo];"
                   f"[0:v][logo]overlay=(W-w)/2:(H-h)/2-H*0.06"
                   + text_filter(words, int(height * 0.05), "h*0.78", 0.8, seconds - 0.8)
                   + ",fps=60,format=yuv420p[v]")
        ffmpeg("-f", "lavfi", "-t", seconds, "-i", f"color=c=black:s={width}x{height}:r=60",
               "-loop", "1", "-framerate", "60", "-t", seconds, "-i", logo_file(self.work), "-f", "lavfi", "-t", seconds, "-i",
               "anullsrc=r=48000:cl=stereo", "-filter_complex", picture, "-map", "[v]", "-map", "2:a",
               "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-c:a", "pcm_s16le", out)
        return seconds


def beats(music, threshold=0.6):
    """Times of strong drum hits of a track, from its `.beat` file (30 values a second)."""
    path = ROOT / "assets" / "audio" / f"{music}.beat"
    if not path.exists():
        return []
    level = np.frombuffer(path.read_bytes(), dtype=np.uint8) / 255.0
    peaks = (level[1:-1] > threshold) & (level[1:-1] >= level[:-2]) & (level[1:-1] > level[2:])
    return list((np.nonzero(peaks)[0] + 1) / 30.0)


def snapped(parts, music):
    """Shifts every cut to the nearest strong beat within a quarter second."""
    hits = beats(music)
    if not hits:
        return parts
    result, clock = [], 0.0
    for part in parts:
        speed = part.get("speed", 1.0)
        end = clock + part["seconds"] / speed
        near = min(hits, key=lambda t: abs(t - end))
        if abs(near - end) <= 0.25:
            end = near
        part = dict(part, seconds=round((end - clock) * speed, 4))
        result.append(part)
        clock = end
    return result


def web(base):
    out = base / "web"
    out.mkdir(exist_ok=True)
    for master in sorted((base / "masters").glob("*.mp4")):
        target = out / master.name
        if target.exists() and target.stat().st_mtime > master.stat().st_mtime:
            continue
        ffmpeg("-i", master, "-vf", "scale=1920:1080:flags=lanczos", "-c:v", "libx264", "-preset", "slow",
               "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart",
               target)
        print(f"web: {target.name}")


def gifs(base, plan, cutter):
    out = base / "gifs"
    out.mkdir(exist_ok=True)
    for gif in plan.get("gif", []):
        target = out / f"{gif['name']}.gif"
        steps = ((720, 30, 200), (640, 25, 200), (560, 20, 160), (480, 15, 128), (400, 15, 96), (360, 12, 64))
        for width, rate, colours in steps:
            ffmpeg("-ss", gif.get("start", 0), "-t", gif["seconds"], "-i", cutter.master(gif["take"]),
                   "-vf", f"fps={rate},scale={width}:-1:flags=lanczos,split[a][b];"
                          f"[a]palettegen=max_colors={colours}:stats_mode=diff[p];"
                          "[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle",
                   "-loop", "0", target)
            if target.stat().st_size <= GIF_LIMIT:
                break
        print(f"gif: {target.name} {target.stat().st_size / 1e6:.1f} MB at {width} px")


def social(base, plan, cutter, languages):
    out = base / "social"
    out.mkdir(exist_ok=True)
    sizes = {"vertical": (1080, 1920), "square": (1080, 1080)}
    for clip in plan.get("social", []):
        for language in languages:
            target = out / f"{clip['name']}_{language}.mp4"
            cutter.sequence(clip["parts"], sizes[clip["format"]], clip["format"], target,
                            music=clip.get("music"), language=language, logo=clip["format"] == "vertical")
            print(f"social: {target.name} {duration(target):.1f} s")


def trailer(base, plan, cutter, languages, draft=False):
    spec = plan["trailer"]
    out = base / "trailer"
    out.mkdir(exist_ok=True)
    parts = snapped(spec["cut"], spec["music"])
    for language in languages:
        small = out / f"trailer_{language}_1080p.mp4"
        if draft:
            cutter.sequence(parts, (1920, 1080), "wide", small, music=spec["music"], language=language,
                            tail=spec.get("end"))
            print(f"trailer: {small.name} {duration(small):.1f} s")
            continue
        big = out / f"trailer_{language}_4k.mp4"
        cutter.sequence(parts, (3840, 2160), "wide", big, music=spec["music"], language=language,
                        tail=spec.get("end"))
        ffmpeg("-i", big, "-vf", "scale=1920:1080:flags=lanczos", "-c:v", "libx264", "-preset", "slow",
               "-crf", "19", "-pix_fmt", "yuv420p", "-c:a", "copy", "-movflags", "+faststart", small)
        print(f"trailer: {big.name} {duration(big):.1f} s")


def sheet(base):
    """One page with everything, to choose from."""
    def rel(path):
        return path.relative_to(base).as_posix()

    blocks = []
    for title, folder, kind in (("Trailer", "trailer", "video"), ("Social clips", "social", "video"),
                                ("README loops", "gifs", "img"), ("Store pictures", "store", "img"),
                                ("Screenshots", "store/screens", "img"), ("Takes", "web", "video")):
        files = sorted((base / folder).glob("*.mp4" if kind == "video" else "*.*")) if (base / folder).exists() else []
        if folder == "store":
            files = sorted(p for p in (base / "store").rglob("*") if p.suffix in (".jpg", ".png")
                           and p.parent.name != "screens")
        if not files:
            continue
        items = []
        for path in files:
            if path.suffix == ".mp4":
                media = f'<video src="{rel(path)}" controls preload="none" muted></video>'
            elif path.suffix in (".gif", ".jpg", ".png"):
                media = f'<img src="{rel(path)}" loading="lazy" alt="{path.stem}">'
            else:
                continue
            items.append(f'<figure>{media}<figcaption>{rel(path)}</figcaption></figure>')
        blocks.append(f"<h2>{title}</h2><div class=grid>{''.join(items)}</div>")
    page = f"""<!DOCTYPE html><html lang=en><meta charset=utf-8><title>Devilish media {base.name}</title>
<style>body{{background:#0c0a0a;color:#ede3d0;font:15px/1.4 system-ui,sans-serif;margin:2rem}}
h1,h2{{font-weight:600}}.grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(320px,1fr));gap:1rem}}
figure{{margin:0}}img,video{{width:100%;background:#000;border:1px solid #3a1414}}
figcaption{{font-size:12px;color:#b8a888;word-break:break-all}}</style>
<h1>Devilish {base.name}: media</h1>{''.join(blocks)}</html>"""
    (base / "index.html").write_text(page)
    print(f"sheet: {base / 'index.html'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("parts", nargs="*", default=[])
    parser.add_argument("--version", default=None)
    parser.add_argument("--lang", default="en,de")
    parser.add_argument("--draft", action="store_true", help="the trailer only at 1080p, for checking")
    args = parser.parse_args()
    parts = args.parts or ["web", "gifs", "social", "trailer", "sheet"]
    base = ROOT / "target" / "media" / (args.version or shoot.version())
    plan = tomllib.loads((TOOLS / "cuts.toml").read_text())
    languages = args.lang.split(",")
    work = pathlib.Path(tempfile.mkdtemp(prefix="devilish-cut-", dir=ROOT / "target" / "media"))
    try:
        cutter = Cutter(base, work)
        if "web" in parts:
            web(base)
        if "gifs" in parts:
            gifs(base, plan, cutter)
        if "social" in parts:
            social(base, plan, cutter, languages)
        if "trailer" in parts:
            trailer(base, plan, cutter, languages, args.draft)
        if "sheet" in parts:
            sheet(base)
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
