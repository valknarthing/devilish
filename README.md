# Devilish

A dark 1v1 fighting game for Linux, Windows and macOS, written in Rust with
[Bevy](https://bevyengine.org). Seven cursed fighters climb a ladder that ends at the Devil.
Trailer, fighters and arenas: [devilish.pivoine.art](https://devilish.pivoine.art).

> **Status: trial version.** All eight fighters, all modes, eight arenas and all finishers are
> playable. Still missing: tests with real
> gamepads, on Windows and on macOS. See [CHANGELOG.md](CHANGELOG.md).

![The Lord throws Hel into the air with their greatsword in front of the gates of Helheim](docs/images/fight.png)

## Play

| Mode | What happens |
|---|---|
| Arcade | Seven circles, the last one is the Devil. Five difficulties, highscores, an ending for everyone |
| Versus | Two players |
| Duel | One match against the computer |
| Survival | One life against an endless row of enemies |
| Training | First steps in 14 lessons, 48 combos to learn, and a dummy with many habits, frame data, recording, hit boxes |
| Demo | Two computer players, starts after 30 seconds on the title screen |

Finish Arcade with all seven fighters to play as the Devil.

Everyone has two Damnations to end a match with, and every arena has a stage kill. They play as
short filmed scenes: wide-screen bars, the arena dims around the pair, slow motion at the strike and
a last shot of the winner. Gore is full, reduced or off.

![Grave Embrace: bony hands break through the floor and seize the Marquis](docs/images/damnation.gif)

![All eight arenas](docs/images/arenas.jpg)

![Choosing a fighter](docs/images/select.png)

Packages for Linux, Windows and macOS are on the
[release page](https://github.com/valknarthing/devilish/releases). Unpack yours and start
`devilish`, or open the disk image on a Mac and drag Devilish into Applications. It needs a graphics
card with Vulkan, or Metal on a Mac. From the source, with Rust and Git LFS:

```bash
cargo run                                # the game, starting at the title screen
cargo run -- --mode training --p1 hel    # straight into a mode, also arcade, computer, survival, demo
cargo run -- --p1 queen --p2 marquis     # one match for two, without menus
cargo run -- --mash 3                    # watch two random fighters
cargo run -- --p1 hel --finisher frostbite       # watch a Damnation
cargo run -- --arena aerie --finisher stage      # watch the stage kill of an arena
cargo run -- --p1 hel --finisher frostbite --swap  # the same from the other side
cargo run -- --gore off                  # or reduced: no blood, losers burn instead
cargo run -- --watch --p1 reaper --p2 harpy      # the computer fights itself
cargo run -- --p1 queen --combo 6        # watch the hardest combo trial of the Queen
cargo xtask media                        # screenshots, videos and the trailer, see docs/MEDIA.md
cargo run -- --help
```

Debian and Ubuntu need `pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev` to build.

### Controls

Gamepads join when you press any button: the first one becomes player one.

| Action | Gamepad (Xbox / PlayStation) | Player 1 | Player 2 |
|---|---|---|---|
| Move | D-pad or left stick | W A S D | Arrow keys |
| Light punch | X / Square | U | Numpad 4 |
| Heavy punch | Y / Triangle | I | Numpad 5 |
| Light kick | A / Cross | J | Numpad 1 |
| Heavy kick | B / Circle | K | Numpad 2 |
| Block | RB, RT / R1, R2 | L | Numpad 3 |
| Throw | LB / L1 | O | Numpad 6 |
| Special, without a command | LT / L2 | P | Numpad 0 |
| Pause | Start | Esc | |
| Menus: choose, back | A, B / Cross, Circle | J or Enter, K or Esc | Numpad 1, Numpad 2 |

All of it can be changed under Options, Controls. Keys are physical positions, so they work on every
keyboard layout. F11 switches to full screen. Under Options you also find German and English texts,
four levels of picture quality, edge smoothing (SMAA, TAA, or NVIDIA DLSS on RTX cards in the Linux and
Windows packages), sharpness, motion blur, a limit of pictures a second, larger small print, numbers above
the fighters, and a calm picture without flashes and shaking. The rules are explained in
[docs/GAMEPLAY.md](docs/GAMEPLAY.md).

## Develop

| Command | Purpose |
|---|---|
| `cargo test --workspace` | All tests |
| `cargo run --features dev` | Faster incremental builds |
| `cargo run -- --boxes` | Show hit boxes (F1 in the game, F3 steps a frame while paused) |
| `cargo run -- --show morningstar` | Perform one move of player one |
| `cargo run -- --fps` | Measure the frame rate |
| `cargo run -- --size 2560x1080` | Try another window shape |
| `cargo run -- --mode arcade --autoplay` | Let the computer play for player one |
| `cargo run -- --script "ok,down,ok,wait:1,shot:a.png"` | Press menu buttons and take pictures |
| `cargo xtask balance` | Win rates of all pairings, from thousands of computer matches |
| `cargo xtask levels` | Compare the difficulties |
| `cargo xtask trials hel` | Look for combos that work, for `assets/trials.ron` |
| `cargo xtask moves hel` | Frame data of a fighter |
| `cargo xtask docs` | Write `docs/fighters/` from the fighter files |
| `cargo xtask check-assets` | Find missing clips, sounds, pictures |
| `cargo run -- --record a.ron` | Save a replay, play it with `--replay a.ron` |

Progress, settings and highscores are in `~/.local/share/devilish` on Linux and
`%APPDATA%\Devilish` on Windows. `DEVILISH_DATA` sets another folder.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the code is organised and why
- [docs/GAMEPLAY.md](docs/GAMEPLAY.md): rules and numbers
- [docs/fighters/](docs/fighters/): moves and frame data of every fighter
- [docs/ADDING_A_FIGHTER.md](docs/ADDING_A_FIGHTER.md): step by step
- [docs/ASSET_PIPELINE.md](docs/ASSET_PIPELINE.md): how models, arena, interface and sound are made
- [docs/BRAND.md](docs/BRAND.md): colours, type, words
- [docs/CREDITS.md](docs/CREDITS.md): sources and licences

## Licence

Source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE.md): free to read, build,
play, change, mod and share for any noncommercial purpose, but not to sell. Parts made by others keep
their own licences. See [NOTICE.md](NOTICE.md) for what is covered.
