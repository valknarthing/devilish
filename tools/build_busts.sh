#!/usr/bin/env bash
# Large portraits for the menus: pictures of the model viewer with soft edges.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --example view
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir -p assets/ui/busts
# Fighter and height of the face in metres.
for entry in lucifer:1.72 hel:1.68 lord:1.72 queen:1.7 marquis:1.7 harpy:1.66 reaper:1.7 devil:1.9; do
  id=${entry%:*}
  VIEW_PORTRAIT=-28 VIEW_FOCUS=0,${entry#*:},0.86 \
    target/debug/examples/view "assets/models/$id.glb" "$tmp/$id.png"
  magick "$tmp/$id.png" -resize 720x720 \
    \( -size 720x720 xc:black -fill white -draw "roundrectangle 130,70 590,640 120,120" -blur 0x46 \) \
    -alpha off -compose CopyOpacity -composite "assets/ui/busts/$id.png"
done
