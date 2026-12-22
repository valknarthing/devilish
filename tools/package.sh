#!/usr/bin/env bash
# Builds the packages for a release: tools/package.sh [linux] [windows]
# Needs Docker and Python. The result is in target/package/.
# With DLSS_SDK pointing at the NVIDIA DLSS SDK (docs/DLSS.md), the Linux package carries DLSS.
# Not the Windows one: NVIDIA's Windows library is made for MSVC and does not link with MinGW.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
work=$PWD/target/package
image=devilish-package
mkdir -p "$work/cargo" "$work/build"
[ $# -gt 0 ] || set -- linux windows
sdk=()
[ -z "${DLSS_SDK:-}" ] || sdk=(-v "$DLSS_SDK:/dlss:ro" -e DLSS_SDK=/dlss -e VULKAN_SDK=/usr)

docker build -q -t "$image" tools/package >/dev/null
# As the current user, so that nothing in target/ belongs to root.
inside() {
    docker run --rm --cpus "${CPUS:-12}" --user "$(id -u):$(id -g)" \
        -v "$PWD:/src:ro" -v "$work:/work" -w /src \
        -e CARGO_HOME=/work/cargo -e CARGO_TARGET_DIR=/work/build -e HOME=/work "${sdk[@]}" "$image" "$@"
}

for system in "$@"; do
    case $system in
        linux) target=x86_64-unknown-linux-gnu program=devilish dlss=${DLSS_SDK:+dlss} ;;
        windows) target=x86_64-pc-windows-gnu program=devilish.exe dlss= ;;
        *) echo "unknown system $system" >&2; exit 2 ;;
    esac
    inside cargo build --locked --release -p devilish_game --target "$target" ${dlss:+--features dlss}
    name=devilish-$version-$system-x86_64
    folder=$work/$name
    rm -rf "$folder"
    mkdir -p "$folder/docs"
    cp "$work/build/$target/release/$program" "$folder/"
    cp -r assets "$folder/"
    cp tools/package/README.txt CHANGELOG.md LICENSE.md NOTICE.md "$folder/"
    cp docs/GAMEPLAY.md docs/CREDITS.md "$folder/docs/"
    cp -r docs/fighters "$folder/docs/"
    inside python3 -I tools/package/licences.py "$target" ${dlss:+devilish_game/dlss} > "$folder/docs/LICENCES.txt"
    if [ -n "$dlss" ]; then
        # NVIDIA's library, under NVIDIA's terms and apart from ours.
        cp "$DLSS_SDK"/lib/Linux_x86_64/rel/libnvidia-ngx-dlss.so.* "$folder/"
        mkdir -p "$folder/docs/NVIDIA-DLSS"
        cp tools/package/dlss/README.txt tools/package/dlss/NOTICES.txt "$folder/docs/NVIDIA-DLSS/"
        cp "$DLSS_SDK/LICENSE.txt" "$folder/docs/NVIDIA-DLSS/LICENSE.txt"
    fi
    rm -f "$folder"-part*
    if [ "$system" = windows ]; then
        sed -i 's/$/\r/' "$folder/README.txt"
        python3 -I tools/package/split.py "$folder" zip
    else
        python3 -I tools/package/split.py "$folder" tar
    fi
done
cd "$work"
sha256sum $(ls | grep -E "^devilish-$version-.*-part.*\.(zip|tar\.gz)$") > SHA256SUMS
cat SHA256SUMS
