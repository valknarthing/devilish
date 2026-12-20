"""Makes all sounds and the music.

Usage: python3 tools/build_audio.py SOUNDFONT.sf2    (needs numpy, fluidsynth and ffmpeg)

Effects are synthesised here. The score below is played by fluidsynth, FluidR3_GM sounds best.
"""
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/audio"
RATE = 44100
rng = np.random.default_rng(13)


# --- Building blocks -------------------------------------------------------------------------

def seconds(length):
    return np.arange(int(length * RATE)) / RATE


def noise(length, low, high, slope=0.0):
    """Noise between two frequencies, darker with a positive slope."""
    count = int(length * RATE)
    spectrum = np.fft.rfft(rng.standard_normal(count))
    f = np.fft.rfftfreq(count, 1 / RATE)
    shape = 1 / (1 + (low / np.maximum(f, 1)) ** 4) / (1 + (f / high) ** 4)
    shape *= (np.maximum(f, 20) / 1000) ** -slope
    out = np.fft.irfft(spectrum * shape, count)
    return out / np.abs(out).max()


def decay(length, speed, attack=0.001):
    t = seconds(length)
    return np.exp(-t * speed) * np.minimum(t / attack, 1)


def thump(length, start, end, speed):
    """A falling tone, the body of every impact."""
    t = seconds(length)
    f = end + (start - end) * np.exp(-t * 28)
    return np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-t * speed)


def metal(length, base, speed, partials=9, spread=1.0):
    t = seconds(length)
    out = np.zeros_like(t)
    for k in range(partials):
        f = base * (1 + k * 1.37 * spread + rng.uniform(-0.12, 0.12))
        out += np.sin(2 * np.pi * f * t + rng.uniform(0, 6)) * np.exp(-t * speed * (1 + k * 0.35)) / (1 + k * 0.35)
    return out / np.abs(out).max()


def mix(*layers):
    """Layers are (start in seconds, volume, samples)."""
    out = np.zeros(max(int(at * RATE) + len(s) for at, _, s in layers))
    for at, volume, samples in layers:
        start = int(at * RATE)
        out[start:start + len(samples)] += samples * volume
    return out


def room(dry, size, share):
    """A dark, decaying echo."""
    tail = noise(size, 120, 3200, 0.5) * np.exp(-seconds(size) * 5 / size)
    count = len(dry) + len(tail)
    n = 1 << (count - 1).bit_length()
    wet = np.fft.irfft(np.fft.rfft(dry, n) * np.fft.rfft(tail, n), n)[:count]
    out = np.zeros(count)
    out[:len(dry)] = dry * (1 - share)
    return out + wet / np.abs(wet).max() * np.abs(dry).max() * share


def drive(samples, amount):
    return np.tanh(samples / np.abs(samples).max() * amount)


def whoosh(length, low, high, peak=0.55):
    t = seconds(length) / length
    bands = [noise(length, low * 2 ** i, low * 2 ** (i + 1)) for i in range(int(np.log2(high / low)))]
    out = np.zeros(len(t))
    for i, band in enumerate(bands):
        centre = peak + 0.12 * (i / len(bands) - 0.5)
        out += band * np.exp(-((t - centre) / 0.17) ** 2) / (1 + i * 0.3)
    return out / np.abs(out).max()


def wet(length, grains):
    """Squelching: many short falling drops."""
    out = np.zeros(int(length * RATE))
    for _ in range(grains):
        size = rng.uniform(0.012, 0.05)
        f = rng.uniform(180, 1100)
        t = seconds(size)
        drop = np.sin(2 * np.pi * f * t * (1 - 4 * t)) * np.sin(np.pi * t / size)
        at = int(rng.beta(1.3, 3) * (len(out) - len(drop)))
        out[at:at + len(drop)] += drop * rng.uniform(0.3, 1)
    return out / np.abs(out).max()


def crack(length, count, span):
    """Breaking bones: a few hard clicks."""
    out = np.zeros(int(length * RATE))
    for _ in range(count):
        click = noise(0.02, 700, 5200) * decay(0.02, 260, 0.0003)
        at = int(rng.uniform(0, span) * RATE)
        out[at:at + len(click)] += click * rng.uniform(0.5, 1)
    return out / np.abs(out).max()


# --- Effects ---------------------------------------------------------------------------------

def effects():
    sounds = {}
    for i in range(3):
        sounds[f"hit_light_{i}"] = room(drive(mix(
            (0, 1.0, thump(0.16, 210 - 20 * i, 75, 30)), (0, 0.8, noise(0.12, 300, 3800, 0.3) * decay(0.12, 55)),
            (0.004, 0.35, crack(0.08, 2, 0.02))), 1.8), 0.25, 0.12)
        sounds[f"hit_heavy_{i}"] = room(drive(mix(
            (0, 1.3, thump(0.4, 170 - 15 * i, 42, 11)), (0, 1.0, noise(0.22, 160, 2600, 0.5) * decay(0.22, 24)),
            (0.006, 0.6, crack(0.14, 5, 0.06)), (0.02, 0.35, wet(0.3, 24))), 2.6), 0.5, 0.2)
        sounds[f"swing_{i}"] = whoosh(0.26 + 0.05 * i, 260, 4200) * 0.8
        sounds[f"blade_{i}"] = mix((0, 1.0, whoosh(0.42, 180, 5800)), (0.17, 0.10, metal(0.5, 1750 + 190 * i, 9)))
    for i in range(2):
        sounds[f"block_{i}"] = room(mix(
            (0, 0.7, metal(0.5, 620 + 130 * i, 13)), (0, 0.9, thump(0.16, 260, 95, 26)), (0, 0.6, noise(0.06, 900, 7000) * decay(0.06, 80))), 0.5, 0.2)
    sounds["crash"] = room(drive(mix(
        (0, 1.2, thump(0.5, 110, 34, 10)), (0, 0.8, noise(0.35, 80, 1500, 0.6) * decay(0.35, 13)), (0.07, 0.4, crack(0.3, 9, 0.2))), 2.0), 0.6, 0.22)
    sounds["step"] = mix((0, 0.6, thump(0.12, 120, 60, 34)), (0, 0.5, noise(0.1, 200, 2400, 0.4) * decay(0.1, 45)))
    sounds["grab"] = mix((0, 0.9, noise(0.16, 200, 2100, 0.4) * decay(0.16, 24, 0.01)), (0, 0.8, thump(0.14, 150, 70, 26)), (0.05, 0.35, crack(0.15, 4, 0.1)))
    t = seconds(1.1)
    flare = noise(1.1, 140, 5200, 0.4) * (np.exp(-t * 3.4) * np.minimum(t / 0.05, 1))
    sounds["holy"] = room(mix((0, 0.9, flare), (0, 0.5, thump(0.6, 320, 60, 7)), (0.0, 0.35, metal(1.2, 880, 3.2, 6, 0.36))), 1.0, 0.35)
    ghost = sum(np.sin(2 * np.pi * np.cumsum(f * (1 + 0.02 * np.sin(2 * np.pi * 5.2 * t)) * (1 - 0.28 * t)) / RATE) for f in (233, 277, 349, 466))
    sounds["soul"] = room(mix((0, 0.5, ghost / 4 * np.sin(np.pi * np.minimum(t / 1.1, 1)) ** 0.7), (0, 0.7, flare[::-1] * 0.8)), 1.4, 0.5)
    sounds["burst"] = room(drive(mix((0, 1.2, thump(0.7, 240, 38, 7)), (0, 0.9, noise(0.6, 90, 4200, 0.4) * decay(0.6, 8))), 1.9), 0.9, 0.3)
    sounds["choke"] = room(mix((0, 0.8, noise(0.5, 260, 1500, 0.3) * decay(0.5, 9, 0.04) * (0.6 + 0.4 * np.sin(2 * np.pi * 27 * seconds(0.5)))), (0.0, 0.7, sounds["grab"])), 0.5, 0.2)
    sounds["sever"] = room(drive(mix(
        (0, 1.4, thump(0.8, 190, 30, 6)), (0, 1.0, noise(0.35, 200, 5200, 0.3) * decay(0.35, 15)),
        (0.01, 0.9, crack(0.4, 16, 0.16)), (0.05, 0.9, wet(0.9, 120)), (0, 0.4, metal(0.9, 540, 6))), 2.4), 1.4, 0.25)
    sounds["drip"] = wet(1.6, 110) * 0.6
    ice = sum(metal(0.9, f, 5, 5, 0.7) for f in (2100, 2750, 3900))
    sounds["frost"] = room(mix((0, 0.5, ice / 3), (0, 0.7, noise(0.9, 1800, 9000) * decay(0.9, 5, 0.06)), (0.02, 0.4, crack(0.5, 14, 0.4))), 1.2, 0.4)
    sounds["grave"] = room(drive(mix(
        (0, 1.2, thump(0.8, 90, 30, 5)), (0, 0.9, noise(0.8, 60, 900, 0.7) * decay(0.8, 5, 0.02)), (0.03, 0.8, crack(0.7, 26, 0.45))), 1.8), 1.0, 0.3)
    flutter = np.maximum(np.sin(2 * np.pi * 23 * seconds(0.8) * (1 + 0.3 * seconds(0.8))), 0) ** 2
    sounds["bats"] = room(mix((0, 1.0, noise(0.8, 260, 3600, 0.3) * flutter * np.exp(-seconds(0.8) * 3.2)), (0, 0.5, whoosh(0.5, 120, 1900))), 0.9, 0.3)
    chimes = mix(*((i * 0.035, 0.45, metal(0.7, f, 6, 6, 0.5)) for i, f in enumerate((1320, 1760, 2210, 2640, 3300))))
    sounds["crystal"] = room(mix((0, 1.0, chimes), (0, 0.7, crack(0.5, 20, 0.35))), 1.1, 0.35)
    t = seconds(1.3)
    howl = noise(1.3, 220, 900, 0.3) * np.sin(np.pi * t / 1.3) ** 1.5 * (1 + 0.4 * np.sin(2 * np.pi * 7 * t))
    sounds["gale"] = room(mix((0, 0.8, howl), (0.1, 0.35, noise(1.0, 1500, 6000) * np.sin(np.pi * seconds(1.0)) ** 2)), 0.9, 0.25)
    blaze = noise(1.2, 60, 1400, 0.6) * decay(1.2, 3.2, 0.04) * (1 + 0.5 * noise(1.2, 5, 30))
    sounds["fire"] = room(mix((0, 1.0, blaze), (0, 0.6, thump(0.5, 130, 40, 8))), 0.9, 0.25)
    sounds["parry"] = room(mix((0, 1.0, metal(1.4, 1180, 3.6, 10)), (0, 0.6, metal(0.9, 1770, 5, 7)), (0, 0.7, noise(0.05, 1500, 9000) * decay(0.05, 90))), 1.0, 0.25)
    return sounds


# --- Score -----------------------------------------------------------------------------------

BPM = 138
TICKS = 480
BAR = 4 * TICKS
STRINGS, LOW, CHOIR, ORGAN, BRASS, BELL, TIMPANI, TAIKO = range(8)
PROGRAMS = {STRINGS: 48, LOW: 43, CHOIR: 52, ORGAN: 19, BRASS: 61, BELL: 14, TIMPANI: 47, TAIKO: 116}
VOLUMES = {STRINGS: 92, LOW: 112, CHOIR: 96, ORGAN: 70, BRASS: 100, BELL: 84, TIMPANI: 118, TAIKO: 122}
PANS = {STRINGS: 44, LOW: 74, CHOIR: 64, ORGAN: 64, BRASS: 84, BELL: 40, TIMPANI: 56, TAIKO: 68}


def midi(notes, path, bpm):
    """Notes are (tick, channel, pitch, length, velocity). Writes a standard MIDI file."""
    events = [(0, b"\xff\x51\x03" + int(60_000_000 / bpm).to_bytes(3, "big"))]
    for channel, program in PROGRAMS.items():
        events += [(0, bytes([0xC0 | channel, program])), (0, bytes([0xB0 | channel, 7, VOLUMES[channel]])),
                   (0, bytes([0xB0 | channel, 10, PANS[channel]])), (0, bytes([0xB0 | channel, 91, 75]))]
    for tick, channel, pitch, length, velocity in notes:
        events.append((int(tick), bytes([0x90 | channel, pitch, min(velocity, 127)])))
        events.append((int(tick + length), bytes([0x80 | channel, pitch, 0])))
    events.sort(key=lambda event: (event[0], event[1][0] & 0xF0 == 0x90))
    data, now = b"", 0
    for tick, message in events:
        delta, now = tick - now, tick
        parts = [delta & 0x7F]
        while delta := delta >> 7:
            parts.append(0x80 | (delta & 0x7F))
        data += bytes(reversed(parts)) + message
    data += b"\x00\xff\x2f\x00"
    path.write_bytes(b"MThd" + struct.pack(">IHHH", 6, 0, 1, TICKS) + b"MTrk" + struct.pack(">I", len(data)) + data)


def fight_score():
    """32 bars in D, leaning on the flat second. Grows in four steps and loops."""
    n = []
    roots = [38, 38, 39, 38, 38, 41, 39, 37]
    chords = {38: (62, 65, 69), 39: (63, 67, 70), 41: (60, 65, 69), 37: (61, 64, 69)}
    figure = [0, 0, 12, 0, 1, 0, 12, 7]
    for bar in range(32):
        at, root, part = bar * BAR, roots[bar % 8], bar // 8
        eighth = TICKS // 2
        for i, step in enumerate(figure):
            accent = 112 if i in (0, 3, 6) else 84
            n.append((at + i * eighth, LOW, root + step - (12 if step >= 12 else 0), eighth * 0.8, accent))
            if part >= 1:
                n.append((at + i * eighth, STRINGS, root + 12 + step, eighth * 0.7, accent - 12))
                if part == 3:
                    n.append((at + i * eighth + eighth // 2, STRINGS, root + 24 + (step % 12), eighth * 0.4, 78))
        for beat, strong in ((0, 122), (1.5, 96), (3, 110), (3.5, 88)):
            n.append((at + beat * TICKS, TAIKO, 45 if strong > 100 else 52, TICKS, strong))
        if part >= 2 or bar % 4 == 3:
            for i in range(8):
                n.append((at + (2 + i / 4) * TICKS, TAIKO, 57, TICKS / 4, 58 + i * 7))
        n.append((at, TIMPANI, root, TICKS, 108))
        if bar % 8 in (3, 7):
            for i in range(12):
                n.append((at + 2 * TICKS + i * TICKS / 6, TIMPANI, root, TICKS / 6, 56 + i * 6))
        chord = chords[root]
        if part in (1, 3):
            n += [(at, CHOIR, p, BAR * 0.98, 98) for p in chord]
            n += [(at, CHOIR, chord[0] - 12, BAR * 0.98, 92)]
        if part >= 2:
            n += [(at, ORGAN, p - 12, BAR * 0.98, 84) for p in chord]
        if part == 2:
            melody = [(0, 69, 1.5), (1.5, 70, 0.5), (2, 69, 1), (3, 65, 1)] if bar % 2 == 0 else [(0, 63, 2), (2, 62, 2)]
            n += [(at + b * TICKS, CHOIR, p, d * TICKS * 0.96, 110) for b, p, d in melody]
        if part == 3 or bar % 8 == 7:
            for beat in (0, 0.75, 1.5):
                n += [(at + beat * TICKS, BRASS, p - 12, TICKS * 0.4, 116) for p in chord[:2]]
        if bar % 8 == 0:
            n.append((at, BELL, 50, BAR * 2, 120))
    return n, 32


def judgment_score():
    """A slow procession for the moment between defeat and Damnation."""
    n = []
    for bar, (root, chord) in enumerate(((38, (62, 65, 69)), (39, (63, 67, 70)), (37, (61, 64, 70)), (38, (62, 65, 69)))):
        at = bar * BAR
        n += [(at, LOW, root, BAR, 100), (at, ORGAN, root, BAR, 88), (at, ORGAN, root + 12, BAR, 76)]
        n += [(at, CHOIR, p, BAR, 96) for p in chord] + [(at, STRINGS, chord[2] + 12, BAR, 62)]
        n += [(at + b * TICKS, TIMPANI, root, TICKS, v) for b, v in ((0, 112), (0.5, 70), (2, 96), (2.5, 62))]
        n.append((at, BELL, 50, BAR, 112))
    return n, 4


def play(score, bpm, soundfont, folder):
    """Renders a score as a seamless loop: the tail is folded back onto the start."""
    notes, bars = score
    file, wav = folder / "score.mid", folder / "score.wav"
    midi(notes, file, bpm)
    subprocess.run(["fluidsynth", "-ni", "-g", "0.55", "-r", str(RATE), "-F", str(wav), "-o", "synth.reverb.room-size=0.85",
                    "-o", "synth.reverb.level=0.75", "-o", "synth.reverb.width=40", soundfont, str(file)], check=True, capture_output=True)
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", str(wav), "-f", "f32le", "-ac", "2", "-"], check=True, capture_output=True).stdout
    audio = np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float)
    length = round(bars * 4 * 60 / bpm * RATE)
    loop = np.zeros((length, 2))
    loop += np.pad(audio[:length], ((0, max(0, length - len(audio))), (0, 0)))
    tail = audio[length:2 * length]
    loop[:len(tail)] += tail
    return loop


def sting(soundfont, folder, notes, bpm=100):
    """A short musical signal with its full tail."""
    loop = play((notes, 4), bpm, soundfont, folder)
    end = np.nonzero(np.abs(loop).max(1) > 0.004)[0][-1] + 1
    return loop[:end]


def save(name, samples, level):
    samples = np.asarray(samples, float)
    samples = samples / np.abs(samples).max() * level
    channels = 1 if samples.ndim == 1 else 2
    if not name.startswith("music_"):
        fade = min(len(samples) // 4, 400)
        samples[-fade:] = (samples[-fade:].T * np.linspace(1, 0, fade)).T
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", str(channels), "-i", "-",
                    "-c:a", "libvorbis", "-q:a", "5", str(OUT / f"{name}.ogg")], input=samples.astype("<f4").tobytes(), check=True)


def main():
    soundfont = sys.argv[1]
    OUT.mkdir(parents=True, exist_ok=True)
    for name, samples in effects().items():
        save(name, samples, 0.89)
    q = TICKS
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        save("music_fight", play(fight_score(), BPM, soundfont, folder), 0.8)
        save("music_judgment", play(judgment_score(), 58, soundfont, folder), 0.8)
        save("round", sting(soundfont, folder, [(0, BELL, 50, 8 * q, 127), (0, TIMPANI, 38, 2 * q, 120), (0, CHOIR, 50, 3 * q, 90), (0, CHOIR, 57, 3 * q, 90)]), 0.85)
        save("fight", sting(soundfont, folder, [(0, TAIKO, 40, q, 127), (0, TIMPANI, 38, 2 * q, 127)]
                            + [(0, BRASS, p, q, 127) for p in (38, 50, 57, 62)]), 0.9)
        save("victory", sting(soundfont, folder, [(0, TIMPANI, 38, 2 * q, 120)]
                              + [(b * q, c, p, d * q, 112) for b, d, chord in ((0, 1.5, (50, 57, 62, 65)), (1.5, 0.5, (51, 58, 63, 67)), (2, 4, (50, 57, 62, 66))) for p in chord for c in (BRASS, CHOIR, ORGAN)]), 0.85)
        save("damnation", sting(soundfont, folder, [(0, TAIKO, 36, 2 * q, 127), (0, BELL, 38, 8 * q, 127), (0, TIMPANI, 38, 4 * q, 127)]
                                + [(0, c, p, 5 * q, 120) for p in (38, 50, 57, 62, 63) for c in (CHOIR, ORGAN)]), 0.9)
    print("\n".join(sorted(p.name for p in OUT.glob("*.ogg"))))


if __name__ == "__main__":
    main()
