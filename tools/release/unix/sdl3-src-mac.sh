#!/bin/sh
# macOS: a copy of SDL's source (the sdl3-src crate at the version in
# launcher/Cargo.lock) with the fixes in tools/release/unix/sdl3-patches applied, in
# build/sdl3-src-mac (git-ignored). package-unix.sh builds rem3d against
# it with cargo's --config patch.crates-io.sdl3-src.path=...
#
#   tools/release/unix/sdl3-src-mac.sh        (package-unix.sh runs it on macOS)
#
# Prints "Patched SDL ..." when it made a new copy (SDL then needs rebuilding:
# its build script doesn't notice), nothing when the copy is up to date.
set -e

cd "$(dirname "$0")/../../.."
VER=$(awk '$0 == "name = \"sdl3-src\"" { getline; gsub(/"/, "", $3); print $3 }' launcher/Cargo.lock)
if [ -z "$VER" ]; then
    echo "sdl3-src not found in launcher/Cargo.lock" >&2
    exit 1
fi
OUT=build/sdl3-src-mac
STAMP="$VER $(cat tools/release/unix/sdl3-patches/*.patch | shasum -a 256 | cut -d' ' -f1)"
if [ -f "$OUT/.patched" ] && [ "$(cat "$OUT/.patched")" = "$STAMP" ]; then
    exit 0
fi

cargo fetch -q --manifest-path launcher/Cargo.toml
SRC=$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/"sdl3-src-$VER" | head -n 1)
if [ ! -f "$SRC/Cargo.toml" ]; then
    echo "sdl3-src-$VER not found in cargo's registry" >&2
    exit 1
fi
rm -rf "${OUT:?}"
mkdir -p build
cp -R "$SRC" "$OUT"
for p in tools/release/unix/sdl3-patches/*.patch; do
    patch -s -p1 -d "$OUT/SDL" < "$p"
done
echo "$STAMP" > "$OUT/.patched"
echo "Patched SDL $VER into $OUT"
