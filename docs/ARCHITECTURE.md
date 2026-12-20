# Architecture

| Crate | Content | May use |
|---|---|---|
| `devilish_sim` | The complete rules of a match | `serde`, `ron`. No engine, no floats, no clock |
| `devilish_game` | Window, input, graphics, interface | Bevy and `devilish_sim` |
| `xtask` | Developer commands | `devilish_sim` |

## One frame

```
keyboard, gamepads ──> input::Players ──┐
random inputs, replay ──────────────────┤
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
| `loading` | Black curtain until models, arena and shaders are ready. The match waits for it |
| `model` | Fighters: clips, limb placement, weapons, wings, severed heads |
| `stage` | Camera, shake, slow motion, image effects |
| `arena` | Scenery, sky, light, fog, fire |
| `fx` | Blood, sparks, dust, trails, projectiles. One mesh per layer, rebuilt every frame on the CPU |
| `hud` | Bars, clock, seals, announcements |
| `audio` | Sounds from events and from the frames of a move, music by phase of the match |

## Damnations

The simulation knows only range, length and beats of a Damnation (`damnations` in
`assets/fighters/*.ron`). What it looks like is in `assets/looks/*.ron`: clips for both fighters, the
grip, the moment of the cut and the camera shots. A beat triggers blood, sound and shake.

## Rules worth keeping

1. **Only the simulation decides.** Graphics read its state and never write to it.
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

## Changing the simulation

If old replays no longer fit, increase `replay::VERSION`. If `all_platforms_compute_the_same_match`
fails after an intended change, copy the new value from its output to `reference_hash.txt`.
