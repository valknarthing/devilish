# Architecture

| Crate | Content | May use |
|---|---|---|
| `devilish_sim` | The complete rules of a match | `serde`, `ron`. No engine, no floats, no clock |
| `devilish_game` | Window, input, graphics, interface | Bevy and `devilish_sim` |
| `xtask` | Developer commands | `devilish_sim` |

## One frame

```
keyboard, gamepads ──> input::Players ──┐
computer, dummy, random inputs, replay ─┤
                                        v
                         bridge::step, 60 times per second
                                        │ [InputFrame; 2]
                                        v
                              devilish_sim::World::step
                                        │
              ┌─────────────────────────┴────────────┐
              v                                      v
     World::state (positions, actions)      Events (hit, jump, round end)
              │                                      │
              v                                      v
   stage, model, hud, debug: drawn every frame,     fx (particles), audio,
   smoothed between two steps                shake, announcements
```

## Modules of the game

| Module | Task |
|---|---|
| `bridge` | Runs the simulation and passes on its events |
| `flow` | Which screen comes next. A state machine without graphics: buttons in, orders out |
| `game` | Feeds buttons to `flow` and carries out its orders. Runs `--script` |
| `pages` | Draws all screens outside of a fight, and the training display |
| `input`, `controls` | Keys and gamepads, which of them does what, and the button for specials |
| `rumble` | Shakes gamepads |
| `save` | Progress, settings, highscores as JSON, with a backup. Damaged files are kept, not overwritten |
| `words` | German texts from `assets/words/`. Everything drawn by `pages` and `hud` is looked up there; a test reports missing lines |
| `training` | Dummy, recorder, measured frame advantage |
| `school` | Lessons and combo trials: partner, goals, new attempts. The combos lie in `assets/trials.ron`, their logic in `devilish_sim::trials`, and a test performs each one against all fighters |
| `loading` | Black curtain until models, arena and shaders are ready. The match waits for it. Things that appear only later (severed heads, stones, bats) stand before the camera behind it, so their shaders are built in time: add new ones to `rehearse` |
| `model` | Fighters: clips, limb placement, weapons, wings, severed heads, and their material (`fighter.wesl`): velvet, light through skin and feathers, glow that grows with the Sin meter. Clips blend with smoothstep and a length per kind of action (`fade_length`): 0.05 s into strikes, 0.04 s into hits, 0.16 s between standing, walking and blocking. `sway` turns head and spine toward the opponent and springs them away from a hit; it runs after the poses and before the limbs are placed |
| `stage` | Camera, shake, slow motion, image effects, picture quality |
| `arena` | Scenery, sky, light, fog, fire, weather, from `assets/arenas/*.ron` |
| `finisher` | What happens to the loser of a Damnation: cut, burnt, frozen, dissolved, taken |
| `quit` | Ends the program only when no shader is being compiled any more: the NVIDIA driver crashes otherwise |
| `fx` | Blood, sparks, dust, trails, projectiles. One mesh per layer (blood, smoke, light), rebuilt every frame on the CPU |
| `air` | What effects do to their surroundings: lights that follow bright particles, the material of smoke and fire (`vapour.wesl`), and hot air, shock waves and smears in the finished picture (`ripple.wesl`) |
| `hud` | Bars, clock, seals, announcements |
| `logo` | The logo of the menus: entrance, then movement to the beat of the title theme |
| `optics` | Reflections, contact shadows, shafts of light and depth blur, for arenas with `optics` in their file and as the quality allows. Replaces the engine's depth blur shader with `lens.wesl`; compare the two when Bevy is updated. Also the edge smoothing (SMAA, TAA or DLSS) and motion blur |
| `face` | What a fighter feels (anger, pain, fear, glee, slack), read from the action and eased with a pace per feeling, and how the eyes show it: lids that slant, squeeze or open wide, pupils, glances while waiting, a blink on every hit. Heads built with a `mouth` get 11 shapes (brows, cheeks, lips, smile, grimace, jaw) that the mood mixes. `fighter.wesl` draws the lids and pupils. The game moves the second eye's texture coordinates by 2 at loading, so the shader knows where the nose is. `--face MOOD` holds a mood and looks player one in the face, for tuning |
| `upscale` | NVIDIA DLSS, only with the `dlss` feature: finds out whether it works and puts it on the camera. See `docs/DLSS.md` |
| `cloth` | Loose cloth and hair: strands of three bones with weight, air drag and a pull to their shape at rest. Legs push them aside, the floor holds them. Runs after the poses, only for the picture, with steps of at most 1/120 s |
| `mirror` | The mirror image in the floor, for High and Ultra: a second camera below the floor draws a small picture without shadows, and the floor's material (`floor.wesl`) shows it, sharp in puddles and blurred on rough stone. `water` in the arena's `optics` is the share under water. Costs about 1 ms, mostly for the second view and hardly for its size |
| `audio` | The announcer (`say_*`), sounds from events and from the frames of a move, a theme per arena and for the menus, music by phase of the match and for the endings |
| `film` | The film mode for marketing media (`--film`): the clock advances by exactly one step per picture and every picture is saved; `audio` then writes its sounds to `cues.txt` instead of playing them. See `docs/MEDIA.md` |

## Input

Devices are read once per drawn frame, and presses shorter than a simulation step are kept for the
next one. The button for specials is not known to the simulation: `bridge` types the command of the
move instead of the player, one input per step. So it obeys the same rules as fingers do, and
replays need nothing new.

## Picture quality

Quality limits the height of the scene to 900, 1080, 1160 or unlimited lines. If the window is larger,
the 3D camera draws into an image that a second camera shows enlarged. `enlarge.wesl` does that along
the edges, so slanted lines do not turn into steps; it costs about 0.4 ms at 3840x2160. The interface
is always drawn with every pixel of the window. Measured on a GeForce RTX 3060 and a 3840x2160 screen in the Ninth
Circle: 62 frames per second with high quality, about 125 with low quality, 22 with ultra.

Edge smoothing is SMAA by default. TAA and DLSS learn from earlier pictures and need motion
vectors; fighters and the scenery have them, but the particles of `fx` are rebuilt every frame and
have none, so with TAA and DLSS sparks and blood are a little softer. DLSS works at the size the
scene is drawn in (DLAA) and leaves the enlarging to `enlarge.wesl`. Film mode and probes always
use SMAA, so media stays the same from run to run. Motion blur is on for high and ultra quality
unless switched off or calm; `steady_blur` shortens the shutter when pictures take longer than
1/60 s, so the smear covers the same time. The ripple pass runs after motion blur and before bloom.
Measured at 3840x2160 on ultra, fighting: 23 pictures a second with SMAA, 21 with SMAA and motion
blur, 22 with TAA and motion blur, 18 with DLSS and motion blur, 33 with DLSS and 1440 lines.

## Damnations

The simulation knows only range, length and beats of a Damnation (`damnations` in
`assets/fighters/*.ron`). What it looks like is a `Scene` in `assets/looks/*.ron`: clips and paths for
both fighters, the grip, camera shots, sounds, props, and a list of `acts` with their frames, for
example `Burn`, `Shatter` or `Bolt`. A beat triggers blood and shake.

The stage kill has one definition for all, `STAGE_KILL` in the simulation, so it plays the same
everywhere. Its `Scene` belongs to the arena (`kill`). From frame `grounds` on, camera and paths are
measured from the middle of the arena instead of from the winner.

With gore off no scene severs anything: the loser burns to ash at the moment of `strike`.

Scenes are filmed like a short film. A shot `(frame, eye from, eye to, focus, focus to)` eases from
one place to the other; the last part is optional and turns the camera during the shot. `lens` is a
curve of the field of view in degrees (34 in fights); two points one frame apart make a cut.
Close shots breathe a little like a hand-held camera, and at `strike` the lens pushes in. Slow motion
eases into and out of the strike; `slow: Some((first frame, frames, speed))` replaces the default of
26 frames at 30 %. Every scene gets the same frame from `finisher.rs` and `hud.rs`: bands of a
2.39:1 picture, a darker arena with a key light and a rim light in the winner's colour, a burst of
light at the strike, a pool of blood with full gore, and a riser and a deep blow in the sound while
the music holds its breath. Shots are written for a winner facing right. When the winner faces left,
both bodies are mirrored, so the mirrored camera sees the same picture with the weapon in the same hand.
A scene usually ends on the winner, low and pushing in, until the name of the Damnation appears.

## Arenas

An arena is `assets/arenas/<id>.glb` with the scenery and `<id>.ron` with everything that moves or
glows. `ARENAS` in `arena.rs` lists them with their owners. Names in the scenery have a meaning:
`ground` must exist, `fly_NUMBER_RADIUS` circles around its place (radius in decimetres) while its children
`wing_*` beat, `pass_*` dances past behind windows, `swing_*` hangs and swings, and `swing_kill_*` is moved by the stage kill.

`optics` in the file switches on reflections of the surroundings, shafts of light, a glossy floor and a lens that blurs the background. The reflections come from `<id>.probe`, a picture in
all directions. Take it again after changing the scenery or the light. Shafts are the most expensive
effect: compare `--fps` with a full screen before raising their steps.  Panes called
`Glass*` or `Moon` let the light through.

## From match to match

`flow` never touches the running match. It returns an `Order::Fight` with fighters, rules and who
controls them; `game` builds the match and puts it into `Upcoming`. At the beginning of the next
frame `bridge::begin` removes everything that belongs to the old match (`Body`, `Fleeting`) and
inserts the new `Match` and `Looks`. Models, bars and curtain are built whenever `Looks` changes.

Menus show a match too, the backdrop, in which nobody presses anything.

## Computer players

`devilish_sim::Ai` sees the world as it was some frames ago and returns an `InputFrame` like a human.
It makes plans from the frame data of its fighter (`moves`) and their personality (`style`).
Its skill from 0 to 100 sets reaction time, mistakes, guard and combos. It never reads the inputs
of the opponent. After changing numbers of a fighter, run `cargo xtask balance`.

`campaign` holds ladder, unlocking and highscore tables, `score` counts points. Both are part of the
simulation crate, so tests play complete Arcade runs without graphics.

## Rules worth keeping

1. **Only the simulation decides.** Graphics read its state and never write to it. The one exception
   is `training`, which refills health and meter.
2. **Same inputs, same match.** Integers only, a seeded random generator, no clock, no hash maps
   with random order. This gives us replays, tests without graphics, and the option of online play.
   `tests/reference_hash.txt` pins the result of one match for Linux and Windows.
3. **Animation follows the simulation.** Clips are positioned by the current frame of a move, so
   picture and hit boxes cannot drift apart.
4. **No side is better.** Both fighters are judged against the same snapshot. The test
   `both_sides_are_equal` mirrors complete matches and compares every step.
5. **Fighters are data.** Moves live in `assets/fighters/*.ron` and are checked while loading.

## Order inside `World::step`

1. Store inputs. During impact freeze, stop here: presses still count afterwards.
2. Per fighter: advance timers, turn, choose an action, move.
3. Push overlapping fighters apart, keep them inside the arena and the camera.
4. Move projectiles.
5. Throws: running holds first, then new grabs. Strikes beat grabs, two grabs cancel out.
6. Strikes: collect all contacts, then apply them, so simultaneous hits trade.
7. Rounds, time and judgment.

## Releases

1. Set the version in `Cargo.toml` and the heading in `CHANGELOG.md`.
2. Run all checks from `AGENTS.md`, commit and push.
3. Tag and push the tag: `git tag -a vX.Y.Z -m "Devilish X.Y.Z" && git push origin vX.Y.Z`.

The repository lives on GitHub (`github.com/valknarthing/devilish`), and GitHub builds every
package; nothing is packaged by hand. A tag runs `.github/workflows/release.yml`:

- Linux in Debian 12 (an old C library, so it runs on most systems) and Windows with MSVC, both
  with DLSS (`docs/DLSS.md`). The Windows program links the C runtime statically.
- macOS as one program for Apple silicon and Intel, in `Devilish.app`, on a disk image, signed
  only ad hoc: players allow it once in System Settings (see `tools/package/README.txt`).
- `tools/package/assemble.py` puts each program together with the assets, the read-me, the
  licences of all libraries (`licences.py`) and NVIDIA's terms. Then the workflow publishes the
  GitHub release with the three files, `SHA256SUMS`, and the version's section of `CHANGELOG.md`
  as notes. Versions before 1.0 are marked as trial versions (prerelease).

Started by hand, the workflow only builds and keeps the files for a week, to try a build first.
`ci.yml` checks every push: the simulation on Linux and under Wine, then the whole workspace with
lints, tests and `cargo xtask check-assets`.

## Changing the simulation

If old replays no longer fit, increase `replay::VERSION`. If `all_platforms_compute_the_same_match`
fails after an intended change, copy the new value from its output to `reference_hash.txt`.
