#!/usr/bin/env bash
# The logo and its shadow for the menus, the README picture and the program icon. Needs Blender and ImageMagick.
set -euo pipefail
cd "$(dirname "$0")/.."
blender -b -P tools/blender/logo.py -- "$PWD/assets/ui/logo.png" 2200 > /dev/null
# A soft dark halo, so that the logo reads in front of bright arenas.
magick assets/ui/logo.png -alpha extract -morphology dilate disk:14 -blur 0x26 \
    -background black -alpha shape -channel A -evaluate multiply 0.85 +channel assets/ui/logo_shadow.png
magick assets/ui/logo.png -resize 1100x docs/images/logo.png

# The icon: the D alone, with a dark edge, stronger colours for small sizes.
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
blender -b -P tools/blender/logo.py -- "$work/sigil.png" 512 sigil > /dev/null
magick "$work/sigil.png" \( +clone -alpha extract -morphology dilate disk:7 -blur 0x3 \
    -background black -alpha shape \) +swap -compose over -composite \
    -channel RGB -modulate 92,170 -sigmoidal-contrast 5x45% +channel assets/ui/icon.png
magick assets/ui/icon.png -define icon:auto-resize=256,64,48,32,16 crates/devilish_game/icon.ico
