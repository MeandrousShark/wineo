#!/bin/bash
# Runs scripts/acceptance-library.sh into temporary folders and checks the
# refusals, the game count, that every game is described in the summary, and
# that two runs write the same library. Nothing here touches the real HOME
# or XDG directories, and no wineo binary is needed. Runs on Linux and macOS,
# with the bash and tools each comes with.
#
# Usage: scripts/test-acceptance-library.sh
# Exits non-zero if any case behaves wrongly.
set -euo pipefail
unset CDPATH

script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
script=$script_dir/acceptance-library.sh
system=$(uname -s)

tmp=$(mktemp -d)
# A run that stops mid-case can leave the 0300 folder behind, which rm can't
# enter.
trap 'chmod -R u+rwx "$tmp" 2>/dev/null; rm -rf "$tmp"' EXIT

failures=0
cases=0

pass() { cases=$((cases + 1)); }
fail() {
    cases=$((cases + 1))
    failures=$((failures + 1))
    echo "FAIL: $*" >&2
}

# expect_exit LABEL CODE ARG...: runs the script with ARGs and checks its exit
# status, leaving stdout and stderr in $tmp/out and $tmp/err.
expect_exit() {
    local label=$1 want=$2 got=0
    shift 2
    "$script" "$@" >"$tmp/out" 2>"$tmp/err" || got=$?
    if [[ $got -eq $want ]]; then
        pass
    else
        fail "$label: exit $got, wanted $want"
    fi
}

expect_exit "--help" 0 --help
if grep -q '^Usage:' "$tmp/out"; then pass; else fail "--help prints no usage"; fi
expect_exit "no arguments" 2
expect_exit "too many arguments" 2 "$tmp/a" "$tmp/b"

# A fresh folder works, and the game count matches the files and the summary.
expect_exit "new folder" 0 "$tmp/one"
envs=$(find "$tmp/one/config/environments" -name '*.toml' | wc -l)
envs=$((envs)) # macOS's wc pads the number
if [[ $envs -ge 40 ]]; then pass; else fail "only $envs games, wanted at least 40"; fi
rows=$(awk '/^Name /{t=1; next} t && NF==0{exit} t' "$tmp/out" | wc -l)
if grep -q "^Wrote $envs games to " "$tmp/out" && [[ $rows -eq $envs ]]; then
    pass
else
    fail "summary does not match $envs games"
fi
if [[ -f $tmp/one/config/library.toml && -x $tmp/one/games/long-running-test.sh ]]; then
    pass
else
    fail "library.toml or the long-running stub is missing"
fi

# What to do next: the command for the library everywhere, and the one for
# host/ only on Linux, since macOS ignores XDG_* and offers neither emulated
# nor Epic games.
program=wineo-gui
if [[ $system == Darwin ]]; then program=/Applications/wineo.app/Contents/MacOS/wineo-gui; fi
printf -v shown '%q' "$(realpath -- "$tmp/one")"
if [[ $(grep 'WINEO_PORTABLE_DIR=' "$tmp/out") == "Open it with: env WINEO_PORTABLE_DIR=$shown $program" ]]; then
    pass
else
    fail "the summary doesn't say how to open the library"
fi
if grep -q 'XDG_CONFIG_HOME=' "$tmp/out"; then host_command=Linux; else host_command=Darwin; fi
if [[ $host_command == "$system" ]]; then pass; else fail "the command for host/ is wrong for $system"; fi

# The script's own date arithmetic: a run of days over a month's end, and a
# session that ends on the next day.
marathon=$tmp/one/stats/wine-marathon-player.jsonl
if [[ $(wc -l <"$marathon") -eq 40 ]] &&
    [[ $(sed -n 1p "$marathon") == *'"started_at":"2026-09-20T18:00:00Z","ended_at":"2026-09-21T04:00:00Z"'* ]] &&
    [[ $(sed -n 12p "$marathon") == *'"started_at":"2026-10-01T18:00:00Z","ended_at":"2026-10-02T04:00:00Z"'* ]] &&
    [[ $(sed -n 40p "$marathon") == *'"started_at":"2026-10-29T18:00:00Z","ended_at":"2026-10-30T04:00:00Z"'* ]] &&
    grep -qF '"started_at":"2025-12-30T22:00:00Z","ended_at":"2025-12-30T23:00:00Z"' "$tmp/one/stats/gog-ember-signal.jsonl" &&
    grep -qF '"started_at":"2026-10-28T21:00:00Z","ended_at":"2026-10-29T00:00:00Z"' "$tmp/one/stats/gog-iron-harbor.jsonl"; then
    pass
else
    fail "the play sessions have wrong dates"
fi

# Every source detection input is present at least once.
for pattern in 'kind = "proxied"' 'kind = "native"' '^gog_id' '^heroic_id' 'store = "egs"' 'store = "amazon"' '^\[emulation\]'; do
    if grep -lq "$pattern" "$tmp"/one/config/environments/*.toml; then
        pass
    else
        fail "no game has $pattern"
    fi
done

# The macOS games (plan 0078): one of each kind of environment a Mac refuses
# that the patterns above don't cover, and one per CrossOver app on a bottle.
# A bottle is told by cxbottle.conf, and wineo runs only an arm64 one, with
# Preview set for crossover-preview.
for name in linux-proton linux-epic mac-crossover mac-crossover-preview; do
    file=$tmp/one/config/environments/$name.toml
    prefix=$tmp/one/prefixes/$name
    case $name in
        linux-proton) runner=GE-Proton99-99 holds=pfx/system.reg ;;
        linux-epic) runner=wine holds=system.reg ;;
        *) runner=${name#mac-} holds=cxbottle.conf ;;
    esac
    if grep -qxF "runner = \"$runner\"" "$file" && [[ -f $prefix/$holds ]]; then
        pass
    else
        fail "$name doesn't have the runner $runner and a prefix with $holds"
    fi
    if [[ $name != mac-* ]]; then
        if [[ -e $prefix/cxbottle.conf ]]; then fail "$name is on a bottle"; else pass; fi
    elif [[ $(sed -n 1p "$prefix/cxbottle.conf") == '[Bottle]' ]] &&
        grep -qxF '"WineArch" = "arm64"' "$prefix/cxbottle.conf" && grep -qxF '"Preview" = "1"' "$prefix/cxbottle.conf"; then
        pass
    else
        fail "$name's bottle isn't one its CrossOver could run"
    fi
done
if grep -qxF 'epic_id = "AppLinuxOnly"' "$tmp/one/config/environments/linux-epic.toml"; then
    pass
else
    fail "linux-epic has no epic_id"
fi

# A Wine game keeps its prefix outside the prefix root (plan 0070), for the
# environment page's Advanced section, and the prefix is built there.
custom=$tmp/one/config/environments/wine-custom-prefix.toml
if grep -qxF 'prefix = "custom-prefixes/wine-custom-prefix"' "$custom" 2>/dev/null &&
    [[ -f $tmp/one/custom-prefixes/wine-custom-prefix/system.reg ]]; then
    pass
else
    fail "no game with a custom prefix path"
fi

# The leftover prefixes (plan 0090): none has a config, only leftover-lost has
# playtime, and leftover-snapshots has two snapshots, which name it by a path
# that moves with the folder.
for name in leftover-plain leftover-lost leftover-snapshots; do
    if [[ -f $tmp/one/prefixes/$name/system.reg && -d $tmp/one/prefixes/$name/drive_c ]] &&
        ! grep -rqF "$name" "$tmp/one/config"; then
        pass
    else
        fail "$name isn't a prefix nothing in config/ names"
    fi
done
if [[ $(find "$tmp/one/stats" "$tmp/one/art" -name 'leftover-*') == "$tmp/one/stats/leftover-lost.jsonl" ]]; then
    pass
else
    fail "leftover-lost isn't the only leftover with something kept"
fi
snapshots=$tmp/one/prefixes/.wineo-snapshots
if [[ $(ls -A "$snapshots") == leftover-saga ]] &&
    [[ $(grep -lF '"prefix":"prefixes/leftover-snapshots"' "$snapshots"/leftover-saga/*/manifest.json | wc -l) -eq 2 ]]; then
    pass
else
    fail "leftover-snapshots doesn't have its two snapshots"
fi

# The panel banners (plan 0083): three different PNGs, each named in its
# game's art.toml.
sums=''
for name in banner-light banner-dark banner-busy; do
    art=$tmp/one/art/$name
    if [[ $(head -c 4 "$art/hero.png" 2>/dev/null | tail -c 3) == PNG ]] &&
        grep -qxF '[hero]' "$art/art.toml" && grep -qxF 'file = "hero.png"' "$art/art.toml"; then
        pass
    else
        fail "$name has no panel banner"
    fi
    sums+=$(cksum "$art/hero.png" 2>/dev/null | cut -d " " -f 1 || true)$'\n'
done
if [[ $(sort -u <<<"${sums%$'\n'}" | wc -l) -eq 3 ]]; then pass; else fail "two panel banners are the same"; fi

# The search games (plan 0069): each title is there, and the file holding it
# has a name that doesn't give the searches away, so a hit comes from the
# title. Grand Tidal Armada IV carries strategy for the --tag check, and
# Quill Yonder Pavilion is hidden, for the hidden match note.
for title in 'Grand Tidal Armada IV' 'Sky-Runner' 'StarForge II' 'Quill Yonder Pavilion'; do
    file=$(grep -lxF "title = \"$title\"" "$tmp"/one/config/environments/*.toml || true)
    name=$(basename -- "$file" .toml)
    if [[ $(wc -l <<<"$file") -eq 1 && -n $file ]] && ! grep -qiE 'gta|tidal|armada|sky|runner|star|forge|qyp|quill|yonder|pavilion' <<<"$name"; then
        pass
    else
        fail "no single game titled $title with a name that doesn't spell it: ${file:-none}"
    fi
done
if grep -qxF 'tags = ["game", "strategy"]' "$tmp/one/config/environments/wine-search-numerals.toml"; then
    pass
else
    fail "Grand Tidal Armada IV isn't tagged strategy"
fi
if awk '/^\[environments\.wine-search-hidden\]$/{t=1; next} /^\[/{t=0} t && /^hidden = true$/{found=1} END{exit !found}' \
    "$tmp/one/config/library.toml"; then
    pass
else
    fail "Quill Yonder Pavilion isn't hidden"
fi

# The hook games (plan 0077). hook_text FILE KEY prints a hook's command from
# the file, whether it is on one line or over several.
hook_text() {
    awk -v key="$2" '
        $0 ~ "^" key " = \x27\x27\x27$" { open = 1; next }
        open && $0 == "\x27\x27\x27" { exit }
        open { print; next }
        index($0, key " = \x27") == 1 { line = substr($0, length(key) + 5); sub(/\x27$/, "", line); print line; exit }
    ' "$1"
}
envs_dir=$tmp/one/config/environments
for name in hooks-wine-all hooks-native-sleep hooks-steam-all hooks-several-lines hooks-target-own; do
    for key in before started; do
        if [[ -n $(hook_text "$envs_dir/$name.toml" "$key") ]] &&
            sh -n -c "$(hook_text "$envs_dir/$name.toml" "$key")" 2>/dev/null; then
            pass
        else
            fail "$name has no usable $key hook"
        fi
    done
done
for name in hooks-wine-all hooks-native-sleep hooks-steam-all hooks-target-own; do
    if [[ -n $(hook_text "$envs_dir/$name.toml" after) ]]; then pass; else fail "$name has no after hook"; fi
    # A table, ahead of any target, so the keys belong to the environment.
    if awk '/^\[hooks\]$/ { t = 1 } /^\[targets/ { exit } END { exit !t }' "$envs_dir/$name.toml"; then
        pass
    else
        fail "$name's [hooks] isn't an environment table"
    fi
done
# A native game with a started hook that sleeps, and a stub that stays up too.
if [[ $(hook_text "$envs_dir/hooks-native-sleep.toml" started) == *'; sleep 600' ]] &&
    grep -qx 'exec sleep 600' "$tmp/one/games/hooks-native-sleep.sh"; then
    pass
else
    fail "hooks-native-sleep doesn't have a sleeping started hook and a running game"
fi
# The panel's games (plan 0087): one that ignores a polite stop after filling
# its log, one that ends by itself, and one whose hooks at both ends are slow.
stubborn=$tmp/one/games/panel-stubborn.sh
if sh -n "$stubborn" && grep -qxF "trap '' TERM HUP INT" "$stubborn" &&
    [[ $(sed '/^exec sleep/d' "$stubborn" | sh | wc -l) -eq 300 ]]; then
    pass
else
    fail "panel-stubborn doesn't ignore a stop and print 300 lines"
fi
if grep -qx 'exec sleep 15' "$tmp/one/games/panel-quits.sh"; then pass; else fail "panel-quits doesn't end by itself"; fi
if [[ $(hook_text "$envs_dir/panel-slow-hooks.toml" before) == *'; sleep 60' &&
    $(hook_text "$envs_dir/panel-slow-hooks.toml" after) == *'; sleep 120' ]]; then
    pass
else
    fail "panel-slow-hooks' hooks aren't slow"
fi
if grep -qxF 'kind = "proxied"' "$envs_dir/hooks-steam-all.toml"; then pass; else fail "hooks-steam-all isn't a Steam game"; fi
# The several-line hook is over three lines, and the others stay on one.
if [[ $(hook_text "$envs_dir/hooks-several-lines.toml" before | wc -l) -eq 3 &&
    $(hook_text "$envs_dir/hooks-wine-all.toml" before | wc -l) -eq 1 ]]; then
    pass
else
    fail "hooks-several-lines' before isn't over three lines, or hooks-wine-all's is"
fi
# A target with its own table, and one with hooks = false.
if grep -qxF '[targets.game.hooks]' "$envs_dir/hooks-target-own.toml" &&
    awk '/^\[targets\.server\]$/ { t = 1; next } /^\[/ { t = 0 } t && /^hooks = false$/ { found = 1 } END { exit !found }' \
        "$envs_dir/hooks-target-own.toml"; then
    pass
else
    fail "hooks-target-own has no target with its own hooks table and one with hooks = false"
fi
# The hooks run, and each leaves its line in the log the game's launch would.
mkdir "$tmp/hookrun"
for key in before started; do
    WINEO_HOOK=$key WINEO_PORTABLE_DIR=$tmp/hookrun sh -c "$(hook_text "$envs_dir/hooks-several-lines.toml" "$key")" || true
done
if [[ $(grep -c ' hooks-several-lines ' "$tmp/hookrun/hook-markers.log") -eq 3 ]]; then
    pass
else
    fail "the several-line hooks didn't leave three marker lines"
fi

# no_leftovers LABEL PARENT: a refusal must not leave its work folder behind.
no_leftovers() {
    if [[ -z $(find "$2" -maxdepth 1 -name '.acceptance-library.*') ]]; then
        pass
    else
        fail "$1: a work folder was left in $2"
    fi
}

# fingerprint DIR: every path, mode, link target, and content hash under DIR,
# so a change to a single byte shows.
if [[ $system == Darwin ]]; then
    paths_and_modes() { find . -exec stat -f '%N %Lp %Y' {} +; }
    hashes() { find . -type f -exec env LC_ALL=C shasum -a 256 {} +; }
else
    paths_and_modes() { find . -printf '%p %m %l\n'; }
    hashes() { find . -type f -exec sha256sum {} +; }
fi
fingerprint() { (cd "$1" && { paths_and_modes && hashes; } | sort); }

# refused LABEL PARENT TARGET...: the script refuses TARGET (and leaves it
# untouched), without leaving a work folder in PARENT.
refused() {
    local label=$1 parent=$2 target=$3 before after
    before=$(fingerprint "$target")
    expect_exit "$label" 1 "$target"
    after=$(fingerprint "$target")
    if [[ $before == "$after" ]]; then pass; else fail "$label: the folder changed"; fi
    no_leftovers "$label" "$parent"
}

# A second run into the same folder refuses and changes nothing, byte for byte.
refused "non-empty folder" "$tmp" "$tmp/one"
if grep -q 'not empty' "$tmp/err"; then pass; else fail "refusal does not say the folder is not empty"; fi

# The generated library has no path of the work folder baked in.
if grep -rqF '.acceptance-library.' "$tmp/one"; then
    fail "the work folder's name ended up in the library"
else
    pass
fi

# A folder holding only a hidden file is not empty.
mkdir "$tmp/hidden"
echo keep >"$tmp/hidden/.keep"
refused "hidden file only" "$tmp" "$tmp/hidden"

# A folder that can't be listed fails closed. (As root the listing works, and
# the file inside still makes it non-empty, so it is refused either way.)
mkdir "$tmp/locked"
echo keep >"$tmp/locked/sentinel"
chmod 0300 "$tmp/locked"
expect_exit "unreadable folder" 1 "$tmp/locked"
if [[ $EUID -ne 0 ]]; then
    if grep -q "can't list" "$tmp/err"; then pass; else fail "an unreadable folder was not refused as unlistable"; fi
fi
chmod 0700 "$tmp/locked"
if [[ $(cat "$tmp/locked/sentinel") == keep && $(find "$tmp/locked" -mindepth 1 | wc -l) -eq 1 ]]; then
    pass
else
    fail "an unreadable folder was changed"
fi
no_leftovers "unreadable folder" "$tmp"

# A symlink is refused even when it points at an empty folder, since the
# rename wouldn't replace it, and what it points at is left alone.
mkdir "$tmp/target-full" "$tmp/target-empty"
echo keep >"$tmp/target-full/sentinel"
ln -s target-full "$tmp/link-full"
ln -s target-empty "$tmp/link-empty"
ln -s nowhere "$tmp/link-dangling"
before=$(fingerprint "$tmp/target-full")
expect_exit "symlink to a non-empty folder" 1 "$tmp/link-full"
expect_exit "symlink to a non-empty folder, trailing slash" 1 "$tmp/link-full/"
expect_exit "symlink to an empty folder" 1 "$tmp/link-empty"
expect_exit "dangling symlink" 1 "$tmp/link-dangling"
if [[ $before == "$(fingerprint "$tmp/target-full")" && -z $(ls -A "$tmp/target-empty") && ! -e $tmp/nowhere ]]; then
    pass
else
    fail "a symlink target was changed"
fi
no_leftovers "symlinks" "$tmp"

# A parent that doesn't exist is refused and not created.
expect_exit "missing parent" 1 "$tmp/no/such/parent/lib"
if [[ ! -e $tmp/no ]]; then pass; else fail "the missing parent was created"; fi

# Names with nothing to create.
expect_exit "dot" 1 .
expect_exit "dot dot" 1 ..
expect_exit "root" 1 /

# A parent whose name ends in a newline, beside one without it: refused, and
# not taken for the other.
mkdir "$tmp/twin" "$tmp/twin"$'\n'
expect_exit "parent ending in a newline" 1 "$tmp/twin"$'\n/lib'
if [[ -z $(ls -A "$tmp/twin") && -z $(ls -A "$tmp/twin"$'\n') ]]; then pass; else fail "a parent ending in a newline was written to"; fi
got=0
(cd "$tmp/twin"$'\n' && "$script" lib) >/dev/null 2>"$tmp/err" || got=$?
if [[ $got -eq 1 && -z $(ls -A "$tmp/twin"$'\n') ]] && grep -q "can't hold a quote" "$tmp/err"; then
    pass
else
    fail "a working folder ending in a newline: exit $got"
fi

# A path the imported emulated game's TOML string can't hold is refused
# and leaves nothing behind.
for name in 'quote"d' 'back\slash' $'new\nline' $'tab\there'; do
    printf -v shown '%q' "$name"
    expect_exit "unquotable folder name $shown" 1 "$tmp/$name"
    if grep -q "can't hold a quote, backslash, or control character" "$tmp/err"; then
        pass
    else
        fail "$shown: refusal doesn't say why"
    fi
    if [[ -e $tmp/$name ]]; then fail "$shown: the folder was made"; else pass; fi
    no_leftovers "unquotable folder name $shown" "$tmp"
done

# A race, reproduced by an exported `ls` that changes DIR right after the
# listing, which is the moment the early check can no longer be trusted. The
# rename still refuses, and the new content in DIR and what a swapped-in
# symlink points at survive.
# shellcheck disable=SC2016 # expanded later, by the shell that evals it
race_ls='ls() { command ls "$@"; local rc=$?; case ${RACE:-} in
    link) rmdir -- "$RACE_DIR"; ln -s -- "$RACE_TARGET" "$RACE_DIR" ;;
    file) echo late >"$RACE_DIR/late" ;;
    esac; return $rc; }'
mkdir "$tmp/race-victim"
echo keep >"$tmp/race-victim/sentinel"
before=$(fingerprint "$tmp/race-victim")
mkdir "$tmp/race-link"
got=0
(
    eval "$race_ls"
    export -f ls
    RACE=link RACE_DIR=$tmp/race-link RACE_TARGET=$tmp/race-victim "$script" "$tmp/race-link" >/dev/null 2>"$tmp/err"
) || got=$?
if [[ $got -eq 1 && -L $tmp/race-link && $before == "$(fingerprint "$tmp/race-victim")" ]]; then
    pass
else
    fail "a symlink swapped in after the check: exit $got, victim or link changed"
fi
mkdir "$tmp/race-file"
got=0
(
    eval "$race_ls"
    export -f ls
    RACE=file RACE_DIR=$tmp/race-file "$script" "$tmp/race-file" >/dev/null 2>"$tmp/err"
) || got=$?
if [[ $got -eq 1 && $(cat "$tmp/race-file/late") == late && $(find "$tmp/race-file" -mindepth 1 | wc -l) -eq 1 ]]; then
    pass
else
    fail "a file added after the check: exit $got, folder changed"
fi
no_leftovers "races" "$tmp"

# A file in the way, and an empty existing folder (trailing slash too).
: >"$tmp/file"
expect_exit "a file in the way" 1 "$tmp/file"
mkdir "$tmp/empty"
expect_exit "an empty existing folder" 0 "$tmp/empty/"
if [[ -f $tmp/empty/config/library.toml && -d $tmp/empty/games ]]; then pass; else fail "the empty folder was not filled"; fi
no_leftovers "success" "$tmp"

# Fixed dates: two runs write the same bytes. The one file that names its
# folder is the imported emulated game, whose ROM argument must be absolute,
# so it's compared with the folder as DIR. The ratings and the anti-cheat list
# are dated from the run, so they're compared without their dates.
tekken=host/config/wineo/environments/tekken-3.toml
placeheld() {
    local dir text
    dir=$(realpath -- "$1")
    text=$(<"$1/$tekken")
    printf '%s\n' "${text//"$dir"/DIR}"
}
saved=host/cache/wineo/details
undated() {
    sed -E 's/"(fetched|ask_again)":"[^"]*"/"\1":"DATE"/g' "$1/$saved"/protondb-*.json "$1/$saved/anticheat.json"
}
fixed() { fingerprint "$1" | grep -vE "  \./($tekken|$saved/(protondb-[0-9]+|anticheat)\.json)\$"; }
if diff <(fixed "$tmp/one") <(fixed "$tmp/empty") >/dev/null &&
    diff <(undated "$tmp/one") <(undated "$tmp/empty") >/dev/null &&
    diff <(placeheld "$tmp/one") <(placeheld "$tmp/empty") >/dev/null; then
    pass
else
    fail "two runs wrote different libraries"
fi
named=$(grep -rlF "$(realpath -- "$tmp/one")" "$tmp/one" || true)
if [[ $named == "$tmp/one/$tekken" ]] && grep -qF '"DIR/host/roms/' < <(placeheld "$tmp/one"); then
    pass
else
    fail "files other than $tekken name the folder: $named"
fi
# Its rom is stored with home as `~`, as an import writes it.
if grep -qxF 'rom = "~/roms/duckstation/Tekken 3 (USA).chd"' "$tmp/one/$tekken"; then
    pass
else
    fail "$tekken doesn't store its rom under ~"
fi

# The panel's details (plan 0094): each saved file is named after its id's
# SHA-256, is JSON, and belongs to a game in host/, and one game has none.
if [[ $system == Darwin ]]; then hash_of() { shasum -a 256; }; else hash_of() { sha256sum; }; fi
host=$tmp/one/host
for game in "steam app_id 1145360 details-steam -en" "gog gog_id 1207664643 details-gog" \
    "epic epic_id AppHotel details-epic" "steam app_id 413150 details-old -en" \
    "steam app_id 105600 details-many-genres -en" "steam app_id 431960 details-no-genre -en"; do
    read -r store key id name suffix <<<"$game"
    hash=$(printf '%s' "$id" | hash_of)
    file=$host/cache/wineo/details/$store-${hash%% *}$suffix.json
    if grep -qxF "$key = \"$id\"" "$host/config/wineo/environments/$name.toml" &&
        grep -qF "\"store\":\"$store\",\"id\":\"$id\"" "$file" &&
        perl -MJSON::PP -0777 -ne 'exit !eval { JSON::PP->new->utf8->decode($_) }' "$file"; then
        pass
    else
        fail "$name has no saved details wineo would read"
    fi
done
if [[ $(find "$host/cache/wineo/details" -type f | wc -l) -eq 23 && -f $host/cache/wineo/gog-product-1207664643.json ]] &&
    grep -qxF 'app_id = "570"' "$host/config/wineo/environments/details-none.toml"; then
    pass
else
    fail "there are details too many, or no GOG product or details-none"
fi
# Nothing answers the question there, and the bar has games to count.
if [[ $(grep -lxE 'gog_id = "99999999[0-9]{2}"' "$host"/config/wineo/environments/details-fill-*.toml | wc -l) -eq 15 &&
    $(grep -cF '[details]' "$host/config/wineo/library.toml") -eq 0 ]]; then
    pass
else
    fail "the question or the progress bar wouldn't show in host/"
fi

# The rated games (plan 0100): each has every answer saved, so wineo needn't
# ask, and each Steam or GOG id's file is named after its hash.
details=$host/cache/wineo/details
for game in "rated-platinum 620" "rated-gold 1245620" "rated-silver 271590" "rated-bronze 377160" \
    "rated-borked 1172470" "rated-pending 3999990201" "rated-no-reports 3999990202"; do
    read -r name id <<<"$game"
    hash=$(printf '%s' "$id" | hash_of)
    if grep -qxF "app_id = \"$id\"" "$host/config/wineo/environments/$name.toml" &&
        grep -qF "\"id\":\"$id\"" "$details/steam-${hash%% *}-en.json" &&
        grep -qF "\"app_id\":$id," "$details/protondb-$id.json"; then
        pass
    else
        fail "$name has an answer missing"
    fi
done
hash=$(printf '%s' 99999999801 | hash_of)
if [[ -f $details/gog-${hash%% *}.json && -f $details/number-gog-${hash%% *}.json ]]; then
    pass
else
    fail "rated-unmatched has an answer missing"
fi
for file in "$details"/*.json; do
    if perl -MJSON::PP -0777 -ne 'exit !eval { JSON::PP->new->utf8->decode($_) }' "$file"; then
        pass
    else
        fail "$file isn't JSON"
    fi
done
# Ratings and the anti-cheat list aren't asked about again at once. wineo takes
# a time more than 7 days ahead for a wrong clock and asks right away, so each
# is ahead of now by less than that. These timestamps sort as text.
utc() {
    if [[ $system == Darwin ]]; then date -u -r "$1" +%Y-%m-%dT%H:%M:%SZ; else date -u -d "@$1" +%Y-%m-%dT%H:%M:%SZ; fi
}
now=$(date +%s)
today=$(utc "$now")
week=$(utc $((now + 7 * 86400)))
for file in "$details"/protondb-*.json "$details/anticheat.json"; do
    fetched=$(sed -nE 's/.*"fetched":"([^"]*)".*/\1/p' "$file")
    again=$(sed -nE 's/.*"ask_again":"([^"]*)".*/\1/p' "$file")
    if [[ -n $fetched && ! $fetched > $today && $again > $today && $again < $week ]] &&
        grep -qF '"failures":0,' "$file"; then
        pass
    else
        fail "wineo would ask about ${file##*/} at once: fetched $fetched, again $again"
    fi
done
# Those Play asks about can start, one is on the list by each way, and one was
# accepted.
for name in anticheat-by-number anticheat-by-title anticheat-accepted; do
    if [[ -f $host/prefixes/$name/drive_c/Games/$name/game.exe ]] &&
        grep -qxF 'runner = "fake"' "$host/config/wineo/environments/$name.toml"; then
        pass
    else
        fail "$name can't start"
    fi
done
if grep -qF '"steam":1172470' "$details/anticheat.json" &&
    grep -qxF 'app_id = "1172470"' "$host/config/wineo/library.toml" &&
    grep -qF '"name":"Ranked Arena 9000"' "$details/anticheat.json" &&
    grep -qxF 'anticheat_accepted = ["old-grudge"]' "$host/config/wineo/library.toml"; then
    pass
else
    fail "a warned or accepted game isn't on the list"
fi

# A tool that fails part way stops the script, with an empty DIR left empty and
# no work folder left. Each tool is a stub that counts its calls and fails one of
# them: first none, to learn how many there are, then the first and the last.
# rm is left out, since only the cleanup uses it, and so is macOS's rename,
# which the races above cover.
mkdir "$tmp/stubs" "$tmp/calls" "$tmp/broken"
tools=(uname basename dirname realpath ls mktemp mkdir chmod ln cp cat touch base64 awk wc date)
if [[ $system != Darwin ]]; then tools+=(mv); fi
for tool in "${tools[@]}"; do
    {
        echo '#!/bin/bash'
        printf 'tool=%q real=%q calls=%q\n' "$tool" "$(command -v "$tool")" "$tmp/calls"
        cat <<'STUB'
n=0
if [[ -e $calls/$tool ]]; then read -r n <"$calls/$tool"; fi
echo $((n + 1)) >"$calls/$tool"
if [[ $FAIL_TOOL == "$tool" && $FAIL_AT -eq $((n + 1)) ]]; then
    echo "$tool: made to fail" >&2
    exit 1
fi
exec "$real" "$@"
STUB
    } >"$tmp/stubs/$tool"
    chmod +x "$tmp/stubs/$tool"
done
# with_failure TOOL N DIR: runs the script into DIR with TOOL's Nth call failing.
with_failure() {
    rm -f "$tmp/calls"/*
    mkdir "$3"
    FAIL_TOOL=$1 FAIL_AT=$2 PATH=$tmp/stubs:$PATH "$script" "$3" >/dev/null 2>"$tmp/err"
}
if with_failure none 0 "$tmp/broken/none"; then pass; else fail "the script fails with counting stubs"; fi
mkdir "$tmp/counts"
cp "$tmp/calls"/* "$tmp/counts/"
for tool in "${tools[@]}"; do
    if [[ ! -e $tmp/counts/$tool ]]; then
        fail "$tool is never called, so its stub checks nothing"
        continue
    fi
    for at in 1 "$(cat "$tmp/counts/$tool")"; do
        if with_failure "$tool" "$at" "$tmp/broken/lib"; then
            fail "$tool failing at call $at didn't stop the script"
        elif [[ -n $(ls -A "$tmp/broken/lib") ]] || ! grep -qE "$tool: made to fail|can't list" "$tmp/err"; then
            fail "$tool failing at call $at left a library, or something else failed first"
        else
            pass
        fi
        rm -rf "$tmp/broken/lib"
        no_leftovers "$tool failing at call $at" "$tmp/broken"
    done
done

# Ctrl+C, sent to the whole process group as a terminal does, right after the
# work folder is made and before the script knows its name.
cat >"$tmp/stubs/mktemp" <<STUB
#!/bin/bash
"$(command -v mktemp)" "\$@"
kill -INT 0
STUB
got=0
PATH=$tmp/stubs:$PATH FAIL_TOOL='' FAIL_AT=0 perl -e 'setpgrp(0, 0); exec @ARGV' "$script" "$tmp/broken/lib" >/dev/null 2>&1 || got=$?
if [[ $got -eq 1 && ! -e $tmp/broken/lib ]]; then pass; else fail "Ctrl+C at mktemp: exit $got"; fi
no_leftovers "Ctrl+C at mktemp" "$tmp/broken"

# A leading dash, in the folder's name and its parent's, a space, and a plus.
# The parent isn't found through CDPATH either.
mkdir -p "$tmp/odd/-pa rent+" "$tmp/cdpath/-pa rent+"
for args in "-- -lib" "-lib2" "-- -pa rent+/lib" "-pa rent+/lib2"; do
    name=${args#-- }
    words=("$name")
    if [[ $name != "$args" ]]; then words=(-- "$name"); fi
    got=0
    (cd "$tmp/odd" && CDPATH=$tmp/cdpath "$script" "${words[@]}") >/dev/null 2>"$tmp/err" || got=$?
    if [[ $got -eq 0 && -f $tmp/odd/$name/config/library.toml ]]; then
        pass
    else
        fail "$args: exit $got: $(cat "$tmp/err")"
    fi
done
if [[ -z $(ls -A "$tmp/cdpath/-pa rent+") ]]; then pass; else fail "the library went through CDPATH"; fi
no_leftovers "odd names" "$tmp/odd/-pa rent+"

# A relative path works from another folder and lands there.
mkdir "$tmp/cwd"
if (cd "$tmp/cwd" && "$script" rel >/dev/null 2>&1); then pass; else fail "a relative folder failed"; fi
if [[ -f $tmp/cwd/rel/config/library.toml ]]; then pass; else fail "a relative folder was not written in place"; fi

echo "$((cases - failures)) of $cases cases behaved correctly"
[[ $failures -eq 0 ]]
