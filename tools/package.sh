#!/usr/bin/env bash
# Builds the packages for a release: tools/package.sh [linux] [windows]
# Needs Docker and Python. The result is in target/package/.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
work=$PWD/target/package
image=devilish-package
mkdir -p "$work/cargo" "$work/build"
[ $# -gt 0 ] || set -- linux windows

docker build -q -t "$image" tools/package >/dev/null
# As the current user, so that nothing in target/ belongs to root.
inside() {
    docker run --rm --cpus "${CPUS:-12}" --user "$(id -u):$(id -g)" \
        -v "$PWD:/src:ro" -v "$work:/work" -w /src \
        -e CARGO_HOME=/work/cargo -e CARGO_TARGET_DIR=/work/build -e HOME=/work "$image" "$@"
}

for system in "$@"; do
    case $system in
        linux) target=x86_64-unknown-linux-gnu program=devilish ;;
        windows) target=x86_64-pc-windows-gnu program=devilish.exe ;;
        *) echo "unknown system $system" >&2; exit 2 ;;
    esac
    inside cargo build --locked --release -p devilish_game --target "$target"
    name=devilish-$version-$system-x86_64
    folder=$work/$name
    rm -rf "$folder"
    mkdir -p "$folder/docs"
    cp "$work/build/$target/release/$program" "$folder/"
    cp -r assets "$folder/"
    cp tools/package/README.txt CHANGELOG.md LICENSE.md NOTICE.md "$folder/"
    cp docs/GAMEPLAY.md docs/CREDITS.md "$folder/docs/"
    cp -r docs/fighters "$folder/docs/"
    inside python3 -I tools/package/licences.py "$target" > "$folder/docs/LICENCES.txt"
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
