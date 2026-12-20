#!/usr/bin/env python3
"""sfx.py: the sound effects, generated with Stable Audio Open on the GPU.

    HF_TOKEN=... tools/audio/.venv/bin/python -I tools/audio/sfx.py [--only a,b] [--force]

Cues, prompts and seeds are in tools/audio/sounds.yaml (sfx:). Every cue gets `takes` versions in
art/audio/sfx/, cleaned up: silence before the sound cut away, a short fade at the end, peak at
-1 dB. The chosen takes (`pick`, a list for sounds with variants) are finished into
assets/audio/<cue>.ogg, or <cue>_0.ogg, <cue>_1.ogg and so on, at the cue's `level`.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
import soundfile as sf
import torch
import yaml

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "art/audio/sfx"
OUT = ROOT / "assets/audio"


def option(name, default=None):
    a = sys.argv[1:]
    return a[a.index(name) + 1] if name in a else default


def clean(audio, sr, seconds):
    """mono, from the first sound on, faded out, peak at -1 dB"""
    mono = audio.mean(axis=0)
    loud = np.abs(mono) > np.abs(mono).max() * 0.06
    start = max(0, int(np.argmax(loud)) - int(0.004 * sr))
    mono = mono[start:start + int(seconds * sr)]
    fade = min(len(mono) // 3, int(0.12 * sr))
    mono[-fade:] *= np.linspace(1.0, 0.0, fade) ** 2
    mono[: int(0.003 * sr)] *= np.linspace(0.0, 1.0, int(0.003 * sr))
    return mono / (np.abs(mono).max() + 1e-9) * 0.89


def loudness(path):
    """integrated loudness in LUFS, measured by ffmpeg"""
    run = subprocess.run(["ffmpeg", "-nostats", "-i", str(path), "-af", "ebur128", "-f", "null", "-"],
                         capture_output=True, text=True)
    found = [line.split()[1] for line in run.stderr.splitlines() if line.strip().startswith("I:")]
    value = float(found[-1]) if found else -70.0
    return value if value > -69 else None


def finish(raw, out, level):
    """Vorbis at the cue's loudness. Short, loud sounds get a compressor and a limiter; the gain is
    corrected by measuring the result, up to four times."""
    target = level - 6
    peak = 20 * np.log10(np.abs(sf.read(raw)[0]).max() + 1e-9)
    room = -1 - peak
    gain = target - (loudness(raw) or target - 6)
    for _ in range(4):
        # At most 12 dB above what the peak allows.
        gain = min(gain, room + 12)
        squeeze = "acompressor=threshold=0.3:ratio=3:attack=5:release=90," if gain > room + 2 else ""
        af = (f"volume={gain:.2f}dB,{squeeze}alimiter=limit=0.71:attack=1:release=60:level=disabled,"
              "aresample=44100")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(raw), "-af", af, "-ac", "1",
                        "-c:a", "libvorbis", "-q:a", "6", str(out)], check=True)
        miss = target - (loudness(out) or target)
        if abs(miss) < 0.7 or gain >= room + 12:
            break
        gain += miss


def main():
    cfg = yaml.safe_load((ROOT / "tools/audio/sounds.yaml").read_text())["sfx"]
    only = set(option("--only", "").split(",")) - {""}
    force = "--force" in sys.argv
    RAW.mkdir(parents=True, exist_ok=True)
    manifest_file = RAW / "manifest.json"
    manifest = json.loads(manifest_file.read_text()) if manifest_file.exists() else {}
    jobs = []
    for name, cue in cfg["cues"].items():
        if only and name not in only:
            continue
        prompt = f"{cue['prompt']}, {cfg['style']}"
        key = json.dumps([cfg["model"], prompt, cfg["negative"], cue["seed"], cue["seconds"],
                          cfg["steps"], cfg["guidance"], cfg["takes"]])
        h = hashlib.sha256(key.encode()).hexdigest()[:10]
        files = [RAW / f"{name}-{h}-{k + 1}.wav" for k in range(cfg["takes"])]
        jobs.append((name, cue, prompt, files))

    todo = [job for job in jobs if force or not all(f.exists() for f in job[3])]
    if todo:
        from diffusers import StableAudioPipeline
        pipe = StableAudioPipeline.from_pretrained(cfg["model"], torch_dtype=torch.float16).to("cuda")
        sr = pipe.vae.sampling_rate
        for name, cue, prompt, files in todo:
            print(f"{name}: {len(files)} takes", flush=True)
            # A little longer than needed: the sound may start late.
            length = float(cue["seconds"]) + 1.5
            for k, path in enumerate(files):
                seed = int(cue["seed"]) + 1000 * k
                generator = torch.Generator("cuda").manual_seed(seed)
                with torch.inference_mode():
                    audio = pipe(prompt, negative_prompt=cfg["negative"], num_inference_steps=cfg["steps"],
                                 guidance_scale=cfg["guidance"], audio_end_in_s=length,
                                 generator=generator).audios[0]
                sf.write(path, clean(audio.float().cpu().numpy(), sr, float(cue["seconds"])), sr)
                manifest[path.name] = {"cue": name, "model": cfg["model"], "prompt": prompt,
                                       "seed": seed, "take": k + 1, "seconds": float(cue["seconds"])}
            manifest_file.write_text(json.dumps(manifest, indent=1))

    for name, cue, prompt, files in jobs:
        picks = cue.get("pick")
        if picks is None:
            continue
        versions = isinstance(picks, list)
        picks = picks if versions else [picks]
        # Versions left over from an earlier, longer list would still be played.
        for old in OUT.glob(f"{name}_*.ogg"):
            if versions and old.stem.removeprefix(f"{name}_").isdigit():
                old.unlink()
        for i, number in enumerate(picks):
            target = f"{name}_{i}.ogg" if versions else f"{name}.ogg"
            finish(files[int(number) - 1], OUT / target, float(cue["level"]))
            print(f"{target} from take {number}")
    print(f"{sum(len(j[3]) for j in jobs)} takes in art/audio/sfx/")


if __name__ == "__main__":
    main()
