#!/bin/sh
# Starts the port from its Mac app or its AppImage: the app's executable, the AppImage's AppRun.
# (Adapted from Rust.Recomp.RE4's tools/release/unix/launcher.sh.)
#
# The package holds nothing of the game. The first time, this asks for the player's own copy, has
# rem3d-setup make the game from it (rem3d-setup's own text says how), then starts it. After that it
# goes straight to the game, or through a short setup after an update that needs one.
#
# Nothing is written into the package. The game, the settings and the saves are in one folder:
#   macOS: ~/Library/Application Support/REM3D
#   Linux: ${XDG_DATA_HOME:-~/.local/share}/REM3D
# with game/ from the setup (its log: game/setup.log).
#
# RecompLauncher starts this too (recomplauncher.json) and shows everything itself, so nothing is
# asked and no window is made then; the output and exit code are those of the program that runs:
#   <game file> --out=<folder>   its setup step
#   --data <folder> [...]        Play
# With its Easy Setup skipped there are no arguments: then this works as for a double click, inside
# the launcher's own folders.
#
# Arguments go on to the game (--window=windowed, --resolution=2, --mute...), but
#   --setup             runs the setup again first: textures that couldn't be made are tried again
# Environment:
#   REM3D_DATA=<folder>       use this folder instead
#   REM3D_GAME_FILE=<file>    the player's copy, so it isn't asked for
#   REM3D_BACKGROUND=1        a test run: no dialogs (progress and errors go to stderr), and the game
#                             keeps its window off the screen

HERE=$(cd "$(dirname "$0")" && pwd)
if [ -x "$HERE/rem3d/rem3d-setup" ]; then
    BIN=$HERE/rem3d
else
    BIN=$(cd "$HERE/../Resources/rem3d" 2>/dev/null && pwd)
fi
if [ -z "$BIN" ] || [ ! -x "$BIN/rem3d-setup" ]; then
    echo "The package is damaged: rem3d-setup isn't in it. Download it again." >&2
    exit 1
fi
TITLE="RE: The Mercenaries 3D"
MAC=
[ "$(uname -s)" = Darwin ] && MAC=1
HIDDEN=
[ -n "$REM3D_BACKGROUND" ] && [ "$REM3D_BACKGROUND" != 0 ] && HIDDEN=1

# --- started by RecompLauncher ------------------------------------------------

# The game folder the launcher's setup made is {install}/game, its data folder {install}/recompdata:
# the game looks for game/ in the data folder.
launcher_game() {
    beside=${1%/}
    beside=${beside%/*}/game
    if [ ! -e "$1/game" ] && [ -f "$beside/setup.version" ]; then
        mkdir -p "$1" && ln -sfn "$beside" "$1/game"
    fi
}

if [ -n "$RECOMPLAUNCHER" ] && [ $# -gt 0 ]; then
    for a in "$@"; do
        case $a in --out=*) exec "$BIN/rem3d-setup" "$@" ;; esac
    done
    next=
    for a in "$@"; do
        [ -n "$next" ] && { launcher_game "$a"; break; }
        case $a in
            --data) next=1 ;;
            --data=*) launcher_game "${a#--data=}"; break ;;
        esac
    done
    exec "$BIN/rem3d" "$@"
fi

if [ -n "$MAC" ]; then
    DATA="$HOME/Library/Application Support/REM3D"
else
    DATA="${XDG_DATA_HOME:-$HOME/.local/share}/REM3D"
fi
DATA=${REM3D_DATA:-${RECOMPLAUNCHER_DATA:-$DATA}}
GAME=$DATA/game
if [ -z "$REM3D_DATA" ] && [ -n "$RECOMPLAUNCHER_DATA" ]; then
    launcher_game "$DATA"
fi
STATE=$DATA/.setup

# --- dialogs --------------------------------------------------------------------

# AppleScript text: backslashes and quotes escaped.
as_text() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

# Linux: zenity, or kdialog (KDE), or nothing.
linux_ui() {
    if command -v zenity >/dev/null 2>&1; then
        echo zenity
    elif command -v kdialog >/dev/null 2>&1; then
        echo kdialog
    fi
}

say_error() {
    printf '%s: %s\n' "$TITLE" "$1" >&2
    [ -n "$HIDDEN" ] && return
    if [ -n "$MAC" ]; then
        osascript -e "display dialog \"$(as_text "$1")\" with title \"$(as_text "$TITLE")\" buttons {\"OK\"} default button \"OK\" with icon stop" >/dev/null 2>&1
    else
        case $(linux_ui) in
            zenity) zenity --error --title="$TITLE" --no-markup --width=480 --text="$1" 2>/dev/null ;;
            kdialog) kdialog --title "$TITLE" --error "$1" 2>/dev/null ;;
        esac
    fi
}

# Prints the chosen file, or nothing (cancelled, or no dialog is possible).
pick_game() {
    [ -n "$HIDDEN" ] && return
    takes="about 15 minutes on a PC with a graphics card and about an hour and a half on a Steam Deck"
    [ -n "$MAC" ] && takes="about an hour and a quarter on an M1 Mac"
    text="Choose your copy of the 3DS game: Resident Evil: The Mercenaries 3D, USA, Rev 1, as a decrypted .cci or .3ds file. The setup then makes the game from it. This takes $takes (keep it plugged in). Then the game starts by itself."
    if [ -n "$MAC" ]; then
        osascript -e "POSIX path of (choose file with prompt \"$(as_text "$text")\" of type {\"cci\", \"3ds\"})" 2>/dev/null
    else
        case $(linux_ui) in
            zenity)
                zenity --info --title="$TITLE" --no-markup --width=480 --text="$text" 2>/dev/null || return
                zenity --file-selection --title="$TITLE: your copy" --file-filter="3DS game (*.cci, *.3ds) | *.cci *.3ds *.CCI *.3DS" 2>/dev/null ;;
            kdialog)
                kdialog --title "$TITLE" --msgbox "$text" 2>/dev/null || return
                kdialog --title "$TITLE: your copy" --getopenfilename "$HOME" "*.cci *.3ds *.CCI *.3DS|3DS game" 2>/dev/null ;;
            *) echo "$TITLE: no zenity or kdialog here; run it with REM3D_GAME_FILE=<your .cci or .3ds> the first time" >&2 ;;
        esac
    fi
}

# Reads what rem3d-setup prints: "progress <0..1> <text>" goes to the window, the reason a file is
# refused to $STATE/wrong-input, the last failure to $STATE/failed.
progress_ui() {
    # a closed progress window must not stop the setup: keep reading
    trap '' PIPE
    while IFS= read -r line; do
        case $line in
            "progress "*)
                if [ -n "$HIDDEN" ]; then
                    printf 'setup: %s\n' "$line" >&2
                    continue
                fi
                rest=${line#progress }
                text=${rest#* }
                pct=$(LC_ALL=C awk -v f="${rest%% *}" 'BEGIN { printf "%d", f * 100 }')
                if [ -n "$MAC" ]; then
                    printf '%s\t%s\n' "$pct" "$text" > "$STATE/progress.tmp" && mv "$STATE/progress.tmp" "$STATE/progress"
                else
                    printf '%s\n# %s (%s%%)\n' "$pct" "$text" "$pct" 2>/dev/null
                fi
                ;;
            "wrong-input game "*) printf '%s\n' "${line#wrong-input game }" > "$STATE/wrong-input" ;;
            "Setup failed: "*) printf '%s\n' "${line#Setup failed: }" > "$STATE/failed" ;;
        esac
    done
}

# Linux: the window itself.
progress_window() {
    ui=
    [ -z "$HIDDEN" ] && [ -z "$MAC" ] && ui=$(linux_ui)
    case $ui in
        zenity)
            zenity --progress --title="$TITLE" --text="Setting up the game" --percentage=0 --auto-close --no-cancel --width=480 2>/dev/null
            ;;
        kdialog)
            ref=$(kdialog --title "$TITLE" --progressbar "Setting up the game" 100 2>/dev/null)
            service=${ref%% *}
            object=${ref#* }
            while IFS= read -r l; do
                case $l in
                    "# "*) qdbus "$service" "$object" setLabelText "${l#\# }" >/dev/null 2>&1 ;;
                    *) qdbus "$service" "$object" Set "" value "$l" >/dev/null 2>&1 ;;
                esac
            done
            qdbus "$service" "$object" close >/dev/null 2>&1
            ;;
    esac
    # what's left when the window was closed early, or all of it
    cat >/dev/null
}

# macOS: the window runs beside the setup and reads $STATE/progress.
mac_window_start() {
    [ -n "$MAC" ] && [ -z "$HIDDEN" ] || return
    rm -f "$STATE/progress" "$STATE/done"
    REM3D_PROGRESS_DIR=$STATE REM3D_TITLE=$TITLE osascript -l JavaScript "$BIN/progress-mac.js" >/dev/null 2>"$STATE/progress-window.log" &
    WINDOW_PID=$!
}

mac_window_stop() {
    [ -n "$WINDOW_PID" ] || return
    : > "$STATE/done"
    sleep 1
    kill "$WINDOW_PID" 2>/dev/null
    WINDOW_PID=
}

# --- setup ------------------------------------------------------------------------

AGAIN=
n=$#
while [ "$n" -gt 0 ]; do
    a=$1
    shift
    if [ "$a" = --setup ]; then AGAIN=1; else set -- "$@" "$a"; fi
    n=$((n - 1))
done

if [ -n "$AGAIN" ] || ! "$BIN/rem3d-setup" --ready --out "$GAME" >/dev/null 2>&1; then
    if ! mkdir -p "$GAME" "$STATE"; then
        say_error "$DATA can't be written to."
        exit 1
    fi
    # before the player looks for the file
    if ! why=$("$BIN/rem3d-setup" --can-compile); then
        why=$(printf '%s\n' "$why" | sed -n 's/^Setup failed: //p')
        # (no quote mark in the text: bash takes it for one inside ${})
        say_error "${why:-The setup could not start.}"
        exit 1
    fi
    file=$REM3D_GAME_FILE
    while :; do
        if [ -z "$file" ] && [ -z "$(find "$GAME/" -maxdepth 1 \( -iname '*.cci' -o -iname '*.3ds' \) 2>/dev/null)" ]; then
            file=$(pick_game)
            if [ -z "$file" ]; then
                [ -n "$HIDDEN" ] && { say_error "no game file: set REM3D_GAME_FILE."; exit 1; }
                exit 0
            fi
        fi
        rm -f "$STATE/wrong-input" "$STATE/failed" "$STATE/status"
        mac_window_start
        { "$BIN/rem3d-setup" ${file:+"$file"} --out "$GAME" 2>"$STATE/setup.err"; echo $? > "$STATE/status"; } | progress_ui | progress_window
        mac_window_stop
        [ "$(cat "$STATE/status" 2>/dev/null)" = 0 ] && break
        if [ -f "$STATE/wrong-input" ]; then
            say_error "$(cat "$STATE/wrong-input")"
            [ -n "$HIDDEN" ] && exit 1
            # a file of the player's: another one
            file=$(pick_game)
            [ -n "$file" ] || exit 0
            continue
        fi
        why=$(cat "$STATE/failed" 2>/dev/null || tail -n 1 "$STATE/setup.err" 2>/dev/null)
        say_error "The setup failed: ${why:-it stopped without a word.}

What it did is in:
$GAME/setup.log"
        exit 1
    done
    rm -rf "$STATE"
fi

# --- the game -----------------------------------------------------------------------

exec "$BIN/rem3d" --data "$DATA" "$@"
