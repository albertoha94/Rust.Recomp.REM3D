#!/bin/sh
# Makes the Mac and the Linux (Steam Deck) release packages, as package.ps1 makes Windows' zip.
# (Adapted from Rust.Recomp.RE4's tools/release/package-unix.sh.)
#
# They hold nothing of the game: rem3d is built with the feature dll, and rem3d-setup makes the game
# on the player's computer from their own copy. tools/release/unix/launcher.sh starts both.
#
#   sh tools/release/package-unix.sh [--appimage | --bare] [--out <folder>]
#
# Run it from a checkout with the zakuro clone in it (README.md), on the system the package is for:
#   macOS (Apple Silicon; Command Line Tools, Rust, CMake):
#     Rust.Recomp.REM3D-v<version>-macos-arm64.dmg   the app (ad-hoc signed) and "Read me first.txt"
#     Rust.Recomp.REM3D-v<version>-macos-arm64.zip   for RecompLauncher: the app, recomplauncher.json
#   Linux x86_64 (Rust, CMake, a C compiler, libusb-1.0 headers; for the Steam Deck in an Ubuntu 24.04
#   distrobox, whose glibc is not too new for it):
#     Rust.Recomp.REM3D-v<version>-linux-x86_64.AppImage   recomplauncher.json at its root
# into build/release, or --out's folder.
#
# --appimage   Linux: appimagetool needs the `file` command. Where that is missing (the distrobox) the
#              script stops once the files are laid out; run it with --appimage where it is there (the
#              SteamOS host) for the rest.
# --bare       a test: only lays the files out, without the parts that are downloaded (Real-ESRGAN, Zig,
#              MoltenVK, libusb). The setup then uses the system's C compiler and leaves the textures.
#
# The other parts come from build/release-deps (git-ignored), downloaded there at fixed versions and
# checked by SHA-256. A file that isn't on the list of what a release may hold stops it.
set -e

MODE=
OUT=
while [ $# -gt 0 ]; do
    case $1 in
        --appimage | --bare) MODE=$1 ;;
        --out) OUT=$2; shift ;;
        *) echo "usage: $0 [--appimage | --bare] [--out <folder>]" >&2; exit 1 ;;
    esac
    shift
done
[ -z "$OUT" ] || { mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd); }
cd "$(dirname "$0")/../.."
REPO=$(pwd)
OUT=${OUT:-$REPO/build/release}
UNIX=$REPO/tools/release/unix
APP_NAME="RE The Mercenaries 3D"
# the oldest macOS the app starts on: MoltenVK 1.4.2's
OLDEST=12.0
fail() { echo "$1" >&2; exit 1; }
# needs_newer <version> <files>: those with any part (every object of an archive, every kind of processor)
# made for a newer macOS than version
needs_newer() {
    than=$1
    shift
    for f in "$@"; do
        otool -arch all -l "$f" | awk -v than="$than" -v file="$f" '
            function number(v, n) { split(v, n, "."); return n[1] * 1000 + n[2] }
            $1 == "cmd" { old = $2 == "LC_VERSION_MIN_MACOSX" }
            $1 == "minos" || (old && $1 == "version") {
                if (number($2) > number(than)) { bad++; if (number($2) > number(most)) most = $2 }
            }
            END { if (bad) print file ": " bad " made for macOS " most }'
    done
}

case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) MAC=1 ;;
    Linux-x86_64) MAC= ;;
    *) fail "macOS on Apple Silicon or Linux x86_64 only" ;;
esac
[ -n "$MAC" ] && [ "$MODE" = --appimage ] && fail "--appimage: Linux only"
version() { sed -n 's/^version = "\(.*\)"/\1/p' "$1" | head -n 1; }
VER=$(version launcher/Cargo.toml)
[ "$VER" = "$(version setup/Cargo.toml)" ] || fail "launcher/Cargo.toml and setup/Cargo.toml have different versions: rem3d and its setup check that they are the same"
[ -f zakuro/crates/zakuro/Cargo.toml ] || fail "no zakuro clone in this folder (README.md, step 2)"

NAME=Rust.Recomp.REM3D-v$VER
STAGE=$OUT/stage-unix
if [ -n "$MAC" ]; then
    APP=$STAGE/dmg/$APP_NAME.app
    TOP=$APP/Contents/Resources
else
    TOP=$STAGE/AppDir
fi
R=$TOP/rem3d

sha256() {
    (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1
}
DEPS=$REPO/build/release-deps
# fetch <url> <sha256> <file in build/release-deps>
fetch() {
    mkdir -p "$DEPS"
    if [ ! -f "$DEPS/$3" ] || [ "$(sha256 "$DEPS/$3")" != "$2" ]; then
        echo "Downloading $1"
        curl -fsSL -o "$DEPS/$3.part" "$1"
        mv "$DEPS/$3.part" "$DEPS/$3"
    fi
    # (a wrong file is downloaded again the next time)
    [ "$(sha256 "$DEPS/$3")" = "$2" ] || fail "$3: unexpected SHA-256"
}
# check <file> <sha256>
check() {
    [ -f "$1" ] && [ "$(sha256 "$1")" = "$2" ] || fail "$1: missing or unexpected SHA-256"
}

COMPILER=system
ZIG=0.17.1
if [ "$MODE" != --bare ]; then
    # Real-ESRGAN: the release Windows' zip has too (v0.2.5.0), its models are the same files
    ESRGAN=https://github.com/xinntao/Real-ESRGAN/releases/download/v0.2.5.0
    if [ -n "$MAC" ]; then
        ESRGAN_ZIP=realesrgan-macos.zip
        ESRGAN_SHA=c1c35d92079085de96b9d547fd7e4464bc8a2e9ccf28d7b8c712d72ade91b7cc
        fetch "$ESRGAN/realesrgan-ncnn-vulkan-20220424-macos.zip" e0ad05580abfeb25f8d8fb55aaf7bedf552c375b5b4d9bd3c8d59764d2cc333a "$ESRGAN_ZIP"
        # Vulkan on Apple's Metal; zakuro looks for it in ../Frameworks from the program's folder
        fetch https://github.com/KhronosGroup/MoltenVK/releases/download/v1.4.2/MoltenVK-macos.tar \
            f95765a6229cb7b915990a2890ce12ebe36a730b021545d3d52ae69ce4c4024e moltenvk.tar
    else
        ESRGAN_ZIP=realesrgan-ubuntu.zip
        ESRGAN_SHA=22c2296a39b40cc43ac92615c827ab6d4b60b7142e8cee59f718e3f8e2cdbda9
        fetch "$ESRGAN/realesrgan-ncnn-vulkan-20220424-ubuntu.zip" e5aa6eb131234b87c0c51f82b89390f5e3e642b7b70f2b9bbe95b6a285a40c96 "$ESRGAN_ZIP"
        # the setup's C compiler: SteamOS has none
        COMPILER=zig-$ZIG
        fetch "https://ziglang.org/download/$ZIG/zig-x86_64-linux-$ZIG.tar.xz" \
            3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a zig.tar.xz
        fetch https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
            ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 appimagetool-x86_64.AppImage
        fetch https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
            2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d runtime-x86_64
    fi
fi

if [ "$MODE" != --appimage ]; then

# --- the programs, with nothing of the game ---------------------------------------

export CMAKE_GENERATOR="${CMAKE_GENERATOR:-Unix Makefiles}"
mkdir -p "$OUT"
TARGET=$OUT/target-unix
if [ -n "$MAC" ]; then
    # for everything compiled here: cargo's linker, cc (hidapi, objc_exception), SDL's cmake and libusb's make.
    # Without it C is made for the macOS of the SDK here, and SDL leaves out its checks for older ones.
    # What is built already doesn't notice a change of it: a folder for each
    export MACOSX_DEPLOYMENT_TARGET=$OLDEST
    TARGET=$TARGET-macos$OLDEST
fi
TARGET=${CARGO_TARGET_DIR:-$TARGET}
export CARGO_TARGET_DIR="$TARGET"
# source files named in the programs (error messages): without this computer's folders, and so the
# user's name, only what comes after them, as package.ps1 does. Of two that fit, the later one counts
CARGO_FOLDER=${CARGO_HOME:-$HOME/.cargo}
SEP=$(printf '\037')
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~$SEP--remap-path-prefix=$CARGO_FOLDER=cargo$SEP--remap-path-prefix=$REPO=rem3d"
# rustc keeps the linker's "was built for newer macOS version" to itself without this
[ -z "$MAC" ] || CARGO_ENCODED_RUSTFLAGS="$CARGO_ENCODED_RUSTFLAGS$SEP-Wlinker-info"
# the same for the C in it (SDL)
export CFLAGS="-ffile-prefix-map=$HOME=~" CXXFLAGS="-ffile-prefix-map=$HOME=~"
SDL_SOURCE=
if [ -n "$MAC" ] && [ "$MODE" != --bare ]; then
    # libusb, for Xbox One / Series and Switch 2 controllers over USB, and SDL with a fix for some of them
    sh "$UNIX/build-libusb-mac.sh"
    export CMAKE_INCLUDE_PATH="$REPO/build/libusb-mac/include"
    export CMAKE_LIBRARY_PATH="$REPO/build/libusb-mac/lib"
    if sh "$UNIX/sdl3-src-mac.sh" | grep "Patched SDL"; then
        (cd launcher && cargo clean --release -p sdl3-sys) 2>/dev/null || true
    fi
    SDL_SOURCE=$REPO/build/sdl3-src-mac
fi
build_rem3d() {
    if [ -n "$MAC" ]; then
        # SDL loads libusb from beside the program. A patched crate changes Cargo.lock: put back after
        cp launcher/Cargo.lock "$OUT/Cargo.lock.saved"
        ok=1
        (cd launcher && cargo rustc --release --features dll --bin rem3d ${SDL_SOURCE:+--config "patch.crates-io.sdl3-src.path=\"$SDL_SOURCE\""} \
            -- -C link-arg=-Wl,-rpath,@executable_path) || ok=
        mv "$OUT/Cargo.lock.saved" launcher/Cargo.lock
        [ -n "$ok" ]
    else
        (cd launcher && cargo build --locked --release --features dll)
    fi
}
# logged <command>: its messages are kept in $OUT/build.log too
logged() {
    rm -f "$OUT/build.ok"
    { "$@" && : > "$OUT/build.ok"; } 2>&1 | tee -a "$OUT/build.log"
    [ -f "$OUT/build.ok" ] || exit 1
    rm "$OUT/build.ok"
}
build_setup() { (cd setup && cargo build --locked --release); }
rm -f "$OUT/build.log"
logged build_setup
logged build_rem3d
RUN=$TARGET/release/rem3d
USB=libusb-1.0.so
[ -n "$MAC" ] && USB=libusb-1.0.dylib
if [ "$MODE" != --bare ] && ! LC_ALL=C grep -q "$USB" "$RUN"; then
    # SDL configured before libusb was there doesn't notice it: once more
    (cd launcher && cargo clean --release -p sdl3-sys)
    logged build_rem3d
    LC_ALL=C grep -q "$USB" "$RUN" || fail "SDL was built without libusb: install its headers (libusb-1.0-0-dev)"
fi
# without this fix of ours the game can end as it starts (sdl3-patches/hidapi-own-run-loop-mode.patch)
if [ -n "$MAC" ] && [ "$MODE" != --bare ]; then
    LC_ALL=C grep -q SDL_hidapi_manager "$RUN" || fail "SDL was built without the fixes in $UNIX/sdl3-patches: delete build/sdl3-src-mac and run this again"
fi
# everything linked in is for the oldest macOS too, whatever made it
if [ -n "$MAC" ]; then
    newer=$(find "$TARGET/release" -type f \( -name '*.a' -o -name '*.rlib' \) | while IFS= read -r f; do needs_newer "$OLDEST" "$f"; done)
    [ -z "$newer" ] || fail "linked in, but made for a newer macOS than $OLDEST: delete $TARGET and run this again
$newer"
    ! grep "built for newer" "$OUT/build.log" >&2 || fail "the linker was given parts made for a newer macOS than $OLDEST (above): delete $TARGET and run this again"
fi
# the build for developers has the game linked in: it must never go out
if [ -n "$MAC" ]; then LIBRARY=librem3d_game.dylib; else LIBRARY=librem3d_game.so; fi
LC_ALL=C grep -q "$LIBRARY" "$RUN" || fail "$RUN isn't the build with the feature dll"

# --- the files ---------------------------------------------------------------------

rm -rf "${STAGE:?}"
mkdir -p "$R/link" "$R/overrides" "$R/licenses/egui-fonts"
cp "$RUN" "$TARGET/release/rem3d-setup" "$R/"
# a Mac's program also lists the object files it was linked from
[ -z "$MAC" ] || strip -S -x "$R/rem3d" "$R/rem3d-setup"
for f in rem3d rem3d-setup; do
    for folder in "$HOME" "$CARGO_FOLDER" "$REPO"; do
        ! LC_ALL=C grep -qF "$folder/" "$R/$f" || fail "$f names this computer's folder $folder: delete $TARGET and run this again"
    done
done
cp README.md LICENSE "$R/"
cp overrides/*.c "$R/overrides/"
# what the game's code may call in rem3d (setup/src/pieces.rs, code.rs)
if [ -n "$MAC" ]; then
    nm -gU "$RUN" | sed -n 's/^.* _\(zakuro_[a-z0-9_]*\)$/\1/p'
else
    nm -D --defined-only "$RUN" | sed -n 's/^.* \(zakuro_[a-z0-9_]*\)$/\1/p'
fi | LC_ALL=C sort > "$R/link/exports.txt"
[ -s "$R/link/exports.txt" ] || fail "rem3d exports no zakuro_* functions: was it built with the feature dll?"
# the list the setup and rem3d tell this release's code by (setup/src/pieces.rs)
{
    echo "version $VER"
    echo "clang $COMPILER"
    for f in "$R"/overrides/*.c; do echo "override $(basename "$f")"; done
} > "$R/link/pieces.txt"

# the licences of the fonts and SDL built into rem3d
crate_dir() {
    (cd launcher && cargo metadata --offline --locked --format-version 1 --features dll) |
        python3 -I -c "import json,os,sys; print([os.path.dirname(p['manifest_path']) for p in json.load(sys.stdin)['packages'] if p['name'] == '$1'][0])"
}
cp "$(crate_dir epaint_default_fonts)"/fonts/*.txt "$R/licenses/egui-fonts/"
cp "$(crate_dir sdl3-src)/SDL/LICENSE.txt" "$R/licenses/SDL3.txt"

if [ "$MODE" != --bare ]; then
    rm -rf "${DEPS:?}/realesrgan"
    mkdir -p "$DEPS/realesrgan" "$R/realesrgan/models"
    (cd "$DEPS/realesrgan" && unzip -q "../$ESRGAN_ZIP")
    check "$DEPS/realesrgan/realesrgan-ncnn-vulkan" "$ESRGAN_SHA"
    check "$DEPS/realesrgan/models/realesrgan-x4plus.bin" 713ee713b0353afaa27976f0563a64a5043bd70b9bd8936c2e26e25ebcdbcddf
    check "$DEPS/realesrgan/models/realesrgan-x4plus.param" 35330ececcea33b6c397a72548e788d5d53becee4734c50b7fada36e89f10a86
    cp "$DEPS/realesrgan/realesrgan-ncnn-vulkan" "$R/realesrgan/"
    chmod +x "$R/realesrgan/realesrgan-ncnn-vulkan"
    cp "$DEPS/realesrgan/models/realesrgan-x4plus.bin" "$DEPS/realesrgan/models/realesrgan-x4plus.param" "$R/realesrgan/models/"
    # the licences, which name Windows' build
    SYSTEM=Ubuntu
    [ -n "$MAC" ] && SYSTEM=macOS
    sed -e 's/realesrgan-ncnn-vulkan\.exe/realesrgan-ncnn-vulkan/g' -e '/^- vcomp140/d' -e 's/built into the exe/built into it/' \
        -e "s/portable Windows release/portable $SYSTEM release/" -e 's/on your PC/on your computer/' \
        tools/release/realesrgan-license.txt > "$R/realesrgan/LICENSE.txt"
    if [ -n "$MAC" ]; then
        # SDL loads it from beside rem3d
        cp build/libusb-mac/lib/libusb-1.0.0.dylib "$R/libusb-1.0.dylib"
        # it lists the object files it was linked from too, with this computer's folders
        strip -S -x "$R/libusb-1.0.dylib"
        cp build/libusb-mac/COPYING "$R/licenses/libusb.txt"
        mkdir -p "$TOP/Frameworks"
        tar -xOf "$DEPS/moltenvk.tar" MoltenVK/MoltenVK/dynamic/dylib/macOS/libMoltenVK.dylib > "$TOP/Frameworks/libMoltenVK.dylib"
        tar -xOf "$DEPS/moltenvk.tar" MoltenVK/LICENSE > "$R/licenses/MoltenVK.txt"
    else
        mkdir "$R/zig"
        tar -xJf "$DEPS/zig.tar.xz" -C "$R/zig" --strip-components=1
        cat > "$R/zig/zig-cc" <<'EOF'
#!/bin/sh
# rem3d-setup's C compiler: Zig's clang for this computer. Zig adds debug data by itself, 8 times the
# size of the code and half as long again to compile: -g0 leaves it out
exec "$(dirname "$0")/zig" cc -g0 -fno-sanitize=undefined "$@"
EOF
        chmod +x "$R/zig/zig-cc"
    fi
fi

if [ -n "$MAC" ]; then
    WHERE="The files are in $APP_NAME.app/Contents/Resources/rem3d/."
    PARTS="libusb-1.0.dylib    libusb 1.0.30 (LGPL-2.1, licenses/libusb.txt), built unchanged from its source
                    release (https://github.com/libusb/libusb/releases/tag/v1.0.30); SDL loads it for
                    Xbox One / Series and Switch 2 controllers over USB. Any compatible
                    libusb-1.0.dylib can take its place.
../Frameworks/libMoltenVK.dylib
                    MoltenVK 1.4.2 (Apache-2.0, licenses/MoltenVK.txt; https://github.com/KhronosGroup/MoltenVK),
                    unchanged: Vulkan on Apple's Metal.
The setup compiles the game with your Mac's own C compiler (Apple's Command Line Tools)."
    SDL_FIX=", with the fix in
                      tools/release/unix/sdl3-patches of the repository"
else
    WHERE="The files are in rem3d/ in the AppImage (--appimage-extract shows them)."
    PARTS="zig/                Zig $ZIG (MIT, zig/LICENSE; https://ziglang.org), unchanged: the setup compiles the
                    game with it. It carries C library headers and sources under licences of their
                    own (glibc: LGPL-2.1, musl: MIT, and others; see zig/lib/libc).
AppImage            its type2 runtime (MIT, https://github.com/AppImage/type2-runtime), with squashfuse
                    (BSD-2-Clause) and libfuse 3 (LGPL-2.1).
libusb              not included: SDL uses the system's for controllers over USB, where there is one."
    SDL_FIX=
fi
cat > "$R/THIRD-PARTY.txt" <<EOF
Third-party software in this release
=====================================

Rust.Recomp.REM3D itself: MIT (LICENSE). Source: https://github.com/albertoha94/Rust.Recomp.REM3D
(overrides/*.c is the port's own C, compiled into the game by the setup.)

No part of Resident Evil: The Mercenaries 3D is included. The game belongs to Capcom; rem3d-setup
recompiles it on your computer from your own copy.

$WHERE

realesrgan/         Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and ncnn
                    (BSD-3-Clause), unchanged from its portable release; the setup upscales the
                    game's textures with it (realesrgan/LICENSE.txt has the licences).
rem3d-setup         includes 3dsrecomp (https://github.com/fearkov/3dsrecomp, MIT), the recompiler,
                    zakuro's texture code (MIT, below), and Rust crates (sha2, png, flate2, rayon, libc
                    and their dependencies; MIT and/or Apache-2.0).
rem3d               includes zakuro (https://github.com/fearkov/zakuro, MIT), with this port's changes
                    (patches/ in the repository), and the Rust crates listed in the repository's
                    Cargo.lock files, under their own licences (MIT, Apache-2.0, zlib, BSD, ISC and
                    similar permissive licences), among them:
                    - SDL 3 (https://github.com/libsdl-org/SDL, zlib licence, built from source)$SDL_FIX,
                      which reads the controllers; its licence in licenses/SDL3.txt.
                    - symphonia (MPL-2.0, unmodified; source: https://github.com/pdeljanov/Symphonia)
                    - egui's built-in fonts: Ubuntu Light (Ubuntu Font Licence 1.0), Noto Emoji (SIL
                      OFL 1.1), Hack (MIT/Bitstream Vera) and emoji-icon-font (MIT); licences in
                      licenses/egui-fonts/.
link/exports.txt    the list of functions rem3d gives the game's code (made from rem3d).
link/pieces.txt     the list the setup tells this release's parts by.
$PARTS

The MIT licence of 3dsrecomp and zakuro:

$(cat zakuro/LICENSE)
EOF

# RecompLauncher's file: at the AppImage's root, beside the app in the Mac's zip
MANIFEST=$TOP/recomplauncher.json
if [ -n "$MAC" ]; then
    mkdir -p "$STAGE/zip"
    MANIFEST=$STAGE/zip/recomplauncher.json
fi
cp tools/release/recomplauncher.json "$MANIFEST"
grep -q "\"$NAME-linux-x86_64.AppImage\"" "$MANIFEST" || fail "tools/release/recomplauncher.json names another version's AppImage: it has to say $NAME-linux-x86_64.AppImage"

if [ -n "$MAC" ]; then
    cp "$UNIX/progress-mac.js" "$R/"
    cp "$UNIX/rem3d.icns" "$TOP/"
    mkdir -p "$APP/Contents/MacOS"
    cp "$UNIX/launcher.sh" "$APP/Contents/MacOS/rem3d-launcher"
    chmod +x "$APP/Contents/MacOS/rem3d-launcher"
    cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>$APP_NAME</string>
	<key>CFBundleExecutable</key>
	<string>rem3d-launcher</string>
	<key>CFBundleIconFile</key>
	<string>rem3d.icns</string>
	<key>CFBundleIdentifier</key>
	<string>io.github.albertoha94.rust-recomp-rem3d</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>$APP_NAME</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$VER</string>
	<key>CFBundleVersion</key>
	<string>$VER</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.action-games</string>
	<key>LSMinimumSystemVersion</key>
	<string>$OLDEST</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
EOF
    # no program or library in the app asks for a newer macOS than it says
    says=$(plutil -extract LSMinimumSystemVersion raw -o - "$APP/Contents/Info.plist")
    newer=$(find "$APP" -type f | while IFS= read -r f; do
        case "$(file -b "$f")" in (Mach-O*) needs_newer "$says" "$f" ;; esac
    done)
    [ -z "$newer" ] || fail "the app says macOS $says or later, but these need a newer one:
$newer"
else
    cp "$UNIX/launcher.sh" "$TOP/AppRun"
    chmod +x "$TOP/AppRun"
    cp "$UNIX/icon.svg" "$TOP/rust-recomp-rem3d.svg"
    cat > "$TOP/rust-recomp-rem3d.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=RE: The Mercenaries 3D
Comment=Rust.Recomp.REM3D: the 3DS game recompiled from your own copy
Exec=AppRun
Icon=rust-recomp-rem3d
Categories=Game;ActionGame;
Terminal=false
EOF
fi

# none of this computer's folders, and so not the user's name, in any file, those of the other parts too
for folder in "$HOME" "$CARGO_FOLDER" "$REPO"; do
    names=$(LC_ALL=C grep -rlF "$folder/" "$TOP" || true)
    [ -z "$names" ] || fail "these name this computer's folder $folder:
$names"
done

fi # not --appimage
[ -x "$R/rem3d" ] || fail "$STAGE: no laid-out files (run it without --appimage first)"

# --- nothing but what's on the list ---------------------------------------------------

ALLOWED='^(rem3d|rem3d-setup|README\.md|LICENSE|THIRD-PARTY\.txt|progress-mac\.js|libusb-1\.0\.dylib)$
^link/(exports|pieces)\.txt$
^overrides/[a-z_]+\.c$
^licenses/(SDL3|libusb|MoltenVK)\.txt$
^licenses/egui-fonts/[A-Za-z0-9_.-]+\.txt$
^realesrgan/(realesrgan-ncnn-vulkan|LICENSE\.txt|models/realesrgan-x4plus\.(bin|param))$
^zig/(zig|zig-cc|LICENSE|README\.md|(lib|doc)/.*)$'
strays=$(cd "$R" && find . -type f | sed 's/^\.\///' | grep -vE "$ALLOWED" || true)
others=$(cd "$TOP" && find . -type f ! -path './rem3d/*' | sed 's/^\.\///' |
    grep -vE '^(Frameworks/libMoltenVK\.dylib|rem3d\.icns|AppRun|recomplauncher\.json|rust-recomp-rem3d\.(svg|desktop))$' || true)
[ -z "$strays$others" ] || fail "not on the list of what a release may hold:
$strays
$others"
if [ "$MODE" = --bare ]; then
    echo "laid out in $TOP"
    exit 0
fi

# --- the package ------------------------------------------------------------------------

if [ -n "$MAC" ]; then
    # signed for nobody (no Developer ID), every program and then the app: Apple Silicon runs nothing unsigned
    for f in "$TOP/Frameworks/libMoltenVK.dylib" "$R/libusb-1.0.dylib" "$R/realesrgan/realesrgan-ncnn-vulkan" "$R/rem3d-setup" "$R/rem3d"; do
        codesign -f -s - "$f"
    done
    codesign -f -s - "$APP"
    codesign --verify --deep --strict "$APP"
    cp "$UNIX/read-me-first-macos.txt" "$STAGE/dmg/Read me first.txt"
    ln -s /Applications "$STAGE/dmg/Applications"
    MADE=$OUT/$NAME-macos-arm64.dmg
    # -ov: over an earlier one
    hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$STAGE/dmg" -fs HFS+ -format UDZO -ov "$MADE"
    # the zip: links, permissions and the signature as they are, no ._ files
    ZIP=$OUT/$NAME-macos-arm64.zip
    mv "$APP" "$STAGE/zip/"
    ditto -c -k --norsrc --noextattr "$STAGE/zip" "$ZIP"
    mkdir "$STAGE/unzipped"
    ditto -x -k "$ZIP" "$STAGE/unzipped"
    codesign --verify --deep --strict "$STAGE/unzipped/$APP_NAME.app"
    echo "$ZIP: $(($(wc -c < "$ZIP") / 1048576)) MB, SHA-256 $(sha256 "$ZIP")"
else
    if ! command -v file >/dev/null 2>&1; then
        echo "The files are laid out in $STAGE. appimagetool needs the \`file\` command, which is missing here:"
        echo "run \`sh tools/release/package-unix.sh --appimage\` where it is (the SteamOS host)."
        exit 0
    fi
    MADE=$OUT/$NAME-linux-x86_64.AppImage
    chmod +x "$DEPS/appimagetool-x86_64.AppImage"
    # unpacked and run, so no FUSE is needed here
    ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$DEPS/appimagetool-x86_64.AppImage" --no-appstream --runtime-file "$DEPS/runtime-x86_64" "$TOP" "$MADE"
fi
rm -rf "${STAGE:?}"
echo "$MADE: $(($(wc -c < "$MADE") / 1048576)) MB, SHA-256 $(sha256 "$MADE")"
