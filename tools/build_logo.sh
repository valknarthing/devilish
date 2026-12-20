#!/usr/bin/env bash
# The logo and its shadow for the menus, and the README picture. Needs Blender and ImageMagick.
set -euo pipefail
cd "$(dirname "$0")/.."
blender -b -P tools/blender/logo.py -- "$PWD/assets/ui/logo.png" 2200 > /dev/null
# A soft dark halo, so that the logo reads in front of bright arenas.
magick assets/ui/logo.png -alpha extract -morphology dilate disk:14 -blur 0x26 \
    -background black -alpha shape -channel A -evaluate multiply 0.85 +channel assets/ui/logo_shadow.png
magick assets/ui/logo.png -resize 1100x docs/images/logo.png
