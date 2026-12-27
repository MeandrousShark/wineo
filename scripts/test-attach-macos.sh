#!/bin/bash
# Checks scripts/attach-macos.sh with stubs for gh, git, and the disk image
# check, so nothing reaches GitHub. It runs a copy of the script beside the stub
# check, and writes only in a temporary folder. It needs jq, which the gh stub
# answers --jq with.
#
# Usage: scripts/test-attach-macos.sh
# Exits non-zero if any case behaves wrongly.
#
# jq's own variables are single-quoted so the shell leaves them alone.
# shellcheck disable=SC2016
set -euo pipefail
unset CDPATH GH_HOST GH_REPO

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
command -v jq >/dev/null || {
    echo "${0##*/}: needs jq" >&2
    exit 1
}

# A space and a #, which every path has to survive. gh reads a # as a label.
# In two steps, since an old Bash takes cd "" as this folder, and the trap
# would then remove it.
top=$(mktemp -d) || exit 1
top=$(cd -- "$top" && pwd -P) || exit 1
trap 'rm -rf "$top"' EXIT
tmp="$top/a b#c"
bin=$tmp/bin
scripts=$tmp/scripts
mkdir -p "$bin" "$scripts"
cp "$script_dir/attach-macos.sh" "$script_dir/check-release-assets.sh" "$scripts/"
script=$scripts/attach-macos.sh

failures=0
cases=0

pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}

version=1.15.0
name=wineo-$version-arm64-macos.dmg
export TAG_SHA=1111111111111111111111111111111111111111
commit=2222222222222222222222222222222222222222

# The state of the fake GitHub is in $GH_STATE: release.json and the tag's
# files, and marker files that make one call go wrong. during-check and
# during-upload are shell lines run in the middle of those, to change things.
cat >"$bin/gh" <<'STUB'
#!/bin/bash
set -euo pipefail
s=$GH_STATE
repo=MeandrousShark/wineo
printf '%s\n' "$*" >>"$s/gh.log"
die() {
    echo "$*" >&2
    exit 1
}
# Whatever the environment said, gh mustn't be left to pick a host or repo.
[[ ${GH_HOST:-} == github.com && -z ${GH_REPO+set} ]] || die "stub: GH_HOST or GH_REPO got through"
case "${1:-} ${2:-}" in
    "auth status")
        echo "Token: gho_sekrit"
        echo "Token: gho_sekrit" >&2
        [[ ! -e $s/logged-out ]]
        ;;
    "api "*)
        [[ $# -eq 6 && $2 == --hostname && $3 == github.com && $5 == --jq ]] || die "stub: bad api call: $*"
        case $4 in
            "repos/$repo/git/ref/tags/v1.15.0") file=$s/ref.json ;;
            "repos/$repo/git/tags/$TAG_SHA") file=$s/tag.json ;;
            *) die "gh: Not Found (HTTP 404)" ;;
        esac
        [[ -f $file ]] || die "gh: Not Found (HTTP 404)"
        jq -r "$6" "$file"
        ;;
    "release view")
        [[ $# -eq 9 && $3 == v1.15.0 && $4 == -R && $5 == "github.com/$repo" && $6 == --json && $8 == --jq ]] ||
            die "stub: bad view: $*"
        count=$(($(cat "$s/views" 2>/dev/null || echo 0) + 1))
        echo "$count" >"$s/views"
        [[ ! -e $s/view-fails-$count ]] || die "error connecting to api.github.com"
        [[ -f $s/release.json ]] || die "release not found"
        # Only the fields asked for, as gh does.
        jq --arg fields "$7" '($fields | split(",")) as $keep
            | with_entries(select(.key as $key | $keep | index($key)))' "$s/release.json" | jq -r "$9"
        ;;
    "release upload")
        [[ $# -eq 6 && $3 == v1.15.0 && $5 == -R && $6 == "github.com/$repo" ]] || die "stub: bad upload: $*"
        path=$4
        [[ $path != *'#'* ]] || die "stub: gh would read the # as a label"
        name=${path##*/}
        if jq -e --arg name "$name" 'any(.assets[]; .name == $name)' "$s/release.json" >/dev/null; then
            die "asset under the same name already exists: [$name]"
        fi
        [[ ! -f $s/during-upload ]] || . "$s/during-upload"
        mode=$(cat "$s/upload" 2>/dev/null || echo ok)
        [[ $mode != lost ]] || die "HTTP 502"
        [[ $mode != vanishes ]] || exit 0
        cp "$path" "$s/served"
        sum=$(shasum -a 256 <"$path")
        digest=sha256:${sum%% *}
        state=uploaded
        case $mode in
            nodigest) digest='' ;;
            unfinished) state=starter digest='' ;;
            wrong-bytes | someone-else) digest=sha256:0000 ;;
        esac
        jq --arg name "$name" --arg state "$state" --arg digest "$digest" '.assets +=
            [{name: $name, state: $state, digest: (if $digest == "" then null else $digest end)}]' \
            "$s/release.json" >"$s/release.new"
        mv "$s/release.new" "$s/release.json"
        case $mode in
            error-but-there | unfinished | someone-else) die "HTTP 502" ;;
        esac
        ;;
    "release download")
        [[ $# -eq 9 && $3 == v1.15.0 && $4 == -R && $5 == "github.com/$repo" && $6 == --pattern && $8 == --dir ]] ||
            die "stub: bad download: $*"
        [[ ! -e $s/download-fails ]] || die "download failed"
        cp "$s/served" "$9/$7"
        ;;
    *) die "stub: unexpected gh $*" ;;
esac
STUB

# The script has to ask GitHub, never a local checkout or remote.
cat >"$bin/git" <<'STUB'
#!/bin/bash
printf '%s\n' "$*" >>"$GH_STATE/git.log"
exit 1
STUB

# during-hash is run once, before the script's first hash: between taking the
# copy and checking it.
REAL_SHASUM=$(command -v shasum)
export REAL_SHASUM
cat >"$bin/shasum" <<'STUB'
#!/bin/bash
if [[ -f ${GH_STATE:-}/during-hash ]]; then
    . "$GH_STATE/during-hash"
    rm "$GH_STATE/during-hash"
fi
exec "$REAL_SHASUM" "$@"
STUB

# The image is a line of "VERSION COMMIT BUILD" here.
cat >"$scripts/check-macos-dmg.sh" <<'STUB'
#!/bin/bash
printf '%s\n' "$@" >"$GH_STATE/check.args"
[[ $# -eq 7 && $1 == --expect-version && $3 == --expect-commit && $5 == --expect-build ]] || exit 2
cp "$7" "$GH_STATE/checked"
ls -ld "${7%/*}" >"$GH_STATE/folder"
[[ ! -L $7 ]] || touch "$GH_STATE/was-a-link"
read -r version commit build <"$7"
[[ ! -f $GH_STATE/during-check ]] || . "$GH_STATE/during-check"
[[ $version == "$2" && $commit == "$4" && $build == "$6" ]] || {
    echo "stub check: the image is $version $commit $build" >&2
    exit 1
}
STUB
chmod +x "$bin/gh" "$bin/git" "$bin/shasum" "$scripts/check-macos-dmg.sh"

expected=$("$scripts/check-release-assets.sh" --list "$version")
expected=$expected$'\nSHA256SUMS'

# new_case: a published Release, its tag, and a good image in $dmg.
n=0
new_case() {
    n=$((n + 1))
    dir=$tmp/case$n
    mkdir -p "$dir/out" "$dir/tmp"
    dmg=$dir/out/$name
    echo "$version $commit release" >"$dmg"
    printf '{"object":{"type":"tag","sha":"%s"}}\n' "$TAG_SHA" >"$dir/ref.json"
    printf '{"object":{"type":"commit","sha":"%s"}}\n' "$commit" >"$dir/tag.json"
    jq -n --arg names "$expected" '{isDraft: false, isImmutable: false, assets: [$names
        | split("\n")[] | {name: ., state: "uploaded", digest: "sha256:1234"}]}' >"$dir/release.json"
}

# edit FILTER [JQ ARGS...]: change the Release.
edit() {
    local filter=$1
    shift
    jq "$@" "$filter" "$dir/release.json" >"$dir/release.new"
    mv "$dir/release.new" "$dir/release.json"
}

# attach STATE DIGEST: the image's name is already on the Release.
attach() {
    edit '.assets += [{name: $name, state: $state, digest: (if $digest == "" then null else $digest end)}]' \
        --arg name "$name" --arg state "$1" --arg digest "$2"
}

digest_of() {
    local sum
    sum=$(shasum -a 256 <"$1")
    echo "sha256:${sum%% *}"
}

# run ARGS...: sets out and status.
run() {
    status=0
    out=$(GH_STATE=$dir TMPDIR=$dir/tmp PATH=$bin:$PATH "$script" "$@" 2>&1) || status=$?
    printf '%s\n' "$out" >>"$tmp/all-output"
}

# expect LABEL STATUS TEXT [ARGS...]: ARGS default to the version and image.
expect() {
    local label=$1 want=$2 text=$3
    shift 3
    (($# > 0)) || set -- "$version" "$dmg"
    run "$@"
    if [[ $status -eq $want ]] && grep -qF -- "$text" <<<"$out"; then
        pass
    else
        fail "$label: exit $status, want $want and '$text': $out"
    fi
}

# uploads LABEL COUNT: how many times gh was asked to upload.
uploads() {
    local count
    count=$(grep -c '^release upload ' "$dir/gh.log" 2>/dev/null) || count=0
    if [[ $count -eq $2 ]]; then pass; else fail "$1: $count uploads, want $2"; fi
}

# also LABEL TEXT: the last run said this too.
also() {
    if grep -qF -- "$2" <<<"$out"; then pass; else fail "$1: no '$2' in: $out"; fi
}

delete_command="gh release delete-asset v$version $name -R github.com/MeandrousShark/wineo"

# no_copy LABEL: the private copy's folder is gone.
no_copy() {
    if [[ -z $(ls -A "$dir/tmp") ]]; then pass; else fail "$1: left behind: $(ls -A "$dir/tmp")"; fi
}

# published LABEL: what was uploaded is byte for byte what was checked.
published() {
    if cmp -s "$dir/checked" "$dir/served"; then pass; else fail "$1: uploaded bytes weren't the checked ones"; fi
}

# Usage and the file itself, before anything is asked of GitHub.
new_case
run
if [[ $status -eq 2 && $out == usage:* ]]; then pass; else fail "no arguments: $status: $out"; fi
expect "an empty argument" 2 usage: ""
expect "one argument" 2 usage: "$version"
expect "three arguments" 2 usage: "$version" "$dmg" extra
expect "a tag for a version" 2 usage: "v$version" "$dmg"
for other in wineo-rehearsal-abc123-arm64-macos.dmg wineo-dry-run-arm64-macos.dmg \
    wineo-1.14.0-arm64-macos.dmg "$name.zip"; do
    cp "$dmg" "$dir/out/$other"
    expect "named $other" 1 "has to be named $name" "$version" "$dir/out/$other"
done
expect "no such file" 1 "there is no file" "$version" "$dir/$name"
if [[ ! -e $dir/gh.log ]]; then pass; else fail "gh was called for a bad argument"; fi

new_case
mkdir "$dir/nogh"
ln -s "$(command -v dirname)" "$dir/nogh/dirname"
status=0
out=$(PATH=$dir/nogh "$script" "$version" "$dmg" 2>&1) || status=$?
if [[ $status -eq 1 && $out == *"gh isn't installed"* ]]; then pass; else fail "no gh: $status: $out"; fi

new_case
touch "$dir/logged-out"
expect "logged out" 1 "gh auth login"
uploads "logged out" 0

# The Release.
new_case
rm "$dir/release.json"
expect "no Release yet" 1 "could not read the v$version Release"
also "no Release yet" "Keep $dmg"
# gh's own reason, since it may be the network instead.
also "no Release yet" "release not found"
uploads "no Release yet" 0

new_case
edit '.isDraft = true'
expect "a draft" 1 "still a draft"
also "a draft" "Keep $dmg"
uploads "a draft" 0

new_case
edit '.isImmutable = true'
expect "an immutable Release" 1 "is immutable"
uploads "an immutable Release" 0

new_case
edit '.isImmutable = true'
attach uploaded "$(digest_of "$dmg")"
expect "the same file on an immutable Release" 0 "is already on the v$version Release"
uploads "the same file on an immutable Release" 0

new_case
edit '.isImmutable = true'
attach uploaded sha256:abcd
expect "another file on an immutable Release" 1 "a published file never changes"

new_case
edit '.isDraft = true'
attach uploaded "$(digest_of "$dmg")"
expect "the same file on a draft" 1 "still a draft"

# A name with a space is another name.
new_case
edit '(.assets[] | select(.name == "SHA256SUMS")).name = "SHA256SUMS backup"'
expect "only a backup of SHA256SUMS" 1 "no finished upload of SHA256SUMS"
uploads "only a backup of SHA256SUMS" 0

new_case
edit '.assets += [{name: ($name + " backup"), state: "uploaded", digest: "sha256:abcd"}]' --arg name "$name"
expect "a backup of the image there" 0 "attached $name"

while read -r asset; do
    new_case
    edit '.assets |= map(select(.name != $gone))' --arg gone "$asset"
    expect "without $asset" 1 "no finished upload of $asset"
    also "without $asset" "Keep $dmg"
    uploads "without $asset" 0
    new_case
    edit '(.assets[] | select(.name == $half)).state = "starter"' --arg half "$asset"
    expect "half of $asset" 1 "no finished upload of $asset"
    uploads "half of $asset" 0
done <<<"$expected"

# The list is check-release-assets.sh's, so a name added there is wanted here.
new_case
cp "$scripts/check-release-assets.sh" "$tmp/list"
printf '#!/bin/bash\necho added-later\n' >"$scripts/check-release-assets.sh"
expect "a longer list" 1 "no finished upload of added-later"
printf '#!/bin/bash\nexit 1\n' >"$scripts/check-release-assets.sh"
expect "no list" 1 "could not list the files"
uploads "no list" 0
cp "$tmp/list" "$scripts/check-release-assets.sh"

# The tag.
new_case
printf '{"object":{"type":"commit","sha":"%s"}}\n' "$commit" >"$dir/ref.json"
expect "a lightweight tag" 1 "isn't an annotated tag"
uploads "a lightweight tag" 0

new_case
rm "$dir/ref.json"
expect "no tag on GitHub" 1 "could not read the tag"
uploads "no tag on GitHub" 0

new_case
rm "$dir/tag.json"
expect "no tag object" 1 "could not read the tag"
uploads "no tag object" 0

new_case
printf '{"object":{"type":"tag","sha":"%s"}}\n' "$commit" >"$dir/tag.json"
expect "a tag of a tag" 1 "doesn't point straight at a commit"
uploads "a tag of a tag" 0

# The shared check.
for stamp in "$version $commit rehearsal" "$version $commit dry-run" \
    "$version 3333333333333333333333333333333333333333 release" "1.14.0 $commit release"; do
    new_case
    echo "$stamp" >"$dmg"
    expect "an image of $stamp" 1 "failed the check, so nothing was uploaded"
    uploads "an image of $stamp" 0
done

# The copy. FILE changing after it was taken changes nothing that's published.
for moment in hash check upload; do
    new_case
    cp "$dmg" "$dir/before"
    printf 'echo changed >>%q\n' "$dmg" >"$dir/during-$moment"
    expect "changed during the $moment" 0 "attached $name"
    published "changed during the $moment"
    if cmp -s "$dir/before" "$dir/served" && ! cmp -s "$dmg" "$dir/served"; then
        pass
    else
        fail "changed during the $moment: the change was uploaded, or never made"
    fi
done

new_case
mv "$dmg" "$dir/out/real.img"
ln -s real.img "$dmg"
echo "$version $commit rehearsal" >"$dir/out/other.img"
printf 'ln -sf other.img %q\n' "$dmg" >"$dir/during-check"
expect "a link" 0 "attached $name"
published "a link"
if [[ ! -e $dir/was-a-link && $(cat "$dir/served") == "$version $commit release" ]]; then
    pass
else
    fail "a link: the link itself was checked or followed late"
fi

new_case
chmod 000 "$dmg"
# Root reads it anyway.
if [[ ! -r $dmg ]]; then
    expect "an unreadable image" 1 "could not copy $dmg"
    uploads "an unreadable image" 0
    no_copy "an unreadable image"
fi

new_case
printf 'kill -TERM $PPID\n' >"$dir/during-check"
expect "stopped during the check" 143 ""
uploads "stopped during the check" 0
no_copy "stopped during the check"

# The Release and the tag are read again before uploading.
moved() {
    local label=$1 change=$2 text=${3:-changed during the check, so nothing was uploaded}
    new_case
    printf '%s\n' "$change" >"$dir/during-check"
    expect "$label" 1 "$text"
    uploads "$label" 0
    no_copy "$label"
}

# release_change FILTER: shell lines for during-check that edit release.json.
release_change() {
    printf 'jq %q "$GH_STATE/release.json" >"$GH_STATE/new" && mv "$GH_STATE/new" "$GH_STATE/release.json"' "$1"
}

moved "turned into a draft" "$(release_change '.isDraft = true')"
moved "locked meanwhile" "$(release_change '.isImmutable = true')"
moved "a file gone meanwhile" "$(release_change 'del(.assets[0])')"
moved "a file replaced meanwhile" "$(release_change '.assets[0].digest = "sha256:5678"')"
moved "the tag moved" 'printf '\''{"object":{"type":"commit","sha":"4444444444444444444444444444444444444444"}}'\'' >"$GH_STATE/tag.json"'
moved "the tag made lightweight" 'printf '\''{"object":{"type":"commit","sha":"4444"}}'\'' >"$GH_STATE/ref.json"' \
    "isn't an annotated tag"
moved "the Release gone meanwhile" 'rm "$GH_STATE/release.json"' "again, so nothing was uploaded"

# What gh is told, whatever the environment says.
new_case
export GH_HOST=github.example.com GH_REPO=github.example.com/someone/else
expect "GH_HOST and GH_REPO set" 0 "attached $name"
unset GH_HOST GH_REPO
new_case
attach uploaded ''
cp "$dmg" "$dir/served"
export GH_HOST=github.example.com GH_REPO=github.example.com/someone/else
expect "GH_HOST and GH_REPO set, downloading" 0 "is already on"
unset GH_HOST GH_REPO

# Attaching, and running it again.
new_case
expect "attach" 0 "attached $name to the v$version Release"
uploads "attach" 1
# The last argument is the copy, under the exact name, in a folder only this
# user can open.
want=$(printf '%s\n' --expect-version "$version" --expect-commit "$commit" --expect-build release)
if [[ $(sed '$d' "$dir/check.args") == "$want" &&
    $(tail -n 1 "$dir/check.args") == "$dir/tmp"/wineo-attach.*/"$name" ]]; then
    pass
else
    fail "the check got: $(cat "$dir/check.args")"
fi
if [[ $(cat "$dir/folder") == drwx------* ]]; then pass; else fail "the copy's folder: $(cat "$dir/folder")"; fi
published "attach"
no_copy "attach"
if jq -e --arg name "$name" --arg digest "$(digest_of "$dmg")" \
    'any(.assets[]; .name == $name and .digest == $digest)' "$dir/release.json" >/dev/null; then
    pass
else
    fail "attach: the Release doesn't have the image"
fi
expect "attach again" 0 "is already on the v$version Release"
uploads "attach again" 1

new_case
attach uploaded sha256:abcd
expect "a different file there" 1 "a published file never changes"
uploads "a different file there" 0

new_case
attach uploaded ''
cp "$dmg" "$dir/served"
expect "the same file, no SHA-256" 0 "is already on"
uploads "the same file, no SHA-256" 0
no_copy "the same file, no SHA-256"

new_case
attach uploaded ''
echo other >"$dir/served"
expect "a different file, no SHA-256" 1 "a published file never changes"

new_case
attach uploaded ''
touch "$dir/download-fails"
expect "no SHA-256 and no download" 1 "could not download $name"

new_case
attach starter ''
expect "an unfinished upload there" 1 "unfinished upload of $name"
also "an unfinished upload there" "$delete_command"
uploads "an unfinished upload there" 0

# What GitHub says after an upload.
upload_case() {
    new_case
    echo "$1" >"$dir/upload"
}

for mode in lost vanishes; do
    upload_case "$mode"
    expect "$mode" 1 "GitHub doesn't show $name on the v$version Release"
    also "$mode" "https://github.com/MeandrousShark/wineo/releases/tag/v$version"
    also "$mode" "Look at the Release page before running this again"
    no_copy "$mode"
done
upload_case error-but-there
expect "an error after the file arrived" 0 "reported an error, but $name is on"
upload_case unfinished
expect "an upload left unfinished" 1 "unfinished upload of $name"
also "an upload left unfinished" "$delete_command"
for mode in wrong-bytes someone-else; do
    upload_case "$mode"
    expect "$mode" 1 "isn't the file that was checked"
    also "$mode" "Check that nobody else attached it, then delete it by hand"
    also "$mode" "$delete_command"
done

upload_case nodigest
expect "uploaded with no SHA-256" 0 "attached $name"
if grep -q '^release download ' "$dir/gh.log"; then pass; else fail "no SHA-256 and no download"; fi
upload_case nodigest
touch "$dir/download-fails"
expect "uploaded, then no download" 1 "could not download $name"

new_case
touch "$dir/view-fails-3"
expect "GitHub gone after the upload" 1 "could not ask GitHub whether $name arrived"

# Paths.
new_case
cd "$dir/out"
expect "a bare file name" 0 "attached $name" "$version" "$name"
new_case
mkdir "$dir/-out"
mv "$dmg" "$dir/-out/"
cd "$dir"
expect "a folder that starts with a dash" 0 "attached $name" "$version" "-out/$name"
cd "$top"

# Across every case.
if ! grep -qE -- 'delete|--clobber|--show-token| -t( |$)' "$tmp"/case*/gh.log; then
    pass
else
    fail "gh was asked to delete, replace, or show the token"
fi
if [[ -z $(find "$tmp" -name git.log) ]]; then pass; else fail "git was called"; fi
if ! grep -q gho_ "$tmp/all-output"; then pass; else fail "a token was printed"; fi

echo "$((cases - failures)) of $cases cases behaved correctly"
[[ $failures -eq 0 ]]
