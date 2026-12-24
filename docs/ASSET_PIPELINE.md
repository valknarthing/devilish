# Asset pipeline

How a character sheet becomes a fighter. Needs Python with `numpy`, `scipy` and Pillow, and the Meshy MCP
for the generating steps. Only arenas need Blender.

| Step | Tool | Result |
|---|---|---|
| 1. Crop the views of the sheet | `ffmpeg` | `art/crops/<id>/` |
| 2. Clean up: T-pose, no weapon, no wings | Meshy image to image, `nano-banana-pro` (9) | `art/edits/<id>/` |
| 3. Model, 30,000 triangles, PBR | Meshy image to 3D, `meshy-t2.5` with `meshy-7` texture, 4K (15) | `art/raw/<id>/body.glb`, not in git |
| 4. Rig, walk and run | Meshy rig (5) | `art/raw/<id>/rig/` |
| 5. Attachments: weapon, wings | steps 2 and 3 with fewer triangles (21 each) | `art/raw/<id>/*.glb` |
| 6. Clips | Meshy animate (3 each), then `tools/strip_clips.py` | `art/raw/<id>/clips.glb` |
| 7. Build | `tools/build_fighter.py` | `assets/models/<id>.glb` |
| 8. Timing | by hand | `assets/looks/<id>.ron` |

Numbers in brackets are credits. Every call is logged in `art/manifest.json`. The rigged file of
step 4 contains the mesh and full textures of step 3, so `body.glb` is not committed.

```sh
python3 tools/build_fighter.py art/fighters/lucifer.json assets/models/lucifer.glb
cargo run --example view -- assets/models/lucifer.glb out.png             # four sides
cargo run --example view -- assets/models/lucifer.glb out.png 4 0.2,0.4   # fifth clip at 20% and 40%
```

`art/fighters/clips.json` lists the clips all fighters share: file, index and the rig they were made
for. The build also cuts the head off and caps the wound. The result holds the parts `Head_on`,
`Stump` and `Head_loose`, and the game shows what is needed.

The list `paint` in a recipe gives every material its own colour: `tools/paint.py` tells metal,
engraved edges, cloth, leather, skin and hair apart by the metal map, the original colours, the
bones and the place on the body. It starts from the raw textures, so change a colour and build again.
The raw normal maps are almost flat, so the script carves the drawn engravings into them. It also
writes two maps for `assets/shaders/fighter.wesl`: the kinds of material (red: how open a place
lies, green: cloth, blue: how much light shines through; stored as the occlusion) and the glow.
Bodies have 4K colours and relief; qualities below High load half of that.

`eyes` in a recipe replaces the crumpled eyes of the model with round ones: `at` holds the places of
the pupils in metres, measured in a front view with `VIEW_PORTRAIT=0 VIEW_FOCUS=0,HEIGHT,0.12`,
`radius` and `open` (half width and height between the lids) are millimetres. `ember` makes burning
points for empty sockets.

`mouth` gives the head shapes for expressions (`tools/face.py`): `at` is the middle of the line where
the lips meet, in metres, `wide` half the width of the mouth and `chin` the distance from the mouth
down to the chin, in millimetres; `strength` scales every shape, for big or deeply furrowed faces. Measure them in the same front view, with `VIEW_FOCUS=0,HEIGHT,0.16`
a picture of 960 pixels holds 60 pixels to the centimetre. Brows and cheeks are placed from the eyes.
The game mixes the shapes by mood, see `face.rs`; `--face anger` shows the result in close-up.
Then renew the pictures: `tools/build_portraits.sh` and `tools/build_busts.sh`.

## Arena, interface, sound

| Result | Command | Needs |
|---|---|---|
| `assets/arenas/firmament.glb` | `blender -b --factory-startup -P tools/blender/firmament.py -- assets/arenas/firmament.glb` | Blender 5.3 |
| the seven other arenas | `blender -b --factory-startup -P tools/blender/arenas.py -- NAME assets/arenas/NAME.glb` | Blender 5.3 |
| `assets/arenas/*.probe` | `target/debug/devilish --mute --arena NAME --probe assets/arenas/NAME.probe` | a built game, a display |
| `assets/ui/arenas/*.png` | `tools/build_previews.sh` | the game built with DLSS, an RTX card, ImageMagick |
| `assets/ui/*.png` | `python3 tools/build_ui.py` | `rsvg-convert` |
| `assets/ui/busts/*.png` | `tools/build_busts.sh` | ImageMagick, a display |
| `assets/ui/logo_*.png`, `icon.png`, `docs/images/logo.png`, `icon.ico` | `tools/build_logo.sh` | Blender 5.3, ImageMagick |
| `assets/audio/music_*.ogg`, stingers, `music_title.beat` (moves the logo) | `tools/audio/.venv/bin/python -I tools/audio/music.py [--only CUES] [--takes N]` | an NVIDIA GPU with 12 GB, `ffmpeg` |
| `assets/audio/*.ogg`, effects | `HF_TOKEN=... tools/audio/.venv/bin/python -I tools/audio/sfx.py [--only CUES]` | an NVIDIA GPU, a Hugging Face token, `ffmpeg` |
| `assets/audio/say_*.ogg`, the announcer | `ELEVENLABS_API_KEY=... tools/audio/.venv/bin/python -I tools/audio/voice.py [--only LINES]` | an ElevenLabs account; costs credits; `ffmpeg` with rubberband |
| older sounds and the fallback music | `python3 tools/build_audio.py FluidR3_GM.sf2` | `fluidsynth`, `ffmpeg` |
| marketing media: screenshots, videos, trailer, store pictures, terminal tapes (`target/media/`), the marketing page (`site/`), see `docs/MEDIA.md` | `cargo xtask media [shoot\|stills\|cut\|tapes\|site]` | a built game, Python with numpy, `ffmpeg`, ImageMagick, VHS, pnpm |

Weapons, bones, rubble and other small things in all arenas come from `tools/blender/clutter.py`.
What is seen from close in the Damnations (weapons, crystals, clock, window, candles, tree) is made in
`tools/blender/forge.py`, which also paints their surfaces and loads the models in `art/raw/props/`.
Fire bowls, steps, the halo, lava and frozen waterfalls are in `tools/blender/scenery.py`. Its random
numbers are its own, so changes there do not move anything else.
Woven cloth, wood, tracery, the garden behind the ball room, far towers and all animals are in
`tools/blender/decor.py`.
Rubies, stones, ice and flesh that fly around are in `assets/models/pieces.glb`:
`blender -b --factory-startup -P tools/blender/pieces.py -- assets/models/pieces.glb`.
The game finds them by their number, so their order must stay.
After rebuilding an arena, renew its probe and its preview.

Portraits are cropped pictures of the model viewer: `VIEW_PORTRAIT=28 VIEW_FOCUS=0,1.72,0.62`.

## Generated sound

`tools/audio/sounds.yaml` holds every cue: prompt, seed, length, loudness, and the chosen take
(`pick`). Music comes from MusicGen (`music.py`), sound effects from Stable Audio Open (`sfx.py`).
Set up the environment once:

```sh
uv venv -p 3.11 tools/audio/.venv && uv pip install -p tools/audio/.venv -r tools/audio/requirements.txt
```

Stable Audio Open is gated: accept its terms on Hugging Face and pass a token as `HF_TOKEN`. The
graphics card does one model at a time, so close the game while generating.

1. Generate takes. They land in `art/audio/music/` or `art/audio/sfx/`, with a `manifest.json` of
   model, prompt and seed. A take is only made again when its settings change.
2. Listen: `python3 -I tools/audio/audition.py target/audition/index.html` writes a page with the
   current sound and all takes, playable on any device.
3. Write the chosen takes as `pick` into `sounds.yaml` and run the script again: it finishes them
   into `assets/audio/`. Themes loop: `music.py` finds a loop point and blends the end into the start.

The game plays `music_<arena>` in each arena, `music_title` in the menus, `music_judgment` once a match
is decided, `music_victory` once when a player wins and `music_ending` after Arcade. A missing track falls back
to `music_fight` or `music_judgment`.

The announcer speaks with a voice designed on ElevenLabs (`voice.py --design` makes candidates,
`voice.voice` in `sounds.yaml` is the chosen one, saved in the account). The script cuts the silence
away, shortens slow takes to `most` seconds, and adds a deeper second voice and a hall. Lines:
`say_round_1` to `5`, `say_round_last`, `say_fight`, `say_wins_<fighter>`, `say_untouched`, `say_draw`,
`say_judgment`, `say_damnation`, `say_stage`, `say_rise`. A missing line is skipped.

## Blender from Claude Code

`.mcp.json` starts Blender's own [MCP server](https://projects.blender.org/lab/blender_mcp), pinned to
one commit. It needs the add-on of the same project in Blender, and a running server: start it in
the add-on's settings, or without a window:

```sh
blender -b --online-mode --command blender_mcp --port 9876
```

It runs any Python code in Blender, so start it only while it is needed.

## Findings

- **Clips are shared.** A clip bought for one rig works on every other. Copying rotations is not
  enough, because arms rest in different poses. `retarget` transfers them in world space after
  aligning arms and legs. Measured against Meshy's own walk and run for the second rig, before legs
  were aligned as well, hands were 3 to 4 cm off, the worst joint 7.5 cm, and feet turned at most 1.3 degrees.
- **Hands come out open**, even if the picture shows fists. `fist` bends the fingers around a bar
  and returns where a weapon goes.
- `meshy-t2.5` takes a single picture. It invented good backs for both pilot fighters.
- Meshy invents details on the back that the picture does not show. The Lord got a hair bun:
  `smooth` in `art/fighters/lord.json` presses such a bump onto the skull.
- Choose the `hit` time by the tip of the weapon, not by the hand.
- Eyelids are painted by `fighter.wesl` over the round eyes. Their colour is taken from the skin around
  the eyes and stored in the place of the occlusion of the material `Eyes`.
- Loose cloth gets a `cloth` entry in the recipe: the height of the belt and the directions of the
  strands of bones. `tools/cloth.py` finds the cloth by its thickness; a solid wedge has to be named
  with a box (`add`). `cloth.rs` swings the strands.
- A tail or another soft part gets `joints` in the recipe: it becomes a chain of bones that
  `move_tail` swings. Have it drawn straight, then the bones fit.
- A clip that jumps forward would carry the fighter through the opponent. `sway` in `clips.json`
  reduces how far the hips leave the spot.
