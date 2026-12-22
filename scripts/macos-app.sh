#!/bin/bash
# Wraps a built wineo-gui into wineo.app, with its name, version, and icon,
# and signs it ad hoc. Runs on an Apple Silicon Mac, with Xcode's command line
# tools and cargo (which renders the icon).
#
# Usage: scripts/macos-app.sh [--binary PATH] [--replace] DIR
#
# Everything is made in a hidden folder inside DIR and moved to DIR/wineo.app
# at the end, so DIR never holds half an app. With --replace the old app stays
# where it is until the new one is complete, and comes back if the last move
# fails. The hidden folder is removed on every exit.
#
# Exits 2 on bad usage and 1 on any other error.
set -euo pipefail

identifier=io.github.meandrousshark.wineo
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
Usage: macos-app.sh [--binary PATH] [--replace] DIR

Writes DIR/wineo.app from a built wineo-gui. DIR must exist.

Options:
  --binary PATH  the wineo-gui to wrap (default: target/release/wineo-gui)
  --replace      replace the wineo.app already in DIR
  -h, --help     show this help
USAGE
}

bad_usage() {
    echo "macos-app: $*" >&2
    usage >&2
    exit 2
}

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
binary=$root/target/release/wineo-gui
replace=0
dir=''
while [[ $# -gt 0 ]]; do
    case $1 in
        -h | --help)
            usage
            exit 0
            ;;
        --binary)
            [[ $# -ge 2 && -n $2 ]] || bad_usage "--binary needs a path"
            binary=$2
            shift
            ;;
        --replace) replace=1 ;;
        -*) bad_usage "unknown option $1" ;;
        *)
            [[ -z $dir && -n $1 ]] || bad_usage "give one folder"
            dir=$1
            ;;
    esac
    shift
done
[[ -n $dir ]] || bad_usage "give the folder to write wineo.app in"

[[ $(uname -s) == Darwin ]] || die "wineo.app can only be made on macOS"
[[ -d $dir ]] || die "$dir isn't a folder"
dir=$(cd -- "$dir" && pwd)
[[ -f $binary ]] || die "no wineo-gui at $binary; build it with: cargo build --release -p wineo-gui"
kind=$(file -b -- "$binary")
[[ $kind == "Mach-O 64-bit executable arm64" ]] || die "$binary isn't an arm64 Mac program (it's $kind)"

app=$dir/wineo.app
# check_old: refuses an existing app, or, with --replace, one that isn't ours.
check_old() {
    local found
    [[ -e $app || -L $app ]] || return 0
    ((replace)) || die "$app already exists; use --replace to replace it"
    [[ -d $app && ! -L $app ]] || die "$app isn't an app, so it wasn't replaced"
    found=$(plutil -extract CFBundleIdentifier raw -o - -- "$app/Contents/Info.plist" 2>/dev/null) || found='not known'
    [[ $found == "$identifier" ]] || die "$app isn't wineo (its identifier is $found), so it wasn't replaced"
}
check_old

version=$(awk -F '"' '
    /^\[/ { inside = ($0 == "[workspace.package]") }
    inside && /^version = / { print $2; exit }
' "$root/Cargo.toml")
[[ $version =~ ^[0-9]+(\.[0-9]+)*$ ]] || die "no version in $root/Cargo.toml that macOS can take: ${version:-none}"

# So an app in /Applications opens for every user, whatever the caller's umask.
umask 022
# Named here and not by mktemp, whose folder would stay behind if Ctrl+C came
# before its name was known.
work=$dir/.wineo-app.$$.$RANDOM
new=$work/wineo.app
old=$work/old/wineo.app

# rename_to FROM TO: one rename(2). mv would move FROM inside a TO that is
# there.
rename_to() {
    LC_ALL=C perl -e 'rename($ARGV[0], $ARGV[1]) or die "macos-app: can\x27t move $ARGV[0] to $ARGV[1]: $!\n"' -- "$1" "$2"
}

cleanup() {
    trap '' HUP INT TERM
    [[ -n $work ]] || return 0
    # The old app was moved aside and nothing took its place.
    if [[ -d $old && ! -e $app ]] && ! rename_to "$old" "$app"; then
        echo "macos-app: the old app is in $old; move it back to $app" >&2
        return
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM

# quietly COMMAND...: shows what it printed only when it fails.
quietly() {
    local output
    output=$("$@" 2>&1) || die "$1 failed: $output"
}

mkdir -m 700 "$work" || {
    work='' # not ours to remove
    die "can't write in $dir"
}
mkdir -p "$new/Contents/MacOS" "$new/Contents/Resources" "$work/old"

# -X leaves extended attributes behind, like a download's quarantine.
program=$new/Contents/MacOS/wineo-gui
cp -X -- "$binary" "$program"
chmod 755 "$program"
# cargo strips release builds itself, but only warns when its own tool fails.
quietly strip "$program"

command -v cargo >/dev/null || die "cargo isn't on PATH, and it renders the icon"
echo "Rendering the icon (the first time builds the renderer)..."
quietly cargo run --quiet --locked --manifest-path "$root/Cargo.toml" -p wineo-gui --example app_icon -- "$work/wineo.iconset"
quietly iconutil --convert icns --output "$new/Contents/Resources/wineo.icns" "$work/wineo.iconset"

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
	<true/>
</dict>
</plist>
PLIST
quietly plutil -lint "$new/Contents/Info.plist"

quietly codesign --force -s - "$new"
quietly codesign --verify --strict "$new"

# Again, since building took a while.
check_old
if [[ -e $app ]]; then rename_to "$app" "$old"; fi
rename_to "$new" "$app"

echo "Wrote $app ($version)"
