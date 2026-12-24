#!/bin/bash
# Wraps a built wineo-gui and wineo into wineo.app, with its name, version,
# icon, and license files, and signs it, ad hoc unless --sign is given. Runs on
# an Apple Silicon Mac, with Xcode's command line tools and cargo (which
# renders the icon).
#
# Usage: scripts/macos-app.sh [OPTIONS] [--] DIR
#
# Everything is made in a hidden folder inside DIR and moved to DIR/wineo.app
# at the end, so DIR never holds half an app. With --replace the old app stays
# where it is until the new one is complete, and comes back if the last move
# fails. The hidden folder is removed on every exit, unless the old app is in
# it and something else has taken its place: then the script says where it is.
#
# It never deletes an app it didn't make, except an old wineo it has already
# replaced with a complete new one. When it can't tell, it leaves the files,
# says where they are, and exits 1. What it can't guard against is someone
# changing DIR on purpose while it runs: each check comes right before the
# move it guards, but they aren't one step.
#
# Exits 2 on bad usage and 1 on any other error.
set -euo pipefail
# With it set, cd can pick another folder, and prints where it went.
unset CDPATH

identifier=io.github.meandrousshark.wineo
# The command is signed on its own, so it has its own name in Keychain and in
# macOS's permission lists.
cli_identifier=$identifier.cli
# CrossOver's arm64 bottles need it: CodeWeavers asks for macOS 26.5, and the
# x86 emulation it ships is built for 26.4 and later. wineo itself would start
# on older ones.
minimum_macos=26.5

die() {
    echo "macos-app: $*" >&2
    exit 1
}

usage() {
    cat <<'USAGE'
Usage: macos-app.sh [OPTIONS] [--] DIR

Writes DIR/wineo.app from a built wineo-gui and wineo. DIR must exist.

Options:
  --binary PATH        the wineo-gui to wrap (default: target/release/wineo-gui)
  --cli PATH           the wineo to put in the app (default: the one beside
                       wineo-gui)
  --replace            replace the wineo.app already in DIR
  --stamp COMMIT KIND  record the full commit hash and the kind of build
                       (release, rehearsal, or dry-run) in Info.plist
  --sign IDENTITY      sign with this identity, the hardened runtime, and a
                       secure timestamp
  --hardened           the hardened runtime with an ad hoc signature, for tests
  --iconset DIR        the icon's pictures, already rendered by wineo-gui's
                       app_icon example (default: render them with cargo)
  -h, --help           show this help
USAGE
}

bad_usage() {
    echo "macos-app: $*" >&2
    usage >&2
    exit 2
}

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
binary=$root/target/release/wineo-gui
cli=''
replace=0
commit=''
build=''
sign=''
hardened=0
iconset=''
dir=''
options=1
while [[ $# -gt 0 ]]; do
    if ((!options)) || [[ $1 != -* ]]; then
        [[ -z $dir && -n $1 ]] || bad_usage "give one folder"
        dir=$1
        shift
        continue
    fi
    case $1 in
        --) options=0 ;;
        -h | --help)
            usage
            exit 0
            ;;
        --binary)
            [[ $# -ge 2 && -n $2 ]] || bad_usage "--binary needs a path"
            binary=$2
            shift
            ;;
        --cli)
            [[ $# -ge 2 && -n $2 ]] || bad_usage "--cli needs a path"
            cli=$2
            shift
            ;;
        --replace) replace=1 ;;
        --stamp)
            [[ $# -ge 3 ]] || bad_usage "--stamp needs a commit and a kind"
            commit=$2
            build=$3
            # Both go into Info.plist, and a release is matched to its tag by
            # the full hash.
            [[ ${#commit} -eq 40 && $commit != *[!0123456789abcdef]* ]] || bad_usage "--stamp needs a full commit hash"
            case $build in
                release | rehearsal | dry-run) ;;
                *) bad_usage "--stamp's kind is release, rehearsal, or dry-run" ;;
            esac
            shift 2
            ;;
        --sign)
            # A leading dash is the next option, or codesign's ad hoc "-".
            [[ $# -ge 2 && -n $2 && $2 != -* ]] || bad_usage "--sign needs an identity"
            sign=$2
            shift
            ;;
        --hardened) hardened=1 ;;
        --iconset)
            [[ $# -ge 2 && -n $2 ]] || bad_usage "--iconset needs a folder"
            iconset=$2
            shift
            ;;
        *) bad_usage "unknown option $1" ;;
    esac
    shift
done
[[ -n $dir ]] || bad_usage "give the folder to write wineo.app in"
[[ -z $sign ]] || ((!hardened)) || bad_usage "--sign already uses the hardened runtime, so leave out --hardened"

[[ $(uname -s) == Darwin ]] || die "wineo.app can only be made on macOS"
[[ -d $dir ]] || die "$dir isn't a folder"
# The dot keeps a newline that ends the path, which $() would drop, and with
# it the difference between two folders.
real=$(cd -- "$dir" && pwd -P && echo .)
real=${real%$'\n'.}
[[ $dir$real != *$'\n'* ]] || die "the folder's path can't hold a newline"
dir=$real
[[ -f $binary ]] || die "no wineo-gui at $binary; build it with: cargo build --release -p wineo-gui"
# check_arm64 PATH
check_arm64() {
    local kind
    kind=$(file -L -b -- "$1")
    [[ $kind == "Mach-O 64-bit executable arm64" ]] || die "$1 isn't an arm64 Mac program (it's $kind)"
}
check_arm64 "$binary"
if [[ -z $cli ]]; then
    cli=wineo
    [[ $binary != */* ]] || cli=${binary%/*}/wineo
fi
# It's run below, and a bare name would be looked up on PATH.
[[ $cli == */* ]] || cli=./$cli
[[ -f $cli ]] || die "no wineo at $cli; build it with: cargo build --release -p wineo-cli"
check_arm64 "$cli"
[[ -z $iconset || -d $iconset ]] || die "no icon at $iconset"
# So iconutil can't take it for an option.
[[ -z $iconset || $iconset == /* ]] || iconset=./$iconset

app=$dir/wineo.app
present() { [[ -e $1 || -L $1 ]]; }
# check_ours PATH: refuses an app in $app's place, now at PATH, that isn't
# ours. A link inside could borrow our identifier for something else.
check_ours() {
    local found
    if [[ -L $1 || ! -d $1 || -L $1/Contents || -L $1/Contents/Info.plist || ! -f $1/Contents/Info.plist ]]; then
        die "$app isn't an app wineo's script made, so it wasn't replaced"
    fi
    found=$(plutil -extract CFBundleIdentifier raw -o - -- "$1/Contents/Info.plist" 2>/dev/null) || found='not known'
    [[ $found == "$identifier" ]] || die "$app isn't wineo (its identifier is $found), so it wasn't replaced"
}
# check_old: refuses an existing app, or, with --replace, one that isn't ours.
check_old() {
    present "$app" || return 0
    ((replace)) || die "$app already exists; use --replace to replace it"
    check_ours "$app"
}
check_old

version=$(awk -F '"' '
    /^\[/ { inside = ($0 == "[workspace.package]") }
    inside && /^version = / { print $2; exit }
' "$root/Cargo.toml")
[[ $version =~ ^[0-9]+(\.[0-9]+)*$ ]] || die "no version in $root/Cargo.toml that macOS can take: ${version:-none}"
# So a command left over from an older build isn't shipped. What follows a +
# only names the commit.
reported=$("$cli" --version) || die "$cli --version failed"
[[ ${reported%%+*} == "wineo $version" ]] ||
    die "$cli isn't wineo $version (it says ${reported:-nothing}); build both with: cargo build --release -p wineo-cli -p wineo-gui"

# So an app in /Applications opens for every user, whatever the caller's umask.
umask 022
work=''
placed=0

# rename_to FROM TO: one rename(2). mv would move FROM inside a TO that is
# there.
rename_to() {
    LC_ALL=C perl -e 'rename($ARGV[0], $ARGV[1]) or die "macos-app: can\x27t move $ARGV[0] to $ARGV[1]: $!\n"' -- "$1" "$2"
}

# A Ctrl+C in the middle of making the work folder, or of the last move, would
# leave cleanup unable to tell whether it happened. So those run with signals
# held: the command ignores them, and one that came is acted on after.
held=0
hold_signals() {
    trap 'held=130' INT
    trap 'held=143' HUP TERM
}
release_signals() {
    trap 'exit 130' INT
    trap 'exit 143' HUP TERM
    ((held == 0)) || exit "$held"
}

cleanup() {
    trap '' HUP INT TERM
    [[ -n $work ]] || return 0
    if ((!placed)) && present "$old"; then
        # Moved aside, and nothing of ours took its place.
        if present "$app" || ! rename_to "$old" "$app"; then
            echo "macos-app: what was at $app is now $old; move it back yourself" >&2
            rm -rf -- "$new" "$work/wineo.iconset" || true
            exit 1
        fi
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT

hold_signals
if made=$(trap '' HUP INT TERM && exec mktemp -d "$dir/.wineo-app.XXXXXX"); then work=$made; fi
new=$work/wineo.app
old=$work/old/wineo.app
release_signals
[[ -n $work ]] || die "can't write in $dir"

# quietly COMMAND...: shows what it printed only when it fails.
quietly() {
    local output
    output=$("$@" 2>&1) || die "$1 failed: $output"
}

mkdir -p "$new/Contents/MacOS" "$new/Contents/Resources" "$work/old"

# add_program FROM TO. -X leaves extended attributes behind, like a
# download's quarantine.
add_program() {
    cp -X -- "$1" "$2"
    chmod 755 "$2"
    # cargo strips release builds itself, but only warns when its own tool fails.
    quietly strip "$2"
}
program=$new/Contents/MacOS/wineo-gui
command_program=$new/Contents/MacOS/wineo
add_program "$binary" "$program"
add_program "$cli" "$command_program"
for notice in "$root/LICENSE" "$root/crates/wineo-gui/THIRD_PARTY.md"; do
    copy=$new/Contents/Resources/${notice##*/}
    cp -X -- "$notice" "$copy"
    # A checkout made under a strict umask would pass its mode on.
    chmod 644 "$copy"
done

if [[ -z $iconset ]]; then
    iconset=$work/wineo.iconset
    command -v cargo >/dev/null || die "cargo isn't on PATH, and it renders the icon"
    echo "Rendering the icon (the first time builds the renderer)..."
    quietly cargo run --quiet --locked --manifest-path "$root/Cargo.toml" -p wineo-gui --example app_icon -- "$iconset"
fi
quietly iconutil --convert icns --output "$new/Contents/Resources/wineo.icns" "$iconset"

stamp=''
if [[ -n $commit ]]; then
    stamp="
	<key>WineoCommit</key>
	<string>$commit</string>
	<key>WineoBuild</key>
	<string>$build</string>"
fi

cat >"$new/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleName</key>
	<string>wineo</string>
	<key>CFBundleDisplayName</key>
	<string>wineo</string>
	<key>CFBundleIdentifier</key>
	<string>$identifier</string>
	<key>CFBundleExecutable</key>
	<string>wineo-gui</string>
	<key>CFBundleIconFile</key>
	<string>wineo</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$version</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.games</string>
	<key>LSMinimumSystemVersion</key>
	<string>$minimum_macos</string>
	<key>NSHighResolutionCapable</key>
	<true/>$stamp
</dict>
</plist>
PLIST
quietly plutil -lint "$new/Contents/Info.plist"

# Never empty, which macOS's Bash 3.2 can't expand under set -u.
signing=(--force -s "${sign:--}")
if [[ -n $sign ]] || ((hardened)); then signing+=(--options runtime); fi
if [[ -n $sign ]]; then signing+=(--timestamp); fi
# Inside out, never --deep: the app's signature seals the command's. Info.plist
# must be written first, or codesign could take Contents/MacOS/wineo, named
# like the app, for the app's own program.
quietly codesign "${signing[@]}" --identifier "$cli_identifier" "$command_program"
quietly codesign "${signing[@]}" "$new"
quietly codesign --verify --deep --strict "$new"

# Again, since building took a while.
check_old
if ((replace)) && present "$app"; then
    rename_to "$app" "$old"
    # What was moved, in case something else took the old app's place.
    check_ours "$old"
fi
if present "$app"; then die "something appeared at $app, so it was left alone"; fi
hold_signals
if (trap '' HUP INT TERM && rename_to "$new" "$app"); then placed=1; fi
release_signals
((placed)) || exit 1

echo "Wrote $app ($version)"
