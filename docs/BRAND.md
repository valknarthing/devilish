# Brand

How Devilish looks and sounds. The code keeps the same values in `stage::palette`.

## Colours

| Name | Value | Use |
|---|---|---|
| Black iron | `#0B0A0C` | Background, frames |
| Dried blood | `#6E0F14` | Health, seals |
| Ember | `#FF4A1C` | Warnings, choices, "Fight" |
| Tarnished gold | `#B08A3E` | Values, rules, ornaments |
| Bone | `#D9CDB4` | Text |

Every fighter has a colour of magic for trails and projectiles, and every arena has one main light.
Ember and bone stay readable on all of them.

## Logo

![Logo](images/logo.png)

A black metal band logo: the script in black iron with bright red edges, grown over
with blood red thorns. It is set in
New Rocker, tall at both ends and low in the middle. `tools/build_logo.sh` renders the layers with
Blender (`tools/blender/logo.py`).

In the menus it moves (`logo.rs`, `assets/shaders/logo.wesl`). On the title screen the script glows and
cools to iron, then the thorns burst from it. After that sparks rise, red light runs through the
thorns, and they flex to the beat of the title theme. The calm setting removes the flash and most of
the pulse.

The program icon is the D of the logo at every size: black iron with red thorns and a red rim that gets
wider at small sizes, so that the letter can be read on a dark taskbar. The same D is the mark of the
wax seals in the fight display.

- Keep free space around it of at least the height of the "l".
- Not smaller than 128 pixels wide; below that, use the D.
- Never recolour or stretch it, and keep the dark halo on busy backgrounds.

## Fighter colours

Every fighter wears several colours, one per material, set as `paint` in `art/fighters/<id>.json`.
The light behind a fighter (`rim` in `assets/looks/<id>.ron`) stays pale, so it does not drown them.

| Fighter | Colours | Player two in a mirror match |
|---|---|---|
| Lucifer | black steel, gold, royal blue, violet wings | red cloth, ash wings |
| Hel | lilac skin, silver steel, violet cloth, bone | drowned green |
| Lord | blue steel, crimson coat, rubies | brass and petrol |
| Queen | black steel, silver edges, ruby red | amber |
| Marquis | plum velvet, gold embroidery, silver, white | bottle green |
| Harpy | gold, petrol wings with sand tips, dark leather | rose red wings |
| Reaper | black iron, bronze edges, bone, blood red cloth | blue cloth |
| Devil | fire red skin, black iron, gold edges | violet skin |

## Type

- **New Rocker** for the logo, names and headings. Never for long texts or numbers that change fast,
  except the clock.
- **Barlow Condensed SemiBold** for everything that has to be read quickly.

Both fonts are under the SIL Open Font License, with the licence text in `assets/fonts/`.

## Shapes

Forged iron plates with gold corners, wax seals for the Sin meter, candles for won rounds and broken
chains, and the D of the logo on the seals. `tools/build_ui.py` draws all of them.

## Words

- Short, dry, a little polite. The Devil never shouts.
- Fighters: Lucifer, Hel, Lord, Queen, Marquis, Harpy, Reaper, Devil.
- Finishers are **Damnations**, supers are **Infernal Wrath**, the meter is **Sin**, stages of Arcade are
  **circles**.
- Address everyone as "you", and use "they" for fighters in rules and descriptions.
- Names, texts and moves are our own. Nothing is taken from other games.

## Sound

Low drums and choirs, metal and breath. Sounds are equally loud in the files; what matters more is
raised in the game. Finishers push the music back.
