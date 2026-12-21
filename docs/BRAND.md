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

A black metal band logo: the script in black iron with bronze edges, grown over
with burnt brown thorns. It is set in
New Rocker, tall at both ends and low in the middle. `tools/build_logo.sh` renders the layers with
Blender (`tools/blender/logo.py`).

In the menus it moves (`logo.rs`, `assets/shaders/logo.wesl`). On the title screen the script glows and
cools to iron, then the thorns burst from it. After that sparks rise, ember light runs through the
thorns, and they flex to the beat of the title theme. The calm setting removes the flash and most of
the pulse.

The program icon shows the whole logo at 128 pixels and more, and a thorned D in bronze below that,
where the script cannot be read. The horned D stays the sigil of the interface.

- Keep free space around it of at least the height of the "l".
- Not smaller than 128 pixels wide; below that, use the thorned D.
- Never recolour or stretch it, and keep the dark halo on busy backgrounds.

## Fighter colours

Every fighter has a signature colour, set as `grade` in `assets/looks/<id>.ron`: a tint for armour
and cloth, stronger colours, and the light that outlines them. Lucifer gold, Hel ice blue, Lord
crimson, Queen ruby, Marquis violet, Harpy bronze, Reaper teal, the Devil fire red.

## Type

- **New Rocker** for the logo, names and headings. Never for long texts or numbers that change fast,
  except the clock.
- **Barlow Condensed SemiBold** for everything that has to be read quickly.

Both fonts are under the SIL Open Font License, with the licence text in `assets/fonts/`.

## Shapes

Forged iron plates with gold corners, wax seals for the Sin meter, candles for won rounds and broken
chains, and the horned D as sigil. `tools/build_ui.py` draws all of them.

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
