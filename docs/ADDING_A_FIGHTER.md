# Adding a fighter

Most of a fighter is data. A new one needs a model, two text files, pictures, an arena, and entries
in three lists. `cargo xtask check-assets` names everything that is still missing.

The selection screen shows eight fighters in two rows of four. A ninth also needs a new layout in
`select` (`crates/devilish_game/src/pages.rs`), and the arcade ladder gets one circle longer.

## 1. Model

Follow [ASSET_PIPELINE.md](ASSET_PIPELINE.md) up to `assets/models/<id>.glb`. The recipe is
`art/fighters/<id>.json`: body, fists, and attachments such as a weapon or wings. All shared clips
come along on their own, so a fighter can be animated without buying motions.

Generating models costs Meshy credits. Agree on the price before every batch.

## 2. Rules: `assets/fighters/<id>.ron`

Copy the file of a fighter with a similar style. Distances are millimetres, times are frames (60 per
second), speeds are millimetres per frame.

```ron
(
    id: "lp", name: "Bone Jab", total: 22,
    trigger: (button: LP),
    // Active in frames 7 to 9: centre 640 forward, from 1300 up, 760 wide, 280 high.
    hits: [(from: 7, to: 9, area: (640, 1300, 760, 280), damage: 33, level: High,
            hit_stun: 18, block_stun: 13, push: 30, hit_stop: 6)],
    cancel: (8, 17),
)
```

| Field | Meaning |
|---|---|
| `trigger` | `motion` (directions), `hold`, `button` |
| `stance` | `Crouch` or `Air`, standing if left out |
| `follows` | The move exists only after these moves |
| `enhanced` | Move that replaces this one when Block is pressed early, normally with `cost: 100` |
| `throw`, `projectile`, `counter`, `warp`, `armor`, `invincible` | Special abilities |
| `style` | How the computer plays: `rush`, `zone`, `air`, `grab`, each from 0 to 100 |
| `damnations` | Two of them, see below |

Every field is explained in `crates/devilish_sim/src/data.rs`. Wrong files are refused with a reason.
The computer needs no extra work: it reads the frame data.

## 3. Look: `assets/looks/<id>.ron`

- `strikes` name a part of a clip: it runs `from` to `hit` during startup, and from `hit` to `to`
  afterwards. Choose `hit` by the tip of the weapon.
- `moves` connects the moves with strikes.
- `second` are the colours in mirror matches, `rim` is the light behind the fighter.
- `damnations` hold one `Scene` for each Damnation. Start from an existing scene with the same idea.

Look at the result often:

```sh
cargo run --example view -- assets/models/<id>.glb out.png 4 0.2,0.4
cargo run -- --p1 <id> --show <move> --boxes
cargo run -- --p1 <id> --finisher <damnation>
```

## 4. Words and pictures

- `assets/stories.ron`: wish, taunt, and an ending in three parts.
- `assets/ui/portraits/<id>.png`: add the fighter to `tools/build_portraits.sh` and run it.
- `assets/ui/busts/<id>.png`: add the height of the face in `tools/build_busts.sh` and run it.

## 5. Arena

Add the scenery to `tools/blender/arenas.py` and its small things to `tools/blender/clutter.py`, describe light and movement in
`assets/arenas/<name>.ron` with the stage kill as `kill`, and run `tools/build_previews.sh`.

## 6. Lists

- `ROSTER` in `crates/devilish_sim/src/campaign.rs`
- `ARENAS` in `crates/devilish_game/src/arena.rs`
- Sources and licences in [CREDITS.md](CREDITS.md)

## 7. Checks

```sh
cargo xtask check-assets     # clips, sounds, pictures
cargo xtask docs             # writes docs/fighters/<id>.md
cargo xtask moves <id>       # which moves the computer uses, and what they achieve
cargo xtask balance 600      # every pairing: aim for 40 to 60 percent
cargo test --workspace       # among others, every finisher against everyone
```
