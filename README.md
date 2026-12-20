# Devilish

A dark 1v1 fighting game for Linux and Windows, written in Rust with
[Bevy](https://bevyengine.org). Seven cursed fighters climb a ladder that ends at the Devil.

> **Status: in development.** All eight fighters, all modes, eight arenas
> and all finishers are playable. Still missing: key bindings, rumble, packages. See
> [CHANGELOG.md](CHANGELOG.md).

![Lucifer and the Reaper fight in front of the statue of a fallen angel](docs/images/fight.png)

## Play

| Mode | What happens |
|---|---|
| Arcade | Seven circles, the last one is the Devil. Five difficulties, highscores, an ending for everyone |
| Versus | Two players |
| Duel | One match against the computer |
| Survival | One life against an endless row of enemies |
| Training | A dummy with many habits, frame data, recording, hit boxes |
| Demo | Two computer players, starts after 30 seconds on the title screen |

Finish Arcade with all seven fighters to play as the Devil.

Everyone has two Damnations to end a match with, and every arena has a stage kill.

![All eight arenas](docs/images/arenas.jpg)

![Choosing a fighter](docs/images/select.png)

```bash
cargo run                                # the game, starting at the title screen
cargo run -- --mode training --p1 hel    # straight into a mode, also arcade, computer, survival, demo
cargo run -- --p1 queen --p2 marquis     # one match for two, without menus
cargo run -- --mash 3                    # watch two random fighters
cargo run -- --p1 hel --finisher frostbite       # watch a Damnation
cargo run -- --arena aerie --finisher stage      # watch the stage kill of an arena
cargo run -- --gore off                  # or reduced: no blood, losers burn instead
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
| Throw | LB, LT / L1, L2 | O | Numpad 6 |
| Pause | Start | Esc | |
| Menus: choose, back | A, B / Cross, Circle | J or Enter, K or Esc | Numpad 1, Numpad 2 |

Keys are physical positions, so they work on every keyboard layout. The rules are explained in
[docs/GAMEPLAY.md](docs/GAMEPLAY.md).

## Develop

| Command | Purpose |
|---|---|
| `cargo test --workspace` | All tests |
| `cargo run --features dev` | Faster incremental builds |
| `cargo run -- --boxes` | Show hit boxes (F1 in the game, F3 steps a frame while paused) |
| `cargo run -- --show morningstar` | Perform one move of player one |
| `cargo run -- --fps` | Measure the frame rate |
| `cargo run -- --mode arcade --autoplay` | Let the computer play for player one |
| `cargo run -- --script "ok,down,ok,wait:1,shot:a.png"` | Press menu buttons and take pictures |
| `cargo xtask balance` | Win rates of all pairings, from thousands of computer matches |
| `cargo xtask levels` | Compare the difficulties |
| `cargo xtask moves hel` | Frame data of a fighter |
| `cargo xtask check-assets` | Find missing clips, sounds, pictures |
| `cargo run -- --record a.ron` | Save a replay, play it with `--replay a.ron` |

Progress, settings and highscores are in `~/.local/share/devilish` on Linux and
`%APPDATA%\Devilish` on Windows. `DEVILISH_DATA` sets another folder.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the code is organised and why
- [docs/GAMEPLAY.md](docs/GAMEPLAY.md): rules and numbers
- [docs/ASSET_PIPELINE.md](docs/ASSET_PIPELINE.md): how models, arena, interface and sound are made
- [docs/CREDITS.md](docs/CREDITS.md): sources and licences
