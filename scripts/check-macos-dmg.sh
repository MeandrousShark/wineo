#!/bin/bash
# Checks a finished Mac disk image: that it's signed by wineo's team and
# notarized, holds the app and nothing else, and was built from the commit it
# should be. macos-release.sh runs it on the file it made, and attach-macos.sh
# runs it again before publishing one.
#
# Usage: scripts/check-macos-dmg.sh [--dry-run] --expect-version VERSION
#            --expect-commit COMMIT --expect-build release|rehearsal|dry-run FILE
#
# --dry-run skips what only Apple can give (the team, timestamps, tickets, and
# Gatekeeper's answer), and accepts only a file stamped dry-run.
#
# FILE is read more than once, so whoever publishes it has to pass a private
# copy that nothing else can change, as attach-macos.sh does.
#
# The image's own signature is checked before it's mounted. It's mounted
# read-only in a temporary folder and detached on every exit. Nothing in it is
# run.
#
# Exits 2 on bad usage and 1 on a failed check.
#
# It has to run with macOS's Bash 3.2 and BSD tools.
set -euo pipefail
unset CDPATH

identifier=io.github.meandrousshark.wineo

usage() {
    echo "usage: ${0##*/} [--dry-run] --expect-version VERSION --expect-commit COMMIT" \
        "--expect-build release|rehearsal|dry-run FILE" >&2
    exit 2
}

die() {
    echo "${0##*/}: $*" >&2
    exit 1
}

version='' commit='' build='' file='' dry_run=0
while [[ $# -gt 0 ]]; do
    case $1 in
        --dry-run) dry_run=1 ;;
        --expect-version | --expect-commit | --expect-build)
            [[ $# -ge 2 ]] || usage
            case $1 in
                --expect-version) version=$2 ;;
                --expect-commit) commit=$2 ;;
                --expect-build) build=$2 ;;
            esac
            shift
            ;;
        -*) usage ;;
        *)
            [[ -z $file && -n $1 ]] || usage
            file=$1
            ;;
    esac
    shift
done
[[ -n $file && $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $commit =~ ^[0-9a-f]{40}$ ]] || usage
case $build in
    release | rehearsal) ((!dry_run)) || usage ;;
    dry-run) ;;
    *) usage ;;
esac

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
# shellcheck source=scripts/macos-team.sh
. "$script_dir/macos-team.sh"
((dry_run)) || mac_team_is_set || die "$mac_team_unset"
[[ $(uname -s) == Darwin ]] || die "a disk image can only be checked on macOS"
[[ -f $file ]] || die "there is no file $file"
# So the path can't be taken for an option.
[[ $file == /* ]] || file=./$file

# bash goes on after a Ctrl+C that a command took in its stride.
trap 'exit 130' INT
trap 'exit 143' HUP TERM

# quietly WHAT COMMAND...: fails the check, saying WHAT and what COMMAND printed.
quietly() {
    local what=$1 output
    shift
    output=$("$@" 2>&1) || die "$what: $output"
}

# check_apple WHAT PATH SPCTL_ARG...: the ticket is attached, and Gatekeeper
# would open it.
check_apple() {
    local what=$1 path=$2 output
    shift 2
    quietly "$what has no valid ticket from Apple" xcrun stapler validate "$path"
    output=$(spctl --assess -vv "$@" "$path" 2>&1) || die "Gatekeeper refuses $what: $output"
    # With Gatekeeper turned off, it accepts anything.
    [[ $output == *"source=Notarized Developer ID"* ]] || die "Gatekeeper doesn't see $what as notarized: $output"
}

if ((dry_run)); then
    quietly "the image's signature is bad" codesign --verify --strict "$file"
else
    quietly "the image isn't signed by wineo's team" codesign --verify --strict -R "=$mac_requirement" "$file"
    [[ $(codesign -dvv "$file" 2>&1) == *$'\n'Timestamp=* ]] || die "the image's signature has no secure timestamp"
    check_apple "the image" "$file" --type open --context context:primary-signature
fi

mount=''
# rmdir is the test for whether anything is mounted: it fails on a mounted
# folder, and can never delete what's in one.
cleanup() {
    local force
    trap '' HUP INT TERM
    [[ -n $mount ]] || return 0
    for force in '' '' '' -force; do
        ! rmdir "$mount" 2>/dev/null || return 0
        # Something may still be reading the volume, so only the last try forces.
        # shellcheck disable=SC2086 # empty means no argument
        hdiutil detach $force "$mount" >/dev/null 2>&1 || sleep 2
    done
    ! rmdir "$mount" 2>/dev/null || return 0
    echo "${0##*/}: can't detach the image at $mount; do it with: hdiutil detach -force $mount" >&2
    exit 1
}
trap cleanup EXIT

# Signals wait until it's known what there is to clean up, and hdiutil isn't
# stopped halfway through mounting.
held=0
trap 'held=130' INT
trap 'held=143' HUP TERM
if made=$(trap '' HUP INT TERM && mktemp -d "${TMPDIR:-/tmp}/wineo-check.XXXXXX") && [[ -n $made ]]; then
    mount=$made
fi
got=0
output=''
if [[ -n $mount ]]; then
    output=$(trap '' HUP INT TERM && hdiutil attach -readonly -nobrowse -noautoopen \
        -mountpoint "$mount" "$file" </dev/null 2>&1) || got=$?
fi
trap 'exit 130' INT
trap 'exit 143' HUP TERM
((held == 0)) || exit "$held"
[[ -n $mount ]] || die "can't make a temporary folder"
((got == 0)) || die "can't mount $file: $output"

# listed FIND_ARG...: what find gives in the image, in a fixed order.
listed() { (cd -- "$mount" && find "$@" | LC_ALL=C sort); }

found=$(listed . -mindepth 1 -maxdepth 1)
[[ $found == $'./Applications\n./wineo.app' ]] ||
    die "the image should hold only wineo.app and Applications, but it holds: $found"
[[ -L $mount/Applications && $(readlink "$mount/Applications") == /Applications ]] ||
    die "Applications in the image isn't a link to /Applications"
app=$mount/wineo.app
found=$(listed wineo.app ! -type d ! -type f)
[[ -z $found ]] || die "the app holds something that isn't a file or a folder: $found"
# The whole list, since a signature doesn't cover a .DS_Store.
ticket=$'\nwineo.app/Contents/CodeResources'
((!dry_run)) || ticket=''
want="wineo.app
wineo.app/Contents$ticket
wineo.app/Contents/Info.plist
wineo.app/Contents/MacOS
wineo.app/Contents/MacOS/wineo
wineo.app/Contents/MacOS/wineo-gui
wineo.app/Contents/Resources
wineo.app/Contents/Resources/LICENSE
wineo.app/Contents/Resources/THIRD_PARTY.md
wineo.app/Contents/Resources/wineo.icns
wineo.app/Contents/_CodeSignature
wineo.app/Contents/_CodeSignature/CodeResources"
found=$(listed wineo.app)
[[ $found == "$want" ]] || die "the app doesn't hold exactly the files it should, but: $found"
# macOS adds these two itself, and neither names anyone.
found=$(xattr -r "$app" 2>&1) || die "can't read the app's extended attributes: $found"
found=$(sed -E '/(^|: )com\.apple\.(provenance|quarantine)$/d' <<<"$found")
[[ -z $found ]] || die "files in the app have extended attributes: $found"

# requirement IDENTIFIER: what a signature has to satisfy, for codesign -R.
requirement() {
    local text="=identifier \"$1\""
    ((dry_run)) || text="$text and $mac_requirement"
    printf '%s' "$text"
}

quietly "the app's signature is bad" codesign --verify --deep --strict -R "$(requirement "$identifier")" "$app"
((dry_run)) || check_apple "the app" "$app" --type execute

# check_program NAME IDENTIFIER
check_program() {
    local path=$app/Contents/MacOS/$1 info flags want_flags=runtime entitlements kind
    kind=$(file -b -- "$path")
    [[ $kind == "Mach-O 64-bit executable arm64" ]] || die "$1 isn't a program for arm64 alone (it's $kind)"
    ((!dry_run)) || want_flags=adhoc,runtime
    quietly "$1's signature is bad" codesign --verify --strict -R "$(requirement "$2")" "$path"
    info=$(codesign -dvv "$path" 2>&1) || die "can't read $1's signature: $info"
    flags=$(sed -n 's/^CodeDirectory .*flags=[^(]*(\([^)]*\)).*/\1/p' <<<"$info")
    [[ $flags == "$want_flags" ]] ||
        die "$1 isn't signed with just the hardened runtime (its flags are ${flags:-not known})"
    ((dry_run)) || [[ $info == *$'\n'Timestamp=* ]] || die "$1's signature has no secure timestamp"
    # wineo needs no exception from the hardened runtime.
    entitlements=$(codesign -d --entitlements - --xml "$path" 2>/dev/null) || die "can't read $1's entitlements"
    [[ -z $entitlements ]] || die "$1 has entitlements, and should have none: $entitlements"
}
check_program wineo-gui "$identifier"
check_program wineo "$identifier.cli"

# check_key KEY WANTED
check_key() {
    local value
    value=$(plutil -extract "$1" raw -o - -- "$app/Contents/Info.plist" 2>/dev/null) || value='missing'
    [[ $value == "$2" ]] || die "the app's $1 is $value, not $2"
}
check_key WineoBuild "$build"
check_key WineoCommit "$commit"
check_key CFBundleShortVersionString "$version"

echo "${file##*/} is a good $build of wineo $version ($commit)"
