#!/bin/bash
# Makes the Mac download: a disk image with wineo.app, built from a pinned
# commit, signed with the maintainer's Developer ID, and notarized by Apple.
# Run it in Terminal on an Apple Silicon Mac with Xcode and rustup. It
# publishes nothing; attach-macos.sh does that.
#
# Usage: scripts/macos-release.sh VERSION | --rehearse | --dry-run
#
#   VERSION     the tag vVERSION, which has to be on GitHub, on its main
#   --rehearse  HEAD of this checkout, which has to be clean, signed and
#               notarized the same way
#   --dry-run   HEAD, without its uncommitted changes, signed ad hoc and never
#               sent to Apple
#
# The file goes in target/macos-release and never replaces one there, since a
# rebuild is never the same file. Keep a release's file until it's attached.
#
# Environment:
#   WINEO_MAC_IDENTITY        the Developer ID Application identity to sign
#                             with (needed unless --dry-run)
#   WINEO_MAC_NOTARY_PROFILE  the profile saved with "notarytool
#                             store-credentials" (default: wineo)
#
# The keys and the login stay in Keychain. This never reads or asks for them.
#
# Everything is built in a private folder under /Users/Shared, so no path a
# compiler puts in a program names the maintainer. It's removed on every exit,
# and a failed run starts over.
#
# Exits 2 on bad usage and 1 on any other error.
#
# It has to run with macOS's Bash 3.2 and BSD tools.
set -euo pipefail
unset CDPATH

shared=/Users/Shared
github=https://github.com/MeandrousShark/wineo.git
# The LSMinimumSystemVersion macos-app.sh writes.
minimum_macos=26.5

usage() {
    echo "usage: ${0##*/} VERSION | --rehearse | --dry-run" >&2
    exit 2
}

die() {
    echo "${0##*/}: $*" >&2
    exit 1
}

say() { echo "==> $*"; }

[[ $# -eq 1 ]] || usage
version=''
case $1 in
    --rehearse) kind=rehearsal ;;
    --dry-run) kind=dry-run ;;
    *)
        kind=release
        version=$1
        [[ $version =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || usage
        ;;
esac

# bash goes on after a Ctrl+C that a command took in its stride.
trap 'exit 130' INT
trap 'exit 143' HUP TERM

present() { [[ -e $1 || -L $1 ]]; }

# Step 1: the tools, and the commit, which for a release waits for the private
# folder.

[[ $(uname -s) == Darwin && $(uname -m) == arm64 ]] || die "this only runs on an Apple Silicon Mac"
[[ ${HOME:-} == /?* ]] || die "HOME isn't set"
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)

# rustup's own programs only pick a toolchain. The build gets that toolchain's
# folder alone, so nothing else beside rustup can be found from it.
rustup=''
for candidate in "$(command -v rustup || true)" "$HOME/.cargo/bin/rustup" /opt/homebrew/opt/rustup/bin/rustup; do
    if [[ -n $candidate && -x $candidate ]]; then
        rustup=$candidate
        break
    fi
done
[[ -n $rustup ]] || die "rustup isn't installed; get it from https://rustup.rs or Homebrew"
rustc=$(cd "$root" && "$rustup" which rustc) || die "rustup has no toolchain to build with"
toolchain=${rustc%/*}
[[ $toolchain == /* && $toolchain != *:* && -x $toolchain/cargo ]] || die "no cargo beside $rustc"
# With it installed, rustc puts the toolchain's path in the programs, and
# that's usually in the home folder.
[[ ! -e $toolchain/../lib/rustlib/src/rust ]] ||
    die "the toolchain has rust-src, which would put its folder's path in the programs; run: rustup component remove rust-src"

# From here on, the system's own tools, not Homebrew's.
export PATH=$toolchain:/usr/bin:/bin:/usr/sbin:/sbin
for tool in git perl file strip otool codesign hdiutil ditto xattr plutil iconutil; do
    command -v "$tool" >/dev/null || die "$tool is missing; install Xcode"
done

identity=${WINEO_MAC_IDENTITY:-}
profile=${WINEO_MAC_NOTARY_PROFILE:-wineo}
if [[ $kind != dry-run ]]; then
    # A leading dash is codesign's ad hoc "-", or an option.
    [[ -n $identity && $identity != -* ]] ||
        die "set WINEO_MAC_IDENTITY to the Developer ID Application identity to sign with"
    [[ $profile != -* ]] || die "WINEO_MAC_NOTARY_PROFILE can't start with a dash"
    for tool in notarytool stapler; do
        xcrun --find "$tool" >/dev/null 2>&1 || die "$tool is missing; install Xcode and choose it with xcode-select"
    done
fi

# A caller's hook or script could point git at another repository, and a
# replacement object could pass another commit off as the tag's.
for variable in "${!GIT_@}"; do unset "$variable"; done
export GIT_NO_REPLACE_OBJECTS=1
# No hook runs on the new worktree.
repo_git() { git -C "$root" -c core.hooksPath=/dev/null "$@"; }

[[ $(repo_git rev-parse --show-toplevel 2>/dev/null) == "$root" ]] || die "$root isn't a git checkout"
if [[ $kind == release ]]; then
    tag=v$version
    name=wineo-$version-arm64-macos.dmg
else
    commit=$(repo_git rev-parse -q --verify 'HEAD^{commit}') || die "this checkout has no commit"
    name=wineo-dry-run-arm64-macos.dmg
    if [[ $kind == rehearsal ]]; then
        changes=$(repo_git status --porcelain) || die "can't read this checkout's status"
        [[ -z $changes ]] || die "this checkout has uncommitted changes, and a rehearsal builds the commit: $changes"
        name=wineo-rehearsal-${commit:0:8}-arm64-macos.dmg
    fi
fi

out=$root/target/macos-release
taken() { die "$out/$name already exists, and is never replaced; move it away first if you don't need it"; }
! present "$out/$name" || taken

# Step 2: a private folder, and the commit in it.

umask 022
work='' work_id='' part='' awake=''

# id_of PATH: which folder that is, and its owner and mode; nothing for
# anything else, like a link.
id_of() {
    perl -e '@s = lstat($ARGV[0]) and -d _ and printf "%s:%s:%s:%o\n", @s[0, 1, 4], $s[2] & 07777' -- "$1"
}

# src_registered: git still lists the worktree, or can't say.
src_registered() {
    local listed
    listed=$(repo_git worktree list --porcelain 2>/dev/null) || return 0
    grep -qxF "worktree $work/src" <<<"$listed"
}
# tell_if_listed: for when git couldn't remove it. Pruning is left to the
# maintainer, since it also drops every other worktree whose folder is missing.
tell_if_listed() {
    ! src_registered ||
        echo "${0##*/}: git still lists the worktree $work/src; once it's gone, run: git worktree prune" >&2
}

cleanup() {
    trap '' HUP INT TERM
    if [[ -n $awake ]]; then
        kill "$awake" 2>/dev/null || true
        wait "$awake" 2>/dev/null || true
    fi
    [[ -z $part ]] || rm -f -- "$part"
    [[ -n $work ]] || return 0
    # Never filled, so there's nothing to lose if it isn't ours.
    if [[ -z $work_id ]] && rmdir "$work" 2>/dev/null; then return 0; fi
    # /Users/Shared is open to every user of this Mac.
    if [[ -z $work_id || $(id_of "$work") != "$work_id" ]]; then
        echo "${0##*/}: $work isn't the folder this run made any more, so it was left alone" >&2
        tell_if_listed
        exit 1
    fi
    ! src_registered || repo_git worktree remove --force "$work/src" >/dev/null 2>&1 || true
    rm -rf -- "$work"
    # Once more, which takes only the record when the folder is gone.
    ! src_registered || repo_git worktree remove --force "$work/src" >/dev/null 2>&1 || true
    tell_if_listed
}
trap cleanup EXIT

# A Mac can go to sleep in the middle of a build or a wait for Apple. With -w,
# this ends even if the script is killed.
if command -v caffeinate >/dev/null; then
    caffeinate -i -w "$$" </dev/null >/dev/null 2>&1 &
    awake=$!
fi

# While signals are held, commands ignore them, and one that came is acted on
# after, when it's known what there is to clean up.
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
# whole COMMAND...: runs it without letting a Ctrl+C stop it halfway.
whole() {
    local got=0
    hold_signals
    (trap '' HUP INT TERM && "$@") || got=$?
    release_signals
    return "$got"
}

# quietly COMMAND...: shows what it printed only when it fails.
quietly() {
    local output
    output=$("$@" 2>&1) || die "$1 failed: $output"
}

# retry COMMAND...: for what fails now and then for no lasting reason.
retry() {
    local left=4
    until "$@"; do
        left=$((left - 1))
        ((left > 0)) || return 1
        sleep 15
    done
}

[[ -d $shared && ! -L $shared ]] || die "$shared isn't a folder"
# cargo reads settings from every folder above the one it builds in.
folder=$shared
while :; do
    ! present "${folder%/}/.cargo" || die "${folder%/}/.cargo would change the build; remove it first"
    [[ $folder != / ]] || break
    folder=${folder%/*}
    folder=${folder:-/}
done
hold_signals
if made=$(trap '' HUP INT TERM && mktemp -d "$shared/wineo-release.XXXXXX") &&
    [[ $made == "$shared"/wineo-release.* ]]; then
    work=$made
    work_id=$(trap '' HUP INT TERM && id_of "$work") || work_id=''
fi
release_signals
[[ -n $work ]] || die "can't write in $shared"
[[ $work_id == *":$EUID:700" ]] || die "$work isn't private to you"
mkdir "$work/home" "$work/tmp" "$work/app" "$work/image" "$work/finished"

# github_git ARG...: git in a repository of its own that no settings of the
# user, the system, or the checkout reach, since one like url.insteadOf could
# answer for GitHub.
github_git() {
    env -i PATH="$PATH" HOME="$work/home" GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 \
        GIT_TERMINAL_PROMPT=0 GIT_NO_REPLACE_OBJECTS=1 git -C "$work/github.git" "$@"
}
if [[ $kind == release ]]; then
    tag=v$version
    say "Checking $tag on GitHub"
    mkdir "$work/github.git"
    quietly github_git init --bare --template=
    remote=$(github_git ls-remote "$github" "refs/tags/$tag" refs/heads/main) || die "can't read $github"
    awk -v ref="refs/tags/$tag" '$2 == ref { found = 1 } END { exit !found }' <<<"$remote" ||
        die "GitHub has no tag $tag; the mirror may be behind"
    quietly github_git fetch --no-tags "$github" "+refs/tags/$tag:refs/tags/$tag" +refs/heads/main:refs/heads/main
    github_tag=$(github_git rev-parse -q --verify "refs/tags/$tag") || die "can't read GitHub's $tag"
    local_tag=$(repo_git rev-parse -q --verify "refs/tags/$tag") || die "there is no local tag $tag; fetch it first"
    [[ $local_tag == "$github_tag" ]] || die "GitHub's $tag is $github_tag, but the local one is $local_tag"
    [[ $(github_git cat-file -t "$github_tag") == tag ]] || die "$tag isn't an annotated tag"
    commit=$(github_git rev-parse -q --verify "$github_tag^{commit}") || die "$tag doesn't name a commit"
    github_git merge-base --is-ancestor "$commit" refs/heads/main ||
        die "$tag isn't on GitHub's main; the mirror may be behind"
fi

src=$work/src
say "Checking out $commit"
whole quietly repo_git worktree add --detach "$src" "$commit"
for script in macos-app.sh macos-team.sh check-macos-dmg.sh; do
    [[ -f $src/scripts/$script ]] || die "$commit has no scripts/$script, so it can't be packaged"
done

if [[ $kind != dry-run ]]; then
    # shellcheck source=scripts/macos-team.sh
    . "$src/scripts/macos-team.sh"
    mac_team_is_set || die "$mac_team_unset"
    # Before the long build, so a wrong identity or profile stops it here.
    say "Trying the signing identity and the notary profile"
    cp /usr/bin/true "$work/probe"
    quietly codesign --force -s "$identity" --timestamp "$work/probe"
    codesign --verify --strict -R "=$mac_requirement" "$work/probe" 2>/dev/null ||
        die "WINEO_MAC_IDENTITY isn't a Developer ID Application identity of team $mac_team_id"
    quietly xcrun notarytool history --keychain-profile "$profile"
fi

# Step 3: the build.

# clean HOME COMMAND...: runs it in the new worktree, with nothing from the
# caller's environment. rustc's own tools find their libraries through the DYLD
# variable, which rustup's proxies set too.
clean() {
    local home=$1
    shift
    (cd "$src" && exec env -i PATH="$PATH" HOME="$home" TMPDIR="$work/tmp" LC_ALL=C \
        CARGO_HOME="$work/cargo" CARGO_TARGET_DIR="$work/target" \
        DYLD_FALLBACK_LIBRARY_PATH="${toolchain%/*}/lib" \
        MACOSX_DEPLOYMENT_TARGET="$minimum_macos" "$@")
}
say "Building wineo and wineo-gui"
clean "$work/home" cargo build --release --locked -p wineo-cli -p wineo-gui 2>&1 | tee "$work/build.log" ||
    die "the build failed"
# rustc only warns, and leaves debug paths in the program.
! grep -qi 'stripping debug info.*failed' "$work/build.log" || die "rustc couldn't strip a program"
# Here, since macos-app.sh would run cargo where it can see the home folder.
clean "$work/home" cargo run --release --locked -p wineo-gui --example app_icon -- "$work/wineo.iconset" ||
    die "rendering the icon failed"
programs=$work/target/release

# Step 4: the programs.

real_home=$(cd -- "$HOME" && pwd -P)
user=$(id -un)
# check_private PATH: nothing at PATH holds the home folder's path. Only paths,
# since a user name can be an ordinary word.
check_private() {
    local found got=0
    found=$(LC_ALL=C grep -rlaF -e "$HOME" -e "$real_home" -e "/Users/$user" -- "$1") || got=$?
    case $got in
        0) die "your home folder's path is in: $found" ;;
        1) ;;
        *) die "can't search $1" ;;
    esac
}

# check_program PATH
check_program() {
    local listed bad
    listed=$(otool -L "$1") || die "otool can't read $1"
    # /System/Volumes holds this Mac's own files, and dots or another case
    # could spell it too.
    bad=$(awk 'NR > 1 && ($1 !~ /^\/(usr\/lib|System)\// || $1 ~ /\/\.?\.?\// ||
        tolower($1) ~ /^\/system\/volumes\//) { print $1 }' <<<"$listed")
    [[ -z $bad ]] || die "${1##*/} links a library other Macs don't have: $bad"
    listed=$(otool -l "$1") || die "otool can't read $1"
    ! grep -q LC_RPATH <<<"$listed" || die "${1##*/} has extra library search paths"
    # Prints nothing for a good one, and says so when it finds no version.
    bad=$(awk -v most="$minimum_macos" '
        function number(text, part) { split(text, part, "."); return part[1] * 1000000 + part[2] * 1000 + part[3] }
        $1 == "cmd" { command = $2 }
        (command == "LC_BUILD_VERSION" && $1 == "minos") || (command == "LC_VERSION_MIN_MACOSX" && $1 == "version") {
            found = 1
            if (number($2) > number(most)) print $2
        }
        END { if (!found) print "a version it does not say" }
    ' <<<"$listed")
    [[ -z $bad ]] || die "${1##*/} needs macOS $bad, and should run on $minimum_macos"
    check_private "$1"
}
say "Checking the programs"
check_program "$programs/wineo"
check_program "$programs/wineo-gui"
reported=$(clean "$work/home" "$programs/wineo" --version) || die "wineo --version failed"
if [[ $kind == release ]]; then
    [[ $reported == "wineo $version" ]] || die "the wineo built from $tag says it's $reported, not wineo $version"
else
    # What follows a + names the commit, and the app holds only the version.
    version=${reported#wineo }
    version=${version%%+*}
fi

# Step 5: the app.

say "Making the app"
if [[ $kind == dry-run ]]; then
    signing=(--hardened)
    app_home=$work/home
else
    signing=(--sign "$identity")
    # codesign finds the login keychain through it.
    app_home=$HOME
fi
clean "$app_home" "$src/scripts/macos-app.sh" --binary "$programs/wineo-gui" --cli "$programs/wineo" \
    --iconset "$work/wineo.iconset" \
    --stamp "$commit" "$kind" "${signing[@]}" -- "$work/app" || die "making the app failed"
app=$work/app/wineo.app

# Step 6: Apple's ticket for the app.

# json_field NAME TEXT: the first string by that name.
json_field() {
    local pattern="\"$1\"[[:space:]]*:[[:space:]]*\"([^\"]*)\""
    [[ ! $2 =~ $pattern ]] || printf '%s' "${BASH_REMATCH[1]}"
}

# notarize FILE: returns once Apple has accepted it.
notarize() {
    local answer id state tries
    say "Sending ${1##*/} to Apple"
    answer=$(xcrun notarytool submit "$1" --keychain-profile "$profile" --output-format json) ||
        die "sending ${1##*/} to Apple failed: $answer"
    id=$(json_field id "$answer")
    [[ $id =~ ^[0-9A-Fa-f-]{36}$ ]] || die "Apple gave no submission ID: $answer"
    say "Waiting for Apple on submission $id"
    for ((tries = 1; tries <= 20; tries++)); do
        answer=$(xcrun notarytool wait "$id" --keychain-profile "$profile" --output-format json) || true
        state=$(json_field status "$answer")
        case $state in
            Accepted) return 0 ;;
            '' | 'In Progress') ;;
            *)
                echo "Apple's log:" >&2
                xcrun notarytool log "$id" --keychain-profile "$profile" >&2 || echo "it can't be read" >&2
                die "Apple didn't accept ${1##*/} ($state)"
                ;;
        esac
        echo "No answer yet, so trying again in 30 seconds" >&2
        sleep 30
    done
    die "Apple gave no answer for submission $id"
}

if [[ $kind != dry-run ]]; then
    quietly ditto -c -k --keepParent "$app" "$work/wineo.app.zip"
    notarize "$work/wineo.app.zip"
    # A new ticket can take a moment to reach the server stapler asks.
    retry xcrun stapler staple "$app" || die "attaching Apple's ticket to the app failed"
fi

# Step 7: the disk image.

say "Making $name"
# Leaves behind attributes and access lists, which can name people.
quietly ditto --norsrc --noextattr --noacl --noqtn "$app" "$work/image/wineo.app"
check_private "$work/image/wineo.app"
ln -s /Applications "$work/image/Applications"
image=$work/finished/$name
# It mounts the new image while filling it, which a Ctrl+C would leave behind.
# macOS's own scanners can keep that volume busy, so it's tried again.
make_image() { quietly hdiutil create -ov -fs APFS -format UDZO -volname wineo -srcfolder "$work/image" "$image"; }
retry whole make_image || die "making the disk image failed"
if [[ $kind == dry-run ]]; then
    quietly codesign --force -s - "$image"
else
    quietly codesign --force -s "$identity" --timestamp "$image"
    notarize "$image"
    retry xcrun stapler staple "$image" || die "attaching Apple's ticket to the disk image failed"
fi

# Step 8: the check, and the finished file.

say "Checking $name"
expected=(--expect-version "$version" --expect-commit "$commit" --expect-build "$kind")
if [[ $kind == dry-run ]]; then expected+=(--dry-run); fi
"$src/scripts/check-macos-dmg.sh" "${expected[@]}" "$image" || die "$name failed the check"

mkdir -p "$out"
hold_signals
if made=$(trap '' HUP INT TERM && mktemp "$out/.wineo-release.XXXXXX"); then part=$made; fi
release_signals
[[ -n $part ]] || die "can't write in $out"
cp -X "$image" "$part"
chmod 644 "$part"
# link(2) fails when anything has the name. mv would replace a file, and ln
# would put it inside a folder.
if ! perl -e 'link($ARGV[0], $ARGV[1]) or die "$!\n"' -- "$part" "$out/$name"; then
    ! present "$out/$name" || taken
    die "can't write $out/$name"
fi

echo "Wrote $out/$name"
if [[ $kind == release ]]; then echo "Publish it with: scripts/attach-macos.sh $version $out/$name"; fi
