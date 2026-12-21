#!/usr/bin/env bash
# The layers of the logo for the menus, the README picture and the program icon. Needs Blender and ImageMagick.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
render() { blender -b -P tools/blender/logo.py -- "$@" > /dev/null; }
render "$PWD/assets/ui/logo_thorns.png" 1600 thorns &
render "$PWD/assets/ui/logo_word.png" 1600 word &
render "$work/crown.png" 1024 crown &
render "$work/letter.png" 1024 letter &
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

# The program icon: the D of the logo. A red rim, wider at small sizes, keeps the black letter readable
# on a dark taskbar. The thorns would only blur the smallest one.
icon() { # SIZE RIM
    magick "$work/letter.png" \( +clone -alpha extract -morphology dilate "disk:$2" -background "#e0261a" -alpha shape \) \
        +swap -background none -compose over -composite "$work/rimmed.png"
    still "$work/crown.png" "$work/rimmed.png"
    [ "$1" -gt 16 ] || cp "$work/rimmed.png" "$work/still.png"
    magick "$work/still.png" -trim +repage -resize 980x980 -background none -gravity center -extent 1024x1024 "$work/icon.png"
    halo "$work/icon.png" 5 6 "$work/icon.png"
    magick "$work/icon.png" -resize "$1x$1" -strip "$work/$1.png"
}
sizes=()
while read -r size rim; do
    icon "$size" "$rim"
    sizes+=("$work/$size.png")
done <<< "512 3
256 5
128 8
64 14
48 17
32 22
16 30"
cp "$work/512.png" assets/ui/icon.png
magick "${sizes[@]:1}" crates/devilish_game/icon.ico
