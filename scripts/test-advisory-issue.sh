#!/bin/bash
# Runs scripts/advisory-issue.sh against a fake `gh` that writes down what it
# was asked, so nothing here touches GitHub or the network.
#
# Usage: scripts/test-advisory-issue.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
script=$script_dir/advisory-issue.sh

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

failures=0
cases=0
pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}

# The fake answers `issue list` with $FAKE_OPEN, keeps a copy of any body
# file, and logs every call, one argument list a line.
mkdir "$tmp/bin"
cat > "$tmp/bin/gh" <<'FAKE'
#!/bin/bash
printf '%s\n' "$*" >> "$FAKE_LOG"
if [ "$1 $2" = "issue list" ]; then
    printf '%s' "${FAKE_OPEN:-}"
    [ -z "${FAKE_OPEN:-}" ] || echo
fi
while [ "$#" -gt 0 ]; do
    if [ "$1" = "--body-file" ]; then
        cp "$2" "$FAKE_BODY"
    fi
    shift
done
[ -z "${FAKE_FAIL:-}" ] || exit 1
FAKE
chmod +x "$tmp/bin/gh"

export FAKE_LOG=$tmp/log FAKE_BODY=$tmp/body
# run OPEN CODE REPORT: sets $status, and leaves the log and the body behind.
run() {
    : > "$FAKE_LOG"
    rm -f "$FAKE_BODY"
    status=0
    FAKE_OPEN=$1 PATH="$tmp/bin:$PATH" "$script" "$2" "$3" > "$tmp/out" 2> "$tmp/err" || status=$?
}
logged() { grep -q -- "$1" "$FAKE_LOG"; }

report=$tmp/report
printf '%s\n' \
    $'\x1b[31merror[vulnerability]\x1b[0m: A deadlock' \
    '    ID: RUSTSEC-2026-0752' \
    '    Advisory: https://rustsec.org/advisories/RUSTSEC-2026-0752' \
    'error[unsound]: something else' \
    '    ID: RUSTSEC-2026-0101' \
    'a ``` fence' \
    'advisories FAILED' > "$report"
clean=$tmp/clean
echo 'advisories ok' > "$clean"
broken=$tmp/broken
echo 'error: failed to fetch advisory database' > "$broken"

# An advisory with no issue open makes the label and the issue.
run "" 1 "$report"
if [ "$status" -eq 0 ] && logged '^label create advisory ' && logged '^issue create --title A dependency has a security advisory --label advisory --body-file ' \
    && ! logged '^issue edit' && ! logged '^issue close'; then pass; else fail "new advisory: status $status, $(cat "$FAKE_LOG")"; fi
# Its text links each advisory once, in order, and has no color codes or
# fence from the report.
if [ "$(grep -c '^- \[RUSTSEC-' "$FAKE_BODY")" -eq 2 ] \
    && grep -q '^- \[RUSTSEC-2026-0101\](https://rustsec.org/advisories/RUSTSEC-2026-0101)$' "$FAKE_BODY" \
    && grep -q '^- \[RUSTSEC-2026-0752\](https://rustsec.org/advisories/RUSTSEC-2026-0752)$' "$FAKE_BODY" \
    && ! grep -q $'\x1b' "$FAKE_BODY" && [ "$(grep -c '```' "$FAKE_BODY")" -eq 2 ] \
    && grep -q '^error\[vulnerability\]: A deadlock$' "$FAKE_BODY"; then pass; else fail "issue text: $(cat "$FAKE_BODY")"; fi

# With the issue open, its text is rewritten and nothing is created or said.
run 41 1 "$report"
if [ "$status" -eq 0 ] && logged '^issue edit 41 --body-file ' && ! logged '^issue create' \
    && ! logged '^label create' && ! logged 'comment'; then pass; else fail "open issue: status $status, $(cat "$FAKE_LOG")"; fi

# A passing check closes the open issue, and does nothing without one.
run 41 0 "$clean"
if [ "$status" -eq 0 ] && logged '^issue close 41 --comment ' && ! logged '^issue edit'; then pass; else fail "fixed: status $status, $(cat "$FAKE_LOG")"; fi
run "" 0 "$clean"
if [ "$status" -eq 0 ] && [ "$(wc -l < "$FAKE_LOG")" -eq 1 ]; then pass; else fail "nothing to do: status $status, $(cat "$FAKE_LOG")"; fi

# A failure that names no advisory changes no issue, open or not.
run "" 1 "$broken"
if [ "$status" -eq 0 ] && [ "$(wc -l < "$FAKE_LOG")" -eq 1 ]; then pass; else fail "tool failure: status $status, $(cat "$FAKE_LOG")"; fi
run 41 1 "$broken"
if [ "$status" -eq 0 ] && [ "$(wc -l < "$FAKE_LOG")" -eq 1 ]; then pass; else fail "tool failure, issue open: status $status, $(cat "$FAKE_LOG")"; fi

# A long report is cut under GitHub's limit.
long=$tmp/long
{ echo 'ID: RUSTSEC-2026-0752'; head -c 200000 /dev/zero | tr '\0' 'x'; } > "$long"
run "" 1 "$long"
if [ "$status" -eq 0 ] && [ "$(wc -c < "$FAKE_BODY")" -lt 65536 ] && [ "$(tail -n 1 "$FAKE_BODY")" = '```' ]; then pass; else fail "long report: $(wc -c < "$FAKE_BODY") bytes"; fi

# gh failing fails the script.
: > "$FAKE_LOG"
status=0
FAKE_FAIL=1 FAKE_OPEN="" PATH="$tmp/bin:$PATH" "$script" 1 "$report" > /dev/null 2>&1 || status=$?
if [ "$status" -eq 1 ]; then pass; else fail "gh failure: status $status"; fi

# Bad usage.
for args in "" "1" "x $report" "1 $tmp/missing"; do
    status=0
    # shellcheck disable=SC2086
    PATH="$tmp/bin:$PATH" "$script" $args > /dev/null 2>&1 || status=$?
    if [ "$status" -eq 2 ]; then pass; else fail "usage '$args': status $status"; fi
done

echo "$((cases - failures)) of $cases cases passed"
[ "$failures" -eq 0 ]
