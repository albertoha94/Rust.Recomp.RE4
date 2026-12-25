#!/bin/sh
# First-start launcher of the macOS app and the Linux AppImage (the app's
# executable / the AppImage's AppRun). The package holds no game: the first
# time, this asks for the player's own .ipa, has re4-prepare recompile it and
# upscale its images (several minutes), then starts the game. After that it
# goes straight to the game (re4-prepare says "Already built" right away, or
# rebuilds after an update of the package).
#
# Data (not inside the package, which is read-only):
#   macOS: ~/Library/Application Support/Rust.Recomp.RE4/
#   Linux: ${XDG_DATA_HOME:-~/.local/share}/Rust.Recomp.RE4/
#     game/   re4-prepare --out (the recompiled game, upscaled images, prepare.log)
#     home/   re4-run --home (saves, and the settings chosen in the game)
#     options.txt   options for re4-run, if there is one (versions 1.1 to 1.3
#             made it; now the game has its own settings page): see read_options
#
# RecompLauncher starts this program too (recomplauncher.json), with arguments
# a double click never has, and shows everything itself. Nothing is asked then,
# no window is made, options.txt is not read, and the output and exit code are those of
# the program that runs:
#   --out=<folder> [--ipa=<file>]   its setup step: re4-prepare
#   <folder> [--home=<folder> ...]  Play: re4-run
# With its Easy Setup skipped there are no arguments, only RECOMPLAUNCHER_DATA:
# then this works as for a double click, inside the launcher's own folders.
# Environment:
#   RE4_DATA=<folder>  use this data folder instead
#   RE4_IPA=<file>     the .ipa to set up from (no file picker)
#   RE4_HIDDEN=1       no dialogs at all (progress and errors go to stderr); re4-run
#                      also keeps its window hidden (scripted test runs)
# Arguments are passed on to re4-run (--windowed, --scale=N, --mute, ...), after
# the ones in options.txt: the same option given here wins.

HERE=$(cd "$(dirname "$0")" && pwd)
if [ -n "$APPDIR" ] && [ -x "$APPDIR/re4/re4-run" ]; then
    BIN=$APPDIR/re4
elif [ -x "$HERE/re4/re4-run" ]; then
    BIN=$HERE/re4
else
    BIN=$(cd "$HERE/../Resources/re4" 2>/dev/null && pwd)
fi
TITLE="Resident Evil 4 Mobile Edition"

if [ "$(uname -s)" = Darwin ]; then
    MAC=1
    DATA="$HOME/Library/Application Support/Rust.Recomp.RE4"
    LIB=librc_game.dylib
else
    MAC=
    DATA=${XDG_DATA_HOME:-$HOME/.local/share}/Rust.Recomp.RE4
    LIB=librc_game.so
fi
DATA=${RE4_DATA:-${RECOMPLAUNCHER_DATA:-$DATA}}
GAME=$DATA/game
# The launcher's data folder is {install}/recompdata and Easy Setup's game is in
# {install}/game: the same one here.
if [ -z "$RE4_DATA" ] && [ "${RECOMPLAUNCHER_DATA##*/}" = recompdata ]; then
    GAME=${RECOMPLAUNCHER_DATA%/*}/game
fi
STATE=$DATA/.setup
VERSION=$(cat "$BIN/VERSION" 2>/dev/null)

# --- dialogs -----------------------------------------------------------------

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
    echo "$TITLE: $1" >&2
    [ -n "$RE4_HIDDEN" ] && return
    if [ -n "$MAC" ]; then
        osascript -e "display dialog \"$(as_text "$1")\" with title \"$(as_text "$TITLE")\" buttons {\"OK\"} default button \"OK\" with icon stop" >/dev/null 2>&1
    else
        case $(linux_ui) in
            zenity) zenity --error --title="$TITLE" --no-markup --text="$1" 2>/dev/null ;;
            kdialog) kdialog --title "$TITLE" --error "$1" 2>/dev/null ;;
        esac
    fi
}

# Prints the chosen .ipa, or nothing (cancelled / no dialog possible).
pick_ipa() {
    if [ -n "$RE4_IPA" ]; then
        printf '%s\n' "$RE4_IPA"
        RE4_IPA=
        return
    fi
    [ -n "$RE4_HIDDEN" ] && return
    text="Choose your copy of the iOS game: Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa (version 1.04.10, unedited). Setup then recompiles it and upscales all its images with AI: this takes a while (up to about 45 minutes), and the game starts by itself."
    if [ -n "$MAC" ]; then
        osascript -e "POSIX path of (choose file with prompt \"$(as_text "$text")\" of type {\"ipa\", \"com.apple.itunes.ipa\", \"public.zip-archive\"})" 2>/dev/null
    else
        case $(linux_ui) in
            zenity)
                zenity --info --title="$TITLE" --no-markup --text="$text" 2>/dev/null || return
                zenity --file-selection --title="$TITLE: your .ipa" --file-filter="iOS app (*.ipa) | *.ipa *.IPA" 2>/dev/null ;;
            kdialog)
                kdialog --title "$TITLE" --msgbox "$text" 2>/dev/null || return
                kdialog --title "$TITLE: your .ipa" --getopenfilename "$HOME" "*.ipa *.IPA|iOS app (*.ipa)" 2>/dev/null ;;
            *) echo "$TITLE: run it with RE4_IPA=<your .ipa> the first time (no zenity or kdialog found)" >&2 ;;
        esac
    fi
}

# Progress window while setup runs; reads "progress <0..1> <text>" lines on stdin.
# Writes $STATE/wrong-input (the reason) when the .ipa isn't the supported game.
progress_ui() {
    # A closed progress window must not stop the setup: keep reading.
    trap '' PIPE
    shown=
    while IFS= read -r line; do
        case $line in
            "progress "*)
                rest=${line#progress }
                f=${rest%% *}
                text=${rest#* }
                if [ -n "$RE4_HIDDEN" ]; then
                    echo "setup: $line" >&2
                    continue
                fi
                # "Already built" alone: no window at all.
                if [ -z "$shown" ] && [ "$f" = "1.000" ]; then
                    continue
                fi
                shown=1
                pct=$(awk -v f="$f" 'BEGIN { printf "%d", f * 100 }')
                if [ -n "$MAC" ]; then
                    printf '%s\t%s\n' "$pct" "$text" > "$STATE/progress.tmp" && mv "$STATE/progress.tmp" "$STATE/progress"
                else
                    printf '%s\n# %s (%s%%)\n' "$pct" "$text" "$pct"
                fi
                ;;
            "wrong-input game "*)
                printf '%s\n' "${line#wrong-input game }" > "$STATE/wrong-input"
                ;;
        esac
    done
}

# The window itself: zenity / kdialog on Linux, a small Cocoa window (JXA) on macOS.
progress_window() {
    if [ -n "$RE4_HIDDEN" ]; then
        cat >/dev/null
        return
    fi
    if [ -n "$MAC" ]; then
        cat >/dev/null
        return
    fi
    case $(linux_ui) in
        zenity)
            zenity --progress --title="$TITLE" --text="Setting up the game" --percentage=0 --auto-close --no-cancel --width=480 2>/dev/null
            ;;
        kdialog)
            ref=$(kdialog --title "$TITLE" --progressbar "Setting up the game" 100 2>/dev/null)
            svc=${ref%% *}
            obj=${ref#* }
            while IFS= read -r l; do
                case $l in
                    "# "*) qdbus "$svc" "$obj" setLabelText "${l#\# }" >/dev/null 2>&1 ;;
                    *) qdbus "$svc" "$obj" Set "" value "$l" >/dev/null 2>&1 ;;
                esac
            done
            qdbus "$svc" "$obj" close >/dev/null 2>&1
            ;;
        *) cat >/dev/null ;;
    esac
}

# macOS: the progress window runs beside the setup, reading $STATE/progress.
mac_window_start() {
    [ -n "$MAC" ] && [ -z "$RE4_HIDDEN" ] || return
    rm -f "$STATE/progress" "$STATE/done"
    RE4_PROGRESS_DIR=$STATE RE4_TITLE=$TITLE osascript -l JavaScript "$BIN/progress-mac.js" >/dev/null 2>"$STATE/progress-window.log" &
    WINDOW_PID=$!
}

mac_window_stop() {
    [ -n "$WINDOW_PID" ] || return
    : > "$STATE/done"
    sleep 1
    kill "$WINDOW_PID" 2>/dev/null
    WINDOW_PID=
}

# --- compiler ----------------------------------------------------------------

CC_ARG=
if [ -n "$MAC" ]; then
    # Xcode's Command Line Tools give cc. Ask xcode-select first: calling cc
    # without them only pops up Apple's installer with no word from us.
    need_cc() {
        xcode-select -p >/dev/null 2>&1 && [ -x "$(xcode-select -p)/usr/bin/clang" ] || [ -x /Library/Developer/CommandLineTools/usr/bin/clang ] \
            || xcrun --find clang >/dev/null 2>&1
    }
else
    # Bundled Zig (zig cc) in the AppImage; else the system's cc.
    if [ -x "$BIN/../zig/zig-cc" ]; then
        CC_ARG=--cc=$(cd "$BIN/../zig" && pwd)/zig-cc
        export ZIG_GLOBAL_CACHE_DIR="$DATA/zig-cache"
        export ZIG_LOCAL_CACHE_DIR="$DATA/zig-cache"
    fi
    need_cc() {
        [ -n "$CC_ARG" ] || command -v "${CC:-cc}" >/dev/null 2>&1
    }
fi

# Zig starts itself again for each file, by the path Linux gives for the running
# program. In a mounted AppImage that path can turn into "zig (deleted)" and the
# compile fails, so a copy outside it does the work: in the cache folder, which
# is deleted with it. $1: the game folder, $2: the .ipa given, if any. Nothing
# is copied when re4-prepare has nothing to compile.
zig_outside() {
    [ -n "$CC_ARG" ] || return
    if [ -f "$1/$LIB" ] && [ "$(cat "$1/rc_game.version" 2>/dev/null)" = "$VERSION" ] && [ -f "$1/recomp/images.json" ]; then
        if [ -z "$2" ] || [ ! -f "$1/game.ipa" ] || cmp -s "$2" "$1/game.ipa"; then
            return
        fi
    fi
    rm -rf "$ZIG_LOCAL_CACHE_DIR/zig"
    if mkdir -p "$ZIG_LOCAL_CACHE_DIR" && cp -R "$BIN/../zig" "$ZIG_LOCAL_CACHE_DIR/zig"; then
        CC_ARG=--cc=$(cd "$ZIG_LOCAL_CACHE_DIR/zig" && pwd)/zig-cc
    else
        # No room, most likely: the one in the AppImage may still do.
        rm -rf "$ZIG_LOCAL_CACHE_DIR/zig"
    fi
}

# --- started by RecompLauncher ------------------------------------------------

# Its setup step.
launcher_prepare() {
    out=
    ipa=
    for a in "$@"; do
        case $a in --out=*) out=${a#--out=} ;; --ipa=*) ipa=${a#--ipa=} ;; esac
    done
    # A finished setup of this build needs no compiler: it only says so.
    if [ "$(cat "$out/setup.version" 2>/dev/null)" != "$VERSION" ] && ! need_cc; then
        # The launcher shows the last lines: one that says what to do.
        if [ -n "$MAC" ]; then
            echo "Setup needs Apple's Command Line Tools. Open Terminal and run \"xcode-select --install\". Once they are installed, set the game up again."
        else
            echo "Setup needs a C compiler (cc) and none was found."
        fi
        exit 1
    fi
    if [ -z "$CC_ARG" ]; then
        exec "$BIN/re4-prepare" "$@"
    fi
    # Zig's cache (about 240 MB) is only scratch: in the launcher's temp folder,
    # which it empties, else next to the game and deleted here.
    if [ -n "$RECOMPLAUNCHER" ] && [ -n "$TMPDIR" ]; then
        export ZIG_GLOBAL_CACHE_DIR="$TMPDIR/zig-cache" ZIG_LOCAL_CACHE_DIR="$TMPDIR/zig-cache"
        zig_outside "$out" "$ipa"
        exec "$BIN/re4-prepare" "$@" "$CC_ARG"
    fi
    export ZIG_GLOBAL_CACHE_DIR="$out/zig-cache" ZIG_LOCAL_CACHE_DIR="$out/zig-cache"
    zig_outside "$out" "$ipa"
    "$BIN/re4-prepare" "$@" "$CC_ARG"
    status=$?
    rm -rf "$out/zig-cache"
    exit $status
}

for a in "$@"; do
    case $a in --out=*) launcher_prepare "$@" ;; esac
done
case $1 in
    "" | -*) ;;
    *) exec "$BIN/re4-run" "$@" ;;
esac

# --- options.txt ---------------------------------------------------------------

# Prints the options switched on in options.txt, one per line: the lines that
# start with --, without the spaces around them. Any line endings (Windows'
# and old Mac ones too); everything else in the file is ignored. Nothing in it
# is ever run as shell.
read_options() {
    [ -f "$DATA/options.txt" ] || return 0
    LC_ALL=C tr '\r' '\n' < "$DATA/options.txt" | LC_ALL=C sed -n -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e '/^--./p'
}

# --- setup -------------------------------------------------------------------

mkdir -p "$GAME" "$STATE" "$DATA/home" || { say_error "Can't create $DATA"; exit 1; }

# The files setup leaves for the game to read. Without one of them the game only
# says to run setup again, so that is done here: re4-prepare puts back what is
# missing, from the player's copy (asked for again if that is what is gone).
files_there() {
    for f in game.ipa recomp/images.json dylibs/libgcc_s.1.dylib dylibs/libstdc++.6.0.9.dylib dylibs/libsqlite3.dylib; do
        [ -f "$GAME/$f" ] || return 1
    done
}

# Setup runs unless this package already finished it.
if files_there && [ -f "$GAME/$LIB" ] && [ -f "$GAME/setup.version" ] && [ "$(cat "$GAME/setup.version")" = "$VERSION" ] && [ -f "$GAME/textures/upscaled-all-v2.txt" ]; then
    :
else
    if ! need_cc; then
        if [ -n "$MAC" ]; then
            say_error "Setup needs Apple's Command Line Tools (the C compiler). Open Terminal, run:

xcode-select --install

then start the game again once they are installed."
        else
            say_error "Setup needs a C compiler (cc) and none was found."
        fi
        exit 1
    fi
    while :; do
        IPA_ARG=
        if [ ! -f "$GAME/game.ipa" ]; then
            ipa=$(pick_ipa)
            [ -n "$ipa" ] || exit 0
            IPA_ARG=--ipa=$ipa
        fi
        rm -f "$STATE/wrong-input" "$STATE/status"
        mac_window_start
        zig_outside "$GAME" "${IPA_ARG#--ipa=}"
        { "$BIN/re4-prepare" "--out=$GAME" ${IPA_ARG:+"$IPA_ARG"} ${CC_ARG:+"$CC_ARG"} 2>"$STATE/prepare.err"; echo $? > "$STATE/status"; } \
            | progress_ui | progress_window
        mac_window_stop
        status=$(cat "$STATE/status" 2>/dev/null)
        if [ "$status" = 0 ]; then
            break
        fi
        if [ -f "$STATE/wrong-input" ]; then
            say_error "$(cat "$STATE/wrong-input")

Choose your unedited Resident Evil 4 1.04.10 .ipa (Resident_Evil__4_Platinum_1.04.10_ios_3.0.ipa)."
            [ -z "$RE4_HIDDEN" ] || exit 1
            continue
        fi
        say_error "Setup failed: $(tail -n 1 "$STATE/prepare.err" 2>/dev/null)

The full log is in:
$GAME/prepare.log"
        exit 1
    done
    # Zig's cache isn't needed once the game is built.
    rm -rf "$DATA/zig-cache"
fi

cd "$DATA" || exit 1
# The file's options, each as one argument, between two marks (the game's settings
# page says what was set there), then the command line's: re4-run takes the last
# one of a kind.
n=$#
set -- "$@" --options-txt
while IFS= read -r line; do
    [ -n "$line" ] && set -- "$@" "$line"
done <<EOF
$(read_options)
EOF
set -- "$@" --options-txt-end
while [ "$n" -gt 0 ]; do
    arg=$1
    shift
    set -- "$@" "$arg"
    n=$((n - 1))
done
exec "$BIN/re4-run" "$GAME" "--home=$DATA/home" "$@"
