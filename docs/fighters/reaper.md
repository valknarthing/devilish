# Reaper

*The Last Hour*. Made by `cargo xtask docs` from `assets/fighters/reaper.ron`, do not edit.

| Health | Walks forward | Walks back | Jumps in the air |
|---|---|---|---|
| 1070 | 1.9 m/s | 1.6 m/s | 0 |

## Normal attacks

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Bone Jab | Light punch | 33 | high | 7 | 22 | -2 |
| Gauntlet Hook | Light punch, after Bone Jab | 47 | mid | 9 | 30 | -6 |
| Coffin Nail | Heavy punch | 91 | mid | 15 | 42 | -8 |
| Grave Step | Light kick | 38 | mid | 9 | 27 | -4 |
| Door Kicker | Heavy kick | 85 | mid | 16 | 42 | -8 |
| Falling Hour | Forward + Heavy punch | 91 | overhead | 24 | 48 | -5 |
| Rib Poke | Crouching: Light punch | 28 | mid | 7 | 20 | -2 |
| Exhume | Crouching: Heavy punch | 124 | mid | 11 | 50 | -21 |
| Toe Tag | Crouching: Light kick | 28 | low | 8 | 24 | -4 |
| Reaping Leg | Crouching: Back + Heavy kick | 76 | low | 14 | 46 | -18 |
| Tombstone Knee | Crouching: Heavy kick | 62 | mid | 12 | 36 | -9 |
| Pallbearer | In the air: Heavy punch | 76 | overhead | 9 | 42 | - |
| Elbow Drop | In the air: Light punch | 43 | overhead | 6 | 30 | - |
| Dropkick | In the air: Heavy kick | 66 | overhead | 8 | 42 | - |
| Grave Knee | In the air: Light kick | 43 | overhead | 6 | 30 | - |
| Last Embrace | Throw | 134 | throw | 5 | 34 | - |

## Specials

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Reap | Down, Back + Light punch | 162 | throw | 12 | 58 | - |
| Reap, enhanced | Reap, then Block | 210 | throw | 12 | 58 | - |
| Soul Hook | Back, Forward + Heavy punch | 57 | mid | 19 | 54 | -19 |
| Soul Hook, enhanced | Soul Hook, then Block | 85 | mid | 17 | 50 | -13 |
| Hourglass | Down, Forward + Light punch | 62 | mid | 20 | 52 | - |
| Hourglass, enhanced | Hourglass, then Block | 91 | mid | 18 | 46 | - |

## Infernal Wrath

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Infernal Wrath: Midnight | Down, Back, Forward + Heavy punch | 344 | mid | 16 | 90 | -24 |

## Damnations

| Damnation | Command | Distance |
|---|---|---|
| The Last Hour | Down, Down + Light punch | 0.5 to 2.2 m |
| Harvest | Back, Forward + Heavy punch | 0.5 to 1.9 m |
| Stage kill | Down, Down + Light kick | 0.0 to 1.5 m |

Times are frames, 60 per second. *On block* is who can act first afterwards: positive is good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).
