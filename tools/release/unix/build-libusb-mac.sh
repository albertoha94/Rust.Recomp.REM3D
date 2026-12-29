#!/bin/sh
# macOS: builds libusb from its official source release into build/libusb-mac
# (git-ignored), for SDL3's controller drivers that talk to USB directly:
#   - Xbox One / Series controllers over USB (Microsoft's and other makers', e.g.
#     PowerA): they are not HID devices and macOS has no driver for them, so
#     neither the GameController framework nor IOKit HID sees them;
#   - Switch 2 controllers (Pro Controller, Joy-Con 2, GameCube) over USB: SDL
#     sends them their start-up over USB.
# Bluetooth controllers don't use it (GameController framework / HIDAPI).
#
#   tools/release/unix/build-libusb-mac.sh        (package-unix.sh runs it on macOS)
#
# Result: build/libusb-mac/include/libusb-1.0/libusb.h and
# build/libusb-mac/lib/libusb-1.0.dylib (install name
# @rpath/libusb-1.0.0.dylib), plus build/libusb-mac/COPYING (LGPL-2.1).
# SDL's CMake finds it through CMAKE_INCLUDE_PATH / CMAKE_LIBRARY_PATH (set by
# package-unix.sh) and loads libusb-1.0.dylib at run time from next to rem3d
# (rem3d carries an @executable_path rpath): copy it there with the exe.
# Needs only the Command Line Tools (cc, make); no Homebrew.
set -e

LIBUSB_VERSION=1.0.30
LIBUSB_SHA256=fea36f34f9156400209595e300840767ab1a385ede1dc7ee893015aea9c6dbaf

cd "$(dirname "$0")/../../.."
OUT=$(pwd)/build/libusb-mac
# The oldest macOS it is for: package-unix.sh's, which is rem3d's and the app's. One built for another is
# built again. (Exported for make too: it links the dylib, and without it takes the SDK's version.)
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"
built_for() { otool -l "$OUT/lib/libusb-1.0.dylib" | awk '$1 == "minos" { print $2; exit }'; }
if [ -f "$OUT/lib/libusb-1.0.dylib" ] && [ -f "$OUT/include/libusb-1.0/libusb.h" ] && [ -f "$OUT/COPYING" ] &&
    [ "$(built_for)" = "$MACOSX_DEPLOYMENT_TARGET" ]; then
    exit 0
fi

SRC=$(pwd)/build/libusb-mac-src
rm -rf "${SRC:?}" "${OUT:?}"
mkdir -p "$SRC"
# the source stays with the packages' other parts, so it is downloaded once
TAR="$(pwd)/build/release-deps/libusb-$LIBUSB_VERSION.tar.bz2"
if [ ! -f "$TAR" ]; then
    mkdir -p "$(pwd)/build/release-deps"
    echo "Downloading libusb $LIBUSB_VERSION"
    curl -fsSL -o "$TAR.part" "https://github.com/libusb/libusb/releases/download/v$LIBUSB_VERSION/libusb-$LIBUSB_VERSION.tar.bz2"
    mv "$TAR.part" "$TAR"
fi
got=$(shasum -a 256 "$TAR" | cut -d' ' -f1)
if [ "$got" != "$LIBUSB_SHA256" ]; then
    rm -f "$TAR"
    echo "libusb-$LIBUSB_VERSION.tar.bz2: unexpected SHA-256" >&2
    exit 1
fi
tar -xjf "$TAR" -C "$SRC"
(
    cd "$SRC/libusb-$LIBUSB_VERSION"
    ./configure --prefix="$OUT" --disable-static --disable-dependency-tracking >configure.log 2>&1 \
        || { tail -n 30 configure.log >&2; exit 1; }
    make -j"$(sysctl -n hw.ncpu)" >make.log 2>&1 || { tail -n 30 make.log >&2; exit 1; }
    make install >install.log 2>&1 || { tail -n 30 install.log >&2; exit 1; }
    cp COPYING "$OUT/COPYING"
)
# Install name relative to the exe's rpath, not this build folder.
install_name_tool -id @rpath/libusb-1.0.0.dylib "$OUT/lib/libusb-1.0.0.dylib"
rm -rf "${SRC:?}"
echo "Built libusb $LIBUSB_VERSION into build/libusb-mac"
