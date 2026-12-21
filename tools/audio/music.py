#!/usr/bin/env python3
"""music.py: the soundtrack, generated with MusicGen on the GPU.

    tools/audio/.venv/bin/python tools/audio/music.py [--only a,b] [--takes N] [--seconds S]
        [--model ID] [--force]

Cues, prompts and seeds are in tools/audio/sounds.yaml (music:). MusicGen writes up to 30 s at a
time; a longer track is continued from its own last seconds. Looping tracks get an end that
flows into their start. Raw takes are cached in art/audio/music/ by a hash of their settings;
the chosen take (`pick`) is finished into assets/audio/<cue>.ogg.

Based on the score of the cables promo (scripts/music.py there).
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
RAW = ROOT / "art/audio/music"
OUT = ROOT / "assets/audio"
# Seconds generated beyond the loop, blended into the start.
SEAM = 4.0


def option(name, default=None):
    a = sys.argv[1:]
    return a[a.index(name) + 1] if name in a else default


def generate(model, processor, prompt, seconds, seed, cfg, device):
    """a first take of up to `chunk` seconds, then continuations from its end"""
    sr = model.config.audio_encoder.sampling_rate
    rate = model.config.audio_encoder.frame_rate
    chunk, overlap = float(cfg["chunk"]), float(cfg["overlap"])
    torch.manual_seed(seed)
    gen = dict(do_sample=True, guidance_scale=float(cfg["guidance"]),
               temperature=float(cfg["temperature"]), top_k=int(cfg["top_k"]))
    inputs = processor(text=[prompt], padding=True, return_tensors="pt").to(device)
    with torch.inference_mode():
        audio = model.generate(**inputs, max_new_tokens=int(min(chunk, seconds) * rate), **gen)
    audio = audio[0, 0].float().cpu().numpy()
    while len(audio) / sr < seconds:
        tail = audio[-int(overlap * sr):]
        need = min(chunk - overlap, seconds - len(audio) / sr + 0.5)
        inputs = processor(audio=tail, sampling_rate=sr, text=[prompt], padding=True,
                           return_tensors="pt").to(device)
        if "input_values" in inputs:
            inputs["input_values"] = inputs["input_values"].to(model.dtype)
        with torch.inference_mode():
            out = model.generate(**inputs, max_new_tokens=int(need * rate), **gen)
        new = out[0, 0].float().cpu().numpy()[len(tail):]
        x = int(0.05 * sr)
        if len(new) <= x:
            break
        ramp = np.linspace(0.0, 1.0, x, dtype=np.float32)
        audio[-x:] = audio[-x:] * (1 - ramp) + new[:x] * ramp
        audio = np.concatenate([audio, new[x:]])
        print(f"  {len(audio) / sr:.0f} / {seconds:.0f} s", flush=True)
    return audio[: int(seconds * sr)], sr


def dropout(audio, sr):
    """the first 2 s window far below the take's median level: a continuation lost the music"""
    w = int(2 * sr)
    rms = [float(np.sqrt(np.mean(audio[i:i + w] ** 2)) + 1e-9) for i in range(w, len(audio) - 2 * w, w)]
    if not rms:
        return None
    med = float(np.median(rms))
    return next((2 + 2 * k for k, r in enumerate(rms) if 20 * np.log10(r / med) < -14), None)


def envelope(audio, sr):
    """onsets at 100 per second: where the beats are"""
    hop = sr // 100
    frames = len(audio) // hop
    energy = np.sqrt(np.mean(audio[: frames * hop].reshape(frames, hop) ** 2, axis=1))
    flux = np.maximum(np.diff(energy, prepend=energy[0]), 0)
    return (flux - flux.mean()) / (flux.std() + 1e-9)


def loop(audio, sr):
    """cuts the take where its continuation best matches its start, and blends the generated
    seconds after the cut into the start: played in a loop, the end runs into the beginning"""
    seam = int(SEAM * sr)
    env = envelope(audio, sr)
    look = 400                                              # 4 s of onsets compared
    first = env[:look]
    latest = (len(audio) - seam) * 100 // sr - look
    earliest = int(latest * 0.8)
    scores = [float(np.dot(env[c:c + look], first)) for c in range(earliest, latest)]
    cut = (earliest + int(np.argmax(scores))) * sr // 100
    out = audio[:cut].copy()
    ramp = np.sqrt(np.linspace(0.0, 1.0, seam, dtype=np.float32))
    out[:seam] = audio[:seam] * ramp + audio[cut:cut + seam] * ramp[::-1]
    return out


def finish(raw, out, looped):
    """44.1 kHz stereo Vorbis at -16 LUFS; a loop keeps its ends, other tracks fade out"""
    af = "loudnorm=I=-16:TP=-1.5:LRA=11,aresample=44100"
    if not looped:
        length = sf.info(raw).duration
        af = f"afade=t=out:st={max(0.0, length - 2.5):.2f}:d=2.5," + af
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(raw), "-af", af, "-ac", "2",
                    "-c:a", "libvorbis", "-q:a", "6", str(out)], check=True)


def beats(raw, out):
    """how hard the drums hit, one byte per 1/30 s: the logo of the menus moves to it"""
    audio, sr = sf.read(raw, dtype="float32")
    n, frames = 2048, int(len(audio) * 30 / sr)
    padded, window = np.pad(audio, n // 2, "wrap"), np.hanning(n)
    spectrum = np.log1p([np.abs(np.fft.rfft(padded[i * sr // 30:][:n] * window)) for i in range(frames)])
    low = np.fft.rfftfreq(n, 1 / sr) < 4000
    rise = np.maximum(0, np.diff(spectrum, axis=0, prepend=spectrum[-1:]))[:, low].mean(1)
    hit = np.clip(rise / np.percentile(rise, 97), 0, 1) ** 2
    level, levels = 0.0, np.zeros(frames)
    for i in list(range(frames)) * 2:                       # twice, so that the end leads into the start
        level = levels[i] = max(hit[i], level * 0.8)
    out.write_bytes((levels * 255).astype(np.uint8).tobytes())


def main():
    book = yaml.safe_load((ROOT / "tools/audio/sounds.yaml").read_text())
    cfg = book["music"]
    only = set(option("--only", "").split(",")) - {""}
    takes = int(option("--takes", "1"))
    model_id = option("--model", cfg["model"])
    force = "--force" in sys.argv
    RAW.mkdir(parents=True, exist_ok=True)
    manifest_file = RAW / "manifest.json"
    manifest = json.loads(manifest_file.read_text()) if manifest_file.exists() else {}

    jobs = []
    # Stingers are short cues of their own, never looped.
    for name, cue in {**cfg["cues"], **cfg.get("stingers", {})}.items():
        if only and name not in only:
            continue
        seconds = float(option("--seconds", cue["seconds"]))
        length = seconds + (SEAM + 6 if cue.get("loop") else 0)
        prompt = f"{cue['prompt']}, {cfg['style']}"
        for take in range(takes):
            seed = int(cue["seed"]) + 100 * take
            key = json.dumps([model_id, prompt, seed, length,
                              {k: cfg[k] for k in ("guidance", "temperature", "top_k", "chunk", "overlap")}])
            h = hashlib.sha256(key.encode()).hexdigest()[:10]
            jobs.append((name, cue, prompt, seed, length, RAW / f"{name}-{h}.wav"))

    todo = [job for job in jobs if force or not job[5].exists()]
    if todo:
        from transformers import AutoProcessor, MusicgenForConditionalGeneration
        processor = AutoProcessor.from_pretrained(model_id)
        model = MusicgenForConditionalGeneration.from_pretrained(model_id, torch_dtype=torch.float16).to("cuda")
        for name, cue, prompt, seed, length, raw in todo:
            for _ in range(4):
                print(f"{name}: {length:.0f} s, seed {seed}, {model_id}", flush=True)
                audio, sr = generate(model, processor, prompt, length, seed, cfg, "cuda")
                gap = dropout(audio, sr)
                if gap is None:
                    break
                print(f"  falls silent at {gap} s: another take", flush=True)
                seed += 1000
            if cue.get("loop"):
                audio = loop(audio, sr)
            sf.write(raw, audio, sr)
            manifest[raw.name] = {"cue": name, "model": model_id, "prompt": prompt, "seed": seed,
                                  "seconds": round(len(audio) / sr, 2), "loop": bool(cue.get("loop"))}
            manifest_file.write_text(json.dumps(manifest, indent=1))

    for name, cue, *_ in jobs:
        pick = cue.get("pick")
        if pick and (RAW / pick).exists():
            finish(RAW / pick, OUT / f"{name}.ogg", bool(cue.get("loop")))
            if cue.get("beat"):
                beats(RAW / pick, OUT / f"{name}.beat")
            print(f"{name}.ogg from {pick}")
    print(f"{len(jobs)} takes in art/audio/music/")


if __name__ == "__main__":
    main()
