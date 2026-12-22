#!/bin/bash
# Checks scripts/macos-app.sh. The refusals run on any system, behind a fake
# `uname` on Linux. On macOS it also wraps tiny C programs in a temporary
# folder and checks the app, --replace, and that a failure or a Ctrl+C at any
# point leaves the old app alone. With a debug build of the CLI in target/, it
# starts a native game from inside a bundle too. It never opens an app, and
# writes nothing outside the temporary folder and cargo's target/.
#
# Usage: scripts/test-macos-app.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail
unset CDPATH

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
script=$script_dir/macos-app.sh
root=$(cd "$script_dir/.." && pwd)
system=$(uname -s)

# Everything is under a name with a space and a plus, which every path in the
# script and in these checks has to survive.
top=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$top"' EXIT
tmp="$top/a b+c"
mkdir "$tmp"

failures=0
cases=0

pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}
finish() {
    echo "$((cases - failures)) of $cases cases behaved correctly"
    [[ $failures -eq 0 ]]
    exit
}

# leftovers DIR: the hidden work folders in it.
leftovers() { find "$1" -maxdepth 1 -name '.wineo-app.*'; }

# refused LABEL CODE TEXT ARG...: the script exits with CODE, says TEXT, and
# leaves no work folder.
refused() {
    local label=$1 want=$2 text=$3 got=0
    shift 3
    "$script" "$@" >"$tmp/out" 2>"$tmp/err" || got=$?
    if [[ $got -eq $want ]] && grep -qF -- "$text" "$tmp/err" && [[ -z $(leftovers "$tmp/apps") ]]; then
        pass
    else
        fail "$label: exit $got, wanted $want and \"$text\", got: $(cat "$tmp/err")"
    fi
}

mkdir "$tmp/apps" "$tmp/bin"
refused "no folder" 2 "give the folder"
refused "two folders" 2 "give one folder" "$tmp/apps" "$tmp/apps"
refused "unknown option" 2 "unknown option --force" --force "$tmp/apps"
refused "--binary without a path" 2 "--binary needs a path" "$tmp/apps" --binary
if [[ $("$script" --help) == Usage:* ]]; then pass; else fail "--help prints no usage"; fi

if [[ $system != Darwin ]]; then
    refused "not macOS" 1 "can only be made on macOS" "$tmp/apps"
    printf '#!/bin/sh\necho Darwin\n' >"$tmp/bin/uname"
    chmod +x "$tmp/bin/uname"
    PATH=$tmp/bin:$PATH
fi

refused "missing folder" 1 "isn't a folder" "$tmp/none"
refused "no binary" 1 "cargo build --release -p wineo-gui" --binary "$tmp/none" "$tmp/apps"
printf '#!/bin/sh\n' >"$tmp/script"
chmod +x "$tmp/script"
refused "a script" 1 "isn't an arm64 Mac program" --binary "$tmp/script" "$tmp/apps"
if [[ $system != Darwin ]]; then
    # /bin/sh is often a link, so its target, and then a link to that.
    elf=$(realpath /bin/sh)
    ln -s "$elf" "$tmp/elf-link"
    refused "a Linux program" 1 "it's ELF" --binary "$elf" "$tmp/apps"
    refused "a link to a Linux program" 1 "it's ELF" --binary "$tmp/elf-link" "$tmp/apps"
    # The rest needs Apple's tools, behind a `file` that takes the script for
    # a Mac program for these last refusals.
    printf '#!/bin/sh\necho "Mach-O 64-bit executable arm64"\n' >"$tmp/bin/file"
    chmod +x "$tmp/bin/file"
    program=$tmp/script
else
    printf '#include <stdio.h>\nint main(void) { puts(WORD); return 0; }\n' >"$tmp/hello.c"
    cc -arch arm64 -DWORD='"first"' -o "$tmp/first" "$tmp/hello.c"
    cc -arch arm64 -DWORD='"second"' -o "$tmp/second" "$tmp/hello.c"
    cc -arch x86_64 -DWORD='"intel"' -o "$tmp/intel" "$tmp/hello.c"
    refused "an Intel program" 1 "isn't an arm64 Mac program" --binary "$tmp/intel" "$tmp/apps"
    program=$tmp/first
fi

# Paths: a newline is refused, not dropped, which would name the folder's
# twin. A leading dash works after --. CDPATH is never followed.
mkdir "$tmp/twin" "$tmp/twin"$'\n' "$tmp/work" "$tmp/work/-apps" "$tmp/cdpath" "$tmp/cdpath/-apps"
echo keep >"$tmp/work/-apps/wineo.app"
refused "a newline at the end" 1 "can't hold a newline" --binary "$program" "$tmp/twin"$'\n'
if (
    failures=0 # only this subshell's own
    cd "$tmp/work"
    export CDPATH=$tmp/cdpath
    refused "a leading dash" 1 "$tmp/work/-apps/wineo.app already exists" --binary "$program" -- -apps
    refused "a leading dash without --" 2 "unknown option -apps" -apps
    ((failures == 0))
); then pass; else fail "a leading dash or CDPATH"; fi
if [[ -z $(ls -A "$tmp/twin")$(ls -A "$tmp/twin"$'\n')$(ls -A "$tmp/cdpath/-apps") ]]; then pass; else fail "a refusal wrote somewhere"; fi

# Something in the way: never touched, and with --replace only our own app.
app=$tmp/apps/wineo.app
echo keep >"$app"
refused "a file in the way" 1 "already exists; use --replace" --binary "$program" "$tmp/apps"
refused "replacing a file" 1 "isn't an app" --replace --binary "$program" "$tmp/apps"
if [[ $(cat "$app") == keep ]]; then pass; else fail "the file in the way changed"; fi
rm "$app"
mkdir -p "$tmp/other/Contents"
cat >"$tmp/other/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>org.example.other</string></dict></plist>
PLIST
ln -s ../other "$app"
refused "replacing a symlink" 1 "isn't an app" --replace --binary "$program" "$tmp/apps"
if [[ -L $app ]]; then pass; else fail "the symlink in the way is gone"; fi
rm "$app"
mv "$tmp/other" "$app"
refused "another app" 1 "already exists; use --replace" --binary "$program" "$tmp/apps"
refused "replacing another app" 1 "isn't wineo" --replace --binary "$program" "$tmp/apps"
if grep -q org.example.other "$app/Contents/Info.plist"; then pass; else fail "another app was changed"; fi
rm -r "$app"
# A folder that borrows our identifier through a link isn't ours either.
mkdir -p "$tmp/ours/Contents" "$app/Contents"
sed 's/org.example.other/io.github.meandrousshark.wineo/' >"$tmp/ours/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>org.example.other</string></dict></plist>
PLIST
echo keep >"$app/sentinel"
ln -s "$tmp/ours/Contents/Info.plist" "$app/Contents/Info.plist"
refused "a linked Info.plist" 1 "isn't an app" --replace --binary "$program" "$tmp/apps"
rm -r "$app/Contents"
ln -s "$tmp/ours/Contents" "$app/Contents"
refused "a linked Contents" 1 "isn't an app" --replace --binary "$program" "$tmp/apps"
if [[ $(cat "$app/sentinel") == keep ]]; then pass; else fail "a folder with links was changed"; fi
rm -r "$app"

if [[ $EUID -ne 0 ]]; then
    chmod 555 "$tmp/apps"
    refused "a folder that can't be written" 1 "can't write in" --binary "$program" "$tmp/apps"
    chmod 755 "$tmp/apps"
fi

if [[ $system != Darwin ]]; then finish; fi

# build LABEL ARG...: the script succeeds and leaves only the app.
build() {
    local label=$1
    shift
    if "$script" "$@" >"$tmp/out" 2>"$tmp/err" && [[ $(ls -A "$tmp/apps") == wineo.app ]]; then
        pass
    else
        fail "$label: $(cat "$tmp/err")"
    fi
}
says() { "$app/Contents/MacOS/wineo-gui"; }
plist() { plutil -extract "$1" raw -o - "$app/Contents/Info.plist"; }

# Under a strict umask, since other users open an app in /Applications.
# Through a link, as a package manager may have it.
ln -s first "$tmp/first-link"
got=0
(umask 077 && "$script" --binary "$tmp/first-link" "$tmp/apps" >"$tmp/out" 2>"$tmp/err") || got=$?
if [[ $got -eq 0 && $(ls -A "$tmp/apps") == wineo.app && $(says) == first ]]; then
    pass
else
    fail "a new app: exit $got: $(cat "$tmp/err")"
    finish
fi
if [[ -z $(find "$app" ! -perm -044) && -z $(find "$app" \( -type d -o -name wineo-gui \) ! -perm -055) ]]; then
    pass
else
    fail "other users can't open the app"
fi
files=$(cd "$app" && find . -type f | LC_ALL=C sort | tr '\n' ' ')
if [[ $files == "./Contents/Info.plist ./Contents/MacOS/wineo-gui ./Contents/Resources/wineo.icns ./Contents/_CodeSignature/CodeResources " ]]; then
    pass
else
    fail "the app holds: $files"
fi
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml")
for pair in CFBundleIdentifier=io.github.meandrousshark.wineo CFBundleName=wineo CFBundleExecutable=wineo-gui \
    "CFBundleShortVersionString=$version" "CFBundleVersion=$version" CFBundlePackageType=APPL \
    LSApplicationCategoryType=public.app-category.games LSMinimumSystemVersion=26.5 NSHighResolutionCapable=true; do
    if [[ $(plist "${pair%%=*}") == "${pair#*=}" ]]; then pass; else fail "${pair%%=*} isn't ${pair#*=}"; fi
done
if codesign --verify --strict "$app" 2>/dev/null &&
    [[ $(codesign -dv "$app" 2>&1) == *$'\n'Identifier=io.github.meandrousshark.wineo$'\n'* ]]; then
    pass
else
    fail "the app isn't signed as wineo"
fi
# The icon file named in Info.plist holds every size.
iconutil --convert iconset --output "$tmp/icon.iconset" "$app/Contents/Resources/$(plist CFBundleIconFile).icns"
for size in 16x16:16 16x16@2x:32 32x32:32 32x32@2x:64 128x128:128 128x128@2x:256 256x256:256 256x256@2x:512 512x512:512 512x512@2x:1024; do
    png=$tmp/icon.iconset/icon_${size%:*}.png
    if [[ $(sips -g pixelWidth "$png" 2>/dev/null | awk '/pixelWidth/ { print $2 }') == "${size#*:}" ]]; then
        pass
    else
        fail "the icon has no ${size%:*} at ${size#*:} pixels"
    fi
done

refused "an app already there" 1 "already exists; use --replace" --binary "$tmp/second" "$tmp/apps"
if [[ $(says) == first ]]; then pass; else fail "a refusal changed the app"; fi
build "--replace" --replace --binary "$tmp/second" "$tmp/apps"
if [[ $(says) == second ]]; then pass; else fail "--replace left the old app"; fi
rm -r "$app"
build "--replace with nothing there" --replace --binary "$tmp/first" "$tmp/apps"

# The old app survives a failure at every step. Each tool is a stub that
# counts its calls and, at the chosen one, fails, or runs the tool and then
# sends Ctrl+C to the whole process group, as a terminal does.
mkdir "$tmp/stubs" "$tmp/calls" "$tmp/counts"
export RACE_SCRIPT=$tmp/race.sh
tools=(file awk mktemp mkdir cp chmod strip cargo iconutil cat plutil codesign perl)
for tool in "${tools[@]}"; do
    {
        echo '#!/bin/bash'
        printf 'tool=%q real=%q calls=%q\n' "$tool" "$(command -v "$tool")" "$tmp/calls"
        cat <<'STUB'
n=0
if [[ -e $calls/$tool ]]; then read -r n <"$calls/$tool"; fi
echo $((n + 1)) >"$calls/$tool"
if [[ $STOP_TOOL != "$tool" || $STOP_AT -ne $((n + 1)) ]]; then exec "$real" "$@"; fi
if [[ $STOP_HOW == fail ]]; then
    echo "$tool: made to fail" >&2
    exit 1
fi
case $STOP_HOW in
    before)
        /bin/bash "$RACE_SCRIPT" || exit 1
        exec "$real" "$@"
        ;;
    after)
        "$real" "$@" || exit
        exec /bin/bash "$RACE_SCRIPT"
        ;;
esac
trap '' INT
"$real" "$@"
kill -INT 0
STUB
    } >"$tmp/stubs/$tool"
    chmod +x "$tmp/stubs/$tool"
done
# stopped HOW TOOL N: replaces the first app with the second, stopped at
# TOOL's Nth call, in a process group of its own.
stopped() {
    rm -f "$tmp/calls"/*
    STOP_HOW=$1 STOP_TOOL=$2 STOP_AT=$3 PATH=$tmp/stubs:$PATH /usr/bin/perl -e 'setpgrp(0, 0); exec @ARGV' \
        "$script" --replace --binary "$tmp/second" "$tmp/apps" >"$tmp/out" 2>"$tmp/err"
}
contents() { (cd "$app" && find . -type f -exec env LC_ALL=C shasum -a 256 {} + | sort); }
before=$(contents)
if stopped fail none 0 && [[ $(says) == second ]]; then pass; else fail "counting stubs: $(cat "$tmp/err")"; fi
cp "$tmp/calls"/* "$tmp/counts/"
after=$(contents)
rm -r "$app"
build "the old app again" --binary "$tmp/first" "$tmp/apps"
if [[ $(contents) == "$before" ]]; then pass; else fail "the same program gave a different app"; fi
for tool in "${tools[@]}"; do
    calls=$(cat "$tmp/counts/$tool" 2>/dev/null || echo 0)
    if [[ $calls -eq 0 ]]; then fail "$tool is never called, so its stub checks nothing"; fi
    for ((at = 1; at <= calls; at++)); do
        for how in fail interrupt; do
            got=0
            stopped "$how" "$tool" "$at" || got=$?
            label="$how at $tool call $at"
            # Only the very last move leaves the new app, and then a whole one.
            want=$before
            if [[ $label == "interrupt at perl call $calls" && $tool == perl ]]; then want=$after; fi
            if [[ $got -eq 0 ]]; then
                fail "$label: the script went on"
            elif [[ $(ls -A "$tmp/apps") != wineo.app || $(contents) != "$want" ]]; then
                fail "$label: the folder holds $(ls -A "$tmp/apps"), or the app changed"
            else
                pass
            fi
            if [[ $how == interrupt && $got -ne 130 ]]; then fail "$label: exit $got, wanted 130"; fi
            if [[ $(contents) != "$before" ]]; then
                rm -rf "$app"
                "$script" --binary "$tmp/first" "$tmp/apps" >/dev/null 2>&1
            fi
        done
    done
done

# Races. An extra stub step, at a tool's Nth call: `before` runs a command and
# then the tool; `after` runs the tool, then the command. Each puts something
# at the app's place at a moment the script can't expect.
cat >"$tmp/race.sh" <<'RACE'
case $RACE in
    file) echo late >"$APP" ;;
    empty) mkdir "$APP" ;;
    folder) mkdir "$APP" && echo late >"$APP/late" ;;
    # Another app takes the old one's place, which goes elsewhere.
    swap)
        mv "$APP" "$APP.elsewhere"
        mkdir -p "$APP/Contents"
        sed 's/io.github.meandrousshark.wineo/org.example.other/' \
            "$APP.elsewhere/Contents/Info.plist" >"$APP/Contents/Info.plist"
        ;;
    # A folder with the name the script is about to get is someone else's.
    collide)
        echo "$APPS/.wineo-app.theirs"
        trap '' INT
        kill -INT 0
        exit 1
        ;;
esac
RACE
# raced RACE WHEN TOOL N ARG...: the script with that step; exit status in got.
raced() {
    local race=$1 when=$2 tool=$3 at=$4
    shift 4
    rm -f "$tmp/calls"/*
    got=0
    RACE=$race APP=$app APPS=$tmp/apps STOP_HOW=$when STOP_TOOL=$tool STOP_AT=$at PATH=$tmp/stubs:$PATH \
        /usr/bin/perl -e 'setpgrp(0, 0); exec @ARGV' "$script" "$@" --binary "$tmp/second" "$tmp/apps" \
        >"$tmp/out" 2>"$tmp/err" || got=$?
}
fresh() {
    rm -rf "$tmp/apps"
    mkdir "$tmp/apps"
    if [[ ${1:-} != empty ]]; then "$script" --binary "$tmp/first" "$tmp/apps" >/dev/null 2>&1; fi
}

# The way back is blocked: whatever took the place stays, and so does the old
# app, where the message says.
for race in file empty folder; do
    fresh
    raced "$race" after perl 1 --replace
    kept=$(sed -n 's/.* is now \(.*\); move it back yourself$/\1/p' "$tmp/err")
    if [[ $got -eq 1 && -n $kept && $("$kept/Contents/MacOS/wineo-gui") == first && -e $app && ! -e $app/Contents ]]; then
        pass
    else
        fail "$race in the way back: exit $got, kept '$kept': $(cat "$tmp/err")"
    fi
done
# Another app swapped in after the last look at the old one is put back.
fresh
raced swap before perl 1 --replace
if [[ $got -eq 1 && $(plist CFBundleIdentifier) == org.example.other && $("$app.elsewhere/Contents/MacOS/wineo-gui") == first &&
    -z $(leftovers "$tmp/apps") ]] && grep -q "isn't wineo" "$tmp/err"; then
    pass
else
    fail "another app swapped in: exit $got: $(cat "$tmp/err")"
fi
# Without --replace, whatever appeared while the app was being made stays.
for race in file empty folder; do
    fresh empty
    raced "$race" after codesign 2
    if [[ $got -eq 1 && -e $app && ! -e $app/Contents && -z $(leftovers "$tmp/apps") ]] &&
        grep -q 'already exists; use --replace' "$tmp/err"; then
        pass
    else
        fail "a late $race: exit $got: $(cat "$tmp/err")"
    fi
done
# A work folder that couldn't be made, with Ctrl+C at that moment, isn't ours
# to remove, whatever its name.
fresh
mkdir "$tmp/apps/.wineo-app.theirs"
echo keep >"$tmp/apps/.wineo-app.theirs/sentinel"
raced collide before mktemp 1 --replace
if [[ $got -eq 130 && $(cat "$tmp/apps/.wineo-app.theirs/sentinel") == keep && $(says) == first ]]; then
    pass
else
    fail "a work folder that isn't ours: exit $got: $(ls -A "$tmp/apps")"
fi
fresh empty

# wineo starts its supervisor by running its own program again, so that has
# to work from inside a bundle. The CLI does it as the app does, without a
# window, so it stands in for wineo-gui.
cli=${CARGO_TARGET_DIR:-$root/target}/debug/wineo
if [[ -x $cli ]]; then
    build "an app around the CLI" --replace --binary "$cli" "$tmp/apps"
    mkdir -p "$tmp/home" "$tmp/portable/config/environments" "$tmp/portable/games"
    printf '#!/bin/sh\nexec sleep 60\n' >"$tmp/portable/games/sleeper.sh"
    chmod +x "$tmp/portable/games/sleeper.sh"
    cat >"$tmp/portable/config/environments/sleeper.toml" <<'TOML'
schema_version = 1
kind = "native"

[targets.game]
exe = "games/sleeper.sh"
default = true
TOML
    bundled() {
        env HOME="$tmp/home" WINEO_PORTABLE_DIR="$tmp/portable" WINEO_TEST_NO_KEYRING=1 \
            WINEO_TEST_CROSSOVER=/nonexistent "$app/Contents/MacOS/wineo-gui" "$@"
    }
    if bundled start sleeper >"$tmp/out" 2>&1 && [[ $(bundled status sleeper 2>&1) == *running* ]]; then
        pass
    else
        fail "a game doesn't start from a bundle: $(cat "$tmp/out")"
    fi
    # pgrep reads a pattern, and the path has a plus in it.
    # shellcheck disable=SC2001 # bash 3.2 can't put the match in a replacement
    pattern=$(sed 's/[][\\.*^$+?(){}|]/\\&/g' <<<"$app/Contents/MacOS/wineo-gui __supervise")
    if pgrep -f "$pattern" >/dev/null; then
        pass
    else
        fail "the supervisor isn't the bundle's own program"
    fi
    if bundled stop sleeper >"$tmp/out" 2>&1 && [[ $(bundled status sleeper 2>&1) != *running* ]]; then
        pass
    else
        fail "a game started from a bundle doesn't stop: $(cat "$tmp/out")"
    fi
elif [[ -n ${CI:-} ]]; then
    fail "no $cli, so starting a game from a bundle wasn't checked"
else
    echo "SKIPPED: no $cli, so starting a game from a bundle wasn't checked"
fi

finish
