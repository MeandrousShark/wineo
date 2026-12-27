#!/bin/bash
# Tests scripts/check-release-assets.sh against throwaway asset folders: the
# complete sets pass, and each way one can be wrong is refused for its own
# reason. Nothing here writes outside a temporary directory.
#
# Usage: scripts/test-release-assets.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
assets=$script_dir/check-release-assets.sh
checksums=$script_dir/write-checksums.sh

tmp=$(mktemp -d)
trap 'rm -rf "${tmp:?}"' EXIT

failures=0
cases=0

pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}

tarball=wineo-1.2.3-x86_64-linux.tar.gz
deb=wineo_1.2.3_amd64.deb
rpm=wineo-1.2.3-1.x86_64.rpm
vendored=wineo-1.2.3-vendored.tar.xz
latest_tarball=wineo-latest-x86_64-linux.tar.gz
latest_deb=wineo_latest_amd64.deb

sums() {
    rm -f "$dir/SHA256SUMS"
    "$checksums" "$dir"
}

# new_dir [--versioned-only]: a complete release in $dir.
n=0
new_dir() {
    n=$((n + 1))
    dir=$tmp/$n
    mkdir "$dir"
    local name
    for name in "$tarball" "$deb" "$rpm" "$vendored"; do
        echo "$name" >"$dir/$name"
    done
    if [[ ${1:-} != --versioned-only ]]; then
        cp "$dir/$tarball" "$dir/$latest_tarball"
        cp "$dir/$deb" "$dir/$latest_deb"
    fi
    sums
}

# run ARGS...: sets out and status.
run() {
    status=0
    out=$("$assets" "$@" 2>&1) || status=$?
}

# expect_ok NAME ARGS...
expect_ok() {
    run "${@:2}"
    if [[ $status -eq 0 ]]; then pass; else fail "$1: exit $status: $out"; fi
}

# expect_refused NAME STATUS REASON ARGS...
expect_refused() {
    run "${@:4}"
    if [[ $status -eq $2 ]] && grep -qF -- "$3" <<<"$out"; then
        pass
    else
        fail "$1: exit $status, want $2 and '$3': $out"
    fi
}

new_dir
expect_ok "six assets" 1.2.3 "$dir"
new_dir --versioned-only
expect_ok "four assets" --versioned-only 1.2.3 "$dir"

expect_refused "four assets where six belong" 1 "does not list exactly" 1.2.3 "$dir"
new_dir
expect_refused "six assets where four belong" 1 "does not list exactly" --versioned-only 1.2.3 "$dir"

for copy in "$latest_tarball" "$latest_deb"; do
    new_dir
    rm "$dir/$copy"
    sums
    expect_refused "$copy never made" 1 "does not list exactly" 1.2.3 "$dir"

    new_dir
    rm "$dir/$copy"
    expect_refused "$copy listed but gone" 1 "$copy: FAILED" 1.2.3 "$dir"

    # sums runs again, so the copy's own sum is right.
    new_dir
    echo other >>"$dir/$copy"
    sums
    expect_refused "$copy differs from its original" 1 "$copy is not the same as" 1.2.3 "$dir"
done

new_dir
echo extra >"$dir/wineo-extra.deb"
sums
expect_refused "an extra file" 1 "does not list exactly" 1.2.3 "$dir"

new_dir
echo changed >>"$dir/$rpm"
expect_refused "a wrong sum" 1 "$rpm: FAILED" 1.2.3 "$dir"

# Every name is still listed once, so only the sums check can catch it.
new_dir
sed -i "s/^[0-9a-f]*  $rpm\$/nonsense  $rpm/" "$dir/SHA256SUMS"
expect_refused "a malformed sum line" 1 "does not match SHA256SUMS" 1.2.3 "$dir"

new_dir
sed -i "s/^[0-9a-f]*  $rpm\$/# $rpm/" "$dir/SHA256SUMS"
expect_refused "a comment in place of a sum" 1 "does not list exactly" 1.2.3 "$dir"

new_dir
echo other >"$dir/$rpm other"
sed -i "/  $rpm\$/d" "$dir/SHA256SUMS"
(cd "$dir" && sha256sum "$rpm other" >>SHA256SUMS)
expect_refused "a longer name in place of an asset" 1 "does not list exactly" 1.2.3 "$dir"

new_dir
rm "$dir/SHA256SUMS"
expect_refused "no SHA256SUMS" 1 "no SHA256SUMS" 1.2.3 "$dir"
expect_refused "no folder" 1 "is not a directory" 1.2.3 "$tmp/nowhere"

listed=$("$assets" --list 1.2.3 | tr '\n' ' ')
if [[ $listed == "$tarball $deb $rpm $vendored $latest_tarball $latest_deb " ]]; then
    pass
else
    fail "--list: $listed"
fi
listed=$("$assets" --versioned-only --list 1.2.3 | tr '\n' ' ')
if [[ $listed == "$tarball $deb $rpm $vendored " ]]; then
    pass
else
    fail "--versioned-only --list: $listed"
fi

expect_refused "no arguments" 2 "usage:"
expect_refused "an empty version" 2 "usage:" --list ""
expect_refused "no folder argument" 2 "usage:" 1.2.3
expect_refused "a folder with --list" 2 "usage:" --list 1.2.3 "$dir"
expect_refused "an unknown option" 2 "usage:" --all 1.2.3 "$dir"

echo "$((cases - failures)) of $cases cases behaved correctly"
[[ $failures -eq 0 ]]
