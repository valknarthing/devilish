# Review of the whole game, 2026-12-21

State: commit `7c5dd41` plus the fixes of this review. Computer: GeForce RTX 3060 12 GB, 3840x2160, Linux.
Proof is a picture, a number or a line of code. What could not be tested is listed at the end.

## Is this PS5 level?

Light, materials, floors and arenas: close to it in a still picture. Characters in motion: no.

| Point (0 to 5, 5 is a current PS5 fighting game) | Now | Reachable with this engine and card | What is missing |
|---|---|---|---|
| Light, reflections, haze | 4 | 4.5 | local reflections, softer shadows |
| Floors and contact with them | 4 | 4.5 | feet slide in some clips |
| Metal, leather, cloth as a material | 4 | 4.5 | clear coat, shine along brushed metal |
| Backgrounds | 3.5 | 4 | older parts beside new ones, nothing lives there |
| Effects | 3.5 | 4.5 | flames looked like separate teardrops (since improved) |
| Sharpness and edges at 4K | 3 | 4 | drawn with 1160 lines; smoothing over time |
| Faces and eyes, still | 3.5 | 4 | hair is a solid shape |
| Faces, moving | 0 | 2.5 | no jaw or brow bones, closed mouths (eyes blink and follow the opponent since then) |
| Hands | 1.5 | 3 | no fingers, fists are baked |
| Cloth and hair, moving | 0.5 | 3.5 | only wings and the Devil's tail moved (cloth and the Queen's hair since then) |
| Animation | 2.5 | 3.5 | generated clips, little weight and few transitions |
| Menus | 3.5 | 4 | plain credits, no sign of gamepad type |

Not reachable here: ray tracing at 60 pictures a second on this card, and characters made by hand with recorded
faces. Those need another engine or a team, not more polish.

## Fixed in this review

Every fix has a test, a picture before and after, or a measurement.

### Picture
- **Edges in steps at 4K.** The scene was drawn with 1200 lines and stretched. `enlarge.wesl` now follows the edges.
  It costs 0.4 ms, so High draws 1160 lines; its speed is as before. Low loses about 5 % (now about 125 a second).
- **Heads and stumps were missing in the first kills.** On a first start their shaders were built only at the blow:
  up to 59 pictures without them. They are now prepared behind the loading curtain.
- **Limbs jumped at 60 steps** on faster screens although bodies moved smoothly. Limbs, weapons and projectiles now
  follow between two steps.
- **Shimmer and dark textures in the distance.** Textures that are not square had no small versions, and colours were
  averaged wrongly.
- Amount and length of effects depended on the speed of the computer.
- Flashes were flat discs. Outline lights stayed when a fighter vanished. Blood of the last fight lay in the next.
- Losers knelt 10 cm above the floor in "Bow", "Last Hour" and "Harvest".

### Behaviour
- The match pauses when the window loses the focus or a gamepad is unplugged.
- A match that cannot be loaded leads back to the menu instead of ending the program.
- Buttons still pressed from the fight no longer skip the result or the offer to continue.
- Options are stored when the window is closed on their page.
- Music at volume 0 is silent; new pieces start at the chosen volume.
- Both keyboard halves and all gamepads steer player 1 when only one person plays.
- The special button works while a dummy is recorded, and F3 steps only in training.

## Found, waiting for a decision

These change rules or balance, so they were not touched in the review. **1 to 6, 8, 9, 11 and
12 have been repaired since.** 7: only the manual was corrected, because in trials the cancels moved the Reaper to 54 %
and the Devil to 47 % of wins. 10: gone since the repair of 1, the computer gets its Damnation as often as it tries.

| # | Finding | Where | Weight |
|---|---|---|---|
| 1 | One more hit on the falling loser skips the whole Damnation | `world.rs:945`, `1000` | high |
| 2 | The computer can never land a Breaker | `ai.rs:225` | high |
| 3 | The Devil loses on time without his second life | `world.rs:977`, `1027` | high |
| 4 | Presses early in the freeze of a hit are lost; combos feel unreliable | `world.rs:294` | high |
| 5 | Time-out compares health in points, not as a share: fighters with more health win | `world.rs:984` | medium |
| 6 | Attacks of the loser still count after a time-out | `world.rs` | medium |
| 7 | No special can be cancelled into an Infernal Wrath, though `GAMEPLAY.md` says so | data | medium |
| 8 | Diving specials are safe when blocked | data | medium |
| 9 | A second projectile does nothing but costs meter | `world.rs` | medium |
| 10 | The computer often stands wrong for its Damnation | `ai.rs` | medium |
| 11 | "Untouched" is awarded after healing | `world.rs` | low |
| 12 | Holding Down first makes motions with Down fail | `command.rs` | low |

Balance: every fighter wins 48.5 to 51.6 % overall. Pairings beyond 55:45: Reaper over Lord 60, Devil over Harpy 60,
Devil over Queen 58, Reaper over Hel 58. Each difficulty beats the one below in 78 to 80 %. No endless combo and no
advantage for one side were found.

## Found, still open

- Repaired since: the empty sky in "Carrion" and "Fallen Star", the flat wings of the dead, the Queen's arm in
  "Crown", flames, the Firmament's stage kill and the cathedral lamps.
- Textures lie uncompressed in graphics memory: 206 to 480 MB per arena, 314 to 411 MB per fighter, about 1.1 GB in a
  fight. Compressed (BC7) it would be a quarter. Calculated; no encoder is installed, so nothing was tried.
- A change of quality affects textures only after a restart.
- One gamepad and one keyboard in Versus: the gamepad is always player 1, and gamepads cannot be swapped.
- The credits page lies unframed on the scene and does not name the tools for music, effects and voice.
- `--replay` does not compare the final state; replays of training do not match.
- Error lines of the Vulkan loader at every start come from the driver files of the system, not from the game.
- "Blood Moon" and four stage kills change the colours of the picture with a shader of their own, which on a first
  start is 3 to 4 pictures late.
- Main memory: 4.4 to 5.9 GB in Arcade, because textures are also kept there after they went to the graphics card.
- The bands behind "Round 1" and "Fight" cover the faces of the fighters just when they are introduced.
- With red-green colour blindness (simulated) the red marker of player 1 looks like the gold frame of every portrait.

## Numbers

| | |
|---|---|
| Speed at 3840x2160, High | Helheim 63, Ninth Circle 62, Ossuary 66, Cathedral 72 pictures a second; 99 % of them within 17.7 ms |
| Other qualities, Ninth Circle | Low 122 to 127, Ultra 22 |
| From start to the first match | 3.8 s with an empty shader store, 3.5 s later |
| Stutter in a match | none above 24 ms in four runs with an empty shader store |
| Memory over an Arcade run | no growth; graphics memory falls back to 2.1 GB after each match (Low) |
| Kills | 192 combinations of kill and victim, 5 pictures each, no crash from the game |
| Menus | 14 pages at 21:9, 16:10 and 854x480: nothing cut off |
| Quitting | 21 of 21 runs clean |
| Tests | 111, all passed; the simulation is unchanged |

Six games at once used up the graphics memory in my tests and ended in crashes. One game cannot do that on this card,
but a card with 4 GB may be too small: this was not tested.

## Features studied

### Living characters
Tried on copies of the models, without new ones.
- **Swinging cloth works.** The skirts of the Queen and of Lucifer follow a push with an automatic selection. Boots are
  torn along with it, so every fighter needs a mask; the paint recipes already know where cloth is. Two or three
  chains of bones as for the Devil's tail, moved by speed and gravity. Medium effort, no credits, largest gain.
- **Mouths cannot open.** Lips are one closed surface; a jaw only stretches the chin. It takes a cut between the lips
  and an inner mouth for each fighter. Large. Eyelids and brows need no cut: medium.
- **Fingers** need new hands. Large, or new models (Meshy, 87 credits left are not enough for eight).

### Fighting-game comfort
**Trials and tutorial have been built since.** Combo trials, a tutorial and a replay viewer can be built on `MoveDef`, `show_inputs` and `Replay`. Missing: the number
of the move in `Event::Hit`, a final check in `--replay`, a free camera. Trials and tutorial medium, photo mode small.

### Options and access
Small: limit of pictures a second, render scale, markers with "1" and "2" and not only colours, larger text. Medium:
German and English texts in files, button signs by type of gamepad, free choice of gamepad for each player.
Done since: all of this except the free choice of gamepad.
HDR output: large, the engine does not offer it ready-made.

### Online play
Possible, and the rules are ready for it: they are exact and contain no clock. Going back and repeating 8 steps takes
0.8 microseconds in the middle and 4.3 at worst, a state has 440 bytes. Missing: a session that keeps about ten states,
effects and sounds that do not play twice, Damnations only after both sides agree, 2 to 3 steps of input delay, and a
way for players to find each other (a room code over a small relay). Large.

## Suggested order

| Package | Gain | Effort | Credits |
|---|---|---|---|
| 1. Rules: findings 1 to 12: done | fights feel fair and reliable | | 0 |
| 2. Older scenery: fire bowls, steps, golden ring, lava, ice, flames and the empty sky in two Damnations; later also windows, cloth, pews, gate, towers, inlays and life in the background: done | even pictures | | 0 |
| 3. Swinging cloth, blinking eyes: done | largest step towards a current console | | 0 |
| 4. Compressed textures | a third to a quarter of the memory, smaller cards | medium | 0 |
| 5. Smoothing over time with sharpening | calm edges in motion | medium, risk of ghost images | 0 |
| 6. Options and access | more players can play | small to medium | 0 |
| 7. Trials, tutorial, replay viewer | reasons to come back | medium | 0 |
| 8. Online play | the largest feature | large | 0 |

Smoothing over time was tried: it calms edges, but softens the whole picture and blurs fast limbs. It needs work on
our own materials first.

## Not tested or not done

- Real gamepads and real Windows. A Windows package was not built again in this review.
- Compressed textures, soft wide shadows, skin with real scattering, clear coat and local reflections: only judged from
  code and pictures, not tried.
- Time from button to picture: not measured. By reading: one step for the smoothing between steps and up to two
  pictures that the graphics card holds back.
- Shimmer was judged from single pictures and four pictures in a row, not from long films.
- Sound was read in code, not heard again.

### Test sheet for gamepads and Windows

1. Plug in the gamepad after the start, press any button: does the menu react?
2. Versus with two gamepads: does each steer its own fighter? Unplug one: does the match pause?
3. All attacks, block, throw and special; does it shake, and does "Rumble: off" stop it?
4. Windows: start, F11, change to another program and back, close the window on the options page, start again:
   are the options kept?
5. If it ends by itself: send `crash.txt` from `%APPDATA%\Devilish`.
