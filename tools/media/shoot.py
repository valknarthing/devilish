#!/usr/bin/env python3
"""Films the shots of `tools/media/shots.toml` and makes a master video and screenshots of each.

    python3 -I tools/media/shoot.py                  # everything that is not done yet
    python3 -I tools/media/shoot.py --only 'combo_*' # some shots (shell patterns)
    python3 -I tools/media/shoot.py --preview        # small and fast, to check ranges
    python3 -I tools/media/shoot.py --list           # what would be filmed

For every shot (and every version of it: with and without displays, full and reduced gore) the
game runs in its film mode, with its own data folder, so no save is touched. On Hyprland the window
opens on a hidden workspace and never takes the focus. The pictures go to `target/media/frames`,
are joined with the mixed sound (`mix.py`) into `target/media/VERSION/masters/NAME.mp4`, the
pictures named in `stills` are kept in `.../stills`, and the frames are deleted again.

A shot that is done is skipped, unless its options changed or `--again` is given. `--gore full`
films only one gore level.

Everything is filmed without motion blur, so that stills of hits stay sharp, and with NVIDIA DLSS, by the game built with it (docs/DLSS.md):

    DLSS_SDK=... VULKAN_SDK=/usr CARGO_TARGET_DIR=target/dlss cargo build -p devilish_game --features dlss

A take stops when DLSS does not work. `--smaa` films with the plain game (`target/debug`) and SMAA
instead, on machines without an RTX card.
Needs ffmpeg (with NVENC, or libx264 with --cpu) and numpy.
"""

import argparse
import fnmatch
import hashlib
import json
import os
import pathlib
import shlex
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import tomllib
from concurrent.futures import ThreadPoolExecutor

ROOT = pathlib.Path(__file__).resolve().parents[2]
TOOLS = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import mix  # noqa: E402

GAME = ROOT / "target" / "dlss" / "debug" / "devilish"
PLAIN = ROOT / "target" / "debug" / "devilish"


def version():
    for line in (ROOT / "Cargo.toml").read_text().splitlines():
        if line.startswith("version"):
            return line.split('"')[1]
    return "dev"


class Take:
    """One version of a shot."""

    def __init__(self, shot, defaults, displays, gore, preview, smoothing="Dlss"):
        self.shot = shot
        self.name = shot["name"]
        if displays == "clean" and shot.get("displays", defaults["displays"]) == "both":
            self.name += "_clean"
        if gore == "reduced":
            self.name += "_reduced"
        self.first, self.last = shot["frames"]
        args = list(shot["args"])
        if displays == "clean":
            args.append("--clean")
        if gore:
            args += ["--gore", gore]
        if shot.get("slow", 1) > 1:
            args += ["--slow", str(shot["slow"])]
        args += ["--film-from", str(self.first), "--film-to", str(self.last)]
        self.args = args
        self.quality = "High" if preview else shot.get("quality", defaults["quality"])
        self.size = (960, 540) if preview else tuple(shot.get("size", defaults["size"]))
        self.stills = shot.get("stills", [])
        self.smoothing = smoothing

    def key(self):
        text = json.dumps([self.args, self.quality, self.size, self.smoothing, "no blur"], sort_keys=True)
        return hashlib.sha1(text.encode()).hexdigest()[:12]


def takes(plan, patterns, preview, gores=None, smoothing="Dlss"):
    defaults = plan["defaults"]
    for shot in plan["shot"]:
        if patterns and not any(fnmatch.fnmatch(shot["name"], p) for p in patterns):
            continue
        displays = shot.get("displays", defaults["displays"])
        for shown in (["shown", "clean"] if displays == "both" else [displays]):
            for gore in shot.get("gore", [None]):
                if gores and gore and gore not in gores:
                    continue
                yield Take(shot, defaults, shown, gore, preview, smoothing)


def screen_scale():
    """How much Hyprland enlarges windows; 1 elsewhere."""
    if not os.environ.get("HYPRLAND_INSTANCE_SIGNATURE") or not shutil.which("hyprctl"):
        return 1.0, False
    monitors = json.loads(subprocess.run(["hyprctl", "monitors", "-j"], check=True,
                                         capture_output=True, text=True).stdout)
    focused = [m for m in monitors if m.get("focused")] or monitors
    return float(focused[0]["scale"]), True


def png_size(path):
    with open(path, "rb") as file:
        head = file.read(24)
    return struct.unpack(">II", head[16:24])


def build(dlss):
    """Builds the game; with DLSS into target/dlss, with NVIDIA's library next to the program,
    where the game finds it also when Hyprland starts it without our environment."""
    if not dlss:
        subprocess.run(["cargo", "build", "-p", "devilish_game"], cwd=ROOT, check=True)
        return
    sdk = os.environ.get("DLSS_SDK")
    if not sdk:
        raise SystemExit("set DLSS_SDK to the NVIDIA DLSS SDK (docs/DLSS.md), or film with --smaa")
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target" / "dlss"),
               VULKAN_SDK=os.environ.get("VULKAN_SDK", "/usr"))
    subprocess.run(["cargo", "build", "-p", "devilish_game", "--features", "dlss"], cwd=ROOT,
                   env=env, check=True)
    for library in pathlib.Path(sdk).glob("lib/Linux_x86_64/rel/libnvidia-ngx-dlss.so.*"):
        shutil.copy2(library, GAME.parent / library.name)


def film(take, frames, logs, scale, hidden):
    """Runs the game and waits until it is done. Returns the number of pictures."""
    if frames.exists():
        shutil.rmtree(frames)
    frames.mkdir(parents=True)
    data = pathlib.Path(tempfile.mkdtemp(prefix="devilish-film-"))
    settings = {"quality": take.quality, "smoothing": take.smoothing, "motion_blur": False}
    (data / "save.json").write_text(json.dumps({"version": 1, "settings": settings}))
    width, height = (round(side / scale) for side in take.size)
    game = GAME if take.smoothing == "Dlss" else PLAIN
    command = [str(game), "--size", f"{width}x{height}", *take.args, "--film", str(frames)]
    log, done = logs / f"{take.name}.log", logs / f"{take.name}.done"
    done.unlink(missing_ok=True)
    count = take.last - take.first + 1
    limit = 120 + count // 3
    script = logs / f"{take.name}.sh"
    script.write_text(
        "#!/bin/sh\n"
        f"cd {shlex.quote(str(ROOT))}\n"
        f"DEVILISH_DATA={shlex.quote(str(data))} timeout {limit} "
        f"{shlex.join(command)} > {shlex.quote(str(log))} 2>&1\n"
        f"echo $? > {shlex.quote(str(done))}\n"
    )
    script.chmod(0o755)
    try:
        if hidden:
            rule = "{ workspace = 'special:shots silent', no_initial_focus = true }"
            subprocess.run(["hyprctl", "dispatch", f"hl.dsp.exec_cmd('{script}', {rule})"],
                           check=True, capture_output=True)
            deadline = time.time() + limit + 30
            while not done.exists():
                if time.time() > deadline:
                    raise RuntimeError(f"{take.name}: no answer from the game")
                time.sleep(0.5)
        else:
            subprocess.run([str(script)], check=False)
        code = done.read_text().strip()
        if code != "0":
            raise RuntimeError(f"{take.name}: the game ended with {code}, see {log}")
        if take.smoothing == "Dlss" and "DLSS works" not in log.read_text(errors="replace"):
            raise RuntimeError(f"{take.name}: DLSS did not work, see {log} (or film with --smaa)")
    finally:
        shutil.rmtree(data, ignore_errors=True)
    pictures = sorted(frames.glob("[0-9]*.png"))
    if len(pictures) != count:
        raise RuntimeError(f"{take.name}: {len(pictures)} pictures instead of {count}")
    if png_size(pictures[0]) != take.size:
        raise RuntimeError(f"{take.name}: pictures of {png_size(pictures[0])} instead of {take.size}")
    return count


def encode(take, frames, out, cpu, keep):
    """Sound, master video, stills; then the frames go."""
    masters, stills = out / "masters", out / "stills"
    masters.mkdir(parents=True, exist_ok=True)
    stills.mkdir(parents=True, exist_ok=True)
    count = take.last - take.first + 1
    lines = (frames / "cues.txt").read_text().splitlines()
    track, plain = mix.mix(lines, ROOT / "assets" / "audio", count, 60, take.first)
    wav = masters / f"{take.name}.wav"
    mix.write_wav(wav, track)
    # Effects and announcer without music, for the trailer.
    mix.write_wav(masters / f"{take.name}.plain.wav", plain)
    video = (["-c:v", "libx264", "-preset", "slow", "-crf", "14"] if cpu else
             ["-c:v", "h264_nvenc", "-preset", "p7", "-tune", "hq", "-rc", "vbr", "-cq", "16",
              "-b:v", "0", "-maxrate", "120M", "-bufsize", "240M"])
    master = masters / f"{take.name}.mp4"
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-framerate", "60", "-i", str(frames / "%05d.png"),
         "-i", str(wav), *video, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "320k",
         "-movflags", "+faststart", str(master) + ".part.mp4"],
        check=True,
    )
    os.replace(str(master) + ".part.mp4", master)
    for index in take.stills:
        source = frames / f"{index:05d}.png"
        if source.exists():
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(source),
                            str(stills / f"{take.name}_{index:05d}.png")], check=True)
    # The sounds with their pictures, for finding the strongest moments later.
    shutil.copy(frames / "cues.txt", masters / f"{take.name}.cues.txt")
    (masters / f"{take.name}.json").write_text(json.dumps({"key": take.key(), "args": take.args}))
    if not keep:
        shutil.rmtree(frames)
    return take.name


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--only", nargs="*", default=[], help="names of shots, patterns allowed")
    parser.add_argument("--preview", action="store_true", help="960x540 on High, into target/media/preview")
    parser.add_argument("--list", action="store_true", help="only list the takes")
    parser.add_argument("--keep-frames", action="store_true")
    parser.add_argument("--cpu", action="store_true", help="encode with libx264 instead of NVENC")
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--again", action="store_true", help="film again even if a take is done")
    parser.add_argument("--plan", type=pathlib.Path, default=TOOLS / "shots.toml",
                        help="another list of shots, for example for checks")
    parser.add_argument("--gore", nargs="*", default=[], help="only these gore levels, for example full")
    parser.add_argument("--smaa", action="store_true", help="without DLSS, for cards without it")
    args = parser.parse_args()

    plan = tomllib.loads(args.plan.read_text())
    smoothing = "Smaa" if args.smaa else "Dlss"
    todo = list(takes(plan, args.only, args.preview, args.gore, smoothing))
    out = ROOT / "target" / "media" / ("preview" if args.preview else version())
    if args.list:
        for take in todo:
            print(f"{take.name:32} {take.last - take.first + 1:5} pictures  {shlex.join(take.args)}")
        return
    if not args.no_build:
        build(smoothing == "Dlss")
    scale, hidden = screen_scale()
    logs = ROOT / "target" / "media" / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    failed = []
    # Filming uses the graphics card, encoding NVENC and the processor: one of each at a time.
    with ThreadPoolExecutor(max_workers=1) as encoder:
        pending = []
        for take in todo:
            sidecar = out / "masters" / f"{take.name}.json"
            master = out / "masters" / f"{take.name}.mp4"
            done = master.exists() and sidecar.exists() and json.loads(sidecar.read_text())["key"] == take.key()
            if done and not args.again:
                print(f"done already: {take.name}")
                continue
            frames = ROOT / "target" / "media" / "frames" / take.name
            started = time.time()
            try:
                count = film(take, frames, logs, scale, hidden)
            except RuntimeError as error:
                print(f"FAILED {error}", file=sys.stderr)
                failed.append(take.name)
                continue
            print(f"filmed {take.name}: {count} pictures in {time.time() - started:.0f} s", flush=True)
            pending.append(encoder.submit(encode, take, frames, out, args.cpu, args.keep_frames))
        for job in pending:
            try:
                print(f"encoded {job.result()}", flush=True)
            except (subprocess.CalledProcessError, OSError) as error:
                print(f"FAILED encoding: {error}", file=sys.stderr)
                failed.append(str(error))
    if failed:
        sys.exit(f"{len(failed)} takes failed: {', '.join(failed)}")
    print(f"all takes in {out}")


if __name__ == "__main__":
    main()
