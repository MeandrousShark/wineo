#!/bin/bash
# Writes the standard library every acceptance checkpoint starts from, so the
# desktop app is always judged against the same games. Nothing here touches
# the real HOME or XDG directories: everything lands in DIR, which is a
# WINEO_PORTABLE_DIR folder.
#
# Usage:
#   scripts/acceptance-library.sh DIR
#   env WINEO_PORTABLE_DIR=DIR wineo-gui
#
# DIR must not exist or must be an empty folder, and nothing in DIR is ever
# changed or deleted. An empty DIR is replaced by a new folder, so its own
# mode, owner, and ACLs don't carry over. The library is built in a private folder (mode 700) made
# next to DIR, then moved into place with one rename, which replaces an empty
# DIR or a missing one and fails on anything else, including a symlink or a
# folder something filled in the meantime. The up-front check only gives a
# friendly message; the rename is what keeps DIR safe. To start over, remove
# the folder yourself and run this again.
#
# Layout of a portable root (see crates/wineo-core/src/paths.rs):
#   config/config.toml              only the runner root, set to runners/
#   config/environments/NAME.toml   the games
#   config/library.toml             favorites, hidden, added dates, [view]
#   stats/NAME.jsonl                playtime and last played
#   art/NAME/                       posters and a few panel banners (grid.png,
#                                   hero.png, and art.toml)
#   prefixes/NAME                   minimal fake Wine prefixes, a Proton one,
#                                   and two CrossOver bottles
#   custom-prefixes/NAME            a fake prefix outside the prefix root
#   games/NAME.sh                   native stubs
#   roms/NAME.EXT                   empty fake ROMs for the emulated games
#   cores/fake_libretro.so          an empty RetroArch core one of them names
#   runners/fake/bin/               a fake Wine runner named "fake"
#   installers/setup.exe            a fake installer the fake runner runs
#   import/legacy-app/              a standalone fake prefix for Import prefix
#   prefixes/adopt-me               a prefix with no environment, for New to adopt
#   prefixes/leftover-*             three more, for Checkup's leftovers (below)
#   host/                           a throwaway HOME for Add emulated games (below)
#   hook-markers.log                not written here: the hook games append to it
#                                   when launched (see Hooks below)
# Every path inside a config is relative to DIR, so the folder can move,
# except one ROM argument under host/ (below).
#
# Add emulated games refuses a portable folder, so its fakes live in DIR/host,
# a throwaway HOME with its own XDG folders, opened without
# WINEO_PORTABLE_DIR (the command is printed at the end):
#   host/bin/                       fake dolphin-emu, duckstation-qt, retroarch
#   host/config/retroarch/cores/    two fake RetroArch cores that both play .sfc
#   host/config/wineo/environments/ one game already imported from host/roms,
#                                   seven for the details and genres, 15 for
#                                   the progress of looking details up, and 13
#                                   for ratings and anti-cheat (below)
#   host/config/wineo/library.toml  Steam numbers two of those were given, and
#                                   a yes to one's anti-cheat warning
#   host/roms/                      the ROM folders, one per emulator
#   host/epic/                      a fake Legendary, the owned list it prints,
#                                   and the versions Epic lists (below)
#   host/data/wineo/epic/legendary/ its saved login
#   host/data/wineo/runners/fake/   the fake Wine runner, for new Epic games
#   host/config/wineo/config.toml   [epic] legendary and the "fake" runner
#   host/cache/wineo/details/       saved details for six of those seven, and
#                                   every answer the 13 need
# The imported game's ROM argument is absolute, so DIR/host can't be moved
# after it's written. The fakes come first on PATH, and wineo takes the first
# match, so a real emulator with the same command name is hidden behind its
# fake. Real emulators under other command names, system-wide Flatpaks, and
# the distro cores in /usr/lib*/libretro still show up beside them. The
# SteamGridDB key still comes from the real keyring.
#
# On macOS the library is the same, but for the dates of the run (below), and
# host/ is no use there: wineo ignores XDG_* and doesn't offer emulated or Epic games, so the script
# prints no command for it. The native stubs run there (Running Test, the
# Sleeper games, Hooks On A Native Game, the Panel games). A Wine, Steam, GOG, Epic, Amazon, or
# emulated game can't, and shows "Linux only".
#
# Each game below has a `# source:` comment saying what it covers, and the
# summary table printed at the end is built from those comments, so the two
# can't disagree. Dates are fixed, so every run writes the same library; the
# "ago" labels drift as days pass (the library was designed on 2026-11-06).
# Only the ratings and the anti-cheat list under host/ are dated from the run,
# since those go stale in a week (below).
#
# What this can't fake, because it lives outside DIR:
#   - Steam install state, name, size, Proton build, and platform. They are
#     read from the real Steam under the real HOME. The made-up app ids below
#     aren't installed there, so the Steam games show "not installed" with no
#     Native or Windows label. In a portable folder the app skips Steam
#     discovery too, so no "new installs" offer appears.
#   - Steam playtime, which also comes from Steam (shown as unknown).
#   - A GOG "Update available" badge. The app never checks GOG in a portable
#     folder, and a check needs a GOG login in the host keyring plus network.
#     The GOG folder state behind "Finish update" is host-only as well.
#   - Any Epic state in the portable library: Epic games live in the host
#     library only, so a portable folder shows no Epic badge, Update row, or
#     Finish update, and Import from Epic says "Epic games live in the host
#     library". They are in DIR/host instead (below), where wineo's records
#     of installed games would hold absolute folders, so the card states come
#     from installing there.
#   - Run state (exited, failed, stopped, lost). It lives in host XDG state.
#     Starting the long-running game below creates a small folder there.
#
# Needs only bash (macOS's 3.2 will do) and the system's own tools: coreutils
# and awk on Linux, and what macOS ships with there, where Perl does the final
# rename.

set -euo pipefail
# With it set, cd can pick another folder, and prints where it went.
unset CDPATH

die() {
    echo "acceptance-library: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: acceptance-library.sh [--] DIR

Writes the standard acceptance-test library into DIR, a WINEO_PORTABLE_DIR
folder with over a hundred games covering every source, tag, favorite, hidden,
playtime, title, and art case the desktop app shows. DIR must not exist or
must be an empty folder, and its parent must exist; nothing is deleted or
overwritten. Then run:

  env WINEO_PORTABLE_DIR=DIR wineo-gui

or, on macOS, with the app scripts/macos-app.sh makes:

  env WINEO_PORTABLE_DIR=DIR /Applications/wineo.app/Contents/MacOS/wineo-gui

DIR/host is a throwaway HOME for Add emulated games, which refuses a portable
folder. Open it with the command printed at the end, which sets HOME, the XDG
folders, and PATH to DIR/host. DIR/host can't be moved afterwards. It's for
Linux only; the rest of the library works on macOS too.

Options:
  -h, --help   show this help
EOF
}

case ${1:-} in
    -h | --help)
        usage
        exit 0
        ;;
    --) shift ;;
esac
[[ $# -eq 1 && -n $1 ]] || {
    usage >&2
    exit 2
}

system=$(uname -s)
bad_path="the folder's path can't hold a quote, backslash, or control character"
dir=$1
# Before any $(), which would drop a newline that ends it.
[[ $dir != *$'\n'* ]] || die "$bad_path"
while [[ $dir == */ && $dir != / ]]; do dir=${dir%/}; done
base=$(basename -- "$dir")
case $base in
    / | . | ..) die "$1 has no folder name to create; give a new folder name" ;;
esac
parent=$(dirname -- "$dir")
[[ -d $parent ]] || die "the parent folder $parent doesn't exist (it is not created for you)"

# A friendly early refusal. It fails closed: a folder that can't be listed
# counts as not empty. The rename at the end is what actually protects DIR.
if [[ -L $dir ]]; then
    die "$dir is a symlink; give the name of a new or empty folder instead"
elif [[ -e $dir ]]; then
    [[ -d $dir ]] || die "$dir exists and is not a folder"
    listing=$(ls -A -- "$dir" 2>&1) || die "can't list $dir, so can't tell it is empty (nothing was changed)"
    [[ -z $listing ]] || die "$dir is not empty; use a new or empty folder (nothing is deleted)"
fi

# Where DIR will be. Its parent exists, and DIR itself isn't a symlink.
real_parent=$(realpath -- "$parent" && echo .)
real_parent=${real_parent%$'\n'.}
final=${real_parent%/}/$base
# host/'s tekken-3.toml holds the path in a TOML string, which none of these
# can be in.
[[ $final != *[\"\\[:cntrl:]]* ]] || die "$bad_path"

# Everything is written into a private folder beside DIR, so nothing else can
# write into it and a symlink swapped into DIR can't redirect a write. Only
# this folder is ever removed, and only until the final rename succeeds.
root=''
moved=0
cleanup() {
    if [[ $moved -eq 0 && -n $root ]]; then
        rm -rf -- "$root"
    fi
}
trap cleanup EXIT
# A signal while the folder is being made waits until its name is known, or it
# would stay behind.
held=0
trap 'held=1' HUP INT TERM
if made=$(trap '' HUP INT TERM && exec mktemp -d -- "${real_parent%/}/.acceptance-library.XXXXXX"); then root=$made; fi
trap 'exit 1' HUP INT TERM
((held == 0)) || exit 1
[[ -n $root ]] || die "can't make a work folder in $parent"

config=$root/config
mkdir -p "$config/environments" "$root/games" "$root/stats" "$root/art" "$root/prefixes"

# Runners stay in the host's data folder even in a portable root, so the
# runner root points inside DIR instead. There's no default runner: the other
# games keep theirs, and New environment's installer items pick "fake" under
# Additional wine options.
printf 'schema_version = 1\n\n[defaults]\nrunner_root = "runners"\n' >"$config/config.toml"

# A fake Wine runner for New environment's installer, Target, and Clean up
# installer items. It builds a bare prefix and runs an installer that is a
# shell script; every other call succeeds without doing anything.
mkdir -p "$root/runners/fake/bin" "$root/installers"
cat >"$root/runners/fake/bin/wine" <<'WINE'
#!/bin/sh
case $1 in
    wineboot)
        if [ "${2:-}" = --init ]; then
            # wineo finds C: and Z: paths through these links, like real Wine.
            mkdir -p "$WINEPREFIX/drive_c" "$WINEPREFIX/dosdevices"
            ln -sfn ../drive_c "$WINEPREFIX/dosdevices/c:"
            ln -sfn / "$WINEPREFIX/dosdevices/z:"
            printf 'WINE REGISTRY Version 2\n\n#arch=win64\n' >"$WINEPREFIX/system.reg"
            printf 'WINE REGISTRY Version 2\n' >"$WINEPREFIX/user.reg"
        fi
        ;;
    *.exe) [ -f "$1" ] && exec sh "$1" ;;
esac
exit 0
WINE
printf '#!/bin/sh\nexit 0\n' >"$root/runners/fake/bin/wineserver"
chmod +x "$root/runners/fake/bin/wine" "$root/runners/fake/bin/wineserver"

# The fake installer: "installs" a game named after the prefix's folder,
# which is the environment's name unless its prefix folder was overridden.
cat >"$root/installers/setup.exe" <<'SETUP'
#!/bin/sh
name=$(basename "$WINEPREFIX")
mkdir -p "$WINEPREFIX/drive_c/Games/$name"
: >"$WINEPREFIX/drive_c/Games/$name/game.exe"
echo "Installed $name"
SETUP

# Covers Import prefix (plan 0064): a prefix outside prefixes/, so no game is
# made from it and it stays for Import prefix's Browse to find. The marker in
# system.reg says win64, so the review doesn't stop to ask for an architecture,
# and the drive link is the one the prefixes above have. Pick the "fake"
# runner for it, then the import, the fetch checkbox's states, and Finished
# with its Choose artwork... button can all be tried without a real prefix.
import_prefix=$root/import/legacy-app
mkdir -p "$import_prefix/dosdevices" "$import_prefix/drive_c/Program Files/Legacy App"
printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win64\n' \
    >"$import_prefix/system.reg"
printf 'WINE REGISTRY Version 2\n' >"$import_prefix/user.reg"
printf 'WINE REGISTRY Version 2\n' >"$import_prefix/userdef.reg"
ln -s ../drive_c "$import_prefix/dosdevices/c:"
: >"$import_prefix/drive_c/Program Files/Legacy App/app.exe"

# Covers New environment's Summary (plan 0064): a compatible prefix where a
# new environment named adopt-me would go, with no environment of its own. On
# Windows, Empty, type "Adopt Me" and pick the "fake" runner under Additional
# wine options: the Summary notes the prefix will be registered in place, and
# so does the strip beside Create.
adopt_prefix=$root/prefixes/adopt-me
mkdir -p "$adopt_prefix/dosdevices" "$adopt_prefix/drive_c"
printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win64\n' \
    >"$adopt_prefix/system.reg"
printf 'WINE REGISTRY Version 2\n' >"$adopt_prefix/user.reg"
printf 'WINE REGISTRY Version 2\n' >"$adopt_prefix/userdef.reg"
ln -s ../drive_c "$adopt_prefix/dosdevices/c:"

# Covers leftover prefixes in Checkup, "wineo validate", and "wineo rm
# --leftover" (plan 0090), with adopt-me above as a fourth and nothing else.
# Use again needs the "fake" runner picked.
# - leftover-plain: Use again and Move to trash, with a save in it, last
#   changed by Windows in 2025.
# - leftover-lost: its playtime is still there, so its config is missing and
#   it has only Use again.
# - leftover-snapshots: its two snapshots go to the trash with it, under the
#   name they were taken for, leftover-saga.
leftover_prefix() {
    local prefix=$root/prefixes/$1
    mkdir -p "$prefix/dosdevices" "$prefix/drive_c/Games/$1/Saves"
    printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win64\n' \
        >"$prefix/system.reg"
    printf 'WINE REGISTRY Version 2\n' >"$prefix/user.reg"
    printf 'WINE REGISTRY Version 2\n' >"$prefix/userdef.reg"
    ln -s ../drive_c "$prefix/dosdevices/c:"
    : >"$prefix/drive_c/Games/$1/game.exe"
    printf 'level 3\n' >"$prefix/drive_c/Games/$1/Saves/one.sav"
}
leftover_prefix leftover-plain
touch -t 202506011200 "$root/prefixes/leftover-plain/"{system,user,userdef}.reg
leftover_prefix leftover-lost
printf '{"started_at":"2026-10-01T18:00:00Z","ended_at":"2026-10-01T19:00:00Z"}\n' >"$root/stats/leftover-lost.jsonl"
leftover_prefix leftover-snapshots
for label in first-boss before-the-patch; do
    snapshot=$root/prefixes/.wineo-snapshots/leftover-saga/$label
    mkdir -p "$snapshot/prefix/drive_c"
    printf 'WINE REGISTRY Version 2\n\n#arch=win64\n' >"$snapshot/prefix/system.reg"
    printf 'schema_version = 1\nprefix = "prefixes/leftover-snapshots"\nrunner = "fake"\narch = "win64"\n' \
        >"$snapshot/config.toml"
    printf '{"version":1,"environment":"leftover-saga","label":"%s","prefix":"prefixes/leftover-snapshots","layout":"Wine","created_at":"2026-10-01T18:00:00Z"}\n' \
        "$label" >"$snapshot/manifest.json"
done

# Eight 600x900 posters (2:3), sized for coverflow, whose middle cover decodes
# up to 960x1440. Each has its own color, a grid of straight lines and a
# diagonal (so a left or right tilt visibly bends them), a corner triangle on
# the top left only (so a mirrored cover shows), and a big digit 1 to 8 (so
# cards tell apart and order in the strip reads). The 2:3 crop shows at the
# frame. Indexed PNGs, about 5 KB each as base64, embedded so no image tool is
# needed and the bytes never change.
posters=(
    iVBORw0KGgoAAAANSUhEUgAAAlgAAAOECAMAAABKM78OAAAAD1BMVEXILS2MGRn/3Hj///8UFBT5fmKoAAAN7UlEQVR42u3d247bxhZF0arY///NgewHNyWS4qUWVSWO/Xgi9GRrDQQwEfiU6lzgiq/AgeXAcmA5B5YbDVbJXTyg0V0DLI0wrOrL0ojAqr4sjQSs/5w7eWA5sBxYDiywHFgOLAfWz3caYLkIrAKWA8uNA6uA5SKwiq/FgeXAcmDNf8R/CqKxeGBpgKUBlkHAAksDLI1vhfW3+/uCMzpY/boy+jCw6jWwjH47WPUKWEYHq2tXRh8IVo3DMvo9YdUyjCujgxVxZfShYNVhXBkdrIgro4MVcWV0sCKujA5WxJXRwYq4MvoosEoQlkHuDKvEYBkErGFcGX0cWCUDyyC3h1USsAwCVgKWQcB6/MNhXBl9KFhlGFdGvzMsg4CVgGUQsBKwDAJWApZBwErAMghYCVgGASsByyBgJWAZBKwELIOAlYBlELASsAwCVgKWQcBKwDIIWAlYBgErAcsgYCVgGQSsBCyDgJWAZRCwErAMAlYClkHASsAyCFgJWAYBKwHLIGAlYBkErAQsg4CVgGUQsBKwDAJWApZBwErAMghYCVgGASsByyBgJWAZBKwELIOAlYBlELASsAwCVgKWQcBKwDIIWAlYBgErAcsgYCVgGQSsBCyDgJWAZRCwErCqQcAKwNrwiAYBazesLc9oELD2wqpggRWAVeuWhzQIWPtglbpJlkFuC+tx04/8/d+2/fvK3ffm1PxhewKWb9UlYPlSXQKW79QlYPlKXQKWb9RtgbX3dUOZ+3OlP6Z73XDyPdbcc648qkHA2gRr/kGXn9UgYG2BVcDSCMBafNLFhzUIWO9hrTzq0tMaBKy3sApYGgFY68+68LgGAesNrHcPO/+8BgFrHVYBSyMAa8PTzj6wQcBag7Xpceee2CBgrcAqYGkEYG193plHNghYi7C2P/DrMxsErCVYBSyNAKxdT/zy0AYBax7Wzkd+fmqDgDULq4ClEYC1/5mfHtsgYM3AOvLQ0+c2CFivsApYGgFYB5968uAGAesZ1uHH/vnkBgFr7iNgafQA61WWQcBqAetFlkHAAkujX1jPsgwCVhtYT7IMAhZYGj3DmsoyCFitYE1kGQQssDT6hvVTlkHAagerzP11lAYBCyyNPmGVp79f1yBgtYFVwAILLI1xYBWwwIrAKmCBBZbGOLAKWGBFYBWwwAJLYxxYBSywIrAukmV0sAwC1jiyjH4/WJfIMjpYBgFrnFcORr81rGoQsMDSGAdWNQhYEVjVIGCBpTEOrGoQsCKwqkHAAkuje1jZF/BGvy+sqCyjgwUWWI1/kaAso98ZVlCW0cECC6zmv0hMltHvDSsmy+hggQVW4BcJyTL63WGFZBkdLLDAivwiEVlGBysiy+hggQVW6BcJyDI6WBFZRgcLLLBiv0hzWUYHKyLL6GCBBVbwF2ksy+hgRWQZHSywwIr+Ik1lGR2siCyjgwUWWOFfpKEso4MVkWV0sMACK/6LNJNldLAisowOFlj3gfW46Udqw/vturqW2y6pAQsssBxYYIEFFlhgubFgZV83mLJHWF/wHsuUYIEFFlgOLAcWWGCB5cByYIEFFlgOLAcWWGCB5cByYIEFFlgOLAcWWGCB5cByYIEFFlgOLAcWWGCB5cByYIEFFlgOLAcWWGCB5cByYIEFFlgOrG7u14kDCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrB5gPW76kdrwxsFxJ1htbkkNWGCBBRZYYIEFFlhggTUWrG963QCW91hggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQXWN8H6FEqwwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAutesB43/UhteGD1CKvNLakBCyywwAILLLDAAgsssMaC5XWD1w3eY4EFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZY94X1uOlHasMDq0dYbW5JDVhggQUWWGCBBRZYYIE1FiyvG7xu8B4LLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwLovrMdNP1Ib3jg4PnWfgNXmltSABRZYYIEFFlhggQUWWGPB+qbXDWB5jwUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGB9EywHlgMLLLDAcmA5sMACCywHlgMLLLDAcmA5sMACCywHlgMLLLDAcmA5sMACCywHlgMLLLDAcmA5sMACCywHlgMLLLDAcmA5sMACCywHlgMLLLDAAgssBxZYYIEFFlgOLLDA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9AmrPP39ugYBqw2sAhZYYGmMA6uABVYEVgELLLA0xoFVwAIrAquABRZYGuPAKmCBFYF1kSyjg2UQsMaRZfT7wbpEltHBMghY47xyMPqtYVWDgAWWxjiwqkHAisCqBgELLI1xYFWDgBWBVQ0CFlga3cPKvoA3+n1hRWUZHSywwGr8QYKyjH5nWEFZRgcLLLCaf5CYLKPfG1ZMltHBAguswAcJyTL63WGFZBkdLLDAinyQiCyjgxWRZXSwwAIr9EECsowOVkSW0cECC6zYB2kuy+hgRWQZHSywwAp+kMayjA5WRJbRwQILrOgHaSrL6GBFZBkdLLDACn+QhrKMDlZEltHBAgus+AdpJsvoYEVkGR0ssO4D63HTH6kN78t1dS23XVIDFlhgObDAAgsssMByY8HKvm4wZY+wfsF7LFOCBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwmt6fAQ8ssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywWsF63PRHasO7FsfXgHft52257ZIasMACCyywwAILLLDAAmssWL29bgArD+uW77HAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgusD8G624EFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWOPBetz0R2rDA6dHWG1uSQ1YYIEFFlhggQUWWGCBNRYsrxu8bvAeCyywwAILLLDAAgsssMACCyywwAILHLDAAgsssMByYIEFFlhggQVHSxxnDiywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDGgDXOwJ86sMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrLFgPW76I7XhgdUjrDa3pAYssMACCyywwAILLLDAGguW1w1eN3iPBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIH1G2DBARZYYIHlwAILLLDAAsuBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEF1jFYj5v+SG1418K62x2F1eaW1IAFFlgOLLDAAgsssNxYsH7T6wawvMcCCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywHFhggQUWWGA5sMACCyywwHJggQUWWGCB5cACCyywwALLgQUWWGCBBZYDCyywwAILLAcWWGCBBRZYDiywwAILLLAcWGCB1RsslzywHFhggQUWWGA5sMACCyywwHJggQUWWGCB5cACCyywwALLgQUWWGCBBZYDCyywwAILLAcWWGCBBRZYDiywwAILLLAcWGCBBRZYYDmwwAILLLDAcmA5sMAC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0yOsNltSAxZYYIEFFlhggQUWWGCNBcvrBq8bvMcCCyywwAILLLDAAgsssMACCyywwAIHLLDAAgsssAwssMACCyywRjjSp3btNwQWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYY8AacdeiBAsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwBoL1mPTH6kNB06PsNpsSQ1YYIEFFlhggQUWWGCBNRYsrxu8bvAeCyywwAILLLDAAgsssMACCyywwAILHLDAAgsssMAysMACCyywwDKwwAILLLDAMrDAAgsssMAysMACCyywwDKwwAILLLDAMrDAAgsssMAysMACCyywwDKwwAILLLDAMrDAAgsssMAysMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrPvCemz6I7Xhrv2iR9y1jFvedkkNWGCBBRZYYIEFFlhggTUWrN5eN4CVh3XL91hggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQXWh2AZWGCBBZaBZWCBBRZYBpaBBRZYYIEFloEFFlhggQWWgQUWWGCBBZaBBRZYYIEFloEFFlhggQWWgQUWWGCBBZaBBRZYYIEFloEFFlhggQWWgQUWWGCBBZaBBRZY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hNXmltSABRZYYIEFFlhggQUWWGPB8rrB6wbvscACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwALrO0cCCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLBSI93twAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssL4d1uOmH6kND6weYbW5JTVggQWWAwsssMACCyw3FiyvG7xu8B7LgQUWWGCBBZYDCyywwAILLAcWWGCBBRZYDiywwAILLLAcWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggfUNsEa8a3GcObDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssL4Z1uOmH6kND6weYbW5JTVggQUWWGCBBRZYYIEF1liwvG7wusF7LLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgusMQ8sBxZYYIEFFlgOLLDAAgsssBxYYIEFFlhgObDAAgsssMByYIEFFlhggeXAAgsssMACy4EFFlhggQWWAwsssMACCywHFlhggQUWWA4ssMACCyywHFgOLLDAAsuB5cAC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X0fpIGCBpdEnrPLy9+s6CFhtYBWwwAJLYxxYBSywIrAKWGCBpTEOrAIWWBFYBSywwNIYB1YBC6wIrItkOTpYDgLWOLIc/X6wLpHl6GA5CFjjvHJw9FvDqg4CFlga48CqDgJWBFZ1ELDA0hgHVnUQsCKwqoOABZZG97CyL+Ad/b6worIcHSywwGr8QYKyHP3OsIKyHB0ssMBq/kFishz93rBishwdLLDACnyQkCxHvzuskCxHBwsssCIfJCLL0cGKyHJ0sMACK/RBArIcHayILEcHCyywYh+kuSxHBysiy9HBAgus4AdpLMvRwYrIcnSwwAIr+kGaynJ0sCKyHB0ssMAKf5CGshwdrIgsRwcLLLDiH6SZLEcHKyLL0cEC6z6wHpv+SG2439bVWt52SQ1YYIFlYIEFFlhggWVjwcq+bnDKHmF9wXsspwQLLLDAMrAMLLDAAsvAMrDAAgssA8vAAgsssAwsAwsssMAysAwssMACy8AysMACCywDy8ACCyywDCwDCyywwDKwDCywwALLwDKwwAILLAPrbb9s88ACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAsvAAgsssMACy8ACCyywwALLwAILLLDAAsvAAgsssMACy8ACC6xnWI9Nf6Q23LWwftsmWG22pAYssMACCyywwAILLLDAGgvWN71uAMd7LLDAAgsssAwssMACCyywDCywwAILLLAMLLDAAgsssAwssMACCyywDCywwAILLLAMLLDAAgsssAwssMACCyywDCywwAILLLAMLLDAAgsssAwssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywvgnWiAMLLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMaD9dj0R2rDgdUjrDZbUgMWWGCBBRZYYIEFFlhgjQXL6wavG7zHAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyzL/A8JLAMLLLDAAgssAwsssMACCywDCyywwAILLAMLLLDAAgssAwsssMACCywDCyywwAILLAMLLLDAAgssAwsssMACCywDCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrBFgPTb9kdpw4PQIq82W1IAFFlhggQUWWGCBBRZYY8HyusHrBu+xwAILLLDAAgsssMACCyywwAILLLDAAQsssMACCywDCyywwAILLAMLLLDAAgssAwsssMACCywDCyywwAILLAMLLLDAAgssAwsssMACCywDCyywwAILLAMLLLC+Ada1XzRYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhgfQ+sx6Y/UhtunCP91K79hlredkkNWGCBBRZYYIEFFlhggTUWrN5eN4CVh3XL91hggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQXWgLAMLAMLLLDAMrAMLLDAAsvAMrDAAgssA8vAAgsssAwsAwsssMAysAwssMACy8AysMACCywDy8ACCyywDCwDCyywwDKwDCywwALLwDKwwAILLLDAMrDAAgsssMAysMACCyywroD12PRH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9AmrPP39ugYBqw2sAhZYYGmMA6uABVYEVgELLLA0xoFVwAIrAquABRZYGuPAKmCBFYF1kSyjg2UQsMaRZfT7wbpEltHBMghY47xyMPqtYVWDgAWWxjiwqkHAisCqBgELLI1xYFWDgBWBVQ0CFlga3cPKvoA3+n1hRWUZHSywwGr8QYKyjH5nWEFZRgcLLLCaf5CYLKPfG1ZMltHBAguswAcJyTL63WGFZBkdLLDAinyQiCyjgxWRZXSwwAIr9EECsowOVkSW0cECC6zYB2kuy+hgRWQZHSywwAp+kMayjA5WRJbRwQILrOgHaSrL6GBFZBkdLLDACn+QhrKMDlZEltHBAgus+AdpJsvoYEVkGR0ssO4D63HTH6kN78t1dS23XVIDFlhgObDAAgsssMByY8HKvm4wZY+wfsF7LFOCBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwHFhggQWWA8uBBRZYYDmwmt6fAQ8ssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywWsF63PRHasO7FseX2wSrzS2pAQsssMACCyywwAILLLDGgtXb6wawvMcCCyywHFhggQUWWGA5sMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILHLDAAgsssMByYIEFFlhggeXAAgsssMACy4EFFlhggQWWAwsssMACCywHFlhggQUWWA4ssMACCyywHFhggQUWWGA5sMACCyywwHJggQUWWGCB5cACCyywwAILrOtgPW76I7XhgdUjrDa3pAYssMACCyywwAILLLDAGguW1w1eN3iPBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhXwRrxwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgusT4/U5q79vGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhjwXrc9EdqwwOrR1htbkkNWGCBBRZYYIEFFlhggTUWLK8bvG7wHgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAui+sx01/pDa8cUb61F37DbXcdkkNWGCBBRZYYIEFFlhggTUWrN5eN4CVh3XL91hggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQXWgLAcWA4ssMACy4HlwAILLLAcWA4ssMACy4HlwAILLLAcWA4ssMACy4HlwAILLLAcWA4ssMACy4HlwAILLLAcWA4ssMACy4HlwAILLLAcWA4ssMACCyywHFhggQUWWGA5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wAILLLDAAgsssMACC6yxYHnd4HWD91hggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBUcvBxZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhjwLoHDrDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACC6z7wHrc9EdqwwOrR1htbkkNWGCBBRZYYIEFFlhggTUWLK8bvG7wHgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAui+sx01/pDY8sHqE1eaW1IAFFlhggQUWWGCBBRZYY8HyusHrBu+xwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrD5hObAcWGCBBZYDy4EFFlhgObAcWGCBBZYDy4EFFlhgObAcWGCBBZYDy4EFFlhgObAcWGCBBZYDy4EFFlhgObAcWGCBBZYDy4EFFlhgObAcWGCBBRZYYDmwwAILLLDAcmCBBRZYYF0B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DQ+sHmG1uSU1YIEFFlhggQUWWGCBBdZYsLxu8LrBeyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAGmGkT9213xBYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhgXQdrnJE+/z8GsMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILrN8O63HTH6kND6weYbW5JTVggQUWWGCBBRZYYIEF1liwvG7wusF7LLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwAILLLDAAgsssMACCyywwALrvrAeN/2R2vDGGelTd+031HLbJTVggQUWWGCBBRZYYIEF1liwenvdAFYe1i3fY4EFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlhggQUWWGCBBRZYYIEFFlgDwnJgObDAAgssB5YDCyywwHJgObDAAgssB5YDCyywwHJgObDAAgssB5YDCyywwHJgObDAAgssB5YDCyywwHJgObDAAgssB5YDCyywwHJgObDAAgsssMByYIEFFlhggeXAAgsssMC6Atbjpj9SndtwS2rAcmA5sBxYYDmw3Fiwsq8bWv7xVmPbb1j7Jb/mPZbRL228lQWWRkQWWBpgGb2jxhtZYGlEZIGlAZbRu2qsygJLIyILLA2wjN5ZY0UWWBoRWWBpgGX07hqLssDSiMgCSwMso3fYWJAFlkZEFlgaYBm9y8asLLA0IrLA0gDL6J02ZmSBpRGRBZYGWEbvtvEiCyyNiCywNMAyeseNJ1lgaURkgaUBltG7bkxkgaURkQWWBlhG77zxQxZYGhFZYGmAZfTuG09/3zFYGhFZYGmAZfSuG2Bp5GWBpQGW0TtvgKWRlgWWBlhG774BlsYIssDSAEujDCMLLI2ILLA0wNK4CFYFSyMCq4KlAZbRx4FVwdKIwKpgaYBl9HFgVbA0IrAqWBpgGb3/RhNZYGm8NFrIAksDLI2LGg1kgaUx0zgvCywNsDQua5yWBZbGbOOsLLA0wNK4sHFSFlgaC41zssDSAEvj0sYpWWBpLDbOyAJLAyyNixsnZIGlsdI4LgssDbA0Lm8clgWWxmrjqCywNMDS+EDjoCywNN40jskCSwMsjY80DskCS+Nt44gssDTA0vhQ44AssDQ2NPbLAksDLI2PNXbLAktjU2OvLLA0PgHrcdMfqc5tuCU1YDmwHFgOLLAcWG4sWF43aBx75+A9lsaOxnZZYGmApfHxxmZZYGnsamyVBZYGWBodNDbKAktjZ2ObLLA0wNLoorFJFlgauxtbZIGlAZZGJ40NssDSONB4LwssDbA0umm8lQWWxqHGO1lgaYCl0VHjjSywNA421mWBpQGWRleNVVlgaRxurMkCSwMsjc4aK7LA0jjRWJYFlgZYGt01FmWBpXGqsSQLLA2wNDpsLMgCS+NkY14WWBpgaXTZmJUFlsbpxpwssDTA0ui0MSMLLI0GjVdZYGmApdFt40UWWBpNGs+ywNIAS6PjxpMssDQaNaaywNIAS6PrxkQWWBrNGj9lgaUBlkbnjR+ywNJo2PgnCywNsDS6byz8O6HB0qiliSywNMDSGKABlkamAZYGWBoDNcDSyDTA0gBLY6AGWBqZBlgaYGkM1ABLI9MASwMsDbAMAhZYGmBp/FZYzu0/sBxYDix386tgObDcOLAqWC4Cq4LlwHLjwKpguQisCpYDy40Dq4LlIrAqWO4CWP5REI0mv/j7d/uyNCKyfFkaYGn03vgny5elkZDly9IAS2OABlga0d/uy9IAS2OExt/f/j+MIGjEIxLuSgAAAABJRU5ErkJggg==
)

# Three 840x440 panel banners, twice the size the panel shows, so none of it
# is cropped and the top right corner is the one under the close button. They
# are light, dark, and busy there. Embedded the way the posters are.
banners=(
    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
)

bs=\\
games=0
library=''

# hook_marker NAME [NOTE]: prints a hook command that appends a line to
# hook-markers.log in the portable folder, which every hook sees as
# WINEO_PORTABLE_DIR, so a launch shows which hooks ran and in what order. The /tmp fallback keeps a hook from
# failing when the folder isn't portable. Written into single-quoted TOML
# strings, so it has no single quote.
hook_marker() {
    printf '%s\n' "echo \"\$(date +%T) $1 \$WINEO_HOOK \${WINEO_END:-}${2:+ $2}\" >>\"\${WINEO_PORTABLE_DIR:-/tmp}/hook-markers.log\""
}

# The date helpers do their own arithmetic, since GNU and BSD date share no way
# to read a date. They answer in REPLY instead of printing, because bash goes
# on when a command substitution inside another command's arguments fails.

# epoch TIMESTAMP: REPLY is the seconds since 1970 of a YYYY-MM-DDTHH:MM:SSZ
# time. Years count from March, so a leap day is the last day of its year.
epoch() {
    [[ $1 =~ ^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})Z$ ]] ||
        die "bug: bad timestamp $1"
    local y=$((10#${BASH_REMATCH[1]})) m=$((10#${BASH_REMATCH[2]})) d=$((10#${BASH_REMATCH[3]}))
    local clock=$((10#${BASH_REMATCH[4]} * 3600 + 10#${BASH_REMATCH[5]} * 60 + 10#${BASH_REMATCH[6]}))
    if ((m <= 2)); then y=$((y - 1)) m=$((m + 12)); fi
    # 719469 days from 0000-03-01, plus the one d starts at, to 1970-01-01.
    REPLY=$(((365 * y + y / 4 - y / 100 + y / 400 + (153 * (m - 3) + 2) / 5 + d - 719469) * 86400 + clock))
}

# iso EPOCH: REPLY is the UTC timestamp in the form the logs and library.toml
# use.
iso() {
    local days=$(($1 / 86400 + 719468)) clock=$(($1 % 86400)) era doe yoe doy y m d
    era=$((days / 146097))
    doe=$((days % 146097))
    yoe=$(((doe - doe / 1460 + doe / 36524 - doe / 146096) / 365))
    doy=$((doe - (365 * yoe + yoe / 4 - yoe / 100)))
    m=$(((5 * doy + 2) / 153))
    d=$((doy - (153 * m + 2) / 5 + 1))
    y=$((era * 400 + yoe + m / 10))
    m=$(((m + 2) % 12 + 1))
    printf -v REPLY '%04d-%02d-%02dT%02d:%02d:%02dZ' \
        "$y" "$m" "$d" $((clock / 3600)) $((clock / 60 % 60)) $((clock % 60))
}

# daily FIRST_DAY COUNT SECONDS: REPLY is COUNT sessions at 18:00 UTC on
# consecutive days, in the START@SECONDS form `add` takes, for big playtimes.
daily() {
    local i first out=''
    epoch "$1T18:00:00Z"
    first=$REPLY
    for ((i = 0; i < $2; i++)); do
        iso $((first + i * 86400))
        out+="$REPLY@$3 "
    done
    REPLY=$out
}

# add NAME [OPTION...]
# Writes one game. Options:
#   kind=wine|native|steam   (default wine)
#   title=TEXT               the card title (no quote or backslash)
#   tags="a b c"
#   gog_id=ID heroic_id=ID store=egs|gog|amazon|steam   source facts
#   app_id=ID                a Steam game's id
#   favorite hidden          library.toml flags
#   added=TIMESTAMP          library.toml date added; left out for none
#   progress=KEY             library.toml progress (playing, on-hold, ...)
#   notes=TEXT               library.toml notes; \n starts a new line (no
#                            quote or other backslash)
#   sessions="START@SECONDS ..."  play sessions in the stats log
#   imported=SECONDS[@LAST_PLAYED]  a Heroic playtime import
#   art=0..7                 a poster from the embedded list
#   banner=0..2              a panel banner from the embedded list, with art=
#   epic_art=APP             with art=, the poster's art.toml source is Epic's
#                            art for APP instead of a manual file
#   noprefix                 leave a Wine game's prefix unbuilt
#   runner=NAME              a Wine game's runner (default wine), which also
#                            picks its prefix's layout: a bottle for
#                            crossover and crossover-preview, Proton's pfx/
#                            for a name with Proton in it
#   epic_id=APP              the game's id at Epic
#   prefix_at=PATH           a Wine game's prefix at PATH under DIR instead
#                            of prefixes/NAME
#   run=sleep                a native stub that sleeps 600 s instead of exiting
#   run=short                one that runs for 15 s
#   run=stubborn             one that prints 300 lines, then stays up 600 s and
#                            ignores a polite stop
#   emulator=ID system=ID rom=FILE   an emulated native game's [emulation]
#                            table; FILE is made empty under roms/
#   setting='KEY = VALUE'    a line of that table, as TOML; give one per setting
#   option='NAME = VALUE'    a line of its [emulation.options], the same way.
#                            With either, a Dolphin or RetroArch game's stub
#                            gets the arguments an import writes, where the
#                            settings go when it starts
#   target=TEXT              the default target's desktop entry name, which the
#                            card shows when there's no title (no quote or backslash)
#   hooks=KIND               a [hooks] table whose commands each append a line
#                            to hook-markers.log (see hook_marker):
#                              markers    before, started, and after
#                              sleep      the same, and started also sleeps 600 s
#                              slow       the same, and before also sleeps 60 s
#                                         and after 120 s
#                              multiline  before over three lines, then started
#                              own        all three, a default target with its own
#                                         [hooks] table, and a second target with
#                                         hooks = false (Wine games only)
add() {
    local name=$1
    shift
    local kind=wine title='' tags='' gog_id='' heroic_id='' store='' app_id='' added=''
    local sessions='' imported='' art='' prefix=1 favorite=0 hidden=0 run='' target=''
    local emulator='' system='' rom='' prefix_at='' banner='' epic_art='' epic_id='' runner=wine progress='' notes='' hooks=''
    local -a settings=() options=()
    local arg tag first
    for arg in "$@"; do
        case $arg in
            kind=*) kind=${arg#kind=} ;;
            title=*) title=${arg#title=} ;;
            tags=*) tags=${arg#tags=} ;;
            gog_id=*) gog_id=${arg#gog_id=} ;;
            heroic_id=*) heroic_id=${arg#heroic_id=} ;;
            store=*) store=${arg#store=} ;;
            app_id=*) app_id=${arg#app_id=} ;;
            added=*) added=${arg#added=} ;;
            sessions=*) sessions=${arg#sessions=} ;;
            imported=*) imported=${arg#imported=} ;;
            art=*) art=${arg#art=} ;;
            banner=*) banner=${arg#banner=} ;;
            epic_id=*) epic_id=${arg#epic_id=} ;;
            runner=*) runner=${arg#runner=} ;;
            epic_art=*) epic_art=${arg#epic_art=} ;;
            run=*) run=${arg#run=} ;;
            target=*) target=${arg#target=} ;;
            emulator=*) emulator=${arg#emulator=} ;;
            system=*) system=${arg#system=} ;;
            rom=*) rom=${arg#rom=} ;;
            setting=*) settings+=("${arg#setting=}") ;;
            option=*) options+=("${arg#option=}") ;;
            progress=*) progress=${arg#progress=} ;;
            notes=*) notes=${arg#notes=} ;;
            hooks=*) hooks=${arg#hooks=} ;;
            noprefix) prefix=0 ;;
            prefix_at=*) prefix_at=${arg#prefix_at=} ;;
            favorite) favorite=1 ;;
            hidden) hidden=1 ;;
            *) die "bug: unknown option for $name: $arg" ;;
        esac
    done
    [[ $name =~ ^[A-Za-z0-9_-]+$ ]] || die "bug: bad name $name"
    if [[ -e $config/environments/$name.toml ]]; then die "bug: $name is listed twice"; fi
    [[ $title != *[\"\\]* ]] || die "bug: $name's title needs TOML escaping"
    [[ $target != *[\"\\]* ]] || die "bug: $name's target name needs TOML escaping"
    [[ ${notes//\\n/} != *[\"\\]* ]] || die "bug: $name's notes need TOML escaping"
    case $progress in
        '' | playing | on-hold | plan-to-play | beaten | completed | abandoned) ;;
        *) die "bug: $name has an unknown progress $progress" ;;
    esac
    [[ -z $target || $kind != steam ]] || die "bug: $name is a Steam game, which has no targets"
    [[ -z $emulator || $kind == native ]] || die "bug: $name is emulated, which only a native game can be"
    [[ -z $emulator || -n $rom ]] || die "bug: $name is emulated but has no rom"
    [[ -n $emulator || $((${#settings[@]} + ${#options[@]})) == 0 ]] || die "bug: $name has emulator settings but no emulator"
    [[ $rom != *[\"\\/]* ]] || die "bug: $name's rom must be a plain file name"
    [[ $runner == wine || $kind == wine ]] || die "bug: $name has a runner, which only a Wine game has"
    [[ $runner =~ ^[A-Za-z0-9-]+$ && $epic_id =~ ^[A-Za-z0-9]*$ ]] || die "bug: $name's runner and epic_id must be plain"
    [[ -z $prefix_at || $kind == wine ]] || die "bug: $name has a prefix path, which only a Wine game has"
    [[ -z $prefix_at || $prefix_at =~ ^[A-Za-z0-9_/-]+$ ]] || die "bug: $name's prefix path must be plain"
    case $hooks in
        '' | markers | sleep | slow | multiline | own) ;;
        *) die "bug: $name has an unknown hooks kind $hooks" ;;
    esac
    [[ $hooks != own || $kind == wine ]] || die "bug: $name has targets with hooks, which only a Wine game has"
    case $run in
        '' | sleep | short | stubborn) ;;
        *) die "bug: $name has an unknown run $run" ;;
    esac
    prefix_at=${prefix_at:-prefixes/$name}
    games=$((games + 1))

    {
        echo 'schema_version = 1'
        case $kind in
            wine)
                echo "prefix = \"$prefix_at\""
                echo "runner = \"$runner\""
                echo 'arch = "win64"'
                ;;
            native) echo 'kind = "native"' ;;
            steam)
                echo 'kind = "proxied"'
                echo 'launcher = "steam"'
                echo "app_id = \"$app_id\""
                ;;
            *) die "bug: unknown kind $kind" ;;
        esac
        if [[ -n $title ]]; then
            echo "title = \"$title\""
        fi
        if [[ -n $tags ]]; then
            first=1
            printf 'tags = ['
            for tag in $tags; do
                if ((first)); then first=0; else printf ', '; fi
                printf '"%s"' "$tag"
            done
            echo ']'
        fi
        if [[ -n $heroic_id ]]; then
            echo "heroic_id = \"$heroic_id\""
        fi
        if [[ -n $gog_id ]]; then
            echo "gog_id = \"$gog_id\""
        fi
        if [[ -n $epic_id ]]; then
            echo "epic_id = \"$epic_id\""
        fi
        if [[ -n $store ]]; then
            echo "store = \"$store\""
        fi
        if [[ -n $hooks ]]; then
            echo
            echo '[hooks]'
            if [[ $hooks == multiline ]]; then
                # A TOML literal multi-line string; its first newline is dropped.
                echo "before = '''"
                hook_marker "$name" 'line 1 of 3'
                echo 'sleep 1'
                hook_marker "$name" 'line 3 of 3'
                echo "'''"
            elif [[ $hooks == slow ]]; then
                echo "before = '$(hook_marker "$name"); sleep 60'"
            else
                echo "before = '$(hook_marker "$name")'"
            fi
            if [[ $hooks == sleep ]]; then
                echo "started = '$(hook_marker "$name"); sleep 600'"
            else
                echo "started = '$(hook_marker "$name")'"
            fi
            if [[ $hooks == slow ]]; then
                echo "after = '$(hook_marker "$name"); sleep 120'"
            elif [[ $hooks != multiline ]]; then
                echo "after = '$(hook_marker "$name")'"
            fi
        fi
        if [[ -n $emulator ]]; then
            echo
            echo '[emulation]'
            echo "emulator = \"$emulator\""
            if [[ -n $system ]]; then
                echo "system = \"$system\""
            fi
            echo "rom = \"roms/$rom\""
            # The + keeps an empty list from being unset in macOS's Bash 3.2.
            for arg in ${settings[@]+"${settings[@]}"}; do
                echo "$arg"
            done
            if ((${#options[@]})); then
                echo
                echo '[emulation.options]'
                printf '%s\n' "${options[@]}"
            fi
        fi
        case $kind in
            wine)
                echo
                echo '[targets.game]'
                # A TOML literal string, so the backslashes stay as they are.
                echo "exe = 'C:${bs}Games${bs}${name}${bs}game.exe'"
                echo 'default = true'
                ;;
            native)
                echo
                echo '[targets.game]'
                echo "exe = \"games/$name.sh\""
                # Relative to the exe's folder, so no file names this one.
                if ((${#settings[@]} + ${#options[@]})); then
                    case $emulator in
                        dolphin) echo "args = [\"-b\", \"-e\", \"../roms/$rom\"]" ;;
                        retroarch) echo "args = [\"-L\", \"../cores/fake_libretro.so\", \"../roms/$rom\"]" ;;
                    esac
                fi
                echo 'default = true'
                ;;
        esac
        if [[ -n $target ]]; then
            echo "name = \"$target\""
            echo 'desktop = true'
        fi
        if [[ $hooks == own ]]; then
            # A target's table replaces the environment's whole one, and
            # hooks = false turns all three off for that target.
            echo
            echo '[targets.game.hooks]'
            echo "after = '$(hook_marker "$name")'"
            echo
            echo '[targets.server]'
            echo "exe = 'C:${bs}Games${bs}${name}${bs}server.exe'"
            echo 'hooks = false'
        fi
    } >"$config/environments/$name.toml"

    if [[ $kind == wine && $prefix == 1 ]]; then
        local prefix_dir=$root/$prefix_at
        case $runner in
            *Proton*) prefix_dir+=/pfx ;;
            crossover*)
                # What wineo reads of a bottle: the file that makes it one, its
                # architecture, and that CrossOver adds no menus for it.
                mkdir -p "$prefix_dir"
                printf '[Bottle]\n"BottleID" = "acceptance-%s"\n"Description" = "wineo: %s"\n"WineArch" = "arm64"\n"Preview" = "1"\n"MenuMode" = "ignore"\n"AssocMode" = "ignore"\n' \
                    "$name" "$name" >"$prefix_dir/cxbottle.conf"
                ;;
        esac
        mkdir -p "$prefix_dir/dosdevices" "$prefix_dir/drive_c/Games/$name"
        printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win64\n' \
            >"$prefix_dir/system.reg"
        printf 'WINE REGISTRY Version 2\n' >"$prefix_dir/user.reg"
        printf 'WINE REGISTRY Version 2\n' >"$prefix_dir/userdef.reg"
        ln -s ../drive_c "$prefix_dir/dosdevices/c:"
        : >"$prefix_dir/drive_c/Games/$name/game.exe"
        if [[ $hooks == own ]]; then : >"$prefix_dir/drive_c/Games/$name/server.exe"; fi
    fi

    if [[ -n $rom ]]; then
        mkdir -p "$root/roms" "$root/cores"
        : >"$root/roms/$rom"
        : >"$root/cores/fake_libretro.so"
    fi

    if [[ $kind == native ]]; then
        local script=$root/games/$name.sh
        # Bounded, so a forgotten run ends by itself.
        case $run in
            sleep) printf '#!/bin/sh\nexec sleep 600\n' >"$script" ;;
            short) printf '#!/bin/sh\nexec sleep 15\n' >"$script" ;;
            stubborn)
                cat >"$script" <<'STUBBORN'
#!/bin/sh
trap '' TERM HUP INT
i=1
while [ "$i" -le 300 ]; do
    echo "Line $i of 300"
    i=$((i + 1))
done
# It ignores a polite stop too, so only Force stop ends it early.
exec sleep 600
STUBBORN
                ;;
            *) printf '#!/bin/sh\nexit 0\n' >"$script" ;;
        esac
        chmod +x "$script"
    fi

    if [[ -n $art ]]; then
        mkdir -p "$root/art/$name"
        printf '%s' "${posters[art]}" | base64 -d >"$root/art/$name/grid.png"
        if [[ -n $epic_art ]]; then
            printf 'schema_version = 1\n\n[grid]\nfile = "grid.png"\nepic = "%s"\n' "$epic_art" \
                >"$root/art/$name/art.toml"
        else
            printf 'schema_version = 1\n\n[grid]\nfile = "grid.png"\nmanual = "poster.png"\n' \
                >"$root/art/$name/art.toml"
        fi
        if [[ -n $banner ]]; then
            printf '%s' "${banners[banner]}" | base64 -d >"$root/art/$name/hero.png"
            printf '\n[hero]\nfile = "hero.png"\nmanual = "banner.png"\n' >>"$root/art/$name/art.toml"
        fi
    fi

    if [[ -n $sessions || -n $imported ]]; then
        local log=$root/stats/$name.jsonl start seconds session
        : >"$log"
        if [[ -n $imported ]]; then
            if [[ $imported == *@* ]]; then
                printf '{"imported":{"seconds":%d,"last_played":"%s"}}\n' \
                    "${imported%@*}" "${imported#*@}" >>"$log"
            else
                printf '{"imported":{"seconds":%d}}\n' "$imported" >>"$log"
            fi
        fi
        for session in $sessions; do
            start=${session%@*}
            seconds=${session#*@}
            epoch "$start"
            iso $((REPLY + seconds))
            printf '{"target":"game","started_at":"%s","ended_at":"%s","seconds":%d,"end":"exited"}\n' \
                "$start" "$REPLY" "$seconds" >>"$log"
        done
    fi

    if ((favorite || hidden)) || [[ -n $added$progress$notes ]]; then
        library+=$'\n'"[environments.$name]"$'\n'
        if ((favorite)); then library+=$'favorite = true\n'; fi
        if ((hidden)); then library+=$'hidden = true\n'; fi
        if [[ -n $added ]]; then library+="added = $added"$'\n'; fi
        if [[ -n $progress ]]; then library+="progress = \"$progress\""$'\n'; fi
        # A TOML basic string, so each \n in the option is a new line.
        if [[ -n $notes ]]; then library+="notes = \"$notes\""$'\n'; fi
    fi
}

# Steam games. The ids are far above any real app id, so the real Steam never
# has them: the cards show "not installed" and have no Native or Windows label.

# source: Steam; tags: none; favorite; not installed; has art; title set; coverflow: gray cover with a poster and a star badge
add steam-orchard-keeper kind=steam app_id=3999990001 title="Orchard Keeper" favorite \
    added=2026-11-01T09:00:00Z art=0

# source: Steam; tags: one (game, so the button says Play); no title
add steam-lantern-run kind=steam app_id=3999990002 tags=game added=2026-10-20T18:30:00Z

# source: Steam; tags: several, mixed case; hidden; title differs from name
add steam-voidmarch kind=steam app_id=3999990003 tags="game Strategy co-op-campaign" \
    title="Voidmarch: Ascension" hidden added=2026-09-02T14:00:00Z

# source: Steam; tags: one, mixed case; favorite and hidden
add steam-tidal-signal kind=steam app_id=3999990004 tags=RPG favorite hidden \
    added=2025-11-11T08:20:00Z

# source: Steam; tags: one; no added date; no art
add steam-glass-orchard kind=steam app_id=3999990005 tags=indie

# source: Steam; tags: one; a poster and no other art, like most Steam games; art page: Fetch missing asks for a game first (search Hades), then fills the hero, logo, and icon and keeps the poster
add steam-poster-only kind=steam app_id=3999990006 title="Hades" tags=game added=2026-12-13T09:00:00Z art=6

# GOG games. Source detection reads gog_id; in a portable folder the app shows
# no GOG folder state or update badge (see the header).

# source: GOG; tags: several; favorite; title differs from name (has an apostrophe); art; recent plays
add gog-iron-harbor gog_id=1207658001 tags="game rpg" title="Iron Harbor: Director's Cut" \
    favorite added=2026-08-14T12:00:00Z art=1 \
    sessions="2026-11-05T19:00:00Z@7200 2026-11-04T20:00:00Z@5400 2026-10-28T21:00:00Z@10800"

# source: GOG; tags: none; no title; short playtime a long time ago
add gog-paper-kingdom gog_id=1207658002 added=2025-12-24T10:15:00Z \
    sessions="2026-06-01T15:00:00Z@600"

# source: GOG; tags: one; hidden; played once
add gog-ember-signal gog_id=1207658003 tags=game hidden added=2026-03-03T17:45:00Z \
    sessions="2025-12-30T22:00:00Z@3600"

# source: GOG through Heroic (gog_id and heroic_id); tags: several; imported playtime of 150 h
add gog-citadel-via-heroic gog_id=1207658004 heroic_id=1207658004 tags="game imported-from-heroic" \
    added=2026-09-20T19:00:00Z imported=540000@2026-09-15T20:00:00Z

# source: GOG (store hint gog on a Heroic import, no gog_id); tags: one; imported playtime plus a session
add gog-hint-only heroic_id=1432567890 store=gog tags=game title="Hint Only" \
    added=2026-02-02T11:00:00Z imported=7200@2026-02-01T20:00:00Z \
    sessions="2026-02-10T20:00:00Z@1800"

# Epic games: a Heroic import whose store hint is egs.

# source: Epic; tags: several, mixed case; favorite; title differs from name; art
add epic-frozen-garden heroic_id=0a1b2c3d4e5f60718293a4b5c6d7e8f9 store=egs \
    tags="game Epic-Exclusive" title="Frozen Garden" favorite added=2026-05-05T10:00:00Z art=2 \
    sessions="2026-10-31T21:00:00Z@4500"

# source: Epic; tags: none; hidden
add epic-wild-voyage heroic_id=1a2b3c4d5e6f708192a3b4c5d6e7f809 store=egs hidden \
    added=2026-01-19T09:30:00Z

# source: Epic; tags: one; imported playtime plus two sessions
add epic-quiet-lagoon heroic_id=2b3c4d5e6f708192a3b4c5d6e7f80910 store=egs tags=game \
    added=2026-04-12T16:00:00Z imported=180000@2026-03-30T22:00:00Z \
    sessions="2026-10-02T20:00:00Z@3600 2026-10-03T20:00:00Z@2400"

# source: Epic's art for an installed Epic game (the art page says "Epic, game AppTidepool"); tags: one; art
add epic-store-art tags=game title="Tidepool Drift" added=2026-11-20T10:00:00Z art=3 epic_art=AppTidepool

# Amazon games: a Heroic import whose store hint is amazon.

# source: Amazon; tags: one; recent play; art
add amazon-velvet-engine heroic_id=amzn1.adg.product.c0ffee00-1111-2222-3333-444455556666 \
    store=amazon tags=game added=2026-07-07T13:00:00Z art=0 \
    sessions="2026-11-03T18:00:00Z@9000"

# source: Amazon; tags: none; not installed (prefix not built); no added date; no title
add amazon-lost-orchard heroic_id=amzn1.adg.product.c0ffee00-7777-8888-9999-aaaabbbbcccc \
    store=amazon noprefix

# Heroic imports with no store label.

# source: no store label (Heroic import with an unknown store hint); Windows; tags: one
add heroic-sideload heroic_id=sideload-0001 store=sideload tags=game added=2026-06-18T12:00:00Z

# source: no store label (Heroic import); Native; tags: none
add heroic-native-lantern kind=native heroic_id=sideload-0002 added=2026-06-19T12:00:00Z

# Native Linux games, each a stub script in games/ that exits at once.

# source: Native; tags: one; favorite; art; recent play
add native-rusty-circuit kind=native tags=game favorite added=2026-10-10T08:00:00Z art=3 \
    sessions="2026-11-05T08:30:00Z@2700 2026-11-02T08:30:00Z@1500"

# source: Native; tags: several, mixed case
add native-savage-tundra kind=native tags="linux-native Indie" added=2026-10-01T10:00:00Z \
    sessions="2026-09-12T19:00:00Z@5400"

# source: Native; tags: none; Unicode title (Cyrillic, CJK, accents); played long ago
add native-pale-archive kind=native title="Звёздный архив 影の塔 Café" \
    sessions="2025-02-14T12:00:00Z@900"

# source: Native; tags: none; favorite and hidden
add native-stellar-odyssey kind=native favorite hidden added=2026-08-30T20:00:00Z

# source: Native; tags: one; RUNNING GAME. Select it in the app and press Play
# (the stub sleeps for 10 minutes, then exits by itself; Stop ends it sooner).
# Starting it writes run state under ~/.local/state/wineo/.portable/ in the
# real HOME (on macOS, ~/Library/Application Support/wineo/state/.portable/),
# nowhere else.
add long-running-test kind=native tags=game title="Running Test (sleeps 10 min)" run=sleep \
    added=2026-11-05T23:00:00Z

# Emulated games, written by hand as plan 0068 step 1 has no import yet. Each
# is a native stub with an [emulation] table and an empty fake ROM, so none
# needs a real emulator. They say Play without a game tag, and their system
# is their only tag.

# source: Dolphin (emulated); tags: one, the system (gamecube); says Play with no game tag; art
add emu-metroid-prime kind=native emulator=dolphin system=gamecube rom="Metroid Prime (USA).rvz" \
    title="Metroid Prime" tags=gamecube added=2026-11-12T18:00:00Z art=5 \
    sessions="2026-11-12T19:00:00Z@3600"

# source: Dolphin (emulated); tags: one, the system (wii); the second Dolphin game, so grouping by Source puts both together and grouping by tag splits them
add emu-mario-galaxy kind=native emulator=dolphin system=wii rom="Super Mario Galaxy (USA).wbfs" \
    title="Super Mario Galaxy" tags=wii added=2026-11-12T18:05:00Z

# source: RetroArch (emulated); tags: one, the system (snes)
add emu-super-metroid kind=native emulator=retroarch system=snes rom="Super Metroid (Japan, USA).sfc" \
    title="Super Metroid" tags=snes added=2026-11-12T18:10:00Z

# source: Emulated (an emulator id this wineo doesn't know, as a newer wineo or a hand edit writes); tags: one, the system (switch)
add emu-unknown-emulator kind=native emulator=someday-emu system=switch rom="Hollow Knight.nsp" \
    title="Hollow Knight (Unknown Emulator)" tags=switch added=2026-11-12T18:15:00Z

# Emulated games with settings of their own (plan 0085), in the section of
# their Settings page named for the emulator.

# source: Dolphin (emulated); tags: one, the system (gamecube); settings: Resolution 4x, VSync On, the other two on Default, and one extra option
add emu-settings-dolphin kind=native emulator=dolphin system=gamecube rom="Wind Waker (USA).rvz" \
    title="Emulator Settings In Dolphin" tags=gamecube added=2026-12-25T18:00:00Z \
    setting='resolution = 4' setting='vsync = true' option='"Graphics.Settings.wideScreenHack" = "True"'

# source: RetroArch (emulated); tags: one, the system (snes); settings: Renderer Vulkan, Aspect ratio 4:3, and one extra option; no Resolution row, and a line saying where it is
add emu-settings-retroarch kind=native emulator=retroarch system=snes rom="Yoshi's Island (USA).sfc" \
    title="Emulator Settings In RetroArch" tags=snes added=2026-12-25T18:01:00Z \
    setting='renderer = "vulkan"' setting='aspect_ratio = "4:3"' option='video_smooth = "true"'

# source: Dolphin (emulated); tags: one, the system (wii); settings: ignored ones from a hand edit, Resolution 40 and an option with a bad name, each shown as written with why; Save works for anything else until one is edited, and Checkup lists both
add emu-settings-ignored kind=native emulator=dolphin system=wii rom="Wii Sports (USA).wbfs" \
    title="Emulator Settings Ignored" tags=wii added=2026-12-25T18:02:00Z \
    setting='resolution = 40' setting='renderer = "vulkan"' option='"wideScreenHack" = "True"'

# source: Cemu (emulated); tags: one, the system (wiiu); settings: left from another emulator, so the Cemu section only clears them, and goes once they're cleared
add emu-settings-leftover kind=native emulator=cemu system=wiiu rom="Mario Kart 8 (USA).wux" \
    title="Emulator Settings Left Over" tags=wiiu added=2026-12-25T18:03:00Z \
    setting='resolution = 4' option='"Graphics.Settings.wideScreenHack" = "True"'

# Plain Wine games (Windows).

daily 2026-09-20 40 36000
# source: Windows; tags: one; 400 h of play, last played in late October
add wine-marathon-player tags=game added=2025-06-10T12:00:00Z art=4 \
    sessions="$REPLY"

# source: Windows; tags: one; not installed (prefix not built)
add wine-broken-foundry tags=game added=2026-10-25T12:00:00Z noprefix

# source: Windows; tags: one that isn't game (work, so the button says Launch); title differs from name; never played; art
add wine-notepad-plus tags=work title="Notepad++" added=2026-10-26T07:00:00Z art=5

# source: Windows; tags: one; Unicode title (macron, CJK, tilde, accents); art
add wine-unicode-quest tags=game title="Ōkami no Tō 影の塔 Café Ñandú" added=2026-10-15T09:00:00Z art=1 \
    sessions="2026-10-29T20:00:00Z@3000"

# source: Windows; tags: none; long title (exactly 120 characters, the longest valid); coverflow: the name card and caption for the longest title
add wine-long-title added=2026-10-12T09:00:00Z \
    title="The Extraordinarily Long and Winding Chronicles of the Wandering Cartographer of the Forgotten Seven Seas Part Two Redux"

# source: Windows; tags: none; DELIBERATE validate warning title_invalid (135 characters), still loads
add wine-invalid-title added=2026-10-13T09:00:00Z \
    title="An Even Longer Title That Breaks the One Hundred and Twenty Character Limit So That Validate Warns While the Card Still Shows It Anyway"

# source: Windows; sorts first by name (aaa) but last by title (Zebra Safari)
add aaa-zebra-safari tags=game title="Zebra Safari" added=2026-09-09T09:00:00Z

# source: Windows; sorts last by name (zzz) but first by title (Aardvark Adventure)
add zzz-aardvark-adventure tags=game title="Aardvark Adventure" added=2026-09-10T09:00:00Z

# source: Windows; tags: none; lowercase title (case-insensitive title sort)
add wine-lowercase-title title="ancient lantern" added=2026-09-11T09:00:00Z

# source: Windows; tags: none; accented first letter in the title (sorts after Z by bytes, not by letter)
add wine-accent-title title="Éclair Tactics" added=2026-09-12T09:00:00Z

# source: Windows; tags: none; title starts with a digit
add wine-digit-title title="7 Days of Dust" added=2026-09-13T09:00:00Z

# source: Windows; tags: a very long tag (80 characters)
add wine-long-tag tags="game a-really-long-tag-name-that-will-wrap-or-be-cut-in-chips-too-and-the-filter-list" \
    added=2026-09-14T09:00:00Z

# source: Windows; tags: mixed case only (Game is not game, so the button says Launch)
add wine-mixed-case-tags tags="Game Co-Op RPG" added=2026-09-15T09:00:00Z

# source: Windows; tags: eight, more than a card can show
add wine-many-tags tags="game rpg co-op indie retro sim strategy action" added=2026-09-16T09:00:00Z

# source: Windows; tags: one; Art page seed: Change searches for the title with its apostrophe and colon, not the name
add wine-assassins-creed-origins tags=game title="Assassin's Creed: Origins" added=2026-09-16T10:00:00Z

# source: Windows; tags: none; no title, so the card shows the default target's desktop name, and the Art page searches for it
add wine-target-named target="Shadow Tactics: Blades of the Shogun" added=2026-09-16T11:00:00Z

# source: Windows; tags: none; a title and a target desktop name ("Launcher") that differ: the card and the Art page search use the title
add wine-title-over-target title="Hollow Knight" target="Launcher" added=2026-09-16T12:00:00Z

# source: Windows; tags: none; favorite and hidden
add wine-favorite-hidden favorite hidden added=2026-09-17T09:00:00Z

# source: Windows; tags: none; hidden only
add wine-hidden-only hidden added=2026-09-18T09:00:00Z

# source: Windows; tags: none; favorite only
add wine-favorite-only favorite added=2026-09-19T09:00:00Z

# source: Windows; tags: none; no added date; never played
add wine-never-played-no-added

# source: Windows; tags: none; no added date; played
add wine-played-no-added sessions="2026-08-08T20:00:00Z@7200"

# source: Windows; tags: none; the oldest added date (2024); never played
add wine-added-oldest added=2024-01-15T08:00:00Z

# source: Windows; tags: none; the newest added date; never played
add wine-added-newest added=2026-11-05T23:30:00Z

# source: Windows; tags: none; a custom prefix path (custom-prefixes/), which its Settings page hides until Show advanced settings, or the page's button, shows Advanced
add wine-custom-prefix prefix_at=custom-prefixes/wine-custom-prefix added=2026-09-21T09:00:00Z

# source: Windows; tags: none; a 45 second session
add wine-short-play added=2026-10-30T09:00:00Z sessions="2026-11-01T10:00:00Z@45"

# source: Windows; tags: one; the newest last-played value before the tray games below (2026-11-06 01:00 UTC, so the local day depends on the time zone)
add wine-played-today tags=game added=2026-10-05T09:00:00Z sessions="2026-11-06T01:00:00Z@1800"

# source: Windows; tags: one; last played a year ago
add wine-played-year-ago tags=game added=2025-10-01T09:00:00Z sessions="2025-11-07T20:00:00Z@14400"

daily 2026-09-25 12 1500
# source: Windows; tags: one; last played about a month ago, 12 sessions of 25 minutes
add wine-played-month-ago tags=game added=2026-08-01T09:00:00Z \
    sessions="$REPLY"

# source: Windows; tags: none; last played 10 days ago
add wine-played-ten-days-ago added=2026-07-01T09:00:00Z sessions="2026-10-27T20:00:00Z@4000"

# source: Windows; tags: several (rpg, co-op); hidden and played yesterday, where Group by's Hidden and Recently played sections meet
add wine-hidden-recent tags="rpg co-op" hidden added=2026-09-12T09:00:00Z sessions="2026-11-05T20:00:00Z@3600"

# Not so fuzzy search (plan 0069). The names don't spell the searches, so
# each hit comes from the title.

# source: Windows; tags: two (game, strategy); search: initials and a Roman numeral (gta, gta4, gta 4, gtaiv, tidal iv, armada 4, gr ar find it; atg doesn't), and strategy for list --tag strategy gta
add wine-search-numerals tags="game strategy" title="Grand Tidal Armada IV" added=2026-09-17T09:00:00Z

# source: Windows; tags: one; search: a hyphen joined (skyrunner finds it)
add wine-search-hyphen tags=game title="Sky-Runner" added=2026-09-17T10:00:00Z

# source: Windows; tags: one; search: camelCase words and a Roman numeral (sf2 and starforge 2 find it)
add wine-search-camel tags=game title="StarForge II" added=2026-09-17T11:00:00Z

# source: Windows; tags: one; hidden; search qyp, or any of its words, and no shown game matches, so the "hidden games match" note shows
add wine-search-hidden tags=game title="Quill Yonder Pavilion" hidden added=2026-09-17T12:00:00Z

# Tray and hide on launch (plan 0063). These all play after every game above,
# so with Hide to the tray off nothing else can reach the tray's Play rows.
# The tray lists the three newest played games that aren't hidden, trashed, or
# running. Expected rows, newest first, before anything is played:
#   1. Play Sleeper Alpha (sleeps 10 min)
#   2. Play Under__score__Quest__2        (the title shows its underscores doubled)
#   3. Play Ōkami no Tō 影の塔 Café Ñandú 夜明けの旅路 影の塔の物…   (39 characters and an ellipsis)
# Never in the rows: Tray Hidden Recent (hidden) and Tray Trash Me (remove it
# in the app and the row goes at once). Not played, so never there: Running
# Test. Next in line, each coming up as the ones above are hidden, run, or
# removed: Sleeper Beta, then Tray Plain Fifth.
# Try: play Alpha from the tray (the window hides when Hide to the tray is on,
# Stop Alpha shows, Beta takes its Play row), play Beta too, stop Alpha (the
# window stays hidden), stop Beta (the window comes back).

# source: Native; tray Play row 1 (newest played); RUNNING GAME that stays up 10 min, the first to start from the tray, hide the window, and show a Stop row
add tray-sleeper-alpha kind=native tags="game tray-test" title="Sleeper Alpha (sleeps 10 min)" run=sleep \
    added=2026-11-07T08:00:00Z sessions="2026-11-09T20:00:00Z@1800 2026-11-08T20:00:00Z@900"

# source: Native; tray Play row 2; underscores in the title, which the menu doubles so they aren't read as mnemonics
add tray-underscore-quest kind=native tags="game tray-test" title="Under_score_Quest_2" \
    added=2026-11-07T08:10:00Z sessions="2026-11-09T18:00:00Z@2400"

# source: Native; tray Play row 3; title over 40 characters (51) with multibyte text, cut at 39 plus an ellipsis
add tray-long-multibyte kind=native tags="game tray-test" \
    title="Ōkami no Tō 影の塔 Café Ñandú 夜明けの旅路 影の塔の物語 Chronicles" \
    added=2026-11-07T08:20:00Z sessions="2026-11-09T16:00:00Z@3000"

# source: Native; tray Play row 4 (takes a row when one above is hidden, running, or removed); second RUNNING GAME that sleeps 10 min, for two Stop rows and the window coming back only when both stop
add tray-sleeper-beta kind=native tags="game tray-test" title="Sleeper Beta (sleeps 10 min)" run=sleep \
    added=2026-11-07T08:30:00Z sessions="2026-11-08T12:00:00Z@1200"

# source: Native; tray Play row 5 (the last one in line behind the others)
add tray-plain-fifth kind=native tags="game tray-test" title="Tray Plain Fifth" \
    added=2026-11-07T08:40:00Z sessions="2026-11-07T12:00:00Z@600"

# source: Native; hidden and played newer than every game above, so it must never be a tray Play row
add tray-hidden-recent kind=native tags="game tray-test" title="Tray Hidden Recent" hidden \
    added=2026-11-07T08:50:00Z sessions="2026-11-09T22:00:00Z@600"

# source: Native; played newer than every game above but Hidden Recent; REMOVE IT in the app (the script can't write trash entries) and its tray Play row must go while the Undo toast shows
add tray-trash-me kind=native tags="game tray-test" title="Tray Trash Me" \
    added=2026-11-07T09:00:00Z sessions="2026-11-09T21:00:00Z@600"

# Coverflow and controller navigation (plan 0066). Every game here carries the
# tag cf-test, so the "Coverflow test strip" and "Coverflow test sections"
# presets (see the end of this script) show just these, none of them played.
# Their posters are numbered 1 to 8, so the order along the strip reads at a
# glance. Under "Coverflow test sections" (group by tag, Show hidden on) the
# strip has three sections, A to Z, then Hidden:
#   cf-nameless   3 games, the first with no poster, so collapsed it's a name card
#   cf-stack      4 games with posters, to collapse into a stacked card with a count
#   cf-test       all of them, long enough for PageUp, PageDown, Home, and End
#   Hidden        Gray Hidden alone
# Marks and the panel are session state, so the script can't set them: press
# Space on a cover to mark it, then Left or Right to see the check badge on a
# cover in the middle and at the sides.

# source: Windows; coverflow: first game of the cf-nameless section has no poster, so open it shows the name card at cover size and collapsed the card shows that name card with the section count
add cf-nameless-first title="Blank Card First" tags="cf-test cf-nameless" added=2026-11-10T09:00:00Z

# source: Windows; coverflow: second game of cf-nameless, with a poster
add cf-nameless-second title="Blank Card Second" tags="cf-test cf-nameless" added=2026-11-10T09:01:00Z art=4

# source: Windows; coverflow: third game of cf-nameless, with a poster
add cf-nameless-third title="Blank Card Third" tags="cf-test cf-nameless" added=2026-11-10T09:02:00Z art=5

# source: Windows; coverflow: cf-stack section of four with posters, collapse it for a stacked card (poster 1 with two blank cards behind it) and a count of 4
add cf-stack-one title="Stack One" tags="cf-test cf-stack" added=2026-11-10T09:03:00Z art=0

# source: Windows; coverflow: second of the four in cf-stack
add cf-stack-two title="Stack Two" tags="cf-test cf-stack" added=2026-11-10T09:04:00Z art=1

# source: Windows; coverflow: third of the four in cf-stack
add cf-stack-three title="Stack Three" tags="cf-test cf-stack" added=2026-11-10T09:05:00Z art=2

# source: Windows; coverflow: fourth of the four in cf-stack
add cf-stack-four title="Stack Four" tags="cf-test cf-stack" added=2026-11-10T09:06:00Z art=3

# source: Windows; coverflow: strip filler 1 of 8 (poster 1), the posters run in order so a left or right tilt, the 2:3 crop, and the walk order all show
add cf-strip-1 title="Strip 1 of 8" tags=cf-test added=2026-11-10T09:10:00Z art=0

# source: Windows; coverflow: strip filler 2 of 8 (poster 2)
add cf-strip-2 title="Strip 2 of 8" tags=cf-test added=2026-11-10T09:11:00Z art=1

# source: Windows; coverflow: strip filler 3 of 8 (poster 3)
add cf-strip-3 title="Strip 3 of 8" tags=cf-test added=2026-11-10T09:12:00Z art=2

# source: Windows; coverflow: strip filler 4 of 8 (poster 4)
add cf-strip-4 title="Strip 4 of 8" tags=cf-test added=2026-11-10T09:13:00Z art=3

# source: Windows; coverflow: strip filler 5 of 8 (poster 5)
add cf-strip-5 title="Strip 5 of 8" tags=cf-test added=2026-11-10T09:14:00Z art=4

# source: Windows; coverflow: strip filler 6 of 8 (poster 6)
add cf-strip-6 title="Strip 6 of 8" tags=cf-test added=2026-11-10T09:15:00Z art=5

# source: Windows; coverflow: strip filler 7 of 8 (poster 7)
add cf-strip-7 title="Strip 7 of 8" tags=cf-test added=2026-11-10T09:16:00Z art=6

# source: Windows; coverflow: strip filler 8 of 8 (poster 8)
add cf-strip-8 title="Strip 8 of 8" tags=cf-test added=2026-11-10T09:17:00Z art=7

# source: Windows; coverflow: a 92 character title with a poster, for the caption under the middle cover (wine-long-title covers a 120 character one on a name card)
add cf-long-caption tags=cf-test added=2026-11-10T09:20:00Z art=6 \
    title="A Caption Long Enough To Be Cut Or Shrunk Under The Middle Cover Of The Strip Right Here"

# source: Steam; coverflow: gray cover, not installed, with a poster (the made-up app id isn't in the real Steam)
add cf-gray-steam kind=steam app_id=3999990101 title="Gray Not Installed" tags=cf-test \
    added=2026-11-10T09:21:00Z art=7

# source: Windows; hidden; coverflow: gray cover with a poster, only there with Show hidden on (both coverflow test presets turn it on)
add cf-gray-hidden title="Gray Hidden" tags=cf-test hidden added=2026-11-10T09:22:00Z art=2

# source: Windows; favorite; coverflow: a cover with the favorite star badge, and the one to mark with Space for the check badge beside it
add cf-badge-poster title="Badges On A Poster" tags=cf-test favorite added=2026-11-10T09:23:00Z art=1

# source: Windows; favorite; coverflow: the favorite star badge on a name card (no poster), and a card to mark with Space
add cf-badge-card title="Badges On A Name Card" tags=cf-test favorite added=2026-11-10T09:24:00Z

# Panel banners (plan 0083). Open each game's panel with a controller in use:
# the close button's badge is over the banner's top right corner.

# source: Windows; tags: one; panel banner light at the top right, under the close button and its controller badge; a title over two lines beside the star and its badge
add banner-light tags=game title="Light Banner With a Title Over Two Lines" \
    added=2026-12-23T10:00:00Z art=3 banner=0

# source: Windows; tags: one; favorite; panel banner dark at the top right, under the close button and its controller badge; the badge by a filled star
add banner-dark tags=game title="Dark Banner" favorite added=2026-12-23T10:01:00Z art=4 banner=1

# source: Windows; tags: one; panel banner busy at the top right, small blocks in strong colors under the close button and its controller badge
add banner-busy tags=game title="Busy Banner" added=2026-12-23T10:02:00Z art=5 banner=2

# The panel's buttons from a controller (plan 0087). Push the right stick, or
# the C-stick up or down, with one of these open. Running Test covers a plain
# Stop, and Hooks On A Native Game a Stop that also ends its started hook.

# source: Native; tags: one; panel buttons: RUNNING GAME that prints 300 lines to scroll in its log and ignores Stop, so Stop turns into Force stop after 3 s
add panel-stubborn kind=native tags=game title="Panel Won't Stop (300 log lines)" run=stubborn added=2026-12-26T10:00:00Z

# source: Native; tags: one; panel buttons: RUNNING GAME that quits by itself after 15 s, to press Stop over and over as it goes; it must not start again
add panel-quits kind=native tags=game title="Panel Quits In 15 Seconds" run=short added=2026-12-26T10:01:00Z

# source: Native; tags: one; panel buttons: before sleeps 60 s, so Cancel is there and Stop cancels the start; after sleeps 120 s once the 15 s game ends, so Stop asks its own question
add panel-slow-hooks kind=native tags=game title="Panel Slow Hooks" hooks=slow run=short added=2026-12-26T10:02:00Z

# No game has a config that can't be read, since wineo then lists no leftover
# prefixes. To see one, add a line like "not TOML" to a config by hand.

# Progress and notes (plan 0076). The panel shows a Progress row for a game
# or for anything that already has a value, and a Notes block for everyone.

# source: Windows; tags: one; progress Playing and notes over several lines, cut to about eight in the panel
add notes-several-lines tags=game title="Notes Over Several Lines" added=2026-11-25T10:00:00Z \
    progress=playing \
    notes="Stuck on the third boss.\nTry the shield from the north tower.\n\nSave slots:\n1. Before the bridge\n2. After the lake\n3. Boss door\n\nRuns at 60 fps with DXVK.\nController works after a restart.\nThe launcher needs the 4 GB patch.\nLast line, past the cut."

# 3,950 characters: past the 3,500 where the dialog starts counting, 50 short
# of the 4,000 limit, so typing a little more turns Save off.
near_limit=''
while ((${#near_limit} < 3950)); do near_limit+="Filler that brings these notes close to the limit. "; done
near_limit=${near_limit:0:3950}

# source: Windows; tags: one; notes of 3,950 characters, so the dialog shows its count and 51 more turn Save off
add notes-near-limit tags=game title="Notes Near The Limit" added=2026-11-25T10:01:00Z \
    notes="$near_limit"

# source: Windows; tags: one; progress Beaten and no notes, so the panel offers Add notes
add progress-no-notes tags=game title="Progress Without Notes" added=2026-11-25T10:02:00Z \
    progress=beaten

# source: Windows; tags: one that isn't game (work); progress On hold, so the row shows on a non-game that has a value
add nongame-with-progress tags=work title="Not A Game With Progress" added=2026-11-25T10:03:00Z \
    progress=on-hold

# source: Windows; tags: one that isn't game (work); no progress, so the panel has no Progress row
add nongame-without-progress tags=work title="Not A Game Without Progress" added=2026-11-25T10:04:00Z

# The Library's progress filter and Group by Progress (plan 0076 step 4). With
# the games above, every value has a game, so grouping by Progress shows all
# six sections in the panel menu's order, then No progress.

# source: Windows; tags: one; progress Plan to play, its own section under Group by Progress and a match for the "Still to finish" preset
add progress-plan-to-play tags=game title="Progress Plan To Play" added=2026-11-25T10:06:00Z \
    progress=plan-to-play

# source: Windows; tags: one; progress Completed, its own section under Group by Progress
add progress-completed tags=game title="Progress Completed" added=2026-11-25T10:07:00Z \
    progress=completed

# source: Windows; tags: one; progress Abandoned, the last value's section, and one the "Has progress" preset leaves out
add progress-abandoned tags=game title="Progress Abandoned" added=2026-11-25T10:08:00Z \
    progress=abandoned

# source: Windows; tags: one; progress Playing, a second game in the Playing section beside Notes Over Several Lines
add progress-playing-too tags=game title="Progress Playing Too" added=2026-11-25T10:09:00Z \
    progress=playing

# Hooks (plan 0077). Each game's Settings page has a Hooks section. Every hook
# command appends a line (time, game, which hook, and WINEO_END for after) to
# hook-markers.log in this folder, so launching one shows the order, with
# tail -f DIR/hook-markers.log. The made-up Steam id can't launch, so the Steam
# game only shows the fields; the others launch and write their markers.

# source: Windows; tags: one; hooks: all three (before, started, after) set, one line each; Play it and the log gets before, started, then after once it exits
add hooks-wine-all tags=game title="Hooks On A Wine Game" hooks=markers added=2026-11-26T10:00:00Z

# source: Native; tags: one; hooks: all three, and started also runs sleep 600; RUNNING GAME that stays up 10 min, so before Stop two sleeps run (pgrep -fx 'sleep 600') and after Stop none, with after's line in the log
add hooks-native-sleep kind=native tags=game title="Hooks On A Native Game" hooks=sleep run=sleep \
    added=2026-11-26T10:01:00Z

# source: Steam; tags: one; hooks: all three on a Steam game's page (it can't launch here, so only the fields show)
add hooks-steam-all kind=steam app_id=3999990102 tags=game title="Hooks On A Steam Game" hooks=markers \
    added=2026-11-26T10:02:00Z

# source: Windows; tags: one; hooks: before written over three lines, so its field says "Set in the config (several lines)." and a save leaves it alone, also with the other two cleared; started is set, after is empty
add hooks-several-lines tags=game title="Hooks Over Several Lines" hooks=multiline added=2026-11-26T10:03:00Z

# source: Windows; tags: one; hooks: all three on the environment, the default target (game) with its own [hooks] table and the server target with hooks = false, so the section names both targets and each target's body says its hooks are set in the config
add hooks-target-own tags=game title="Hooks Set On Targets" hooks=own added=2026-11-26T10:04:00Z

# macOS and CrossOver (plan 0078). The same folder opens on both systems. On a
# Mac every kind Linux brings shows "Linux only" where Play would be and can't
# start: Steam (steam-*), GOG (gog-*), Heroic imports (heroic-sideload,
# epic-frozen-garden, amazon-velvet-engine), emulated (emu-*), Wine (wine-*),
# and the first two games here. The two after them are the reverse.
# The bottles are made up, and showing them runs nothing. Play on a Mac would
# hand one to the real CrossOver, with a game that's an empty file; make a real
# environment with wineo to see one start.

# source: Windows, on Proton; on macOS it shows "Linux only"; on Linux it looks ready, and Play says the runner isn't installed (no such build exists, so nothing downloads or starts)
add linux-proton runner=GE-Proton99-99 tags=game title="Linux Only On Proton" added=2026-12-21T10:00:00Z

# source: Windows, with an Epic id as a wineo-installed Epic game has; on macOS it shows "Linux only" with no Version, Update, or Finish install; on Linux it's a plain Windows game, since a portable folder has no Epic games
add linux-epic epic_id=AppLinuxOnly tags=game title="Linux Only From Epic" added=2026-12-21T10:01:00Z

# source: CrossOver; on macOS it looks ready with CrossOver.app installed, and Play offers to move it to crossover-preview when only the Preview is; on Linux it looks ready too, and Play says CrossOver runs on macOS only
add mac-crossover runner=crossover tags=game title="Mac On CrossOver" added=2026-12-21T10:02:00Z

# source: CrossOver Preview; on macOS it looks ready with CrossOver Preview.app installed; on Linux as above
add mac-crossover-preview runner=crossover-preview tags=game title="Mac On CrossOver Preview" \
    added=2026-12-21T10:03:00Z

# Add emulated games (plan 0068 step 6). Imports refuse a portable folder, so
# these live in DIR/host, a throwaway HOME. The one absolute path, the
# imported game's ROM argument, is where DIR will be after the final rename.
# Each ROM below says which case it covers.
host=$root/host
final_host=$final/host
mkdir -p "$host/bin" "$host/config/retroarch/cores" "$host/config/wineo/environments" \
    "$host/data" "$host/state" "$host/cache"

# The fake emulators log what they were given and stay up for a minute, so
# Play shows a running game and its playtime, then exit by themselves. They
# find their log beside their own folder, so nothing in them names DIR.
for fake in dolphin-emu duckstation-qt retroarch; do
    cat >"$host/bin/$fake" <<'FAKE'
#!/bin/sh
printf '%s\n' "${0##*/} $*" >>"$(dirname -- "$0")/../emulators.log"
sleep 60
FAKE
    chmod +x "$host/bin/$fake"
done

# Two cores that both play .sfc, so the core page asks. Their info files sit
# beside them, where wineo looks first.
for core in snes9x:Snes9x bsnes:bsnes; do
    id=${core%%:*}
    : >"$host/config/retroarch/cores/${id}_libretro.so"
    printf 'display_name = "%s"\nsystemid = "super_nes"\nsupported_extensions = "smc|sfc"\n' \
        "${core#*:}" >"$host/config/retroarch/cores/${id}_libretro.info"
done

rom() {
    mkdir -p "$(dirname -- "$host/roms/$1")"
    printf '%s' "${2:-}" >"$host/roms/$1"
}

# DuckStation's folder covers the scan rules.
# rom: a cue with its bin: one tile, Final Fantasy VII; the bin isn't listed
rom "duckstation/Final Fantasy VII (USA).cue" 'FILE "Final Fantasy VII (USA).bin" BINARY
  TRACK 01 MODE2/2352
    INDEX 01 00:00:00
'
rom "duckstation/Final Fantasy VII (USA).bin"
# rom: an m3u with its discs in a subfolder: one tile, Metal Gear Solid; neither disc is listed
rom "duckstation/Metal Gear Solid (USA).m3u" 'discs/Metal Gear Solid (USA) (Disc 1).chd
discs/Metal Gear Solid (USA) (Disc 2).chd
'
rom "duckstation/discs/Metal Gear Solid (USA) (Disc 1).chd"
rom "duckstation/discs/Metal Gear Solid (USA) (Disc 2).chd"
# rom: bracketed notes dropped from the title: Crash Bandicoot
rom "duckstation/Crash Bandicoot (USA) (Rev 1) [!].chd"
# rom: two files that clean to one title: two Spyro tiles, each noting its file name
rom "duckstation/Spyro the Dragon (USA).chd"
rom "duckstation/Spyro the Dragon (Europe).chd"
# rom: already imported as tekken-3 (below): dimmed, "Already imported as tekken-3"
rom "duckstation/Tekken 3 (USA).chd"
# rom: not a game DuckStation plays: not listed
rom "duckstation/readme.txt" 'Not a game.'

# Dolphin's folder: an .rvz could be GameCube or Wii, so the system page asks.
# rom: system page, then tagged with the system picked
rom "dolphin/Metroid Prime (USA).rvz"
# rom: always gamecube, by its .gcm
rom "dolphin/The Legend of Zelda - The Wind Waker (USA).gcm"
# rom: always wii, by its .wbfs
rom "dolphin/Super Mario Galaxy (USA).wbfs"

# RetroArch's folder: both cores play it, so the core page asks.
# rom: tagged snes, from the core's systemid
rom "snes/Super Metroid (Japan, USA).sfc"
# rom: the second SNES game
rom "snes/Chrono Trigger (USA).sfc"

# The already-imported game, as an import would have written it: `rom` with
# home as `~`, and the argument absolute, since launches don't expand `~`.
cat >"$host/config/wineo/environments/tekken-3.toml" <<TEKKEN
schema_version = 1
kind = "native"
title = "Tekken 3"
tags = ["ps1"]

[emulation]
emulator = "duckstation"
system = "ps1"
rom = "~/roms/duckstation/Tekken 3 (USA).chd"

[targets.tekken-3]
exe = "duckstation-qt"
args = ["-batch", "-fullscreen", "--", "$final_host/roms/duckstation/Tekken 3 (USA).chd"]
default = true
name = "Tekken 3"
TEKKEN

# Details in the game panel (plan 0094). wineo saves them in the host's cache,
# so these share DIR/host too. The Steam and GOG games are real, so their links
# open real pages, and the text is made up. wineo asks again 30 days after
# these fixed dates, so as days pass every copy here turns old.
# Nothing is installed for them, so they're for reading and not for playing.

# details_game NAME TITLE KEY=VALUE LINE...: a game with the store id KEY, and
# the rest of its config.
details_game() {
    local name=$1 title=$2 id=$3
    shift 3
    {
        printf 'schema_version = 1\n'
        printf '%s\n' "$@"
        printf 'title = "%s"\ntags = ["details"]\n%s = "%s"\n' "$title" "${id%%=*}" "${id#*=}"
    } >"$host/config/wineo/environments/$name.toml"
}
steam_lines=('kind = "proxied"' 'launcher = "steam"')
wine_lines() { printf 'prefix = "~/prefixes/%s"\nrunner = "fake"\narch = "win64"\n' "$1"; }

# saved_details STORE ID HASH FETCHED ASK_AGAIN RECORD: an answer as wineo
# saves it. HASH is the SHA-256 of ID, written out since macOS and Linux have
# different commands for it. A Steam file names its language too.
details_dir=$host/cache/wineo/details
mkdir -p "$details_dir"
saved_details() {
    local file=$1-$3
    if [[ $1 == steam ]]; then file+=-en; fi
    printf '{"store":"%s","id":"%s","language":"en","copy":{"fetched":"%s","record":%s},"failures":0,"ask_again":"%s"}\n' \
        "$1" "$2" "$4" "$6" "$5" >"$details_dir/$file.json"
}

# Steam, everything there, and a summary long enough for More to scroll.
long='Every escape from the house below starts at the same door, and none of them ends the same way.'
for part in one two three four five six seven eight; do
    long+="\\n\\nPart $part of a long summary. It goes on for a few lines, so that More has something to scroll with the stick, the wheel, and the keys, and each part has its own number to show how far down it is."
done
details_game details-steam Hades app_id=1145360 "${steam_lines[@]}"
saved_details steam 1145360 710a20befe2db40c39830a83304b3231d1edc5486612774443fc56b6d23846bd \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
    "{\"summary\":\"$long\",\"developers\":[\"Supergiant Games\"],\"publishers\":[\"Supergiant Games\"],\"tags\":[19,122,492,1646],\"released\":\"2020-09-17\",\"on_steam\":\"2019-12-10\"}"

# GOG, with its product saved, which is where the GOG page link comes from. A
# summary short enough to need no More, and a genre wineo has no name for.
details_game details-gog "The Witcher 3: Wild Hunt" gog_id=1207664643 "$(wine_lines details-gog)"
saved_details gog 1207664643 78e312c2ada54b2c4dcd75eee083596ab9eaaf019b9b81167627856014c8c71b \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
    '{"summary":"A monster hunter looks for someone.","developers":["CD PROJEKT RED"],"publishers":["CD PROJEKT RED"],"genres":[{"id":null,"name":"Role-playing (RPG)"},{"id":null,"name":"Card Games"}],"themes":[{"id":null,"name":"Action"}],"released":"2015-05-18"}'
cat >"$host/cache/wineo/gog-product-1207664643.json" <<'PRODUCT'
{"fetched_at":0,"product":{"id":1207664643,"title":"The Witcher 3: Wild Hunt","slug":"the_witcher_3_wild_hunt","game_type":null,"compatibility":{"windows":true,"mac":false,"linux":false},"languages":{},"images":{"background":null,"logo":null,"logo2x":null,"icon":null,"sidebar_icon":null,"sidebar_icon2x":null},"installers":[],"patches":[],"dlc_ids":[],"dlcs":[]}}
PRODUCT

# Epic, which has no page link, with no publisher and no date, so those rows
# are left out. The id is made up, like the other Epic games' here.
details_game details-epic "Alan Wake 2" epic_id=AppHotel "$(wine_lines details-epic)"
saved_details epic AppHotel cd1da43c15c6d56a1623e40be455f74b3cbcb15b29d1f1b5174f59ecf2bd585e \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
    '{"summary":"A writer looks for the way out of his own story.","developers":["Remedy Entertainment"],"themes":[{"id":null,"name":"Horror"}]}'

# An old copy, months past its time to ask again, and only a first day on
# Steam, so the row says On Steam since.
details_game details-old "Stardew Valley" app_id=413150 "${steam_lines[@]}"
saved_details steam 413150 199f71bc8b15760aae5e2b1f108f762645a2a02b37510074ec9c1d909cd980dd \
    2026-01-05T10:00:00Z 2026-02-04T10:00:00Z \
    '{"summary":"An old copy: a farm, a valley, and a lot of parsnips.","developers":["ConcernedApe"],"publishers":["ConcernedApe"],"tags":[599,122,492],"on_steam":"2016-02-26"}'

# For the Library's genre filter: one game with twelve genres, and one with
# saved details and no genre, which No genre finds along with those that have
# nothing saved.
details_game details-many-genres Terraria app_id=105600 "${steam_lines[@]}"
saved_details steam 105600 97347eb733ee8bf08411ccc6188993ff2feb97137c2e25a50edf2c5a827d74c0 \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
    '{"summary":"Dig, fight, and build, in nearly every genre there is.","developers":["Re-Logic"],"publishers":["Re-Logic"],"tags":[1662,1625,1646,1774,128,3799,1664,1773,1667,1743,19,122]}'
details_game details-no-genre "Wallpaper Engine" app_id=431960 "${steam_lines[@]}"
saved_details steam 431960 af6d7260dfa5e71fb2befa7196ad1570bcd21f0d9825bbeb28ca401fd03ccd67 \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
    '{"summary":"Moving wallpapers, which are no genre of game.","developers":["Wallpaper Engine Team"],"tags":[]}'

# Nothing saved: only the Links row.
details_game details-none "Dota 2" app_id=570 "${steam_lines[@]}"

# The question about looking details up shows in DIR/host's library, since
# nothing answered it there. After a yes wineo really goes online and asks
# about Dota 2 and these, one every 2 seconds, so the progress bar stays for
# about half a minute. Their GOG ids are made up, so none is found, which
# counts as tried. A portable folder never asks, so DIR itself shows neither
# the question nor the bar, and locks the switch in Settings.
for number in 01 02 03 04 05 06 07 08 09 10 11 12 13 14 15; do
    details_game "details-fill-$number" "Nobody Knows $number" "gog_id=99999999$number" \
        "$(wine_lines "details-fill-$number")"
done

# Ratings on ProtonDB and anti-cheat (plan 0100). They share DIR/host for the
# same reason, and show once Look them up is pressed there. Every answer these
# need is saved. wineo asks about ratings and the anti-cheat list every week,
# and takes a date further ahead than that for a wrong clock, so theirs are
# worked out here: a library is good for about 6 days, and after that the real
# answers replace these. The details keep the fixed dates above. The ratings
# are made up, whatever the real ones are.
now=$(date +%s)
iso "$now"
rating_fetched=$REPLY
iso $((now + 6 * 86400))
rating_again=$REPLY

# saved_rating NUMBER RATING: what ProtonDB said about a Steam number.
saved_rating() {
    printf '{"app_id":%s,"copy":{"fetched":"%s","rating":%s},"failures":0,"ask_again":"%s"}\n' \
        "$1" "$rating_fetched" "$2" "$rating_again" >"$details_dir/protondb-$1.json"
}
# rated_game NAME TITLE NUMBER HASH RATING: a Steam game with its answers saved.
rated_game() {
    details_game "$1" "$2" "app_id=$3" "${steam_lines[@]}"
    saved_details steam "$3" "$4" 2026-12-28T10:00:00Z 2027-01-27T10:00:00Z \
        "{\"titles\":[\"$2\"],\"summary\":\"A game for the rating row.\",\"tags\":[19]}"
    saved_rating "$3" "$5"
}
# hand_game NAME TITLE: a game no store knows, which the fake runner starts.
hand_game() {
    local prefix=$host/prefixes/$1
    {
        printf 'schema_version = 1\n%s\n' "$(wine_lines "$1")"
        printf 'title = "%s"\ntags = ["details"]\n\n[targets.game]\n' "$2"
        printf "exe = 'C:%sGames%s%s%sgame.exe'\ndefault = true\n" "$bs" "$bs" "$1" "$bs"
    } >"$host/config/wineo/environments/$1.toml"
    mkdir -p "$prefix/dosdevices" "$prefix/drive_c/Games/$1"
    printf 'WINE REGISTRY Version 2\n;; All keys relative to \\\\Machine\n\n#arch=win64\n' >"$prefix/system.reg"
    printf 'WINE REGISTRY Version 2\n' >"$prefix/user.reg"
    printf 'WINE REGISTRY Version 2\n' >"$prefix/userdef.reg"
    ln -s ../drive_c "$prefix/dosdevices/c:"
    : >"$prefix/drive_c/Games/$1/game.exe"
}

# Platinum, and the same lately, so only one tier shows.
rated_game rated-platinum "Portal 2" 620 524148f24802f8c68974c2e1ecc8b8f47d0d60b7a0d1948951c050a25b5a8e59 \
    '{"rated":{"tier":"platinum","recent":"platinum","reports":1204}}'
# Gold, and another tier lately.
rated_game rated-gold "ELDEN RING" 1245620 fe16bb1876de8709bc47cad716c50c8b4b4e62a1a4c159c72fee466986678047 \
    '{"rated":{"tier":"gold","recent":"platinum","reports":2310}}'
# Silver, with no recent tier saved.
rated_game rated-silver "Grand Theft Auto V Legacy" 271590 2b988e63fddf7f345fec2dae3ec87852741e5f2e1136a6df5418edb544125b45 \
    '{"rated":{"tier":"silver","recent":null,"reports":87}}'
# Bronze, and worse lately.
rated_game rated-bronze "Fallout 4" 377160 1cf9a9b686228885284ed88eb50e72381618c5df61edc35b764ed08a41b3f96b \
    '{"rated":{"tier":"bronze","recent":"borked","reports":412}}'
# Borked, from one report. It's on the anti-cheat list too, so both rows show.
rated_game rated-borked "Apex Legends" 1172470 9763cde97e500b9cc3f28535c6f89cfcb214c1911afd98dd3e52fdd3baa10bfe \
    '{"rated":{"tier":"borked","recent":"borked","reports":1}}'
# Too few reports for a rating yet.
rated_game rated-pending "Barely Out Yet" 3999990201 e949926e325cc65591ac5abc1fa2e41648587376507efdf80120e74839cb2a81 \
    '{"pending":{"reports":2}}'
# ProtonDB doesn't have it.
rated_game rated-no-reports "Never Reported" 3999990202 8aab6bac8fb2ed53c1bad3832bcfd0fcfc84b8c7cc97a4b163c9614a30a34239 \
    '"no-reports"'

# A GOG game that was looked for on Steam and not found, so it has no rating
# row, and its ProtonDB link is a search.
details_game rated-unmatched "No Match Here" gog_id=99999999801 "$(wine_lines rated-unmatched)"
unmatched='{"titles":["No Match Here"],"summary":"A GOG game that is not on Steam.","developers":["Nobody"]}'
saved_details gog 99999999801 b0ffad741d56356fbcffc9d9ec00fbaac1536533e13194c028357390e0844ebb \
    2026-12-28T10:00:00Z 2027-01-27T10:00:00Z "$unmatched"
printf '{"store":"gog","id":"99999999801","from":%s,"app_id":null}\n' "$unmatched" \
    >"$details_dir/number-gog-b0ffad741d56356fbcffc9d9ec00fbaac1536533e13194c028357390e0844ebb.json"

# Added by hand with no number, so there's nothing to look up. Its Settings
# page has an empty Steam number field.
hand_game rated-by-hand "Found On A Shelf"
# Added by hand and given Portal 2's number, which brings its details and
# rating, and the line saying whose they are. Settings has Clear.
hand_game rated-given "My Old Disc"
# On the anti-cheat list by the number it was given, with two anti-cheats
# named. Play asks first. Start anyway remembers it.
hand_game anticheat-by-number "Legends With Friends"
# On the list by its title, with no anti-cheat named.
hand_game anticheat-by-title "Ranked Arena 9000"
# On the list and accepted before, so the row shows and Play just starts it.
hand_game anticheat-accepted "Old Grudge"

cat >"$details_dir/anticheat.json" <<LIST
{"copy":{"fetched":"$rating_fetched","etag":null,"entries":[{"name":"Apex Legends","slug":"apex-legends","status":"Denied","anticheats":["Easy Anti-Cheat","Hyperion"],"steam":1172470},{"name":"Ranked Arena 9000","slug":"ranked-arena-9000","status":"Broken"},{"name":"Old Grudge","slug":"old-grudge","status":"Broken","anticheats":["BattlEye"]}]},"failures":0,"ask_again":"$rating_again"}
LIST
# No [details] table, so the question about looking games up still shows.
cat >"$host/config/wineo/library.toml" <<'LIBRARY'
schema_version = 1

[environments.rated-given]
added = 2026-12-28T10:00:00Z
app_id = "620"

[environments.anticheat-by-number]
added = 2026-12-28T10:01:00Z
app_id = "1172470"

[environments.anticheat-accepted]
added = 2026-12-28T10:02:00Z
anticheat_accepted = ["old-grudge"]
LIBRARY

# Epic games (plan 0073 step 7). Epic games live in the host library, so they
# share DIR/host with the emulated games. A fake Legendary, set as [epic]
# legendary, answers from the files under host/epic and never reaches Epic:
# any code that is only letters and digits logs in, as "Acceptance Tester".
# A `legendary` on host/bin says it is 0.20.0, so removing the setting shows
# the download offer naming that older copy; answering Yes then downloads the
# real Legendary into DIR/host. Each game below says which case it covers.
#
# wineo's records of installed games hold absolute folders, so nothing here
# is installed ahead: the card states come from using the app.
#   - Update available: install Harbor Lights, change its line in
#     host/epic/versions to AppHarbor=1.1, and start the app again.
#     The game panel's Update row then says "Update available" as a button
#     that opens the update, like Update in the Actions menu.
#   - Finish update: Cancel that update partway.
#   - Install didn't finish (Finish install): Cancel an install partway.
#   - Downloaded, but no environment owns it: remove an installed game's
#     environment to the trash.
epic_dir=$host/epic
epic_data=$host/data/wineo/epic
mkdir -p "$epic_dir/bin" "$epic_data/legendary" "$host/data/wineo/runners/fake/bin"
printf 'schema_version = 1\n\n[defaults]\nrunner = "fake"\n\n[epic]\nlegendary = "~/epic/bin/legendary"\n' \
    >"$host/config/wineo/config.toml"
cp -- "$root/runners/fake/bin/wine" "$root/runners/fake/bin/wineserver" \
    "$host/data/wineo/runners/fake/bin/"
printf '{}\n' >"$epic_data/legendary/user.json"
cat >"$host/bin/legendary" <<'OLD'
#!/bin/sh
[ "${1:-}" = --version ] && echo 'legendary version "0.20.0", codename "Acceptance"'
exit 0
OLD
chmod +x "$host/bin/legendary"

# The fake. Downloads take about ten seconds, so Cancel can be tried, and
# leave a resume file a cancel keeps, as Legendary does. It finds its files
# beside its own folder, so nothing in it names DIR.
cat >"$epic_dir/bin/legendary" <<'LEGENDARY'
#!/bin/bash
here=$(cd "$(dirname -- "$0")/.." && pwd)
state=$LEGENDARY_CONFIG_PATH
user=$state/user.json
[ "${1:-}" = -y ] && shift
version() { sed -n "s/^$1=//p" "$here/versions"; }
rebuild() {
    local sep='' f
    { printf '{'; for f in "$state"/fake-installed/*.json; do [ -f "$f" ] || continue
      printf '%s' "$sep"; cat "$f"; sep=','; done; printf '}'; } >"$state/installed.json.tmp"
    mv "$state/installed.json.tmp" "$state/installed.json"
}
case ${1:-} in
--version) echo 'legendary version "0.21.1", codename "Acceptance"' ;;
status)
    if [ -f "$user" ]; then account='Acceptance Tester'; else account='<not logged in>'; fi
    printf '{"account": "%s", "config_directory": "%s", "egl_sync_enabled": false, "games_available": 0, "games_installed": 0}\n' \
        "$account" "$state" ;;
auth)
    case ${2:-} in
    --delete) rm -f "$user" ;;
    --code)
        if [[ ${3:-} =~ ^[A-Za-z0-9]+$ ]]; then printf '{}\n' >"$user"
        else echo '[cli] ERROR: Login attempt failed, please see log for details.' >&2; fi ;;
    esac ;;
list)
    if [ ! -f "$user" ]; then echo 'ValueError: No saved credentials' >&2; exit 1; fi
    # Each @APP@ is the version the versions file gives now.
    script=''
    while IFS='=' read -r app value; do script+="s|@$app@|$value|g;"; done <"$here/versions"
    sed "$script" "$here/list.json" ;;
info)
    if [ ! -f "$user" ]; then echo 'ValueError: No saved credentials' >&2; exit 1; fi
    printf '{"game": {"app_name": "%s", "external_activation": null, "title": "%s", "version": "%s"}, "install": null, "manifest": {"build_version": "%s", "disk_size": 2491276428, "download_size": 1513683825, "launch_exe": "Game.exe", "prerequisites": null}}\n' \
        "$2" "$2" "$(version "$2")" "$(version "$2")" ;;
install)
    app=$2; shift 2; base=''; folder=''; repair=''
    while [ $# -gt 0 ]; do
        case $1 in --base-path) base=$2; shift ;; --game-folder) folder=$2; shift ;; --repair) repair=1 ;; esac
        shift
    done
    if [ ! -f "$user" ]; then echo 'ValueError: No saved credentials' >&2; exit 1; fi
    recorded=$state/fake-installed/$app.json
    if [ -z "$base" ] && [ -f "$recorded" ]; then
        path=$(sed -n 's/.*"install_path": "\([^"]*\)".*/\1/p' "$recorded")
    else
        path=$base/$folder
    fi
    mkdir -p "$state/tmp"
    trap 'echo "[cli] INFO: Command was aborted via KeyboardInterrupt, cleaning up..." >&2; : >"$state/tmp/$app.resume"; exit 0' INT
    echo "[cli] INFO: Preparing download for \"$app\" ($app)..." >&2
    echo "[DLManager] INFO: Download Manager running with process-id: $$" >&2
    for step in 1 2 3 4 5 6 7 8 9 10; do
        sleep 1
        printf '[DLManager] INFO: = Progress: %d.00%% (%d/10), Running for 00:00:%02d, ETA: 00:00:%02d\n' \
            $((step * 10)) "$step" "$step" $((10 - step)) >&2
    done
    mkdir -p "$path"
    : >"$path/Game.exe"
    mkdir -p "$state/fake-installed"
    printf '"%s": {"app_name": "%s", "install_path": "%s", "version": "%s", "executable": "Game.exe", "launch_parameters": "", "can_run_offline": true, "needs_verification": false}' \
        "$app" "$app" "$path" "$(version "$app")" >"$recorded"
    rebuild
    rm -f "$state/tmp/$app.resume" "$state/tmp/$app.repair"
    echo '[cli] INFO: Finished installation process in 10.00 seconds.' >&2 ;;
uninstall)
    rm -f "$state/fake-installed/$2.json"
    rebuild ;;
launch)
    app=$2
    if [ ! -f "$user" ]; then echo '[cli] ERROR: Login failed, cannot continue!' >&2; exit 1; fi
    path=$(sed -n 's/.*"install_path": "\([^"]*\)".*/\1/p' "$state/fake-installed/$app.json")
    printf '{"egl_parameters": ["-epicapp=%s", "-EpicPortal"], "environment": {}, "game_directory": "%s", "game_executable": "Game.exe", "game_parameters": [], "launch_command": [], "pre_launch_command": "", "pre_launch_wait": false, "user_parameters": [], "working_directory": "%s"}\n' \
        "$app" "$path" "$path" ;;
*) echo "unknown command $1" >&2; exit 2 ;;
esac
exit 0
LEGENDARY
chmod +x "$epic_dir/bin/legendary"

# What Epic lists now, by app, read each time the fake prints the list. An
# installed game whose version differs has an update waiting.
cat >"$epic_dir/versions" <<'VERSIONS'
AppHarbor=1.0
AppMeadow=1.0
AppMeadowNight=1.0
AppSiege=1.0
AppLinked=1.0
VERSIONS

# epic_game APP TITLE [VERSION|-] [ATTRIBUTE=VALUE] [DLC_APP:DLC_TITLE]: one
# entry of the owned list. A `-` version means no Windows build.
epic_game() {
    local app=$1 title=$2 version=${3:-} attribute=${4:-} dlc=${5:-} assets attributes='' dlcs=''
    if [[ $version == - ]]; then
        assets='{"Mac": {"build_version": "1.0"}}'
    else
        assets="{\"Windows\": {\"build_version\": \"@$app@\"}}"
    fi
    if [[ -n $attribute ]]; then
        attributes="\"${attribute%%=*}\": {\"type\": \"STRING\", \"value\": \"${attribute#*=}\"}"
    fi
    if [[ -n $dlc ]]; then
        dlcs="{\"app_name\": \"${dlc%%:*}\", \"app_title\": \"${dlc#*:}\", \"asset_infos\": {\"Windows\": {\"build_version\": \"@${dlc%%:*}@\"}}, \"metadata\": {}}"
    fi
    printf '{"app_name": "%s", "app_title": "%s", "asset_infos": %s, "metadata": {"customAttributes": {%s}, "keyImages": []}, "dlcs": [%s]}' \
        "$app" "$title" "$assets" "$attributes" "$dlcs"
}
{
    printf '['
    # epic: not installed, dimmed; the game for Update available and Finish update (see above)
    epic_game AppHarbor "Harbor Lights"
    printf ','
    # epic: not installed, dimmed; installs with one DLC ("plus 1 DLC", "Downloading 2 of 2"), and Cancel leaves it to finish ("Install didn't finish", then "Finish install")
    epic_game AppMeadow "Meadow Run" 1 'CanRunOffline=true' 'AppMeadowNight:Meadow Run - Night Shift'
    printf ','
    # epic: another launcher manages it: "Another launcher manages it", can't be picked
    epic_game AppSiege "Tower Siege" 1 'ThirdPartyManagedApp=Uplay'
    printf ','
    # epic: no Windows build: "No Windows build", can't be picked
    epic_game AppOrchard "Orchard Mac" -
    printf ','
    # epic: needs an account at another launcher: "Needs an account at another launcher", can't be picked
    epic_game AppLinked "Linked Legends" 1 'partnerLinkType=ubisoft'
    printf ']\n'
} >"$epic_dir/list.json"

# Summary: the table comes from the `# source:` comment above each add call.
summary=$(awk '
    /^# source:/ { note = substr($0, 11); next }
    /^add / {
        if (note == "") { print "missing # source: comment for " $2 > "/dev/stderr"; exit 1 }
        printf "%-28s %s\n", $2, note
        note = ""
    }
' "${BASH_SOURCE[0]}") || die "a game has no # source: comment"
shown=$(printf '%s\n' "$summary" | wc -l)
[[ $shown -eq $games ]] || die "bug: $games games but $shown summary rows"

{
    printf 'schema_version = 1\n\n[view]\n'
    printf 'sort = "name"\ndescending = false\nfavorites_first = false\n'
    printf 'zoom = 100\nposter_only = false\nrandom = "launchable"\n'
    printf '%s' "$library"
    # Plan 0076, DELIBERATE validate warning: a stray entry, with no
    # environment, that holds notes, so validate reports it, --fix keeps it,
    # and Checkup lists it among the strays.
    printf '\n[environments.stray-with-notes]\nadded = 2026-11-25T10:05:00Z\n'
    printf 'progress = "completed"\nnotes = "Notes left behind by a removed game."\n'
    # Saved views (plan 0062): the whole view, defaults left out, Show hidden
    # with a grouping, a name long enough to be cut off, ids and a tag this
    # library doesn't have, lowercase beside uppercase for the A to Z order,
    # and a comment an edit must keep.
    cat <<'EOF'

# Couch co-op: typing "couch CO-OP" to save should offer Update instead.
[presets."Couch co-op"]
sort = "last-played"
descending = true
favorites_first = true
stores = ["gog", "steam"]
tags = ["rpg"]
not_tags = ["indie"]
show_hidden = false
group = "tag"
layout = "list"

[presets.Tools]
tags = ["work"]

[presets."Hidden gems"]
show_hidden = true
group = "state"

[presets."A preset name that runs to sixty characters to test the cuts"]
sort = "playtime"
descending = true

# DELIBERATE validate warnings: Odd's itch, amiga, and someday are ids no
# wineo knows.
[presets.Odd]
stores = ["gog", "itch"]
platforms = ["amiga"]
tags = ["no-such-tag"]
not_progress = ["someday"]

# Plan 0076: a stored group = "progress", so applying it groups by Progress.
[presets."By progress"]
group = "progress"

# Plan 0076: three included progress values, so Filters (Still to finish)
# matches and the tab shows a chip for each.
[presets."Still to finish"]
progress = ["playing", "on-hold", "plan-to-play"]

# Plan 0076: "No progress" excluded, whose chip reads "Has progress", beside
# an excluded value, whose chip reads "Not abandoned".
[presets."Has progress"]
not_progress = ["none", "abandoned"]

# Plan 0063: a name wider than the Filters button's 120 px cut, so "Filters
# (Name)" is as wide as it gets and the toolbar folds into More sooner. Picking
# it shows the tray games, newest played first.
[presets."Everything from the tray test, newest first"]
sort = "last-played"
descending = true
tags = ["tray-test"]

[presets.alpha]
group = "source"

[presets.Beta]
layout = "list"

# Plan 0066: the whole library as a coverflow strip, as the maintainer's
# library would be.
[presets.Coverflow]
layout = "coverflow"

# Only the cf-test games, flat, with Show hidden on so the gray hidden cover is
# in the strip: Home, End, PageUp, and PageDown, the badges, art-less cards.
[presets."Coverflow test strip"]
layout = "coverflow"
tags = ["cf-test"]
show_hidden = true

# The same games in sections: collapse cf-stack for a stacked card with a count,
# cf-nameless for a name card, and try Up and Down between sections.
[presets."Coverflow test sections"]
layout = "coverflow"
tags = ["cf-test"]
show_hidden = true
group = "tag"
EOF
} >"$config/library.toml"

# Give the folder the mode a plain mkdir would, since mktemp made it 700.
chmod "$(printf '%03o' $((0777 & ~$(umask))))" "$root"

# rename_over FROM TO: one rename(2), which replaces an empty folder or a
# missing name, and refuses a non-empty folder, a symlink, or a file. macOS's
# mv has no -T, and would move FROM inside a folder that is there.
rename_over() {
    if [[ $system == Darwin ]]; then
        LC_ALL=C /usr/bin/perl -e 'rename($ARGV[0], $ARGV[1]) or die "$!\n"' -- "$1" "$2"
    else
        mv -T -- "$1" "$2"
    fi
}

# The rename refuses whatever happened to DIR since the check.
if ! failure=$(rename_over "$root" "$dir" 2>&1); then
    die "can't move the library into $dir; it may have changed since the check or be a mount point, so nothing was written there ($failure)"
fi
moved=1

echo "Wrote $games games to $final"
echo
echo "Name                         Covers"
echo "$summary"
echo
if [[ $system == Darwin ]]; then
    printf 'Open it with: env WINEO_PORTABLE_DIR=%q /Applications/wineo.app/Contents/MacOS/wineo-gui\n' "$final"
    echo "(scripts/macos-app.sh makes the app.)"
    echo
    echo "The native games run on macOS: Running Test and the Sleeper games stay up 10 minutes."
    echo "The Wine, Steam, GOG, Epic, Amazon, and emulated games show \"Linux only\"."
    echo "$final/host is for Linux: macOS has no emulated or Epic games to try there."
    exit 0
fi
printf 'Open it with: env WINEO_PORTABLE_DIR=%q wineo-gui\n' "$final"
echo
echo "Add emulated games refuses a portable folder. Try it in the throwaway HOME:"
# $PATH is meant literally, for the shell the command is pasted into.
# shellcheck disable=SC2016
printf 'env HOME=%q XDG_CONFIG_HOME=%q XDG_DATA_HOME=%q XDG_STATE_HOME=%q XDG_CACHE_HOME=%q PATH=%q:"$PATH" wineo-gui\n' \
    "$final/host" "$final/host/config" "$final/host/data" "$final/host/state" \
    "$final/host/cache" "$final/host/bin"
echo "Its ROM folders are in $final/host/roms."
echo "Epic games are there too, with a fake Legendary set in its config.toml: see Settings"
echo "and Import from Epic. The script's Epic notes say how to reach each card state."
echo "The games tagged details have saved details for the panel, all but details-none and"
echo "the Nobody Knows ones. Look them up, over the library there, goes online and asks about"
echo "those, which takes about half a minute and shows the progress bar."
echo "Filters has a Genre section there: details-many-genres has twelve, and No genre finds"
echo "details-no-genre and every game with nothing saved."
echo "After Look them up, the rated- games show their ProtonDB rating and the anticheat- ones"
echo "their anti-cheat. Play asks first for anticheat-by-number and anticheat-by-title."
