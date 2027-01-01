#!/bin/bash
# Keep one GitHub issue open while a locked dependency has a security
# advisory, for the daily advisory watch (.github/workflows/advisory-watch.yml).
#
# Usage: scripts/advisory-issue.sh CODE REPORT
#   CODE    cargo-deny's exit code from `check advisories`
#   REPORT  the file holding what it printed
#
# With advisories in REPORT it opens the issue, or rewrites the open one's
# text without a new comment, so a day with no change notifies nobody. With
# CODE 0 it closes the open issue. A failure that names no advisory, such as a
# download that didn't work, touches no issue.
#
# Needs gh, logged in through GH_TOKEN, and GH_REPO. Exits 2 on bad usage and
# 1 when gh fails.
set -euo pipefail

label=advisory
title="A dependency has a security advisory"
# GitHub refuses an issue body over 65536 characters.
limit=40000

if [ "$#" -ne 2 ] || ! [[ $1 =~ ^[0-9]+$ ]] || [ ! -f "$2" ]; then
    echo "usage: $0 CODE REPORT" >&2
    exit 2
fi
code=$1
report=$2

open=$(gh issue list --state open --label "$label" --json number --jq '.[0].number // empty')

if [ "$code" -eq 0 ]; then
    if [ -n "$open" ]; then
        gh issue close "$open" --comment "Today's check found no advisory against the locked dependencies."
        echo "closed issue $open"
    fi
    exit 0
fi

ids=$(grep -o 'RUSTSEC-[0-9]\{4\}-[0-9]\{4\}' "$report" | sort -u || true)
if [ -z "$ids" ]; then
    echo "cargo-deny failed without naming an advisory; no issue changed" >&2
    exit 0
fi

body=$(mktemp)
trap 'rm -f "$body"' EXIT
{
    echo "The daily check found advisories against the dependencies in \`Cargo.lock\` on \`main\`:"
    echo
    while read -r id; do
        echo "- [$id](https://rustsec.org/advisories/$id)"
    done <<< "$ids"
    echo
    echo "A release can't be built until each is fixed or listed in \`deny.toml\`. This text is rewritten every day until then, and the issue closes itself once the check passes."
    echo
    echo '```'
    # Color codes and a closing fence in the report would break the block.
    # shellcheck disable=SC2016
    head -c "$limit" "$report" | sed -e 's/\x1b\[[0-9;]*m//g' -e 's/```/` ` `/g'
    echo
    echo '```'
} > "$body"

if [ -n "$open" ]; then
    gh issue edit "$open" --body-file "$body"
    echo "updated issue $open"
else
    gh label create "$label" --color B60205 --description "A locked dependency has a security advisory" --force
    gh issue create --title "$title" --label "$label" --body-file "$body"
fi
