# Lord

*The Blood Baron*. Made by `cargo xtask docs` from `assets/fighters/lord.ron`, do not edit.

| Health | Walks forward | Walks back | Jumps in the air |
|---|---|---|---|
| 1050 | 2.0 m/s | 1.7 m/s | 0 |

## Normal attacks

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Backhand | Light punch | 31 | high | 7 | 21 | -2 |
| Ill Manners | Light punch, after Backhand | 44 | mid | 8 | 28 | -6 |
| Signature | Heavy punch, after Ill Manners | 78 | mid | 13 | 44 | -15 |
| Inheritance | Heavy punch | 92 | mid | 15 | 43 | -10 |
| Trespass | Light kick | 39 | mid | 9 | 26 | -4 |
| Eviction | Heavy kick | 85 | mid | 15 | 41 | -8 |
| Guillotine | Forward + Heavy punch | 102 | overhead | 25 | 50 | -6 |
| Low Bow | Crouching: Light punch | 28 | mid | 7 | 19 | -1 |
| Red Dawn | Crouching: Heavy punch | 130 | mid | 11 | 50 | -21 |
| Spur | Crouching: Light kick | 28 | low | 8 | 23 | -3 |
| Cut Down | Crouching: Back + Heavy kick | 77 | low | 14 | 46 | -18 |
| Iron Courtesy | Crouching: Heavy kick | 65 | mid | 12 | 35 | -8 |
| Falling Gallows | In the air: Heavy punch | 79 | overhead | 10 | 44 | - |
| Slap from Above | In the air: Light punch | 44 | overhead | 6 | 30 | - |
| Night Flight | In the air: Heavy kick | 67 | overhead | 8 | 41 | - |
| Landing Right | In the air: Light kick | 44 | overhead | 6 | 30 | - |
| Show the Door | Throw | 120 | throw | 6 | 34 | - |

## Specials

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Crimson Riposte | Down, Back + Heavy punch | - | - | - | 46 | - |
| Crimson Riposte, enhanced | Crimson Riposte, then Block | - | - | - | 42 | - |
| Riposte | answers a caught attack | 125 | mid | 8 | 44 | -20 |
| Riposte, enhanced | answers a caught attack | 172 | mid | 8 | 40 | -14 |
| Bat Step | Down, Forward + Light kick | - | - | - | 38 | - |
| Bat Step, enhanced | Bat Step, then Block | 83 | mid | 20 | 36 | +2 |
| Drain | Down, Back + Light punch | 114 | throw | 12 | 56 | - |
| Drain, enhanced | Drain, then Block | 156 | throw | 11 | 54 | - |

## Infernal Wrath

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Infernal Wrath: Blood Moon | Down, Back, Forward + Heavy punch | 359 | mid | 16 | 94 | -20 |

## Damnations

| Damnation | Command | Distance |
|---|---|---|
| Last Communion | Forward, Down + Light punch | 0.3 to 1.4 m |
| Blood Moon | Down, Back + Heavy kick | 0.5 to 2.4 m |
| Stage kill | Down, Down + Light kick | 0.0 to 1.5 m |

Times are frames, 60 per second. *On block* is who can act first afterwards: positive is good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).
