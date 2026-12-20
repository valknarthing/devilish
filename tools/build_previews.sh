#!/bin/sh
# Takes the pictures of all arenas for the selection page: tools/build_previews.sh
# Needs a built game (cargo build), a graphics card and ImageMagick.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
mkdir -p assets/ui/arenas
take() {
    target/debug/devilish --mute --arena "$id" --empty --screenshot-at 200 \
        --screenshot "$work/$id.png" >/dev/null 2>&1
    magick "$work/$id.png" -resize '1030x580^' -gravity center -extent 1030x580 \
        -strip -depth 8 "assets/ui/arenas/$id.png"
}
# Two at a time.
for file in assets/arenas/*.ron; do
    id=$(basename "$file" .ron)
    if [ -z "${first:-}" ]; then
        take & first=$!
    else
        take
        wait "$first"
        first=
    fi
done
wait
rm -r "$work"
