# Asset pipeline

How a character sheet becomes a fighter. Needs `ffmpeg`, Python with `numpy`, and the Meshy MCP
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

## Arena, interface, sound

| Result | Command | Needs |
|---|---|---|
| `assets/arenas/firmament.glb` | `blender -b --factory-startup -P tools/blender/firmament.py -- assets/arenas/firmament.glb` | Blender 5.3 |
| the seven other arenas | `blender -b --factory-startup -P tools/blender/arenas.py -- NAME assets/arenas/NAME.glb` | Blender 5.3 |
| `assets/ui/arenas/*.png` | `tools/build_previews.sh` | a built game, ImageMagick, a display |
| `assets/ui/*.png` | `python3 tools/build_ui.py` | `rsvg-convert` |
| `assets/ui/busts/*.png` | `tools/build_busts.sh` | ImageMagick, a display |
| `assets/audio/*.ogg` | `python3 tools/build_audio.py FluidR3_GM.sf2` | `fluidsynth`, `ffmpeg` |

Portraits are cropped pictures of the model viewer: `VIEW_PORTRAIT=28 VIEW_FOCUS=0,1.72,0.62`.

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
- A tail or another soft part gets `joints` in the recipe: it becomes a chain of bones that
  `move_tail` swings. Have it drawn straight, then the bones fit.
- A clip that jumps forward would carry the fighter through the opponent. `sway` in `clips.json`
  reduces how far the hips leave the spot.
