# Harpy

*The Carrion Saint*. Made by `cargo xtask docs` from `assets/fighters/harpy.ron`, do not edit.

| Health | Walks forward | Walks back | Jumps in the air |
|---|---|---|---|
| 950 | 2.2 m/s | 2.0 m/s | 1 |

## Normal attacks

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Peck | Light punch | 26 | high | 6 | 19 | -1 |
| Pick Clean | Light punch, after Peck | 38 | mid | 7 | 24 | -3 |
| Open Wide | Heavy punch, after Pick Clean | 67 | mid | 12 | 40 | -13 |
| Rake | Heavy punch | 73 | mid | 12 | 36 | -8 |
| Claw Tap | Light kick | 34 | mid | 7 | 23 | -3 |
| Weathercock | Heavy kick | 84 | mid | 18 | 42 | -5 |
| Death from the Roof | Forward + Heavy punch | 80 | overhead | 22 | 46 | -6 |
| Nip | Crouching: Light punch | 24 | mid | 5 | 18 | -2 |
| Updraft | Crouching: Heavy punch | 110 | mid | 10 | 46 | -18 |
| Hop Scratch | Crouching: Light kick | 24 | low | 6 | 21 | -3 |
| Clip the Wings | Crouching: Back + Heavy kick | 65 | low | 12 | 42 | -16 |
| Perch | Crouching: Heavy kick | 57 | mid | 10 | 33 | -8 |
| Swoop | In the air: Heavy punch | 65 | overhead | 7 | 38 | - |
| Wing Slap | In the air: Light punch | 38 | overhead | 4 | 26 | - |
| Plunge | In the air: Heavy kick | 61 | overhead | 6 | 36 | - |
| Spur | In the air: Light kick | 38 | overhead | 4 | 26 | - |
| Carried Off | Throw | 103 | throw | 5 | 34 | - |

## Specials

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Talon Dive | In the air: Down, Forward + Heavy kick | 88 | overhead | 8 | 44 | - |
| Talon Dive, enhanced | In the air: Talon Dive, then Block | 128 | overhead | 7 | 44 | - |
| Gale | Down, Forward + Light punch | 46 | mid | 16 | 46 | - |
| Gale, enhanced | Gale, then Block | 84 | mid | 14 | 42 | - |
| Sky Snatch | In the air: Down, Forward + Light punch | 136 | throw | 5 | 30 | - |
| Sky Snatch, enhanced | In the air: Sky Snatch, then Block | 184 | throw | 4 | 30 | - |

## Infernal Wrath

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Infernal Wrath: The Flock Descends | Down, Back, Forward + Heavy punch | 358 | mid | 13 | 88 | -20 |

## Damnations

| Damnation | Command | Distance |
|---|---|---|
| Carrion | Down, Down + Heavy kick | 0.5 to 1.8 m |
| Tempest | Back, Forward + Light punch | 0.7 to 2.6 m |
| Stage kill | Down, Down + Light kick | 0.0 to 1.5 m |

Times are frames, 60 per second. *On block* is who can act first afterwards: positive is good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).
