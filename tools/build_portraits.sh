#!/usr/bin/env bash
# Small portraits for the health bars: pictures of the model viewer.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --example view
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# Fighter and height of the middle in metres.
for entry in lucifer:1.79 hel:1.75 lord:1.74 queen:1.78 marquis:1.72 harpy:1.72 reaper:1.75 devil:1.94; do
  id=${entry%:*}
  VIEW_PORTRAIT=28 VIEW_FOCUS=0,${entry#*:},0.36 \
    target/debug/examples/view "assets/models/$id.glb" "$tmp/$id.png"
  magick "$tmp/$id.png" -resize 256x256 -strip "assets/ui/portraits/$id.png"
done
