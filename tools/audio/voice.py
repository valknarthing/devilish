#!/usr/bin/env python3
"""voice.py: the announcer, spoken by a voice designed with ElevenLabs. Costs credits.

    ELEVENLABS_API_KEY=... tools/audio/.venv/bin/python -I tools/audio/voice.py [--only a,b] [--design]

Settings are in tools/audio/sounds.yaml (voice:). `--design` makes three candidates for each voice
description in art/audio/voice/, to be chosen on the audition page (tools/audio/audition.py).
Without it every line gets `takes` versions there, and the one named by `pick` (else the first) is
finished into assets/audio/. Takes that exist are not paid for again.
"""
import base64
import hashlib
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf
import yaml

ROOT = Path(__file__).resolve().parents[2]
RAW = ROOT / "art/audio/voice"
OUT = ROOT / "assets/audio"
API = "https://api.elevenlabs.io/v1"
# A hall around the voice, and the same voice a fourth lower underneath it.
HELL = ("[0:a]aresample=44100,asplit=3[a][b][c];"
        "[b]rubberband=pitch=0.749:formant=shifted,volume=-5dB[low];"
        "[c]rubberband=pitch=0.944:formant=shifted,adelay=14,volume=-9dB[twin];"
        "[a][low][twin]amix=inputs=3:normalize=0,highpass=f=45,equalizer=f=110:t=q:w=1:g=3,"
        "acompressor=threshold=0.12:ratio=4:attack=4:release=120:makeup=2,asoftclip=type=tanh,"
        "apad=pad_dur=0.9,aecho=0.9:0.5:43|71|113|167|241:0.22|0.18|0.14|0.1|0.07[out]")


def option(name, default=None):
    a = sys.argv[1:]
    return a[a.index(name) + 1] if name in a else default


def post(path, body):
    """The answer of the API, and what it cost."""
    request = urllib.request.Request(f"{API}/{path}", json.dumps(body).encode(), {
        "xi-api-key": os.environ["ELEVENLABS_API_KEY"], "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(request, timeout=180) as answer:
            return answer.read(), answer.headers.get("character-cost", "?")
    except urllib.error.HTTPError as error:
        sys.exit(f"{path}: HTTP {error.code}: {error.read().decode()[:500]}")


def ffmpeg(*args):
    return subprocess.run(["ffmpeg", "-nostats", "-y", *map(str, args)], check=True, capture_output=True,
                          text=True).stderr


def treat(raw, out, level=-16, most=None):
    """The dry speech without silence around it, at most `most` seconds long, in the hall of hell at
    `level` LUFS. Returns the length of the speech."""
    ffmpeg("-i", raw, "-ac", 1, "-ar", 44100, out)
    dry, sr = sf.read(out)
    loud = np.flatnonzero(np.abs(dry) > np.abs(dry).max() * 0.03)
    dry = dry[max(0, loud[0] - sr // 200):loud[-1] + sr // 50]
    sf.write(out, dry, sr)
    length = len(dry) / sr
    pace = max(1.0, length / most) if most else 1.0
    wet = out.with_suffix(".wet.wav")
    ffmpeg("-i", out, "-filter_complex", HELL.replace("[0:a]", f"[0:a]atempo={pace:.3f},"), "-map", "[out]",
           "-c:a", "pcm_f32le", wet)
    gain = 0.0
    for _ in range(4):
        ffmpeg("-i", wet, "-af", f"volume={gain:.2f}dB,alimiter=limit=0.84:attack=1:release=60:level=disabled",
               "-ar", 44100, out)
        found = [line.split()[1] for line in ffmpeg("-i", out, "-af", "ebur128", "-f", "null", "-").splitlines()
                 if line.strip().startswith("I:")]
        gain += level - float(found[-1])
    wet.unlink()
    return length / pace


def design(cfg, only, manifest):
    for name, voice in cfg["designs"].items():
        if only and name not in only:
            continue
        body = {"model_id": cfg["designer"], "voice_description": voice["text"], "text": cfg["sample"],
                "seed": voice["seed"], "guidance_scale": cfg["guidance"]}
        h = hashlib.sha256(json.dumps(body).encode()).hexdigest()[:10]
        if (RAW / f"voice_{name}-{h}-1.wav").exists():
            continue
        answer, cost = post("text-to-voice/design", body)
        previews = json.loads(answer)["previews"]
        for k, preview in enumerate(previews, 1):
            raw = RAW / f"voice_{name}-{h}-{k}.mp3"
            raw.write_bytes(base64.b64decode(preview["audio_base_64"]))
            path = raw.with_suffix(".wav")
            treat(raw, path)
            manifest[path.name] = {"cue": f"voice_{name}", "model": cfg["designer"], "prompt": voice["text"],
                                   "seed": voice["seed"], "take": k, "seconds": preview["duration_secs"],
                                   "voice": preview["generated_voice_id"]}
        print(f"{name}: {len(previews)} voices, {cost} credits", flush=True)
        (RAW / "manifest.json").write_text(json.dumps(manifest, indent=1))


def speak(cfg, only, manifest):
    lines = {name: line for name, line in cfg["lines"].items() if not only or name in only}
    jobs = []
    for name, line in lines.items():
        h = hashlib.sha256(json.dumps([cfg["voice"], cfg["model"], line["text"]]).encode()).hexdigest()[:10]
        line["files"] = [RAW / f"{name}-{h}-{k + 1}.wav" for k in range(cfg["takes"])]
        jobs += [(name, line, k, path) for k, path in enumerate(line["files"])]

    def make(job):
        name, line, k, path = job
        raw, cost = path.with_suffix(".mp3"), 0
        if not raw.exists():
            answer, cost = post(f"text-to-speech/{cfg['voice']}?output_format=mp3_44100_192",
                                {"text": line["text"], "model_id": cfg["model"], "seed": k + 1})
            raw.write_bytes(answer)
        seconds = treat(raw, path, cfg["level"], line["most"])
        manifest[path.name] = {"cue": name, "model": cfg["model"], "prompt": line["text"], "seed": k + 1,
                               "take": k + 1, "seconds": round(seconds, 2), "voice": cfg["voice"]}
        return int(cost)

    with ThreadPoolExecutor(4) as pool:
        costs = list(pool.map(make, jobs))
    (RAW / "manifest.json").write_text(json.dumps(manifest, indent=1, sort_keys=True))
    for name, line in lines.items():
        ffmpeg("-i", line["files"][line.get("pick", 1) - 1], "-c:a", "libvorbis", "-q:a", 6, OUT / f"{name}.ogg")
    print(f"{len(lines)} lines, {len(jobs)} takes, {sum(costs)} credits")


def main():
    cfg = yaml.safe_load((ROOT / "tools/audio/sounds.yaml").read_text())["voice"]
    only = set(option("--only", "").split(",")) - {""}
    RAW.mkdir(parents=True, exist_ok=True)
    file = RAW / "manifest.json"
    manifest = json.loads(file.read_text()) if file.exists() else {}
    if "--design" in sys.argv:
        design(cfg, only, manifest)
    else:
        speak(cfg, only, manifest)


if __name__ == "__main__":
    main()
