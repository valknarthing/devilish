# Hel

*Queen of the Dead*. Made by `cargo xtask docs` from `assets/fighters/hel.ron`, do not edit.

| Health | Walks forward | Walks back | Jumps in the air |
|---|---|---|---|
| 1060 | 2.0 m/s | 2.0 m/s | 0 |

## Normal attacks

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Cold Hand | Light punch | 34 | high | 7 | 21 | -2 |
| Widow's Cut | Light punch, after Cold Hand | 59 | mid | 10 | 34 | -9 |
| Harvest | Heavy punch | 85 | mid | 14 | 40 | -9 |
| Frozen Heel | Light kick | 41 | mid | 8 | 25 | -4 |
| Winter's Arch | Heavy kick | 93 | high | 14 | 40 | -8 |
| Bonesplitter | Forward + Heavy punch | 97 | overhead | 23 | 47 | -6 |
| Grave Scratch | Crouching: Light punch | 29 | mid | 6 | 19 | -2 |
| Raise the Dead | Crouching: Heavy punch | 137 | mid | 11 | 48 | -19 |
| Ankle Biter | Crouching: Light kick | 30 | low | 7 | 22 | -3 |
| Black Ice | Crouching: Back + Heavy kick | 81 | low | 13 | 44 | -17 |
| Stone Knee | Crouching: Heavy kick | 69 | mid | 11 | 35 | -9 |
| Descending Moon | In the air: Heavy punch | 76 | overhead | 9 | 42 | - |
| Crow's Beak | In the air: Light punch | 46 | overhead | 5 | 30 | - |
| Pale Rider | In the air: Heavy kick | 71 | overhead | 7 | 40 | - |
| Falling Stone | In the air: Light kick | 46 | overhead | 5 | 30 | - |
| Out of My Realm | Throw | 125 | throw | 6 | 34 | - |

## Specials

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Frost Rot | Down, Forward + Light punch | 65 | mid | 17 | 48 | - |
| Frost Rot, enhanced | Frost Rot, then Block | 101 | mid | 17 | 42 | - |
| Grave Hands | Down, Back + Light kick | 83 | low | 25 | 54 | - |
| Grave Hands, enhanced | Grave Hands, then Block | 119 | low | 22 | 50 | - |
| Sickle Pull | Back, Forward + Heavy punch | 77 | mid | 16 | 46 | -14 |
| Sickle Pull, enhanced | Sickle Pull, then Block | 119 | mid | 16 | 44 | -10 |

## Infernal Wrath

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Infernal Wrath: Endless Winter | Down, Back, Forward + Heavy punch | 404 | mid | 15 | 92 | -26 |

## Damnations

| Damnation | Command | Distance |
|---|---|---|
| Frostbite | Down, Down + Light punch | 0.4 to 1.7 m |
| Grave Embrace | Forward, Down + Heavy kick | 0.9 to 2.6 m |
| Stage kill | Down, Down + Light kick | 0.0 to 1.5 m |

Times are frames, 60 per second. *On block* is who can act first afterwards: positive is good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).
