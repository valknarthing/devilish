#!/usr/bin/env bash
# The layers of the logo for the menus, the README picture and the program icon. Needs Blender and ImageMagick.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
render() { blender -b -P tools/blender/logo.py -- "$@" > /dev/null; }
render "$PWD/assets/ui/logo_thorns.png" 1600 thorns &
render "$PWD/assets/ui/logo_word.png" 1600 word &
render "$work/thorns.png" 1024 thorns square &
render "$work/word.png" 1024 word square &
render "$work/emblem.png" 1024 emblem &
for job in $(jobs -p); do wait "$job"; done

# Light and shadow for the shader: glow of the thorns, glow of the word, dark halo.
blur() { magick "$1" -alpha extract -morphology dilate "disk:$2" -blur "0x$3" -resize 400x -strip "$4"; }
magick assets/ui/logo_thorns.png assets/ui/logo_word.png -background none -flatten "$work/both.png"
blur assets/ui/logo_thorns.png 1 16 "$work/r.png"
blur assets/ui/logo_word.png 1 18 "$work/g.png"
blur "$work/both.png" 8 14 "$work/b.png"
magick "$work/r.png" "$work/g.png" "$work/b.png" -combine -colorspace sRGB -type TrueColor "PNG24:assets/ui/logo_glow.png"

# Still pictures: thorns, shadow of the word, word, and a dark halo around everything.
halo() { magick "$1" \( +clone -alpha extract -morphology dilate "disk:$2" -blur "0x$3" -background black -alpha shape \) \
    +swap -background none -compose over -composite "$4"; }
still() { halo "$2" 6 10 "$work/raised.png"; magick "$1" "$work/raised.png" -background none -flatten "$work/still.png"; }
still assets/ui/logo_thorns.png assets/ui/logo_word.png
halo "$work/still.png" 6 14 "$work/wide.png"
magick "$work/wide.png" -resize 1100x docs/images/logo.png
still "$work/thorns.png" "$work/word.png"
halo "$work/still.png" 4 6 "$work/full.png"
magick "$work/full.png" -resize 512x512 assets/ui/icon.png

# The script cannot be read below 128 pixels: small sizes show the thorned D.
magick "$work/emblem.png" -trim +repage -resize 940x940 -background none -gravity center -extent 1024x1024 "$work/centred.png"
halo "$work/centred.png" 12 6 "$work/small.png"
sizes=()
for size in 256 128; do magick "$work/full.png" -resize "${size}x$size" "$work/$size.png"; sizes+=("$work/$size.png"); done
for size in 64 48 32 16; do
    magick "$work/small.png" -resize "${size}x$size" -channel RGB -sigmoidal-contrast 4x45% +channel "$work/$size.png"
    sizes+=("$work/$size.png")
done
magick "${sizes[@]}" crates/devilish_game/icon.ico
