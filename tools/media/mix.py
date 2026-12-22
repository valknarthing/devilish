#!/usr/bin/env python3
"""Mixes the sound track of a film from its cues.

The film mode of the game (`devilish --film DIR`) plays nothing and writes every sound to
`DIR/cues.txt` instead, with the number of its picture (see the top of
`crates/devilish_game/src/audio.rs`). This script places the sound files of `assets/audio` at
those moments, with their loudness, panning and speed, and writes a 48 kHz stereo WAV file.

    python3 -I tools/media/mix.py DIR/cues.txt out.wav [--plain no_music.wav] [--pictures N] [--fps 60]

Needs numpy and ffmpeg (for reading the OGG files).
"""

import argparse
import pathlib
import subprocess
import sys

import numpy as np

RATE = 48_000
ROOT = pathlib.Path(__file__).resolve().parents[2]


def decibels(value):
    return 10.0 ** (value / 20.0)


class Library:
    """Sound files, read once."""

    def __init__(self, folder):
        self.folder = folder
        self.cache = {}

    def get(self, name):
        if name not in self.cache:
            path = self.folder / f"{name}.ogg"
            raw = subprocess.run(
                ["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-ac", "2",
                 "-ar", str(RATE), "-"],
                check=True, capture_output=True,
            ).stdout
            self.cache[name] = np.frombuffer(raw, dtype=np.float32).reshape(-1, 2)
        return self.cache[name]


def resampled(sound, rate):
    """Plays faster and higher with a rate above 1, as the game does."""
    if abs(rate - 1.0) < 1e-4:
        return sound
    count = int(len(sound) / rate)
    where = np.arange(count) * rate
    index = np.arange(len(sound))
    return np.stack([np.interp(where, index, sound[:, c]) for c in range(2)], axis=1)


def panned(sound, side):
    """From -1 (left) to 1 (right); the middle keeps the loudness of the file."""
    gains = np.minimum(np.sqrt(np.clip([1.0 - side, 1.0 + side], 0.0, 2.0)), 1.0)
    return sound * gains


def add(track, sound, at):
    if at >= len(track):
        return
    if at < 0:
        sound = sound[-at:]
        at = 0
    end = min(len(track), at + len(sound))
    track[at:end] += sound[: end - at]


def ramp(length, start, end):
    return np.linspace(start, end, max(length, 1), dtype=np.float32)


class Channel:
    """Music or announcer: sounds with fades and changes of loudness. As in the game, a new sound
    starts beside the old ones, and a stop ends all of them."""

    def __init__(self, length):
        self.track = np.zeros((length, 2), dtype=np.float32)
        self.playing = []

    def start(self, sound, at, gain, looped, fade_in):
        self.playing.append(dict(sound=sound, start=at, looped=looped,
                                 gains=[(at, 0.0), (at + max(fade_in, 1), gain)]))

    def volume(self, at, gain, fade):
        for playing in self.playing:
            points = playing["gains"]
            now = float(np.interp(at, [p[0] for p in points], [p[1] for p in points]))
            points += [(at, now), (at + max(fade, 1), gain)]

    def stop(self, at, fade):
        self.volume(at, 0.0, fade)
        self.finish(at + fade)

    def finish(self, end):
        """Writes every sound up to `end` and forgets them."""
        for playing in self.playing:
            render(self.track, playing, end)
        self.playing = []


def render(track, playing, end):
    start = playing["start"]
    end = min(end, len(track))
    if end <= start:
        return
    sound = playing["sound"]
    length = end - start
    if playing["looped"]:
        sound = np.tile(sound, (-(-length // len(sound)), 1))
    sound = sound[:length]
    xs = [p[0] for p in playing["gains"]]
    ys = [p[1] for p in playing["gains"]]
    curve = np.interp(np.arange(start, start + len(sound)), xs, ys).astype(np.float32)
    add(track, sound * curve[:, None], start)


def mix(cues, folder, pictures, fps, first):
    length = int(pictures * RATE / fps) + RATE // 2
    library = Library(folder)
    effects = np.zeros((length, 2), dtype=np.float32)
    music = Channel(length)
    voice = Channel(length)
    for line in cues:
        parts = line.split()
        if not parts or parts[0].startswith("#"):
            continue
        frame, kind, args = int(parts[0]), parts[1], parts[2:]
        at = int(max(frame - first, 0) * RATE / fps)
        if kind == "sfx":
            name, volume, side, rate = args[0], float(args[1]), float(args[2]), float(args[3])
            sound = resampled(library.get(name), rate)
            add(effects, panned(sound, side) * decibels(volume), at)
        elif kind == "music":
            name, volume, repeat, fade = args[0], float(args[1]), args[2], int(args[3])
            music.start(library.get(name), at, decibels(volume), repeat == "loop", fade * RATE // 1000)
        elif kind == "music_stop":
            music.stop(at, int(args[0]) * RATE // 1000)
        elif kind == "music_volume":
            music.volume(at, decibels(float(args[0])), int(args[1]) * RATE // 1000)
        elif kind == "voice":
            voice.start(library.get(args[0]), at, decibels(float(args[1])), False, 1)
        elif kind == "voice_stop":
            voice.stop(at, int(args[0]) * RATE // 1000)
        else:
            print(f"mix: unknown cue {kind}", file=sys.stderr)
    for channel in (music, voice):
        channel.finish(length)
    end = int(pictures * RATE / fps)
    track = (effects + music.track + voice.track)[:end]
    # Without music, for films with music of their own such as the trailer.
    plain = (effects + voice.track)[:end]
    # Gentle safety: never clip, whatever comes together.
    for part in (track, plain):
        peak = float(np.max(np.abs(part))) if len(part) else 0.0
        if peak > 0.98:
            part *= 0.98 / peak
    return track, plain


def write_wav(path, track):
    pcm = (np.clip(track, -1.0, 1.0) * 32767.0).astype("<i2")
    import wave

    with wave.open(str(path), "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes(pcm.tobytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("cues", type=pathlib.Path)
    parser.add_argument("output", type=pathlib.Path)
    parser.add_argument("--pictures", type=int, help="length in pictures (default: all PNGs beside the cues)")
    parser.add_argument("--fps", type=int, default=60)
    parser.add_argument("--plain", type=pathlib.Path, help="also write the sounds without music here")
    parser.add_argument("--assets", type=pathlib.Path, default=ROOT / "assets")
    args = parser.parse_args()
    lines = args.cues.read_text().splitlines()
    first = 1
    if lines and lines[0].startswith("# devilish film cues: first picture "):
        first = int(lines[0].split("first picture ")[1].split(",")[0])
    pictures = args.pictures or len(list(args.cues.parent.glob("[0-9]*.png")))
    track, plain = mix(lines, args.assets / "audio", pictures, args.fps, first)
    write_wav(args.output, track)
    if args.plain:
        write_wav(args.plain, plain)
    print(f"mix: {len(track) / RATE:.2f} s to {args.output}")


if __name__ == "__main__":
    main()
