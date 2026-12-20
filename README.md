# Devilish

A dark 1v1 fighting game for Linux and Windows, written in Rust with
[Bevy](https://bevyengine.org). Seven cursed fighters climb a ladder that ends at the Devil.

> **Status: in development.** Lucifer, Reaper, Hel, the Lord, the Queen and the Marquis fight in the Shattered Firmament,
> with effects, sound and one Damnation. Menus, computer opponents and the other two fighters follow. See
> [CHANGELOG.md](CHANGELOG.md).

![Lucifer and the Reaper fight in front of the statue of a fallen angel](docs/images/fight.png)

## Play

```bash
cargo run                                # Lucifer against Reaper, two players
cargo run -- --p1 queen --p2 marquis     # lucifer, reaper, hel, lord, queen, marquis
cargo run -- --mash 3                    # watch two random fighters
cargo run -- --judgment                  # watch Lucifer's Damnation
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
| Pause, rematch | Start | Esc, Enter | |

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
| `cargo run -- --record a.ron` | Save a replay, play it with `--replay a.ron` |

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the code is organised and why
- [docs/GAMEPLAY.md](docs/GAMEPLAY.md): rules and numbers
- [docs/ASSET_PIPELINE.md](docs/ASSET_PIPELINE.md): how models, arena, interface and sound are made
- [docs/CREDITS.md](docs/CREDITS.md): sources and licences
