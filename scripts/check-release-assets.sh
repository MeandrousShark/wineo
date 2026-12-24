#!/bin/bash
# Check a release's assets in DIR: SHA256SUMS names exactly the files VERSION
# ships, every sum is right, and each fixed-name copy has the same bytes as its
# versioned file. release.yml and publish-packages.sh both use it, so the list
# is written only here.
#
# Usage: scripts/check-release-assets.sh [--versioned-only] VERSION DIR
#        scripts/check-release-assets.sh [--versioned-only] --list VERSION
#
# --versioned-only leaves the copies out, for releases from before they
# existed. --list prints the names SHA256SUMS has to hold.
#
# Exits 2 on bad usage and 1 on a failed check.
set -euo pipefail

usage() {
    echo "usage: ${0##*/} [--versioned-only] VERSION DIR" >&2
    echo "       ${0##*/} [--versioned-only] --list VERSION" >&2
    exit 2
}

die() {
    echo "${0##*/}: $*" >&2
    exit 1
}

versioned_only='' list=''
while (($# > 0)); do
    case $1 in
        --versioned-only) versioned_only=1 ;;
        --list) list=1 ;;
        -*) usage ;;
        *) break ;;
    esac
    shift
done
if [[ -n $list ]]; then
    [[ $# -eq 1 ]] || usage
else
    [[ $# -eq 2 ]] || usage
fi
version=$1
[[ -n $version ]] || usage

tarball=wineo-$version-x86_64-linux.tar.gz
deb=wineo_${version}_amd64.deb
latest_tarball=wineo-latest-x86_64-linux.tar.gz
latest_deb=wineo_latest_amd64.deb

assets=("$tarball" "$deb" "wineo-$version-1.x86_64.rpm" "wineo-$version-vendored.tar.xz")
[[ -n $versioned_only ]] || assets+=("$latest_tarball" "$latest_deb")

if [[ -n $list ]]; then
    printf '%s\n' "${assets[@]}"
    exit 0
fi

dir=$2
[[ -d $dir ]] || die "$dir is not a directory"
cd "$dir"
[[ -f SHA256SUMS ]] || die "no SHA256SUMS in $PWD"

# Only what sha256sum reads as a sum counts as listed. It skips a comment, even
# one that names an asset.
listed=$(sed -E '/^#/d; s/^[^ ]+ [ *]//' SHA256SUMS | sort)
[[ $listed == "$(printf '%s\n' "${assets[@]}" | sort)" ]] ||
    die "SHA256SUMS does not list exactly the expected assets:
$listed"

# --strict fails on a malformed line instead of skipping it.
if ! failed=$(sha256sum --strict -c SHA256SUMS 2>&1); then
    die "an asset does not match SHA256SUMS:
$(grep -v ': OK$' <<<"$failed")"
fi

# A copy can have a right sum of its own and still be another file.
same() { cmp -s "$1" "$2" || die "$1 is not the same as $2"; }
if [[ -z $versioned_only ]]; then
    same "$latest_tarball" "$tarball"
    same "$latest_deb" "$deb"
fi
