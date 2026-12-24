#!/bin/bash
# Checks scripts/macos-app.sh in a temporary folder: the refusals, the app, each
# option, --replace, and that a failure or a Ctrl+C at any point leaves the old
# app alone. On macOS it wraps tiny C programs with Apple's tools; on Linux,
# shell scripts with stand-ins for those tools. Only macOS checks the real
# signatures and icon, and, with a debug build of the CLI in target/, starts a
# native game from inside a bundle. It never signs with an identity or opens an
# app, and writes nothing outside the temporary folder and cargo's target/.
#
# Usage: scripts/test-macos-app.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail
unset CDPATH

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
script=$script_dir/macos-app.sh
root=$(cd "$script_dir/.." && pwd)
system=$(uname -s)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml")

# Everything is under a name with a space and a plus, which every path in the
# script and in these checks has to survive.
# In two steps, since an old Bash takes cd "" as this folder, and the trap
# would then remove it.
top=$(mktemp -d) || exit 1
top=$(cd -- "$top" && pwd -P) || exit 1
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
printf '#include <stdio.h>\nint main(void) { puts(WORD); return 0; }\n' >"$tmp/hello.c"
# program_saying PATH WORD: an arm64 Mac program, or on Linux a script, that
# prints WORD whatever it's asked.
program_saying() {
    if [[ $system == Darwin ]]; then
        cc -arch arm64 -DWORD="\"$2\"" -o "$1" "$tmp/hello.c"
    else
        printf '#!/bin/sh\necho "%s"\n' "$2" >"$1"
        chmod +x "$1"
    fi
}
# The wineo beside every wineo-gui made here.
program_saying "$tmp/wineo" "wineo $version"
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
    # The rest needs Apple's tools, so it runs behind stand-ins that do only
    # what the checks look at. Their `file` takes any script for a Mac program.
    cat >"$tmp/bin/file" <<'STANDIN'
#!/bin/sh
for last; do :; done
if grep -q '^# intel' "$last"; then
    echo "Mach-O 64-bit executable x86_64"
else
    echo "Mach-O 64-bit executable arm64"
fi
STANDIN
    # GNU cp has no -X.
    # shellcheck disable=SC2016 # the stand-in expands them, not this script
    printf '#!/bin/bash\n[[ $1 != -X ]] || shift\nexec %q "$@"\n' "$(command -v cp)" >"$tmp/bin/cp"
    printf '#!/bin/sh\nexit 0\n' >"$tmp/bin/strip"
    cat >"$tmp/bin/cargo" <<'STANDIN'
#!/bin/bash
/bin/mkdir "${!#}"
STANDIN
    cat >"$tmp/bin/iconutil" <<'STANDIN'
#!/bin/bash
: >"$4"
STANDIN
    cat >"$tmp/bin/codesign" <<'STANDIN'
#!/bin/bash
[[ $1 != --verify && -d ${!#} ]] || exit 0
/bin/mkdir -p "${!#}/Contents/_CodeSignature"
: >"${!#}/Contents/_CodeSignature/CodeResources"
STANDIN
    cat >"$tmp/bin/plutil" <<'STANDIN'
#!/bin/bash
[[ $1 != -lint ]] || exit 0
# The path, not the name: the failure checks count calls to perl.
exec /usr/bin/perl -e '
    my ($key, $file) = @ARGV;
    open my $in, "<", $file or exit 1;
    local $/;
    <$in> =~ m{<key>\Q$key\E</key>\s*(?:<string>([^<]*)</string>|<(true|false)/>)} or exit 1;
    print $1 // $2, "\n";
' "$2" "${!#}"
STANDIN
    chmod +x "$tmp/bin"/*
    program=$tmp/script
    program_saying "$tmp/first" first
    program_saying "$tmp/second" second
    printf '#!/bin/sh\n# intel\necho "wineo %s"\n' "$version" >"$tmp/intel"
    chmod +x "$tmp/intel"
else
    program_saying "$tmp/first" first
    program_saying "$tmp/second" second
    cc -arch x86_64 -DWORD="\"wineo $version\"" -o "$tmp/intel" "$tmp/hello.c"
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
command_says() { "$app/Contents/MacOS/wineo" --version; }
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
if [[ -z $(find "$app" ! -perm -044) && -z $(find "$app" \( -type d -o -name wineo-gui -o -name wineo \) ! -perm -055) ]]; then
    pass
else
    fail "other users can't open the app"
fi
files=$(cd "$app" && find . -type f | LC_ALL=C sort | tr '\n' ' ')
want_files="./Contents/Info.plist ./Contents/MacOS/wineo ./Contents/MacOS/wineo-gui ./Contents/Resources/LICENSE \
./Contents/Resources/THIRD_PARTY.md ./Contents/Resources/wineo.icns ./Contents/_CodeSignature/CodeResources "
if [[ $files == "$want_files" ]]; then
    pass
else
    fail "the app holds: $files"
fi
if [[ $(command_says) == "wineo $version" ]]; then pass; else fail "the app holds another wineo"; fi
if cmp -s "$root/LICENSE" "$app/Contents/Resources/LICENSE" &&
    cmp -s "$root/crates/wineo-gui/THIRD_PARTY.md" "$app/Contents/Resources/THIRD_PARTY.md"; then
    pass
else
    fail "the license files aren't the repository's"
fi
for pair in CFBundleIdentifier=io.github.meandrousshark.wineo CFBundleName=wineo CFBundleExecutable=wineo-gui \
    "CFBundleShortVersionString=$version" "CFBundleVersion=$version" CFBundlePackageType=APPL \
    LSApplicationCategoryType=public.app-category.games LSMinimumSystemVersion=26.5 NSHighResolutionCapable=true; do
    if [[ $(plist "${pair%%=*}") == "${pair#*=}" ]]; then pass; else fail "${pair%%=*} isn't ${pair#*=}"; fi
done
if [[ $system == Darwin ]]; then
    if codesign --verify --deep --strict "$app" 2>/dev/null &&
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
fi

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
    raced "$race" after codesign 3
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

# The options, behind a codesign that only writes down what it's asked, so
# nothing is signed and no identity is ever looked for.
mkdir "$tmp/record"
cat >"$tmp/record/codesign" <<'STUB'
#!/bin/bash
printf '%s|' "$@" >>"$SIGNED"
echo >>"$SIGNED"
# What Info.plist held when the app was signed.
if [[ $1 != --verify && -d ${!#} ]]; then cp "${!#}/Contents/Info.plist" "$SIGNED.plist"; fi
[[ $(wc -l <"$SIGNED") -ne ${SIGN_FAIL:-0} ]]
STUB
cat >"$tmp/record/strip" <<'STUB'
#!/bin/bash
echo "$1" >>"$STRIPPED"
exec "$REAL_STRIP" "$@"
STUB
chmod +x "$tmp/record"/*
real_strip=$(command -v strip)
# recorded ARG...: replaces the app behind those; exit status in got.
recorded() {
    : >"$tmp/signed"
    : >"$tmp/stripped"
    rm -f "$tmp/signed.plist"
    got=0
    SIGNED=$tmp/signed STRIPPED=$tmp/stripped REAL_STRIP=$real_strip PATH=$tmp/record:$PATH \
        "$script" --replace --binary "$tmp/first" "$@" "$tmp/apps" >"$tmp/out" 2>"$tmp/err" || got=$?
}
# in_app FILE: its lines, with the app being made written as APP.
in_app() { sed 's,[^|]*/\.wineo-app\.[^/|]*/wineo\.app,APP,g' "$1"; }
# signs LABEL OPTIONS ARG...: ARG makes exactly these calls, with OPTIONS on
# the command, then on the app.
signs() {
    local label=$1 options=$2 want
    shift 2
    recorded "$@"
    want="$options--identifier|io.github.meandrousshark.wineo.cli|APP/Contents/MacOS/wineo|
${options}APP|
--verify|--deep|--strict|APP|"
    if [[ $got -eq 0 && $(in_app "$tmp/signed") == "$want" ]]; then
        pass
    else
        fail "$label: exit $got, signed with: $(in_app "$tmp/signed") $(cat "$tmp/err")"
    fi
}
identity='Not A Real Identity (TEST)'
signs "ad hoc" "--force|-s|-|"
if [[ $(in_app "$tmp/stripped") == $'APP/Contents/MacOS/wineo-gui\nAPP/Contents/MacOS/wineo' ]]; then
    pass
else
    fail "stripped: $(cat "$tmp/stripped")"
fi
if ! grep -q Wineo "$app/Contents/Info.plist"; then pass; else fail "a stamp without --stamp"; fi
# With the icon given, cargo isn't run.
mkdir "$tmp/no-cargo" "$tmp/made.iconset"
printf '#!/bin/sh\ntouch %q\nexit 1\n' "$tmp/cargo-ran" >"$tmp/no-cargo/cargo"
chmod +x "$tmp/no-cargo/cargo"
given=$tmp/made.iconset
[[ $system != Darwin ]] || given=$tmp/icon.iconset
PATH=$tmp/no-cargo:$PATH recorded --iconset "$given"
if [[ $got -eq 0 && ! -e $tmp/cargo-ran && -e $app/Contents/Resources/wineo.icns && -d $given ]]; then
    pass
else
    fail "--iconset: exit $got: $(cat "$tmp/err")"
fi
signs "--hardened" "--force|-s|-|--options|runtime|" --hardened
signs "--sign" "--force|-s|$identity|--options|runtime|--timestamp|" --sign "$identity"

hash=0123456789abcdef0123456789abcdef01234567
for stamp_kind in release rehearsal dry-run; do
    recorded --stamp "$hash" "$stamp_kind"
    # As it was at signing, and as the app has it.
    for plist_file in "$tmp/signed.plist" "$app/Contents/Info.plist"; do
        if [[ $got -eq 0 && $(plutil -extract WineoCommit raw -o - "$plist_file") == "$hash" &&
            $(plutil -extract WineoBuild raw -o - "$plist_file") == "$stamp_kind" ]]; then
            pass
        else
            fail "--stamp $stamp_kind: exit $got, no stamp in $plist_file: $(cat "$tmp/err")"
        fi
    done
done

# A checkout made under a strict umask still gives an app everyone can read.
# Stand-ins only: the copy has no crates for the real renderer.
if [[ $system != Darwin ]]; then
    mkdir -p "$tmp/tree/scripts" "$tmp/tree/crates/wineo-gui"
    cp "$script" "$tmp/tree/scripts/"
    cp "$root/Cargo.toml" "$root/LICENSE" "$tmp/tree/"
    cp "$root/crates/wineo-gui/THIRD_PARTY.md" "$tmp/tree/crates/wineo-gui/"
    chmod 600 "$tmp/tree/LICENSE" "$tmp/tree/crates/wineo-gui/THIRD_PARTY.md"
    if "$tmp/tree/scripts/macos-app.sh" --replace --binary "$tmp/first" "$tmp/apps" >"$tmp/out" 2>"$tmp/err" &&
        [[ -z $(find "$app" ! -perm -044) ]]; then
        pass
    else
        fail "license files others can't read: $(cat "$tmp/err")"
    fi
fi

# A signing step that fails leaves the old app, whatever it's signed with.
build "an app to keep" --replace --binary "$tmp/second" "$tmp/apps"
before=$(contents)
for call in 1 2 3; do
    SIGN_FAIL=$call recorded --sign "$identity"
    if [[ $got -eq 1 && $(contents) == "$before" && $(ls -A "$tmp/apps") == wineo.app ]]; then
        pass
    else
        fail "--sign with codesign call $call failing: exit $got: $(cat "$tmp/err")"
    fi
done

# Each refusal leaves the app that's there.
# refused_keeping LABEL CODE TEXT ARG...
refused_keeping() {
    local label=$1 want=$2 text=$3
    shift 3
    refused "$label" "$want" "$text" --replace --binary "$tmp/first" "$@" "$tmp/apps"
    if [[ $(contents) != "$before" ]]; then fail "$label: the app changed"; fi
}
refused_keeping "--sign with --hardened" 2 "leave out --hardened" --sign "$identity" --hardened
refused_keeping "--hardened with --sign" 2 "leave out --hardened" --hardened --sign "$identity"
refused_keeping "--sign before an option" 2 "--sign needs an identity" --sign --hardened
refused_keeping "--sign with an empty identity" 2 "--sign needs an identity" --sign ''
refused "--sign without an identity" 2 "--sign needs an identity" "$tmp/apps" --sign

refused "--stamp alone" 2 "needs a commit and a kind" "$tmp/apps" --stamp
refused "--stamp without a kind" 2 "needs a commit and a kind" "$tmp/apps" --stamp "$hash"
for bad in '' 0123abc "${hash}0" "${hash%?}" "${hash%?}G" "${hash%?}A" "${hash%??????}</dict"; do
    refused_keeping "a commit of '$bad'" 2 "needs a full commit hash" --stamp "$bad" release
done
for bad in '' nightly Release 'release</string>'; do
    refused_keeping "a kind of '$bad'" 2 "release, rehearsal, or dry-run" --stamp "$hash" "$bad"
done

refused "--cli without a path" 2 "--cli needs a path" "$tmp/apps" --cli
refused "--cli with an empty path" 2 "--cli needs a path" "$tmp/apps" --cli ''
refused "--iconset without a folder" 2 "--iconset needs a folder" "$tmp/apps" --iconset
refused_keeping "a missing icon" 1 "no icon at $tmp/none" --iconset "$tmp/none"
refused_keeping "a missing command" 1 "no wineo at $tmp/none; build it with: cargo build --release -p wineo-cli" \
    --cli "$tmp/none"
refused_keeping "an Intel command" 1 "$tmp/intel isn't an arm64 Mac program" --cli "$tmp/intel"
mkdir "$tmp/alone"
cp "$tmp/first" "$tmp/alone/wineo-gui"
refused "no wineo beside wineo-gui" 1 "no wineo at $tmp/alone/wineo;" --replace --binary "$tmp/alone/wineo-gui" "$tmp/apps"
for says_this in "wineo 0.0.1" "wineo ${version}0" "wineo $version.1" "wine $version" "wineo 0.0.1+$version"; do
    program_saying "$tmp/wrong" "$says_this"
    refused_keeping "a command saying '$says_this'" 1 "$tmp/wrong isn't wineo $version (it says $says_this)" --cli "$tmp/wrong"
done
if [[ $system == Darwin ]]; then
    printf 'int main(void) { return 1; }\n' >"$tmp/broken.c"
    cc -arch arm64 -o "$tmp/broken" "$tmp/broken.c"
else
    printf '#!/bin/sh\nexit 1\n' >"$tmp/broken"
    chmod +x "$tmp/broken"
fi
refused_keeping "a command that fails" 1 "$tmp/broken --version failed" --cli "$tmp/broken"

# A commit after the version still counts as that version, and --cli is the
# command that goes in, with no wineo beside wineo-gui needed.
mkdir "$tmp/else where"
program_saying "$tmp/else where/other" "wineo $version+3.g0123abc.dirty"
build "--cli" --replace --binary "$tmp/alone/wineo-gui" --cli "$tmp/else where/other" "$tmp/apps"
if [[ $(command_says) == "wineo $version+3.g0123abc.dirty" && $(says) == first ]]; then
    pass
else
    fail "--cli put in another command"
fi
# A bare name is the file here, never one on PATH.
mkdir "$tmp/decoy"
program_saying "$tmp/decoy/wineo" "wineo 0.0.1"
program_saying "$tmp/decoy/other" "wineo 0.0.1"
# bare LABEL FOLDER ARG...: from FOLDER, with other programs of those names on
# PATH.
bare() {
    local label=$1 folder=$2
    shift 2
    if (cd "$folder" && PATH=$tmp/decoy:$PATH "$script" --replace "$@" "$tmp/apps") >"$tmp/out" 2>"$tmp/err"; then
        pass
    else
        fail "$label: $(cat "$tmp/err")"
    fi
}
bare "a bare --binary" "$tmp" --binary first
bare "a bare --cli" "$tmp/else where" --binary "$tmp/first" --cli other

# signed_as PATH IDENTIFIER FLAGS
signed_as() {
    local info
    info=$(codesign -dv "$1" 2>&1)
    [[ $info == *$'\n'"Identifier=$2"$'\n'* && $info == *"($3)"* ]]
}
# signatures FLAGS: what codesign says about the app and the command.
signatures() {
    if codesign --verify --deep --strict "$app" 2>/dev/null &&
        signed_as "$app" io.github.meandrousshark.wineo "$1" &&
        signed_as "$app/Contents/MacOS/wineo" io.github.meandrousshark.wineo.cli "$1" &&
        [[ $(says) == first && $(command_says) == "wineo $version" ]]; then
        pass
    else
        fail "not signed $1, or a program doesn't run"
    fi
}
if [[ $system == Darwin ]]; then
    build "a real hardened app" --replace --binary "$tmp/first" --hardened "$tmp/apps"
    signatures adhoc,runtime
    build "a real ad hoc app" --replace --binary "$tmp/first" "$tmp/apps"
    signatures adhoc
fi

# Linux has no bundle to start a game from.
if [[ $system != Darwin ]]; then finish; fi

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
