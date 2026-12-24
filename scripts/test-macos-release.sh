#!/bin/bash
# Checks scripts/macos-release.sh and scripts/check-macos-dmg.sh in a temporary
# folder: which commits are refused, what the build sees, each check on the
# programs and on the finished image, notarizing, and that a failure or a
# Ctrl+C at any point leaves nothing behind.
#
# Everything runs in a small repository of its own, with stand-ins for cargo,
# Apple's tools, and GitHub, on Linux and macOS alike. macOS also does dry runs
# with the real codesign, otool, ditto, and hdiutil, on tiny C programs. It
# never uses a signing identity or Keychain, and never contacts Apple.
#
# Usage: scripts/test-macos-release.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail
unset CDPATH

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
system=$(uname -s)

# In two steps, since Bash 3.2 takes cd "" as this folder, and the trap would
# remove it.
top=$(mktemp -d) || exit 1
top=$(cd -- "$top" && pwd -P) || exit 1
trap 'rm -rf "$top"' EXIT
# A space, which every path has to survive.
tmp="$top/a b"
state=$tmp/state
bin=$tmp/toolchain/bin
fakes=$tmp/fakes
repo=$tmp/repo
out=$repo/target/macos-release
shared=$tmp/shared
mkdir -p "$state/programs" "$bin" "$fakes" "$shared" "$tmp/aside" "$tmp/path" "$tmp/home" "$tmp/tmp" \
    "$repo/scripts" "$repo/crates/wineo-gui"

failures=0
cases=0
pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}
# ok LABEL COMMAND...: a case that passes when COMMAND does.
ok() {
    local label=$1
    shift
    if "$@"; then pass; else fail "$label"; fi
}

for variable in "${!GIT_@}"; do unset "$variable"; done
unset WINEO_MAC_IDENTITY WINEO_MAC_NOTARY_PROFILE
export HOME=$tmp/home TMPDIR=$tmp/tmp
git config --global user.name Tester
git config --global user.email tester@example.invalid
git config --global init.defaultBranch main

# The repository: the real scripts, with a team, a build folder, and a
# GitHub of the tests' own. The scripts have no option for any.
version=9.8.7
team=TESTTEAM01
identity="Developer ID Application: Not Real ($team)"
cp "$script_dir/macos-app.sh" "$script_dir/check-macos-dmg.sh" "$repo/scripts/"
github="file://$tmp/github.git"
sed -e "s|^shared=/Users/Shared\$|shared='$shared'|" -e "s|^github=https://.*|github='$github'|" \
    "$script_dir/macos-release.sh" >"$repo/scripts/macos-release.sh"
sed "s|^mac_team_id=.*|mac_team_id=$team|" "$script_dir/macos-team.sh" >"$repo/scripts/macos-team.sh"
chmod +x "$repo/scripts"/*.sh
grep -qxF "shared='$shared'" "$repo/scripts/macos-release.sh"
grep -qxF "github='$github'" "$repo/scripts/macos-release.sh"
grep -qxF "mac_team_id=$team" "$repo/scripts/macos-team.sh"
printf '[workspace.package]\nversion = "%s"\n' "$version" >"$repo/Cargo.toml"
echo license >"$repo/LICENSE"
echo notices >"$repo/crates/wineo-gui/THIRD_PARTY.md"
echo target/ >"$repo/.gitignore"
git init -q "$repo"
in_repo() { git -C "$repo" "$@"; }
in_repo add .
in_repo commit -q -m first
git init -q --bare "$tmp/github.git"
# Settings that would send a request for GitHub to another repository, which
# has whatever tag a release needs.
git init -q --bare "$tmp/decoy.git"
for scope in --global --local; do
    in_repo config "$scope" "url.file://$tmp/decoy.git.insteadOf" "$github"
done

minimum() { sed -n 's/^minimum_macos=//p' "$script_dir/$1"; }
ok "the two scripts disagree on the oldest macOS" test "$(minimum macos-app.sh)" = "$(minimum macos-release.sh)"

# The stand-ins. Each reads and writes files in $state, since the build drops
# the environment. A program is a shell script, a disk image is a tar, and a
# signature is a last line saying SIGNED|IDENTIFIER|TEAM|FLAGS|TIMESTAMP|ENTITLEMENTS.
fake() {
    {
        echo '#!/bin/bash'
        printf 'state=%q\n' "$state"
        cat
    } >"$fakes/$1"
    chmod +x "$fakes/$1"
}
fake uname <<'STANDIN'
[[ $1 != -m ]] || { echo arm64; exit; }
echo Darwin
STANDIN
fake sleep <<<'exit 0'
fake strip <<<'exit 0'
fake file <<'STANDIN'
if grep -qa '^# universal' "${!#}"; then
    echo "Mach-O universal binary with 2 architectures: [x86_64:Mach-O 64-bit executable x86_64] [arm64]"
elif grep -qa '^# intel' "${!#}"; then
    echo "Mach-O 64-bit executable x86_64"
else
    echo "Mach-O 64-bit executable arm64"
fi
STANDIN
# What the build is given, since macOS drops DYLD variables on the way to a
# stand-in, which is a script.
fake env <<'STANDIN'
printf '%s|' "$@" >>"$state/env"
echo >>"$state/env"
exec /usr/bin/env "$@"
STANDIN
fake git <<'STANDIN'
echo "${GIT_NO_REPLACE_OBJECTS:-unset} $*" >>"$state/git"
case " $* " in
    *" worktree remove "* | *" worktree prune "*) [[ ! -e $state/worktree-stuck ]] || exit 1 ;;
esac
exec /usr/bin/git "$@"
STANDIN
fake cp <<'STANDIN'
[[ $1 != -X ]] || shift
exec /bin/cp "$@"
STANDIN
fake caffeinate <<'STANDIN'
[[ ! -e $state/no-caffeinate ]] || exit 1
echo "$$" >"$state/awake.pid"
echo "$PPID $*" >"$state/awake"
for ((n = 0; n < 600; n++)); do
    kill -0 "$PPID" 2>/dev/null || exit 0
    /bin/sleep 0.1
done
STANDIN
fake cargo <<'STANDIN'
if [[ $1 == run ]]; then
    echo "$HOME $*" >>"$state/icon"
    exec /bin/mkdir "${!#}"
fi
kill -0 "$(cat "$state/awake.pid" 2>/dev/null)" 2>/dev/null && touch "$state/build.awake"
/usr/bin/env >"$state/build.env"
pwd >"$state/build.pwd"
echo "$*" >"$state/build.args"
/usr/bin/git rev-parse HEAD >"$state/build.commit"
ls -ld "${CARGO_TARGET_DIR%/*}" >"$state/build.mode"
[[ ! -e $state/build-says ]] || cat "$state/build-says" >&2
[[ ! -e $state/on-build ]] || . "$state/on-build"
/bin/mkdir -p "$CARGO_TARGET_DIR/release"
/bin/cp "$state/programs/wineo" "$state/programs/wineo-gui" "$CARGO_TARGET_DIR/release/"
STANDIN
fake iconutil <<'STANDIN'
echo icon >"$4"
STANDIN
fake plutil <<'STANDIN'
[[ $1 != -lint ]] || exit 0
exec /usr/bin/perl -e '
    my ($key, $file) = @ARGV;
    open my $in, "<", $file or exit 1;
    local $/;
    <$in> =~ m{<key>\Q$key\E</key>\s*<string>([^<]*)</string>} or exit 1;
    print "$1\n";
' "$2" "${!#}"
STANDIN
fake otool <<'STANDIN'
if [[ $1 == -L ]]; then
    printf '%s:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n' "$2"
    printf '\t/System/Library/Frameworks/AppKit.framework/Versions/C/AppKit (compatibility version 45.0.0)\n'
    /usr/bin/perl -ne 'print "\t$1 (compatibility version 1.0.0)\n" if /^# links (.*)/' "$2"
    exit
fi
minos=$(sed -n 's/^# minos //p' "$2")
printf 'Load command 9\n      cmd LC_BUILD_VERSION\n  cmdsize 32\n platform 1\n    minos %s\n      sdk 99.0\n' "${minos:-26.5}"
printf 'Load command 10\n      cmd LC_SOURCE_VERSION\n  version 99.0\n'
if grep -q '^# rpath' "$2"; then printf 'Load command 11\n          cmd LC_RPATH\n      cmdsize 32\n'; fi
STANDIN
fake codesign <<'STANDIN'
target=${!#}
file=$target
[[ ! -d $target ]] || file=$target/Contents/MacOS/wineo-gui
# The programs in an image have signatures of their own.
records='^SIGNED|'
[[ $target != *.dmg ]] || records='^SIGNED|wineo-'
record=$(grep -a "$records" "$file" | tail -n 1)
if [[ $1 == --force ]]; then
    printf '%s|' "$@" >>"$state/signed"
    echo >>"$state/signed"
    who='' flags='' stamp='' name=${target##*/}
    [[ $target != *.dmg ]] || name=wineo-image
    if [[ -d $target ]]; then
        name=$(plutil -extract CFBundleIdentifier raw -o - "$target/Contents/Info.plist")
        /bin/mkdir -p "$target/Contents/_CodeSignature"
        echo seal >"$target/Contents/_CodeSignature/CodeResources"
    fi
    while [[ $# -gt 1 ]]; do
        case $1 in
            -s) who=$2 ;;
            --identifier) name=$2 ;;
            --options) flags=$2 ;;
            --timestamp) stamp=stamped ;;
        esac
        shift
    done
    team=''
    if [[ $who == - ]]; then
        flags=adhoc${flags:+,$flags}
    else
        team=${who##*(}
        team=${team%)}
    fi
    printf '\nSIGNED|%s|%s|%s|%s|\n' "$name" "$team" "$flags" "$stamp" >>"$file"
    exit
fi
[[ -n $record ]] || { echo "$target: code object is not signed at all" >&2; exit 1; }
IFS='|' read -r _ name team flags stamp entitlements <<<"$record"
case $1 in
    --verify)
        while [[ $# -gt 1 ]]; do
            if [[ $1 == -R ]]; then
                [[ $2 == =* ]] || exit 2
                pattern='identifier "([^"]*)"'
                if [[ $2 =~ $pattern && ${BASH_REMATCH[1]} != "$name" ]]; then echo "requirement: identifier" >&2; exit 3; fi
                pattern='subject.OU\] = "([^"]*)"'
                if [[ $2 =~ $pattern && ${BASH_REMATCH[1]} != "$team" ]]; then echo "requirement: team" >&2; exit 3; fi
            fi
            shift
        done
        ;;
    -dvv)
        {
            echo "Executable=$file"
            echo "Identifier=$name"
            echo "CodeDirectory v=20500 size=9 flags=0x10000(${flags:-none}) hashes=9+7 location=embedded"
            if [[ -n $stamp ]]; then echo "Timestamp=1 Jan 2027 at 00:00:00"; else echo "Signed Time=1 Jan 2027"; fi
        } >&2
        ;;
    -d) printf '%s' "$entitlements" ;;
esac
STANDIN
fake ditto <<'STANDIN'
if [[ $1 == -c ]]; then
    [[ $* == "-c -k --keepParent "* ]] || exit 1
    exec tar -cf "$5" -C "${4%/*}" "${4##*/}"
fi
echo "$*" >"$state/ditto"
while [[ $1 == --* ]]; do shift; done
exec /bin/cp -R "$1" "$2"
STANDIN
fake xattr <<'STANDIN'
[[ ! -e $state/xattrs ]] || cat "$state/xattrs"
STANDIN
fake hdiutil <<'STANDIN'
echo "$*" >>"$state/hdiutil"
target=${!#}
case $1 in
    create)
        while [[ $1 != -srcfolder ]]; do shift; done
        exec tar -cf "$target" -C "$2" .
        ;;
    attach)
        [[ ! -e $state/attach-fails ]] || { echo "attach failed" >&2; exit 1; }
        [[ $* == *" -readonly "* && $* == *" -nobrowse "* ]] || exit 1
        while [[ $1 != -mountpoint ]]; do shift; done
        echo "$2" >"$state/mounted"
        # As the terminal does it, while the image is being mounted.
        [[ ! -e $state/attach-interrupted ]] || kill -INT 0
        tar -xf "$target" -C "$2"
        ;;
    detach)
        if [[ -e $state/busy && $2 != -force ]]; then echo busy >&2; exit 16; fi
        [[ $(cat "$state/mounted") == "$target" ]] || exit 1
        # The mount folder is left empty, as it is under a real volume.
        aside=$(/usr/bin/mktemp -d "$state/detached.XXXXXX") && mv "$target" "$aside/" && /bin/mkdir "$target" &&
            rm "$state/mounted"
        ;;
esac
STANDIN
fake xcrun <<'STANDIN'
echo "$*" >>"$state/apple"
target=${!#}
id=01234567-89ab-cdef-0123-456789abcdef
case "$1 $2" in
    "--find "*) [[ ! -e $state/no-$2 ]] ;;
    "notarytool history") [[ ! -e $state/no-profile ]] || { echo "no such profile" >&2; exit 1; } ;;
    "notarytool submit") printf '{"id":"%s","message":"Successfully uploaded file","path":"x"}\n' "$id" ;;
    "notarytool wait")
        [[ $3 == "$id" ]] || exit 1
        # One answer a line, then only Accepted.
        answer=$(sed -n 1p "$state/answers" 2>/dev/null)
        [[ -z $answer ]] || { sed 1d "$state/answers" >"$state/rest"; mv "$state/rest" "$state/answers"; }
        case ${answer:-Accepted} in
            drop) echo "The network connection was lost." >&2; exit 1 ;;
            always-drop) echo always-drop >>"$state/answers"; exit 1 ;;
            *) printf '{\n  "message": "Processing complete",\n  "id": "%s",\n  "status": "%s"\n}\n' "$id" "${answer:-Accepted}" ;;
        esac
        ;;
    "notarytool log") echo '{"issues": "the binary is not signed"}' ;;
    "stapler staple")
        if [[ -s $state/staple-fails ]]; then
            sed 1d "$state/staple-fails" >"$state/rest"
            mv "$state/rest" "$state/staple-fails"
            exit 65
        fi
        if [[ -d $target ]]; then echo ticket >"$target/Contents/CodeResources"; else echo TICKET >>"$target"; fi
        ;;
    "stapler validate")
        if [[ -d $target ]]; then [[ -e $target/Contents/CodeResources ]]; else grep -qa '^TICKET$' "$target"; fi
        ;;
    *) exit 1 ;;
esac
STANDIN
fake spctl <<'STANDIN'
echo "$*" >>"$state/spctl"
case $* in
    "--assess -vv --type open --context context:primary-signature "*) which=image ;;
    "--assess -vv --type execute "*) which=app ;;
    *) exit 2 ;;
esac
if [[ -e $state/$which-refused ]]; then echo "rejected" >&2; exit 3; fi
echo "${!#}: accepted" >&2
if [[ -e $state/$which-not-assessed ]]; then echo "override=security disabled" >&2; else echo "source=Notarized Developer ID" >&2; fi
STANDIN

# Every tool goes through a wrapper that counts its calls and, at the one
# named in $state/stop, fails, or runs the tool and then sends Ctrl+C to the
# whole process group, as a terminal does. Not grep, whose failure means it
# found nothing.
tools=(uname sleep strip file cp cargo iconutil plutil otool codesign ditto xattr hdiutil xcrun spctl
    git perl mktemp mkdir chmod ln awk id)
for tool in "${tools[@]}"; do
    real=$fakes/$tool
    [[ -e $real ]] || real=$(command -v "$tool")
    {
        echo '#!/bin/bash'
        printf 'tool=%q real=%q state=%q\n' "$tool" "$real" "$state"
        cat <<'WRAPPER'
if [[ ! -e $state/stop ]]; then exec "$real" "$@"; fi
n=0
if [[ -e $state/calls.$tool ]]; then read -r n <"$state/calls.$tool"; fi
echo $((n + 1)) >"$state/calls.$tool"
read -r how stop_tool at <"$state/stop"
if [[ $stop_tool != "$tool" || $at -ne $((n + 1)) ]]; then exec "$real" "$@"; fi
echo "$tool $*" >"$state/stopped"
if [[ $how == fail ]]; then
    echo "$tool: made to fail" >&2
    exit 1
fi
trap '' INT
"$real" "$@"
got=$?
kill -INT 0
exit "$got"
WRAPPER
    } >"$bin/$tool"
    chmod +x "$bin/$tool"
done
cp "$fakes/caffeinate" "$fakes/env" "$bin/"
printf '#!/bin/sh\nexit 1\n' >"$bin/rustc"
# shellcheck disable=SC2016 # the stand-in expands it
printf '#!/bin/bash\n[[ $* == "which rustc" ]] && echo %q\n' "$bin/rustc" >"$tmp/path/rustup"
chmod +x "$bin/rustc" "$tmp/path/rustup"
system_path=$PATH
fake_path=$tmp/path:$bin:$system_path

# program NAME [LINE]: the wineo or wineo-gui the build makes, with LINE in it.
program() {
    printf '#!/bin/sh\necho "wineo %s"\nexit 0\n%s\n' "$version" "${2:-}" >"$state/programs/$1"
    chmod +x "$state/programs/$1"
}
# reset: no output, good programs, and Apple saying yes.
reset() {
    rm -rf "$out"
    find "$state" -mindepth 1 -delete
    mkdir "$state/programs"
    program wineo
    program wineo-gui
}
# fresh FOLDER: puts an empty one in its place.
fresh() {
    mv "$1" "$(mktemp -d "$tmp/aside/XXXXXX")/"
    mkdir "$1"
}

# release ARG...: the script, in a process group of its own; exit status in got.
# A caller running this in the background would have it ignore Ctrl+C.
sign_as=$identity
release() {
    got=0
    WINEO_MAC_IDENTITY=$sign_as PATH=$fake_path RUSTFLAGS=--not-for-the-build CALLER_SECRET=1 \
        /usr/bin/perl -e 'setpgrp(0, 0); $SIG{INT} = "DEFAULT"; exec { $ARGV[0] } @ARGV' \
        "$repo/scripts/macos-release.sh" "$@" >"$tmp/out" 2>"$tmp/err" </dev/null || got=$?
}
# clean_after: nothing is mounted or running, and no work folder, worktree, or
# half file is left.
clean_after() {
    ! kill -0 "$(cat "$state/awake.pid" 2>/dev/null)" 2>/dev/null || return 1
    [[ ! -e $state/mounted && -z $(ls -A "$shared") && -z $(find "$tmp/tmp" -name 'wineo-*') &&
        $(in_repo worktree list | wc -l) -eq 1 && -z $(find "$out" -name '.wineo-release.*' 2>/dev/null) ]]
}
# refused LABEL CODE TEXT ARG...: exits with CODE, says TEXT, writes no file,
# and leaves nothing.
refused() {
    local label=$1 want=$2 text=$3
    shift 3
    release "$@"
    if [[ $got -eq $want ]] && grep -qF -- "$text" "$tmp/err" && clean_after && [[ -z $(ls -A "$out" 2>/dev/null) ]]; then
        pass
    else
        fail "$label: exit $got, wanted $want and \"$text\", got: $(cat "$tmp/err")"
    fi
}
# made LABEL NAME ARG...: writes only NAME, and leaves nothing else.
made() {
    local label=$1 name=$2
    shift 2
    release "$@"
    if [[ $got -eq 0 && $(ls -A "$out") == "$name" ]] && clean_after; then
        pass
    else
        fail "$label: exit $got, wrote $(ls -A "$out" 2>/dev/null): $(cat "$tmp/err")"
    fi
}
# never_built LABEL: the last run stopped before the build.
never_built() { ok "$1: it was built anyway" test ! -e "$state/build.env"; }

reset
refused "no argument" 2 "usage:"
refused "two arguments" 2 "usage:" --rehearse --dry-run
for bad in '' v9.8.7 9.8 9.8.7.6 09.8.7 9.8.7-rc1 --release; do refused "'$bad'" 2 "usage:" "$bad"; done

# Which commits are released. Each stops before the build.
in_repo tag -a -m x "v$version"
in_repo push -q "$tmp/decoy.git" main "v$version"
refused "a tag only where git's settings point" 1 "GitHub has no tag v$version" "$version"
in_repo tag -d "v$version" >/dev/null
refused "no tag anywhere" 1 "GitHub has no tag v$version" "$version"
in_repo push -q "$tmp/github.git" main
in_repo tag -a -m x "v$version"
refused "a tag only on Gitea" 1 "GitHub has no tag v$version" "$version"
in_repo push -q "$tmp/github.git" "v$version"
in_repo tag -d "v$version" >/dev/null
refused "a tag only on GitHub" 1 "no local tag v$version" "$version"
in_repo tag -a -m "another" "v$version"
refused "a tag that isn't GitHub's, on the same commit" 1 "but the local one is" "$version"
in_repo tag -f "v$version" HEAD >/dev/null
in_repo push -q -f "$tmp/github.git" "v$version"
refused "a lightweight tag" 1 "isn't an annotated tag" "$version"
in_repo checkout -q -b side
in_repo commit -q --allow-empty -m side
in_repo tag -f -a -m x "v$version" >/dev/null
in_repo push -q -f "$tmp/github.git" "v$version"
refused "a tag that isn't on GitHub's main" 1 "isn't on GitHub's main" "$version"
never_built "a refused tag"
in_repo checkout -q main
in_repo tag -f -a -m x "v$version" >/dev/null
in_repo push -q -f "$tmp/github.git" "v$version"
tagged=$(in_repo rev-parse HEAD)
# HEAD moves on, so building it in place of the tag would show.
in_repo commit -q --allow-empty -m second
head=$(in_repo rev-parse HEAD)

release_name=wineo-$version-arm64-macos.dmg
rehearsal_name=wineo-rehearsal-${head:0:8}-arm64-macos.dmg
dry_name=wineo-dry-run-arm64-macos.dmg

# What's needed first.
sign_as=''
refused "no identity" 1 "set WINEO_MAC_IDENTITY" --rehearse
sign_as=-
refused "an ad hoc release" 1 "set WINEO_MAC_IDENTITY" "$version"
sign_as="Developer ID Application: Someone Else (OTHERTEAM1)"
refused "another team's identity" 1 "isn't a Developer ID Application identity of team $team" --rehearse
never_built "another team's identity"
sign_as=$identity
touch "$state/no-profile"
refused "a notary profile that doesn't work" 1 "no such profile" --rehearse
never_built "a bad profile"
rm "$state/no-profile"
touch "$state/no-stapler"
refused "no stapler" 1 "stapler is missing" --rehearse
rm "$state/no-stapler"
mkdir "$shared/.cargo"
release --dry-run
ok "cargo settings above the build: $(cat "$tmp/err")" grep -q "would change the build" "$tmp/err"
rmdir "$shared/.cargo"
# Folders further up, as /Users is above /Users/Shared.
for folder in "$tmp" "$top"; do
    mkdir "$folder/.cargo"
    refused "cargo settings in $folder" 1 "$folder/.cargo would change the build" --dry-run
    never_built "cargo settings in $folder"
    rmdir "$folder/.cargo"
done
mkdir -p "$tmp/toolchain/lib/rustlib/src/rust"
refused "a toolchain with rust-src" 1 "rustup component remove rust-src" --dry-run
rmdir "$tmp/toolchain/lib/rustlib/src/rust"

# The placeholder that ships until the maintainer gives the team ID.
in_repo checkout -q -b no-team
sed "s|^mac_team_id=.*|mac_team_id=NOT-SET-YET|" "$script_dir/macos-team.sh" >"$repo/scripts/macos-team.sh"
in_repo commit -q -a -m "No team"
refused "a rehearsal without a team ID" 1 "team ID isn't set yet" --rehearse
never_built "no team ID"
made "a dry run without a team ID" "$dry_name" --dry-run
in_repo checkout -q main
# Nothing in the environment stands in for it.
got=0
# shellcheck disable=SC2016 # the inner bash expands them
mac_team_id=OTHERTEAM1 MAC_TEAM_ID=OTHERTEAM1 WINEO_MAC_TEAM_ID=OTHERTEAM1 bash -c \
    '. "$1" && [[ $mac_team_id == "$2" && $mac_requirement == *"\"$2\"" ]]' _ "$repo/scripts/macos-team.sh" "$team" || got=$?
ok "the environment changed the team" test "$got" -eq 0

# A release.
reset
made "a release" "$release_name" "$version"
if [[ $got -ne 0 ]]; then
    echo "$((cases - failures)) of $cases cases behaved correctly, and the rest need a release" >&2
    exit 1
fi
ok "the release wasn't built from the tag" test "$(cat "$state/build.commit")" = "$tagged"
ok "the build isn't release and locked: $(cat "$state/build.args")" \
    test "$(cat "$state/build.args")" = "build --release --locked -p wineo-cli -p wineo-gui"
names=$(sed 's/=.*//' "$state/build.env" | grep -vxE '_|PWD|SHLVL|OLDPWD' | LC_ALL=C sort | tr '\n' ' ')
ok "the build got other variables: $names" \
    test "${names/DYLD_FALLBACK_LIBRARY_PATH /}" = "CARGO_HOME CARGO_TARGET_DIR HOME LC_ALL MACOSX_DEPLOYMENT_TARGET PATH TMPDIR "
ok "the build's PATH" grep -qxF "PATH=$bin:/usr/bin:/bin:/usr/sbin:/sbin" "$state/build.env"
ok "the build's oldest macOS" grep -qxF MACOSX_DEPLOYMENT_TARGET=26.5 "$state/build.env"
ok "the build knows the home folder" test -z "$(grep -F "$HOME" "$state/build.env")"
libraries="|DYLD_FALLBACK_LIBRARY_PATH=$tmp/toolchain/lib|"
ok "rustc's tools can't find their libraries: $(cat "$state/env")" \
    test "$(grep '|cargo|' "$state/env" | grep -cF "$libraries")" = 2
icon=$(sed "s|$shared/wineo-release\.[^/]*|WORK|g" "$state/icon")
ok "the icon was rendered by: $icon" test "$icon" = \
    "WORK/home run --release --locked -p wineo-gui --example app_icon -- WORK/wineo.iconset"
ok "git with replacement objects: $(grep -v '^1 ' "$state/git")" test -z "$(grep -v '^1 ' "$state/git")"
for variable in CARGO_HOME CARGO_TARGET_DIR HOME TMPDIR; do
    ok "$variable is outside the private folder" grep -qF "$variable=$shared/wineo-release." "$state/build.env"
done
ok "the source is outside the private folder" grep -qF "$shared/wineo-release." "$state/build.pwd"
ok "the private folder's mode: $(cat "$state/build.mode")" grep -q '^drwx------' "$state/build.mode"
ok "the file can't be read by others" test -n "$(find "$out/$release_name" -perm 644)"
signs="--force|-s|$identity|"
want="${signs}--timestamp|WORK/probe|
${signs}--options|runtime|--timestamp|--identifier|io.github.meandrousshark.wineo.cli|APP/Contents/MacOS/wineo|
${signs}--options|runtime|--timestamp|APP|
${signs}--timestamp|WORK/finished/$release_name|"
signed=$(sed -e "s|$shared/wineo-release\.[^/]*/app/\.wineo-app\.[^/]*/wineo\.app|APP|" -e "s|$shared/wineo-release\.[^/]*|WORK|" "$state/signed")
ok "signed with: $signed" test "$signed" = "$want"
want="notarytool history --keychain-profile wineo
notarytool submit WORK/wineo.app.zip --keychain-profile wineo --output-format json
notarytool wait 01234567-89ab-cdef-0123-456789abcdef --keychain-profile wineo --output-format json
stapler staple WORK/app/wineo.app
notarytool submit WORK/finished/$release_name --keychain-profile wineo --output-format json
notarytool wait 01234567-89ab-cdef-0123-456789abcdef --keychain-profile wineo --output-format json
stapler staple WORK/finished/$release_name
stapler validate WORK/finished/$release_name
stapler validate MOUNT/wineo.app"
apple=$(sed -e '/^--find/d' -e "s|$shared/wineo-release\.[^/]*|WORK|" -e "s|$tmp/tmp/wineo-check\.[^/]*|MOUNT|" "$state/apple")
ok "Apple was asked: $apple" test "$apple" = "$want"
ok "the submission ID isn't shown" grep -qF 01234567-89ab-cdef-0123-456789abcdef "$tmp/out"
ok "the app was copied with its attributes" grep -q -- "--norsrc --noextattr --noacl --noqtn" "$state/ditto"
ok "the volume's name" grep -q -- " -volname wineo " "$state/hdiutil"
ok "it doesn't say how to publish" grep -qF "attach-macos.sh $version $out/$release_name" "$tmp/out"
ok "git refs changed" test "$(in_repo for-each-ref --format='%(refname)' | grep -cvE '^refs/(heads|tags)/')" = 0
cp "$out/$release_name" "$tmp/release.dmg"

ok "the Mac could sleep during the build" test -e "$state/build.awake"
awake=$(cat "$state/awake")
ok "kept awake with: $awake" test "$awake" = "${awake%% *} -i -w ${awake%% *}"
# A failing one, and none at all, which only Linux can show.
reset
touch "$state/no-caffeinate"
made "a dry run with a caffeinate that fails" "$dry_name" --dry-run
if [[ $system != Darwin ]]; then
    reset
    mv "$bin/caffeinate" "$tmp/aside/"
    made "a dry run without caffeinate" "$dry_name" --dry-run
    mv "$tmp/aside/caffeinate" "$bin/"
fi
reset
mkdir -p "$out"

echo mine >"$out/$release_name"
release "$version"
ok "a file already there: $(cat "$tmp/err")" grep -q "already exists, and is never replaced" "$tmp/err"
ok "a file already there was replaced" test "$got-$(cat "$out/$release_name")" = 1-mine
never_built "a file already there"
# It appears while the build runs.
reset
printf 'mkdir -p %q; echo late >%q\n' "$out" "$out/$release_name" >"$state/on-build"
release "$version"
ok "a late file was replaced" test "$got-$(cat "$out/$release_name")" = 1-late
ok "a late file left something" clean_after

# A folder by that name keeps what it had, and nothing goes in it.
reset
printf 'mkdir -p %q\n' "$out/$release_name" >"$state/on-build"
release "$version"
ok "a late folder: exit $got: $(cat "$tmp/err")" grep -q "already exists, and is never replaced" "$tmp/err"
ok "a late folder swallowed the file" test "$got-$(ls -A "$out/$release_name")" = 1-
ok "a late folder left something" clean_after

# The other modes.
reset
export WINEO_MAC_NOTARY_PROFILE=another
made "a rehearsal" "$rehearsal_name" --rehearse
unset WINEO_MAC_NOTARY_PROFILE
ok "a rehearsal builds HEAD" test "$(cat "$state/build.commit")" = "$head"
ok "the notary profile isn't the one named" test -z "$(grep notarytool "$state/apple" | grep -vE -- '--find|--keychain-profile another')"
ok "a rehearsal says how to publish" test -z "$(grep attach-macos "$tmp/out")"
cp "$out/$rehearsal_name" "$tmp/rehearsal.dmg"
reset
for change in LICENSE new-file; do
    echo changed >>"$repo/$change"
    refused "a rehearsal with a changed $change" 1 "uncommitted changes" --rehearse
    rm "$state/apple"
    sign_as=''
    made "a dry run with a changed $change" "$dry_name" --dry-run
    sign_as=$identity
    ok "a dry run spoke to Apple" test ! -e "$state/apple" -a ! -e "$state/spctl"
    in_repo checkout -q LICENSE
    rm -f "$repo/new-file"
    cp "$out/$dry_name" "$tmp/dry.dmg"
    reset
done

# The programs. A home path in either, a library from elsewhere, and so on.
for name in wineo wineo-gui; do
    for bad in "links /opt/homebrew/opt/xz/lib/liblzma.5.dylib|links a library other Macs don't have: /opt/homebrew" \
        "links @rpath/libthing.dylib|links a library other Macs don't have: @rpath" \
        "links /System/Volumes/Data/opt/x.dylib|links a library other Macs don't have: /System/Volumes" \
        "links /system/volumes/Data/x.dylib|links a library other Macs don't have" \
        "links /System/volumes/Data/x.dylib|links a library other Macs don't have: /System/volumes" \
        "links /System/./Volumes/x.dylib|links a library other Macs don't have: /System/./" \
        "links /usr/lib/../local/x.dylib|links a library other Macs don't have: /usr/lib/../" \
        "links /usr/local/lib/libz.dylib|links a library other Macs don't have: /usr/local" \
        "rpath|extra library search paths" "minos 26.6|needs macOS 26.6" "minos 26.5.1|needs macOS 26.5.1" \
        "minos 27.0|needs macOS 27.0" "$HOME/.cargo/registry|your home folder's path" \
        "/Users/$(id -un)/x|your home folder's path"; do
        reset
        program "$name" "# ${bad%%|*}"
        refused "$name with ${bad%%|*}" 1 "${bad#*|}" --dry-run
        ok "$name with ${bad%%|*} was put in an app" test ! -e "$state/signed"
    done
    for good in "minos 11.0" "minos 26.4.9" "links /usr/lib/swift/libswiftCore.dylib" \
        "links /System/iOSSupport/usr/lib/x.dylib"; do
        reset
        program "$name" "# $good"
        made "$name with $good" "$dry_name" --dry-run
    done
done
reset
printf '#!/bin/sh\necho "wineo %s+1.g0123abcd"\n' "$version" >"$state/programs/wineo"
refused "a release that says another version" 1 "not wineo $version" "$version"
made "a rehearsal of a commit after the tag" "$rehearsal_name" --rehearse
reset
printf '#!/bin/sh\necho "wineo 1.2.3"\n' >"$state/programs/wineo"
refused "a command of another version" 1 "isn't wineo $version" --dry-run
# In the app, but in neither program.
reset
echo "$HOME" >"$repo/LICENSE"
in_repo checkout -q -b named
in_repo commit -q -a -m named
refused "a home path elsewhere in the app" 1 "your home folder's path is in" --dry-run
in_repo checkout -q main

# A build that only warns.
reset
# shellcheck disable=SC2016 # as rustc writes it
echo 'warning: stripping debug info with `rust-objcopy` failed: signal: 6 (SIGABRT)' >"$state/build-says"
refused "a program that wasn't stripped" 1 "couldn't strip" --dry-run
ok "the warning isn't shown" grep -q rust-objcopy "$tmp/out"
reset
echo exit 7 >"$state/on-build"
refused "a build that fails" 1 "the build failed" --dry-run

# Notarizing.
reset
printf 'drop\ndrop\nIn Progress\n' >"$state/answers"
made "a dropped wait" "$rehearsal_name" --rehearse
ok "a dropped wait sent the file again" test "$(grep -c "notarytool submit" "$state/apple")" = 2
for answer in Invalid Rejected Something; do
    for before in '' $'Accepted\n'; do
        reset
        echo "$before$answer" >"$state/answers"
        refused "Apple saying $answer" 1 "didn't accept" --rehearse
        ok "$answer doesn't show Apple's log" grep -q "the binary is not signed" "$tmp/err"
    done
done
reset
echo always-drop >"$state/answers"
refused "no answer at all" 1 "gave no answer" --rehearse
reset
echo once >"$state/staple-fails"
made "a slow ticket" "$rehearsal_name" --rehearse
reset
printf '1\n2\n3\n4\n5\n' >"$state/staple-fails"
refused "no ticket" 1 "attaching Apple's ticket to the app failed" --rehearse

# The work folder swapped for another one isn't removed.
reset
cat >"$state/on-build" <<SWAP
work=\${CARGO_TARGET_DIR%/*}
mv "\$work" "$tmp/moved"
/bin/mkdir -m 700 "\$work"
echo keep >"\$work/sentinel"
exit 1
SWAP
release --dry-run
ok "someone else's folder was removed" test "$got-$(cat "$shared"/*/sentinel)" = 1-keep
ok "it doesn't say it left the folder" grep -q "so it was left alone" "$tmp/err"
fresh "$shared"
ok "the moved worktree isn't mentioned" grep -q "git still lists the worktree $shared/wineo-release" "$tmp/err"
in_repo worktree prune
ok "the moved worktree left something" clean_after
# git won't let go of the worktree.
reset
touch "$state/worktree-stuck"
release --dry-run
ok "a worktree that stays isn't mentioned" grep -q "git still lists the worktree $shared/wineo-release" "$tmp/err"
ok "it pruned the checkout's worktrees" test -z "$(grep " worktree prune" "$state/git")"
ok "a worktree that stays: exit $got" test "$got-$(ls -A "$out")-$(ls -A "$shared")" = "0-$dry_name-"
rm "$state/worktree-stuck"
in_repo worktree prune
release --rehearse
ok "a good run says git lists a worktree" test "$got-$(grep -c "still lists" "$tmp/err")" = 0-0

# The shared check, on the images made above.
# check IMAGE KIND [ARG...]: exit status in got.
check() {
    local image=$1 kind=$2 commit=$head
    shift 2
    [[ $kind != release ]] || commit=$tagged
    got=0
    PATH=$fake_path /usr/bin/perl -e 'setpgrp(0, 0); $SIG{INT} = "DEFAULT"; exec { $ARGV[0] } @ARGV' "$repo/scripts/check-macos-dmg.sh" \
        --expect-version "$version" --expect-commit "$commit" --expect-build "$kind" "$@" "$image" \
        >"$tmp/out" 2>"$tmp/err" </dev/null || got=$?
}
# bad_image LABEL TEXT IMAGE KIND [ARG...]: fails, says TEXT, and leaves
# nothing mounted.
bad_image() {
    local label=$1 text=$2
    shift 2
    check "$@"
    if [[ $got -eq 1 ]] && grep -qF -- "$text" "$tmp/err" && clean_after; then
        pass
    else
        fail "$label: exit $got, wanted \"$text\", got: $(cat "$tmp/err")"
    fi
}
# good_image LABEL IMAGE KIND [ARG...]
good_image() {
    local label=$1
    shift
    check "$@"
    if [[ $got -eq 0 ]] && clean_after; then pass; else fail "$label: exit $got: $(cat "$tmp/err")"; fi
}
reset
good_image "a good release" "$tmp/release.dmg" release
ok "it's mounted so it can be changed or seen" grep -q -- "attach -readonly -nobrowse" "$state/hdiutil"
good_image "a good rehearsal" "$tmp/rehearsal.dmg" rehearsal
good_image "a good dry run" "$tmp/dry.dmg" dry-run --dry-run
bad_image "a rehearsal as a release" "WineoBuild is rehearsal, not release" "$tmp/rehearsal.dmg" release
bad_image "a release as a rehearsal" "WineoBuild is release, not rehearsal" "$tmp/release.dmg" rehearsal
bad_image "a dry run in full" "isn't signed by wineo's team" "$tmp/dry.dmg" dry-run
bad_image "a dry run as a release" "isn't signed by wineo's team" "$tmp/dry.dmg" release
# Its ticket is a file a dry run doesn't have.
bad_image "a rehearsal as a dry run" "exactly the files" "$tmp/rehearsal.dmg" dry-run --dry-run
bad_image "no file" "there is no file" "$tmp/none.dmg" release

# usage_of ARG...: bad usage.
usage_of() {
    got=0
    PATH=$fake_path "$repo/scripts/check-macos-dmg.sh" "$@" >"$tmp/out" 2>"$tmp/err" || got=$?
    ok "exit $got for: $*" test "$got" -eq 2
}
all=(--expect-version "$version" --expect-commit "$head")
usage_of
usage_of "$tmp/release.dmg"
usage_of "${all[@]}" "$tmp/release.dmg"
usage_of "${all[@]}" --expect-build release
usage_of "${all[@]}" --expect-build nightly "$tmp/release.dmg"
usage_of "${all[@]}" --expect-build release --dry-run "$tmp/dry.dmg"
usage_of "${all[@]}" --expect-build rehearsal --dry-run "$tmp/dry.dmg"
usage_of "${all[@]}" --expect-build release "$tmp/release.dmg" "$tmp/dry.dmg"
usage_of "${all[@]}" --expect-build release --force "$tmp/release.dmg"
usage_of --expect-version "$version" --expect-commit "${head:0:8}" --expect-build release "$tmp/release.dmg"
usage_of --expect-version '' --expect-commit "$head" --expect-build release "$tmp/release.dmg"
usage_of "$tmp/release.dmg" --expect-build

# Another version, and another commit.
version=9.8.6 check "$tmp/release.dmg" release
ok "another version: $(cat "$tmp/err")" grep -q "CFBundleShortVersionString is 9.8.7, not 9.8.6" "$tmp/err"
tagged=$head check "$tmp/release.dmg" release
ok "a stale build: $(cat "$tmp/err")" grep -q "WineoCommit is $tagged, not $head" "$tmp/err"

# changed KIND COMMAND: the image KIND.dmg with COMMAND run in its folder, as
# changed.dmg, with the image itself still signed as it was.
changed() {
    local open
    open=$(mktemp -d "$tmp/aside/XXXXXX")
    tar -xf "$tmp/$1.dmg" -C "$open"
    (cd "$open" && eval "$2")
    tar -cf "$tmp/changed.dmg" -C "$open" .
    echo >>"$tmp/changed.dmg"
    grep -aE '^(SIGNED\|wineo-|TICKET$)' "$tmp/$1.dmg" >>"$tmp/changed.dmg"
}
macos=wineo.app/Contents/MacOS
# resign NAME IDENTIFIER TEAM FLAGS TIMESTAMP ENTITLEMENTS
# shellcheck disable=SC2329 # eval in changed calls it
resign() { printf 'SIGNED|%s|%s|%s|%s|%s\n' "$2" "$3" "$4" "$5" "$6" >>"$macos/$1"; }
app_id=io.github.meandrousshark.wineo
for kind in release dry; do
    build=$kind
    args=()
    who=$team flags=runtime
    if [[ $kind == dry ]]; then build=dry-run args=(--dry-run) who='' flags=adhoc,runtime; fi
    # spoiled LABEL TEXT COMMAND
    spoiled() {
        changed "$kind" "$3"
        bad_image "$kind, $1" "$2" "$tmp/changed.dmg" "$build" ${args[@]+"${args[@]}"}
    }
    changed "$kind" true
    good_image "$kind, repacked" "$tmp/changed.dmg" "$build" ${args[@]+"${args[@]}"}
    spoiled "another file" "should hold only" "touch notes.txt"
    spoiled "a .DS_Store" "should hold only" "touch .DS_Store"
    spoiled "no Applications" "should hold only" "rm Applications"
    spoiled "Applications elsewhere" "isn't a link to /Applications" "rm Applications && ln -s /tmp Applications"
    spoiled "Applications as a folder" "isn't a link to /Applications" "rm Applications && mkdir Applications"
    spoiled "a .DS_Store in the app" "exactly the files" "touch wineo.app/Contents/Resources/.DS_Store"
    spoiled "an extra folder" "exactly the files" "mkdir wineo.app/Contents/Extra"
    spoiled "no command" "exactly the files" "rm $macos/wineo"
    spoiled "no license" "exactly the files" "rm wineo.app/Contents/Resources/LICENSE"
    spoiled "a link in the app" "isn't a file or a folder" "rm $macos/wineo && ln -s wineo-gui $macos/wineo"
    for name in wineo wineo-gui; do
        id=$app_id
        [[ $name != wineo ]] || id=$app_id.cli
        for kind_of in intel universal; do
            spoiled "$name for $kind_of" "$name isn't a program for arm64 alone" "echo '# $kind_of' >>$macos/$name"
        done
        spoiled "$name by another name" "signature is bad" "resign $name org.example '$who' $flags stamped ''"
        spoiled "$name not hardened" "$name isn't signed with just the hardened runtime" \
            "resign $name $id '$who' '${flags%runtime}' stamped ''"
        spoiled "$name with another flag" "$name isn't signed with just the hardened runtime" \
            "resign $name $id '$who' $flags,library-validation stamped ''"
        spoiled "$name with entitlements" "$name has entitlements" \
            "resign $name $id '$who' $flags stamped '<plist><dict/></plist>'"
        spoiled "$name not signed" "signature is bad" "grep -av '^SIGNED' $macos/$name >x; cat x >$macos/$name; rm x"
        if [[ $kind == release ]]; then
            spoiled "$name of another team" "signature is bad" "resign $name $id OTHERTEAM1 $flags stamped ''"
            spoiled "$name with no timestamp" "$name's signature has no secure timestamp" "resign $name $id $who $flags '' ''"
        fi
    done
    spoiled "no stamp" "WineoBuild is missing" \
        "sed 's/WineoBuild/Other/' wineo.app/Contents/Info.plist >x; cat x >wineo.app/Contents/Info.plist; rm x"
    echo "$macos/wineo: com.apple.metadata:kMDItemWhereFroms" >"$state/xattrs"
    bad_image "$kind, an extended attribute" "have extended attributes" "$tmp/$kind.dmg" "$build" ${args[@]+"${args[@]}"}
    printf 'a: com.apple.provenance\nb: com.apple.quarantine\ncom.apple.provenance\n' >"$state/xattrs"
    good_image "$kind, macOS's own attributes" "$tmp/$kind.dmg" "$build" ${args[@]+"${args[@]}"}
    rm "$state/xattrs"
done
changed release "rm wineo.app/Contents/CodeResources"
bad_image "no ticket in the app" "exactly the files" "$tmp/changed.dmg" release
# A dry run accepts only its own stamp, even on a file that's right otherwise.
changed dry "sed 's/>dry-run</>release</' wineo.app/Contents/Info.plist >x; cat x >wineo.app/Contents/Info.plist; rm x"
bad_image "a release stamp in a dry run" "WineoBuild is release, not dry-run" "$tmp/changed.dmg" dry-run --dry-run

# The image itself is refused before it's mounted.
# unmounted LABEL TEXT SED_SCRIPT
unmounted() {
    rm -f "$state/hdiutil"
    LC_ALL=C sed "$3" "$tmp/release.dmg" >"$tmp/changed.dmg"
    bad_image "$1" "$2" "$tmp/changed.dmg" release
    ok "$1: it was mounted" test ! -e "$state/hdiutil"
}
unmounted "an unsigned image" "isn't signed by wineo's team" '/^SIGNED|wineo-/d'
unmounted "another team's image" "isn't signed by wineo's team" "/^SIGNED|wineo-/s/$team/OTHERTEAM1/"
unmounted "an image with no timestamp" "no secure timestamp" '/^SIGNED|wineo-/s/stamped//'
unmounted "an image with no ticket" "the image has no valid ticket" '/^TICKET$/d'
LC_ALL=C sed '/^SIGNED|wineo-/d' "$tmp/dry.dmg" >"$tmp/changed.dmg"
rm -f "$state/hdiutil"
bad_image "an unsigned dry run" "signature is bad" "$tmp/changed.dmg" dry-run --dry-run
ok "an unsigned dry run was mounted" test ! -e "$state/hdiutil"
for which in image app; do
    touch "$state/$which-refused"
    bad_image "Gatekeeper refusing the $which" "Gatekeeper refuses the $which" "$tmp/release.dmg" release
    rm "$state/$which-refused"
    touch "$state/$which-not-assessed"
    bad_image "Gatekeeper turned off for the $which" "doesn't see the $which as notarized" "$tmp/release.dmg" release
    rm "$state/$which-not-assessed"
done
# With the placeholder, a full check says what's wrong.
mkdir "$tmp/unset"
cp "$repo/scripts/check-macos-dmg.sh" "$tmp/unset/"
in_repo show no-team:scripts/macos-team.sh >"$tmp/unset/macos-team.sh"
got=0
PATH=$fake_path "$tmp/unset/check-macos-dmg.sh" --expect-version "$version" --expect-commit "$tagged" \
    --expect-build release "$tmp/release.dmg" >"$tmp/out" 2>"$tmp/err" || got=$?
ok "a check without a team ID: exit $got" test "$got-$(grep -c "team ID isn't set yet" "$tmp/err")" = 1-1

# Detaching.
touch "$state/attach-fails"
bad_image "an image that doesn't mount" "can't mount" "$tmp/release.dmg" release
rm "$state/attach-fails"
touch "$state/attach-interrupted"
check "$tmp/release.dmg" release
ok "Ctrl+C while mounting: exit $got" test "$got" -eq 130
ok "Ctrl+C while mounting left it mounted" clean_after
rm -f "$state/attach-interrupted" "$state/mounted"
touch "$state/busy"
good_image "a busy volume" "$tmp/release.dmg" release
rm "$state/busy"

# stopped HOW TOOL N COMMAND...: COMMAND, stopped at TOOL's Nth call.
stopped() {
    rm -f "$state"/calls.* "$state/stopped"
    echo "$1 $2 $3" >"$state/stop"
    shift 3
    "$@"
    rm "$state/stop"
}
# at_every_call COMMAND...: stops COMMAND at each call of each tool, and has
# survived judge what's left.
at_every_call() {
    local calls counts
    counts=$(mktemp -d "$tmp/aside/XXXXXX")
    stopped fail none 0 "$@"
    ok "$1 behind counting stubs: $(cat "$tmp/err")" test "$got" -eq 0
    cp "$state"/calls.* "$counts/"
    for tool in "${tools[@]}"; do
        calls=$(cat "$counts/calls.$tool" 2>/dev/null || echo 0)
        for ((at = 1; at <= calls; at++)); do
            for how in fail interrupt; do
                stopped "$how" "$tool" "$at" "$@"
                stop=$(cat "$state/stopped" 2>/dev/null || true)
                survived "$1, $how at $tool call $at ($stop)"
            done
        done
    done
}
# left_over LABEL: says what's left, and makes room for the next case.
left_over() {
    fail "$1: something is left: $(ls -A "$shared") $(ls -A "$tmp/tmp") $(in_repo worktree list) $(cat "$tmp/err")"
    fresh "$shared"
    fresh "$tmp/tmp"
    rm -f "$state/mounted"
    in_repo worktree prune
}

# shellcheck disable=SC2329 # stopped calls it
checked() { check "$tmp/release.dmg" release; }
survived() {
    if ! clean_after; then
        left_over "$1"
        return
    fi
    case "$how $got $stop" in
        "interrupt 130 "* | "fail 1 "*) pass ;;
        # Tried again, or came while it was cleaning up.
        *" 0 hdiutil detach "*) pass ;;
        *) fail "$1: exit $got: $(cat "$tmp/err")" ;;
    esac
}
reset
at_every_call checked

# shellcheck disable=SC2329 # stopped calls it
released() {
    rm -rf "$out"
    release "$version"
}
survived() {
    local left
    left=$(ls -A "$out" 2>/dev/null || true)
    case "$how $stop" in
        "fail perl "*)
            # Without perl it can't tell whose folder it is, and says so.
            # An empty one it can always remove.
            if [[ $got -eq 1 && -n $(ls -A "$shared"/*/ 2>/dev/null) ]] && grep -q "so it was left alone" "$tmp/err"; then
                pass
                fresh "$shared"
                in_repo worktree prune
                return
            fi
            ;;
    esac
    if ! clean_after; then
        left_over "$1"
        return
    fi
    case "$how $got $stop" in
        "fail 0 hdiutil create "* | "fail 0 xcrun stapler staple "* | "fail 0 xcrun notarytool wait "* | \
            *" 0 hdiutil detach "* | *" 0 git "*" worktree "* | "interrupt 0 perl "*)
            # Tried again, or came while it was cleaning up.
            if [[ $left == "$release_name" ]]; then pass; else fail "$1: it wrote '$left'"; fi
            ;;
        "interrupt 130 perl -e link("*) if [[ $left == "$release_name" ]]; then pass; else fail "$1: it wrote '$left'"; fi ;;
        "interrupt 130 "* | "fail 1 "*) if [[ -z $left ]]; then pass; else fail "$1: it wrote '$left'"; fi ;;
        *) fail "$1: exit $got, wrote '$left': $(cat "$tmp/err")" ;;
    esac
}
reset
at_every_call released

# On macOS, dry runs with its own tools, and only cargo and the icon stood in.
if [[ $system == Darwin ]]; then
    mkdir -p "$tmp/real/bin" "$tmp/real-path"
    cp "$fakes/cargo" "$fakes/iconutil" "$bin/rustc" "$tmp/real/bin/"
    printf '#!/bin/bash\necho "%s"\n' "$tmp/real/bin/rustc" >"$tmp/real-path/rustup"
    chmod +x "$tmp/real-path/rustup"
    fake_path=$tmp/real-path:$system_path
    printf '#include <stdio.h>\nint main(void) { puts(WORD); return 0; }\n' >"$tmp/hello.c"
    # compiled NAME WORD ARG...
    compiled() {
        local name=$1 word=$2
        shift 2
        cc -arch arm64 -mmacosx-version-min=26.5 -DWORD="\"$word\"" -o "$state/programs/$name" "$tmp/hello.c" "$@"
    }
    real_reset() {
        reset
        compiled wineo "wineo $version"
        compiled wineo-gui gui
    }
    real_reset
    made "a real dry run" "$dry_name" --dry-run
    if [[ $got -eq 0 ]]; then
        cp "$out/$dry_name" "$tmp/real.dmg"
        good_image "a real dry run, checked again" "$tmp/real.dmg" dry-run --dry-run
        bad_image "a real dry run, checked in full" "isn't signed by wineo's team" "$tmp/real.dmg" dry-run
        echo junk >>"$tmp/real.dmg"
        bad_image "a real image with something added" "signature is bad" "$tmp/real.dmg" dry-run --dry-run
        ok "a real image is still mounted" test -z "$(mount | grep -F "$top")"
    fi
    real_reset
    compiled wineo "wineo $version" -Wl,-rpath,/opt/homebrew/lib
    refused "a real search path" 1 "extra library search paths" --dry-run
    real_reset
    echo 'int thing(void) { return 0; }' >"$tmp/thing.c"
    cc -arch arm64 -mmacosx-version-min=26.5 -dynamiclib -install_name /opt/homebrew/lib/libthing.dylib \
        -o "$tmp/libthing.dylib" "$tmp/thing.c"
    compiled wineo-gui gui "-Wl,-needed_library,$tmp/libthing.dylib"
    refused "a real Homebrew library" 1 "other Macs don't have: /opt/homebrew/lib/libthing.dylib" --dry-run
    real_reset
    compiled wineo-gui "$HOME/.cargo"
    refused "a real home path" 1 "your home folder's path" --dry-run
fi

echo "$((cases - failures)) of $cases cases behaved correctly"
[[ $failures -eq 0 ]]
