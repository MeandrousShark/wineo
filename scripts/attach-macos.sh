#!/bin/bash
# Attach the Mac disk image to a published GitHub Release. Run it on the Mac
# after scripts/macos-release.sh, so nothing is copied between machines.
#
# Usage: scripts/attach-macos.sh VERSION FILE
#
# FILE has to be wineo-VERSION-arm64-macos.dmg and pass check-macos-dmg.sh as a
# release build of the commit GitHub's tag names. Running it again is safe: the
# same file already attached is a success. It never deletes or replaces a file.
#
# Exits 2 on bad usage and 1 on a failed check or upload.
#
# It has to run with macOS's Bash 3.2 and BSD tools.
set -euo pipefail
unset CDPATH

repo=MeandrousShark/wineo

usage() {
    echo "usage: ${0##*/} VERSION FILE" >&2
    exit 2
}

die() {
    echo "${0##*/}: $*" >&2
    exit 1
}

sha_of() {
    local out
    out=$(shasum -a 256 <"$1") || return 1
    echo "${out%% *}"
}

# read_release: $release gets "DRAFT IMMUTABLE", then "STATE DIGEST NAME" for
# each file.
read_release() {
    release=$(gh release view "$tag" -R "$repo" --json isDraft,isImmutable,assets --jq '
        "\(.isDraft) \(.isImmutable)",
        (.assets[] | "\(.state) \(if (.digest // "") == "" then "-" else .digest end) \(.name)")')
}

# asset_of NAME: "STATE DIGEST" of that file on the Release, or nothing.
asset_of() {
    awk -v name="$1" 'NR > 1 && $3 == name { print $1, $2; exit }' <<<"$release"
}

# get_attached_sum DIGEST: $attached gets the SHA-256 of the attached file, from
# GitHub's digest, or from a download when it reports none.
get_attached_sum() {
    if [[ $1 == sha256:* ]]; then
        attached=${1#sha256:}
        return
    fi
    work=$(mktemp -d "${TMPDIR:-/tmp}/wineo-attach.XXXXXX") || return 1
    gh release download "$tag" -R "$repo" --pattern "$name" --dir "$work" || return 1
    attached=$(sha_of "$work/$name")
}

[[ $# -eq 2 ]] || usage
version=$1 file=$2
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || usage
tag=v$version
name=wineo-$version-arm64-macos.dmg
[[ ${file##*/} == "$name" ]] || die "the file has to be named $name, not ${file##*/}"
[[ -f $file ]] || die "there is no file $file"
# So the path can't be taken for an option, and always has a folder part.
[[ $file == /* ]] || file=./$file
script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)

work=
trap '[[ -z $work ]] || rm -rf "$work"' EXIT

command -v gh >/dev/null || die "gh isn't installed"
# Its output names the account and part of the token, so none of it is shown.
gh auth status --active --hostname github.com >/dev/null 2>&1 ||
    die "gh isn't logged in to github.com; run: gh auth login"

later="Keep $file and run this again later"
read_release || die "could not read the $tag Release. If CI hasn't published it yet, that's why. $later"
read -r draft immutable <<<"$release"
[[ $draft == false ]] || die "the $tag Release is still a draft, so CI hasn't published it. $later"
[[ $immutable == false ]] ||
    die "the $tag Release is immutable, so GitHub takes no new files for it"
# The list publish-packages.sh waits for.
expected=$("$script_dir/check-release-assets.sh" --list "$version") ||
    die "could not list the files of $tag"
while read -r asset; do
    [[ $(asset_of "$asset") == "uploaded "* ]] ||
        die "the $tag Release has no finished upload of $asset, so CI hasn't published it all. $later"
done <<<"$expected"$'\nSHA256SUMS'

# Asked of GitHub, since a local tag or the Gitea remote can differ from it.
ref=$(gh api "repos/$repo/git/ref/tags/$tag" --jq '"\(.object.type) \(.object.sha)"') ||
    die "could not read the tag $tag from GitHub"
read -r type sha <<<"$ref"
[[ $type == tag ]] || die "GitHub's $tag isn't an annotated tag"
object=$(gh api "repos/$repo/git/tags/$sha" --jq '"\(.object.type) \(.object.sha)"') ||
    die "could not read the tag $tag from GitHub"
read -r type commit <<<"$object"
[[ $type == commit ]] || die "GitHub's $tag doesn't point straight at a commit"

sum=$(sha_of "$file") || die "could not read $file"
"$script_dir/check-macos-dmg.sh" --expect-version "$version" --expect-commit "$commit" \
    --expect-build release "$file" || die "$file failed the check, so nothing was uploaded"
[[ $(sha_of "$file") == "$sum" ]] ||
    die "$file changed while it was being checked, so nothing was uploaded"

delete="gh release delete-asset $tag $name -R $repo"
found=$(asset_of "$name")
sent='' failed=''
if [[ -z $found ]]; then
    # From the file's folder, since gh reads a # in a path as the start of a
    # label. A failure can still leave the file there, so GitHub is asked next
    # either way.
    if (cd -- "${file%/*}/" && gh release upload "$tag" "$name" -R "$repo"); then
        sent=1
    else
        failed=1
    fi
    read_release || die "could not ask GitHub whether $name arrived. Keep $file and run this again"
    found=$(asset_of "$name")
    [[ -n $found ]] || die "$name was not attached. Keep $file and run this again"
fi

read -r state digest <<<"$found"
[[ $state == uploaded ]] || die "GitHub has an unfinished upload of $name, which was never published. Delete it with:
  $delete
then run this again"
get_attached_sum "$digest" ||
    die "could not download $name from the $tag Release to compare it. Keep $file and run this again"
if [[ $attached != "$sum" ]]; then
    [[ -z $sent ]] || die "the $name now on the $tag Release isn't the file that was checked. Delete it by hand:
  $delete"
    die "the $tag Release has a different $name, and a published file never changes"
fi

if [[ -n $sent ]]; then
    echo "attached $name to the $tag Release"
elif [[ -n $failed ]]; then
    echo "the upload reported an error, but $name is on the $tag Release and matches"
else
    echo "$name is already on the $tag Release"
fi
