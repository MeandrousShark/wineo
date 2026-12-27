#!/bin/bash
# Attach the Mac disk image to a published GitHub Release. Run it on the Mac
# after scripts/macos-release.sh, so nothing is copied between machines.
#
# Usage: scripts/attach-macos.sh VERSION FILE
#
# FILE has to be wineo-VERSION-arm64-macos.dmg and pass check-macos-dmg.sh as a
# release build of the commit GitHub's tag names. It's copied first, and only
# the copy is checked and uploaded. Running it again is safe: the same file
# already attached is a success. It never deletes or replaces a file.
#
# Exits 2 on bad usage and 1 on a failed check or upload.
#
# It has to run with macOS's Bash 3.2 and BSD tools.
set -euo pipefail
unset CDPATH

repo=MeandrousShark/wineo
# Every call names the host too, so GH_HOST or GH_REPO can't send one elsewhere.
export GH_HOST=github.com
unset GH_REPO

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

# read_release: $release gets "DRAFT IMMUTABLE", then a line of state, digest,
# and name for each file, split by tabs since a name can hold a space.
read_release() {
    release=$(gh release view "$tag" -R "github.com/$repo" --json isDraft,isImmutable,assets --jq '
        "\(.isDraft) \(.isImmutable)",
        (.assets[] | "\(.state)\t\(if (.digest // "") == "" then "-" else .digest end)\t\(.name)")')
}

# asset_of NAME: "STATE DIGEST" of that file on the Release, or nothing.
asset_of() {
    awk -F '\t' -v name="$1" 'NR > 1 && $3 == name { print $1, $2; exit }' <<<"$release"
}

# read_tag: $commit gets the commit of GitHub's annotated tag. It asks GitHub,
# since a local tag or the Gitea remote can differ from it.
read_tag() {
    local object type sha
    object=$(gh api --hostname github.com "repos/$repo/git/ref/tags/$tag" \
        --jq '"\(.object.type) \(.object.sha)"') || die "could not read the tag $tag from GitHub"
    read -r type sha <<<"$object"
    [[ $type == tag ]] || die "GitHub's $tag isn't an annotated tag"
    object=$(gh api --hostname github.com "repos/$repo/git/tags/$sha" \
        --jq '"\(.object.type) \(.object.sha)"') || die "could not read the tag $tag from GitHub"
    read -r type commit <<<"$object"
    [[ $type == commit ]] || die "GitHub's $tag doesn't point straight at a commit"
}

# get_attached_sum DIGEST: $attached gets the SHA-256 of the attached file, from
# GitHub's digest, or from a download when it reports none.
get_attached_sum() {
    if [[ $1 == sha256:* ]]; then
        attached=${1#sha256:}
        return
    fi
    mkdir "$work/attached" || return 1
    gh release download "$tag" -R "github.com/$repo" --pattern "$name" --dir "$work/attached" ||
        return 1
    attached=$(sha_of "$work/attached/$name")
}

[[ $# -eq 2 ]] || usage
version=$1 file=$2
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || usage
tag=v$version
name=wineo-$version-arm64-macos.dmg
[[ ${file##*/} == "$name" ]] || die "the file has to be named $name, not ${file##*/}"
[[ -f $file ]] || die "there is no file $file"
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
# A locked Release can still hold this file from an earlier run.
[[ $immutable == false || -n $(asset_of "$name") ]] ||
    die "the $tag Release is immutable, so GitHub takes no new files for it"
# The list publish-packages.sh waits for.
expected=$("$script_dir/check-release-assets.sh" --list "$version") ||
    die "could not list the files of $tag"
while read -r asset; do
    [[ $(asset_of "$asset") == "uploaded "* ]] ||
        die "the $tag Release has no finished upload of $asset, so CI hasn't published it all. $later"
done <<<"$expected"$'\nSHA256SUMS'

read_tag

# A private copy, so FILE changing from here on can't change what's published.
# mktemp makes the folder for this user alone.
work=$(mktemp -d "${TMPDIR:-/tmp}/wineo-attach.XXXXXX") || die "could not make a temporary folder"
copy=$work/$name
cp -- "$file" "$copy" || die "could not copy $file"
sum=$(sha_of "$copy") || die "could not read the copy of $file"
"$script_dir/check-macos-dmg.sh" --expect-version "$version" --expect-commit "$commit" \
    --expect-build release "$copy" || die "$file failed the check, so nothing was uploaded"

delete="gh release delete-asset $tag $name -R github.com/$repo"
found=$(asset_of "$name")
tried='' sent=''
if [[ -z $found ]]; then
    # The check takes a while, so the Release or the tag may have moved since.
    checked_release=$release checked_commit=$commit
    read_release || die "could not read the $tag Release again, so nothing was uploaded. $later"
    read_tag
    [[ $release == "$checked_release" && $commit == "$checked_commit" ]] ||
        die "the $tag Release or its tag changed during the check, so nothing was uploaded. Run this again"
    tried=1
    # From the copy's folder, since gh reads a # in a path as the start of a
    # label. A failure can still leave the file there, so GitHub is asked next
    # either way.
    if (cd -- "$work" && gh release upload "$tag" "$name" -R "github.com/$repo"); then
        sent=1
    fi
    read_release || die "could not ask GitHub whether $name arrived. Keep $file and run this again"
    found=$(asset_of "$name")
    [[ -n $found ]] ||
        die "GitHub doesn't show $name on the $tag Release. Look at the Release page before running this again:
  https://github.com/$repo/releases/tag/$tag"
fi

read -r state digest <<<"$found"
[[ $state == uploaded ]] || die "GitHub has an unfinished upload of $name, which was never published. Delete it with:
  $delete
then run this again"
get_attached_sum "$digest" ||
    die "could not download $name from the $tag Release to compare it. Keep $file and run this again"
if [[ $attached != "$sum" ]]; then
    [[ -z $tried ]] ||
        die "the $name now on the $tag Release isn't the file that was checked. Check that nobody else attached it, then delete it by hand:
  $delete"
    die "the $tag Release has a different $name, and a published file never changes"
fi

if [[ -n $sent ]]; then
    echo "attached $name to the $tag Release"
elif [[ -n $tried ]]; then
    echo "the upload reported an error, but $name is on the $tag Release and matches"
else
    echo "$name is already on the $tag Release"
fi
