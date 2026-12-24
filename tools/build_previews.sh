#!/bin/sh
# Takes the pictures of all arenas for the selection page: tools/build_previews.sh
# Needs the game built with DLSS (docs/DLSS.md) in target/dlss, an RTX card and ImageMagick:
#   DLSS_SDK=... VULKAN_SDK=/usr CARGO_TARGET_DIR=target/dlss cargo build -p devilish_game --features dlss
# The pictures are taken on Ultra with DLSS and without motion blur, in a data folder of their own, so no save is touched.
set -eu
cd "$(dirname "$0")/.."
game=target/dlss/debug/devilish
[ -x "$game" ] || { echo "build the game with DLSS first, see above" >&2; exit 1; }
work=$(mktemp -d)
mkdir -p assets/ui/arenas "$work/data"
echo '{"version":1,"settings":{"quality":"Ultra","smoothing":"Dlss","motion_blur":false}}' > "$work/data/save.json"
take() {
    DEVILISH_DATA="$work/data" "$game" --mute --arena "$id" --empty --screenshot-at 200 \
        --screenshot "$work/$id.png" > "$work/$id.log" 2>&1
    grep -q "DLSS works" "$work/$id.log" || { echo "$id: DLSS did not work" >&2; exit 1; }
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
