"""Draws the interface artwork: frames, seals, candles and the sigil.

Usage: python3 tools/build_ui.py    (needs rsvg-convert)

Sizes are twice the size on a 1920x1080 screen.
"""
import math
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets/ui"
DEFS = """<defs>
<linearGradient id="iron" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4a444c"/><stop offset=".18" stop-color="#262228"/><stop offset=".6" stop-color="#131115"/><stop offset="1" stop-color="#29242b"/></linearGradient>
<linearGradient id="gold" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f0d08a"/><stop offset=".35" stop-color="#b08a3e"/><stop offset=".75" stop-color="#6b4c1b"/><stop offset="1" stop-color="#a27c36"/></linearGradient>
<linearGradient id="blood" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e2463c"/><stop offset=".22" stop-color="#a5151b"/><stop offset=".6" stop-color="#6e0f14"/><stop offset="1" stop-color="#3a0508"/></linearGradient>
<linearGradient id="hurt" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffe9c4"/><stop offset=".4" stop-color="#ff7a3a"/><stop offset="1" stop-color="#a8300c"/></linearGradient>
<radialGradient id="wax" cx=".38" cy=".3" r=".8"><stop offset="0" stop-color="#e84238"/><stop offset=".45" stop-color="#9c1419"/><stop offset="1" stop-color="#4a0509"/></radialGradient>
<radialGradient id="cold" cx=".38" cy=".3" r=".8"><stop offset="0" stop-color="#413c44"/><stop offset=".6" stop-color="#1c191e"/><stop offset="1" stop-color="#0c0a0d"/></radialGradient>
<radialGradient id="flame" cx=".5" cy=".7" r=".6"><stop offset="0" stop-color="#fff6d8"/><stop offset=".4" stop-color="#ffb347"/><stop offset=".8" stop-color="#ff4a1c"/><stop offset="1" stop-color="#ff4a1c" stop-opacity="0"/></radialGradient>
<filter id="soft" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="9"/></filter>
<filter id="shade" x="-.2" y="-.4" width="1.4" height="1.9"><feDropShadow dx="0" dy="5" stdDeviation="5" flood-color="#000" flood-opacity=".75"/></filter>
</defs>"""


def save(name, width, height, body):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}">{DEFS}{body}</svg>'
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rsvg-convert", "-o", str(OUT / f"{name}.png")], input=svg.encode(), check=True)


def points(list_of_points):
    return " ".join(f"{x:.1f},{y:.1f}" for x, y in list_of_points)


def sigil(cx, cy, size, fill, extra=""):
    """The horned D."""
    k = size / 100
    letter = ("M-26,-34 L10,-34 C42,-34 48,-12 48,6 C48,34 30,50 0,50 L-26,50 L-18,42 L-18,-26 Z"
              "M-2,-22 L-2,38 C20,38 30,24 30,6 C30,-12 22,-22 6,-22 Z")
    horns = ("M-20,-32 C-44,-36 -50,-58 -38,-78 C-38,-58 -30,-48 -8,-44 Z"
             "M18,-33 C44,-34 58,-56 46,-80 C46,-60 34,-50 8,-45 Z")
    spike = "M-18,50 L-30,74 L-8,50 Z M-40,4 L-18,-4 L-18,12 Z"
    return f'<g transform="translate({cx} {cy}) scale({k})" fill="{fill}" fill-rule="evenodd" {extra}><path d="{letter}"/><path d="{horns}"/><path d="{spike}"/></g>'


def rivet(x, y, r=7):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="url(#gold)" stroke="#1a1206" stroke-width="2"/><circle cx="{x - r * .3}" cy="{y - r * .35}" r="{r * .28}" fill="#fff3cf"/>'


def curl(x, y, k, flip=1):
    """A thorny tendril."""
    return (f'<g transform="translate({x} {y}) scale({k * flip} {k})" fill="none" stroke="url(#gold)" stroke-width="5" stroke-linecap="round">'
            '<path d="M0,0 C40,-6 74,-26 92,-2 C104,18 74,30 70,10"/><path d="M34,-5 C40,-18 52,-24 62,-26"/><path d="M0,0 C30,10 52,22 60,40"/></g>')


# Health bar, 680 x 60 on screen. The inner end is slanted, the outer one meets the portrait.
outer = [(0, 22), (1230, 22), (1262, 4), (1288, 22), (1344, 60), (1288, 98), (1262, 116), (1230, 98), (0, 98)]
hole = [(16, 38), (1268, 38), (1302, 60), (1268, 82), (16, 82)]
path = "M" + " L".join(f"{x},{y}" for x, y in outer) + " Z M" + " L".join(f"{x},{y}" for x, y in hole) + " Z"
marks = "".join(f'<path d="M{16 + 1286 * i / 10:.0f},38 v12" stroke="#000" stroke-opacity=".55" stroke-width="3"/>' for i in range(1, 10))
save("bar", 1360, 120,
     f'<path d="{path}" fill="url(#iron)" fill-rule="evenodd" filter="url(#shade)"/>'
     f'<polygon points="{points(outer)}" fill="none" stroke="url(#gold)" stroke-width="4"/>'
     f'<polygon points="{points(hole)}" fill="none" stroke="#000" stroke-width="5"/>'
     f'<polygon points="{points(hole)}" fill="none" stroke="url(#gold)" stroke-width="2.5"/>{marks}'
     '<path d="M20,41 H1262" stroke="#fff" stroke-opacity=".16" stroke-width="4"/>'
     + rivet(1262, 22) + rivet(1262, 98) + rivet(1318, 60, 9))
save("blood", 16, 88, '<rect width="16" height="88" fill="url(#blood)"/><rect y="8" width="16" height="9" fill="#fff" opacity=".28"/>')
save("hurt", 16, 88, '<rect width="16" height="88" fill="url(#hurt)"/>')

# Portrait frame, 150 x 150 on screen.
corner = [(30, 6), (270, 6), (294, 30), (294, 270), (270, 294), (30, 294), (6, 270), (6, 30)]
inner = [(40, 24), (260, 24), (276, 40), (276, 260), (260, 276), (40, 276), (24, 260), (24, 40)]
path = "M" + " L".join(f"{x},{y}" for x, y in corner) + " Z M" + " L".join(f"{x},{y}" for x, y in inner) + " Z"
save("portrait", 300, 300,
     f'<path d="{path}" fill="url(#iron)" fill-rule="evenodd"/>'
     f'<polygon points="{points(corner)}" fill="none" stroke="url(#gold)" stroke-width="4"/>'
     f'<polygon points="{points(inner)}" fill="none" stroke="url(#gold)" stroke-width="3"/>'
     + rivet(22, 22) + rivet(278, 22) + rivet(22, 278) + rivet(278, 278))

# Clock, 150 x 150 on screen: a thorned ring.
ring = []
for i in range(48):
    a = 2 * math.pi * i / 48 - math.pi / 2
    r = (146 if i % 12 == 0 else 134) if i % 4 == 0 else (116 if i % 2 else 119)
    ring.append((150 + r * math.cos(a), 150 + r * math.sin(a)))
save("clock", 300, 300,
     f'<polygon points="{points(ring)}" fill="url(#iron)" stroke="url(#gold)" stroke-width="4" stroke-linejoin="miter"/>'
     '<circle cx="150" cy="150" r="98" fill="#0b0a0c" stroke="url(#gold)" stroke-width="5"/>'
     '<circle cx="150" cy="150" r="88" fill="none" stroke="#6e0f14" stroke-width="3"/>')

# Wax seals of the Sin meter, 84 x 84 on screen.
blob = []
for i in range(60):
    a = 2 * math.pi * i / 60
    r = 74 + 2.6 * math.sin(a * 5 + 1) + 2 * math.sin(a * 3 + 2) + 1.4 * math.sin(a * 9)
    blob.append((84 + r * math.cos(a), 84 + r * math.sin(a)))
for name, fill, mark, rim in (("seal_lit", "wax", "#f3b46a", "#ff8a5a"), ("seal_cold", "cold", "#4b444d", "#3a343c")):
    save(name, 168, 168,
         f'<polygon points="{points(blob)}" fill="url(#{fill})" stroke="#0a0506" stroke-width="3" stroke-linejoin="round"/>'
         f'<circle cx="84" cy="84" r="52" fill="none" stroke="#000" stroke-opacity=".45" stroke-width="7"/>'
         f'<circle cx="84" cy="85" r="50" fill="none" stroke="{rim}" stroke-opacity=".35" stroke-width="2.5"/>'
         + sigil(82, 92, 56, "#000", 'opacity=".5"') + sigil(80, 90, 56, mark))

# Candles count won rounds, 34 x 62 on screen.
wax = '<path d="M18,62 C18,56 50,56 50,62 L52,112 L16,112 Z" fill="#d9cdb4"/><path d="M24,60 v30 a4,4 0 0 0 8,0 v-30 Z" fill="#b9aa8a"/><path d="M42,60 v18 a3,3 0 0 0 6,0 v-16 Z" fill="#f1e7d0"/><path d="M8,110 H60 L52,122 H16 Z" fill="url(#gold)"/><path d="M34,60 V48" stroke="#1a1206" stroke-width="3"/>'
save("candle_lit", 68, 124, '<ellipse cx="34" cy="34" rx="24" ry="28" fill="#ff6a1c" opacity=".5" filter="url(#soft)"/>' + wax + '<path d="M34,4 C48,26 46,50 34,52 C22,50 20,28 34,4 Z" fill="url(#flame)"/><path d="M34,24 C40,36 39,48 34,49 C29,48 28,36 34,24 Z" fill="#fff6d8"/>')
save("candle_cold", 68, 124, f'<g opacity=".55">{wax}</g>')

save("sigil", 512, 512, sigil(250, 300, 290, "url(#gold)", 'stroke="#1a1206" stroke-width="2"'))
# Dark band behind announcements.
save("band", 1024, 256, '<defs><linearGradient id="fade"><stop offset="0" stop-opacity="0"/><stop offset=".3" stop-opacity=".8"/><stop offset=".7" stop-opacity=".8"/><stop offset="1" stop-opacity="0"/></linearGradient><linearGradient id="line"><stop offset="0" stop-color="#b08a3e" stop-opacity="0"/><stop offset=".5" stop-color="#f0d08a"/><stop offset="1" stop-color="#b08a3e" stop-opacity="0"/></linearGradient></defs><rect y="30" width="1024" height="196" fill="url(#fade)"/><rect y="28" width="1024" height="4" fill="url(#line)"/><rect y="224" width="1024" height="4" fill="url(#line)"/>')
print("\n".join(sorted(p.name for p in OUT.glob("*.png"))))

# Direction in a move list, pointing right.
save("arrow", 64, 64, '<path d="M8,24 L34,24 L34,10 L58,32 L34,54 L34,40 L8,40 Z" fill="#d9cdb4" stroke="#0b0a0c" stroke-width="3" stroke-linejoin="round"/>')
# Edge of a page: black iron with a thin golden line, meant to be stretched as nine slices.
save("frame", 192, 192, '<rect x="3" y="3" width="186" height="186" rx="6" fill="#0d0b0e" fill-opacity=".9" stroke="#050405" stroke-width="6"/>'
     '<rect x="11" y="11" width="170" height="170" fill="none" stroke="url(#gold)" stroke-width="3"/>'
     + "".join(f'<path transform="translate({x} {y}) rotate({r})" d="M0,0 L34,0 L24,10 L10,10 L10,24 L0,34 Z" fill="url(#gold)" stroke="#1a1206" stroke-width="2"/>' for x, y, r in [(5, 5, 0), (187, 5, 90), (187, 187, 180), (5, 187, 270)]))
