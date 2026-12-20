# Marquis

*The Libertine*. Made by `cargo xtask docs` from `assets/fighters/marquis.ron`, do not edit.

| Health | Walks forward | Walks back | Jumps in the air |
|---|---|---|---|
| 910 | 2.4 m/s | 2.2 m/s | 0 |

## Normal attacks

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Flick | Light punch | 24 | high | 6 | 19 | -1 |
| Flattery | Light punch, after Flick | 35 | mid | 7 | 24 | -3 |
| Insult | Heavy punch, after Flattery | 65 | mid | 11 | 38 | -12 |
| Needlework | Heavy punch | 66 | mid | 12 | 37 | -9 |
| Shoe Buckle | Light kick | 31 | mid | 7 | 23 | -3 |
| Pirouette | Heavy kick | 77 | mid | 19 | 42 | -4 |
| Compliment | Forward + Heavy punch | 75 | overhead | 22 | 44 | -4 |
| Under the Table | Crouching: Light punch | 22 | mid | 5 | 18 | -2 |
| Hats Off | Crouching: Heavy punch | 102 | mid | 10 | 46 | -18 |
| Spur Scratch | Crouching: Light kick | 22 | low | 6 | 21 | -3 |
| Pull the Rug | Crouching: Back + Heavy kick | 61 | low | 12 | 42 | -16 |
| Indiscretion | Crouching: Heavy kick | 53 | mid | 10 | 33 | -8 |
| Chandelier | In the air: Heavy punch | 59 | overhead | 8 | 40 | - |
| Bon Mot | In the air: Light punch | 35 | overhead | 5 | 28 | - |
| Leap of Passion | In the air: Heavy kick | 55 | overhead | 6 | 38 | - |
| Stolen Step | In the air: Light kick | 35 | overhead | 5 | 28 | - |
| Change of Partners | Throw | 95 | throw | 5 | 34 | - |

## Specials

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Flèche | Down, Forward + Light punch | 75 | mid | 15 | 50 | -21 |
| Flèche, enhanced | Flèche, then Block | 108 | mid | 14 | 46 | -12 |
| Riposte | Down, Back + Heavy punch | - | - | - | 36 | - |
| Riposte, enhanced | Riposte, then Block | - | - | - | 32 | - |
| Touché | answers a caught attack | 89 | mid | 6 | 38 | -17 |
| Touché, enhanced | answers a caught attack | 131 | mid | 6 | 36 | -12 |
| Masque | Down, Back + Light kick | - | - | - | 34 | - |
| Masque, enhanced | Masque, then Block | - | - | - | 32 | - |
| Masque: The Truth | Light punch, after Masque or Masque, enhanced | 81 | overhead | 17 | 40 | -7 |
| Masque: The Lie | Light kick, after Masque or Masque, enhanced | 68 | low | 13 | 38 | -11 |

## Infernal Wrath

| Move | Command | Damage | Height | Starts | Length | On block |
|---|---|---|---|---|---|---|
| Infernal Wrath: Last Dance | Down, Back, Forward + Heavy punch | 324 | mid | 14 | 92 | -18 |

## Damnations

| Damnation | Command | Distance |
|---|---|---|
| Thousand Cuts | Back, Forward + Light punch | 0.5 to 1.9 m |
| Final Curtain | Down, Down + Heavy punch | 0.7 to 2.4 m |
| Stage kill | Down, Down + Light kick | 0.0 to 1.5 m |

Times are frames, 60 per second. *On block* is who can act first afterwards: positive is good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).
