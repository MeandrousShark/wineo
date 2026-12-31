/// Stands in for `cmd /c FILE.bat` with one of wineo's Galaxy setup batch
/// files: `@echo off`, `cd /d "DIR"`, `"PROGRAM" ARGS`, and
/// `>"CODE" echo %ERRORLEVEL%`. Like cmd in a batch file, it expands each
/// `%NAME%` once from its environment, an unset one to nothing, so a missing
/// variable fails as it would for real. It appends the program, folder, and
/// arguments, tab-separated, to `${FAKE_CMD_LOG:-$WINEPREFIX/fake-cmd.log}`.
/// A program that isn't there gets 9009; otherwise the code is in
/// `PROGRAM.exit` beside it (0 without one), and `PROGRAM.nocode` beside it
/// means no code file is written. When the program is msiexec, the package
/// after `/i` counts as it. The host gets the low 8 bits.
///
/// A macro, so `FAKE_WINE` and `FAKE_UMU` can include it with `concat!`.
macro_rules! fake_cmd {
    () => {
        r#"fake_cmd() {
    # Wine sets it for every program.
    : "${SystemRoot:=C:\\windows}"
    fake_unix() { printf '%s' "$1" | sed 's/^[Zz]://; s/\\/\//g'; }
    # Expands each %NAME% once from the environment, as cmd does in a batch
    # file: an unset one is empty, `%%` is `%`, and what a value holds is
    # never expanded again.
    fake_expand() {
        rest=$1
        expanded=
        while :; do
            case $rest in
            *%*%*) ;;
            *) break ;;
            esac
            expanded=$expanded${rest%%\%*}
            rest=${rest#*%}
            name=${rest%%\%*}
            rest=${rest#*%}
            case $name in
            '') expanded=$expanded% ;;
            *[!A-Za-z0-9_]* | [0-9]*) expanded=$expanded%$name% ;;
            *)
                value=
                eval "value=\${$name-}"
                expanded=$expanded$value
                ;;
            esac
        done
        printf '%s' "$expanded$rest"
    }
    fake_line() { fake_expand "$(sed -n "$1p" "$2" | tr -d '\r')"; }
    bat=$(fake_unix "$1")
    dir=$(fake_line 2 "$bat" | sed 's/^cd \/d "\(.*\)"$/\1/')
    line=$(fake_line 3 "$bat")
    out=$(sed -n '4p' "$bat" | tr -d '\r' | sed 's/^>"\(.*\)" echo %ERRORLEVEL%$/\1/')
    out=$(fake_expand "$out")
    program=${line#\"}
    program=${program%%\"*}
    args=${line#*\"}
    args=${args#*\"}
    args=${args# }
    target=$program
    case $program in
    *[\\/]msiexec.exe)
        target=${args#/i \"}
        target=${target%%\"*}
        ;;
    esac
    target=$(fake_unix "$target")
    printf '%s\t%s\t%s\n' "$program" "$dir" "$args" >>"${FAKE_CMD_LOG:-$WINEPREFIX/fake-cmd.log}"
    if [ -n "$target" ] && [ -f "$target" ]; then
        code=$(cat "$target.exit" 2>/dev/null || echo 0)
    else
        code=9009
    fi
    if [ -n "$out" ] && [ ! -e "$target.nocode" ]; then
        printf '%s\r\n' "$code" >"$(fake_unix "$out")"
    fi
    return $((code & 255))
}
"#
    };
}

/// The `cmd /c FILE.bat` stand-in on its own, for a test's own fake runner.
pub const FAKE_CMD: &str = fake_cmd!();

/// A program named exit-N exits with N right away, a program named stubborn
/// ignores requests to close, a program named slow takes a moment before
/// wineserver can see it, noisy writes megabytes in bursts, noisy-exit leaves
/// a background writer behind, handoff exits and leaves something running for
/// a couple of seconds the way an installer hands off to its child,
/// break-wineserver deletes the wineserver beside it, a program whose name ends
/// in install-game.exe installs a game into the prefix, and any other program
/// runs until `wineboot --end-session` or `wineserver -k` ends it.
pub const FAKE_WINE: &str = concat!(
    "#!/bin/sh\n",
    fake_cmd!(),
    r#"pids="$WINEPREFIX/fake-pids"
record_pids() {
    # Renamed into place, so nothing ever reads a half-written file.
    echo "$*" >"$pids.$$" && mv -f "$pids.$$" "$pids"
}
# wineo lowers the core limit right after spawning, so wait for that to land.
record_core_when_one() {
    i=0
    while [ "$i" -lt 100 ] && ! grep -Eq '^Max core file size +1 ' /proc/self/limits; do
        sleep 0.1
        i=$((i + 1))
    done
    grep 'Max core file size' /proc/self/limits >"$WINEPREFIX/core-limit"
}
burst() {
    line=$(printf 'x%.0s' $(seq 1023))
    i=0
    while [ "$i" -lt 2048 ]; do
        echo "$line"
        i=$((i + 1))
    done
}
case "$1" in
cmd)
    case "$3" in *.bat)
        fake_cmd "$3"
        exit
        ;;
    esac
    ;;
--version)
    echo wine-fake
    exit 0
    ;;
wineboot)
    if [ "$2" = --init ]; then
        mkdir -p "$WINEPREFIX/drive_c"
        printf 'WINE REGISTRY Version 2\n\n#arch=win64\n' >"$WINEPREFIX/system.reg"
        if [ -n "${WINEO_TEST_RECORD_CORE-}" ]; then
            record_core_when_one
        fi
        if [ -n "${WINEO_TEST_REMOVE_INSTALLER-}" ]; then
            rm -f "$WINEO_TEST_REMOVE_INSTALLER"
        fi
    elif [ "$2" = --end-session ] && read -r program _ 2>/dev/null <"$pids"; then
        kill "$program" 2>/dev/null
    fi
    exit 0
    ;;
reg)
    echo "$*" >>"$WINEPREFIX/reg.log"
    if [ -n "${WINEO_TEST_REMOVE_WINE-}" ]; then
        rm -f "$WINEO_TEST_REMOVE_WINE"
    fi
    exit 0
    ;;
winemenubuilder.exe)
    echo "$*" >>"$WINEPREFIX/menubuilder.log"
    exit 1
    ;;
esac
echo "fake wine: $*"
echo "fake wine: FAKE_VAR=${FAKE_VAR-}"
case "$1" in
exit-*)
    exit "${1#exit-}"
    ;;
slow)
    sleep 0.5
    ;;
quiet-corelimit)
    record_core_when_one
    exit 0
    ;;
corelimit)
    # Records its core limit for a test, then runs like any other program.
    sleep 0.5
    grep 'Max core file size' /proc/self/limits >"$WINEPREFIX/core-limit"
    ;;
noisy)
    # Two megabytes, a pause long enough for the size check to run, then two
    # more, so the log is cleared while the program is still going.
    burst
    sleep 2
    burst
    ;;
noisy-exit)
    # Exits right away, leaving something in the prefix still writing.
    (sleep 0.5; burst; burst; rm -f "$pids") &
    record_pids "$! $!"
    exit 0
    ;;
handoff)
    (sleep 2; touch "$WINEPREFIX/handoff-done"; rm -f "$pids") &
    record_pids "$! $!"
    exit 0
    ;;
break-wineserver)
    rm -f "${0%/*}/wineserver"
    exit 0
    ;;
*install-game.exe)
    mkdir -p "$WINEPREFIX/drive_c/Games/Game"
    : >"$WINEPREFIX/drive_c/Games/Game/Game.exe"
    exit 0
    ;;
*fail-game.exe)
    # Installs the game, then fails anyway.
    mkdir -p "$WINEPREFIX/drive_c/Games/Game"
    : >"$WINEPREFIX/drive_c/Games/Game/Game.exe"
    exit 3
    ;;
esac
# Started in the prefix, which is how macOS fixtures, seeing no environment,
# tell it from a stranger that reused its number.
(cd "$WINEPREFIX" 2>/dev/null; exec sleep 60) &
if [ "$1" = stubborn ]; then
    trap '' TERM
else
    trap 'kill "$!" 2>/dev/null; rm -f "$pids"; exit 0' TERM
fi
record_pids "$$ $!"
wait
rm -f "$pids"
"#
);

/// Defines `state_of PID`, which prints a process's state letter (`Z` for a
/// zombie, `T` when stopped), fails with 1 once it's gone, and with 2 when it
/// can't tell.
///
/// Linux reads `/proc`, where only a missing `/proc/PID` means gone. Without
/// it, or with `FAKE_PROBE_WITH_PS` set, it asks `ps`, which counts as "gone"
/// only when it exits 1 printing nothing at all, and as an answer only when it
/// exits 0 printing nothing on stderr and one line holding a state letter
/// `ps` documents followed only by documented modifiers. macOS's `?`, SIDL for
/// a process still being created, counts as a letter.
///
/// A macro, so `FAKE_WINESERVER` can include it with `concat!`.
macro_rules! state_of {
    () => {
        r#"state_of() {
    if [ -z "${FAKE_PROBE_WITH_PS-}" ] && [ -e /proc/self/stat ]; then
        # Read every line: the name may hold a newline. No `cat` here, since
        # the sandboxed fixtures link only a few tools.
        s=
        if ! { while IFS= read -r line; do s="$s$line "; done <"/proc/$1/stat"; } 2>/dev/null; then
            [ -e "/proc/$1" ] || return 1
            printf "can't read /proc/%s/stat\n" "$1" >&2
            return 2
        fi
        # Reaped after the file was opened, it reads as empty.
        [ -n "$s" ] || [ -e "/proc/$1" ] || return 1
        # The name may hold spaces and parentheses, so the state is the
        # first field after the last ")".
        s=${s##*)}
        s=${s# }
        s=${s%% *}
        case $s in
        [DIRSTtWXZ]) printf '%s\n' "$s" && return 0 ;;
        esac
        printf 'unexpected /proc/%s/stat state: %s\n' "$1" "$s" >&2
        return 2
    fi
    if [ -e /proc/self/stat ]; then
        letters='DIRSTtWXZ?' mods='sl+<NL'
    else
        letters='DIRSTUZ?' mods='+<>AEHLNSUVWXs'
    fi
    # ps's stderr reaches the capture before its stdout is printed, so only a
    # silent stderr leaves the marker in front.
    said=$({ out=$(ps -o stat= -p "$1" 2>&3; printf '/%s' "$?"); printf 'ps-stdout:%s' "$out"; } 3>&1)
    case $said in
    ps-stdout:*/1) [ "$said" = ps-stdout:/1 ] && return 1 ;;
    ps-stdout:*/0)
        line=${said#ps-stdout:}
        line=${line%/0}
        nl='
'
        case $line in *"$nl") line=${line%"$nl"} ;; *) line=$nl ;; esac
        line=${line#"${line%%[! ]*}"}
        line=${line%"${line##*[! ]}"}
        case $line in
        [$letters]*)
            case ${line#?} in
            *[!$mods]*) ;;
            *) printf '%s\n' "${line%"${line#?}"}" && return 0 ;;
            esac
            ;;
        esac
        ;;
    esac
    printf 'ps -p %s gave no clear answer: %s\n' "$1" "$said" >&2
    return 2
}
"#
    };
}

/// [`state_of!`] on its own, for a hook or script that needs to know whether
/// a process still runs.
pub const STATE_OF: &str = state_of!();

/// Defines `recorded PID [WRITTEN]`, which tells whether a process is the one
/// recorded in the file `$pids` names, by its age against the record's: the
/// file's own, or `WRITTEN`, the record's time in seconds since the epoch,
/// when one record in a shared file carries its own. Shared by the fake
/// wineserver and the fake CrossOver, which must never signal a process that
/// took a recorded number since.
macro_rules! recorded {
    () => {
        r#"# Whether process $1 is at least as old as the pids file, so it's the one
# recorded there and not one that took its number since: 0 if so, 1 if not
# or it's gone, 2 when it can't tell. `stat` and `date` are found by their
# own paths, since sandboxed tests give the fakes a PATH without them. The
# file's age is counted a second up, for the coarse clocks both sides use.
# Sets `why` when it can't tell.
recorded() {
    why=
    # Before `set` below replaces the arguments.
    given=${2-}
    # As in `state_of`: gone only when ps exits 1 saying nothing at all, and
    # an age only from a clean exit with something on stdout alone.
    said=$({ out=$(ps -o etime= -p "$1" 2>&3; printf '/%s' "$?"); printf 'ps-stdout:%s' "$out"; } 3>&1)
    case $said in
    ps-stdout:/1) return 1 ;;
    ps-stdout:*[0-9]*/0)
        age=${said#ps-stdout:}
        age=${age%/0}
        ;;
    *)
        why="ps couldn't say how long it has run: $said"
        return 2
        ;;
    esac
    # `[[dd-]hh:]mm:ss`, split into its numbers on purpose.
    # shellcheck disable=SC2046
    set -- $(printf '%s\n' "$age" | tr -- '-:' '  ')
    days=0
    if [ $# -eq 4 ]; then
        days=${1#0}
        shift
    fi
    seconds=0
    for part; do
        seconds=$((seconds * 60 + ${part#0}))
    done
    seconds=$((seconds + days * 86400))
    # The fake removes the record as it ends, so a record gone by now is one
    # whose processes it has already seen to.
    [ -e "$pids" ] || return 1
    written=$given
    now=
    # Colon-separated, like PATH, so a folder may hold a space.
    tools=${FAKE_WINESERVER_TOOLS:-/usr/bin:/bin}
    ifs=$IFS
    IFS=:
    for dir in $tools; do
        if [ -z "$written" ] && [ -x "$dir/stat" ]; then
            written=$("$dir/stat" -c %Y "$pids" 2>/dev/null || "$dir/stat" -f %m "$pids" 2>/dev/null)
        fi
        if [ -z "$now" ] && [ -x "$dir/date" ]; then
            now=$("$dir/date" +%s 2>/dev/null)
        fi
    done
    IFS=$ifs
    case $written in '' | *[!0-9]*)
        # Removed since the check above, by the fake ending or the other
        # wineserver call, which is as handled as before it.
        [ -e "$pids" ] || return 1
        why="no stat in $tools read the record's age"
        return 2
        ;;
    esac
    case $now in '' | *[!0-9]*)
        why="no date in $tools told the time"
        return 2
        ;;
    esac
    [ "$seconds" -ge $((now - written - 1)) ]
}
"#
    };
}

/// Treats the fake wine program as the only process in the prefix.
///
/// `Runner::wait_idle` takes any exit of `wineserver -w` as settled, so when
/// this can't tell, or gives up with the program still running, it ends
/// itself with a signal instead.
pub const FAKE_WINESERVER: &str = concat!(
    "#!/bin/sh\n",
    state_of!(),
    r#"pids="$WINEPREFIX/fake-pids"
"#,
    recorded!(),
    r#"# Says why $1 can't be told and keeps the record, so the fixture's own
# cleanup still has it.
unclear() {
    echo "fake wineserver: can't tell whether $1 is the process recorded in $pids: $why" >&2
}
case "$1" in
-w)
    # Gives up after a minute, so a recorded pid that never goes away can't hold
    # it forever. Tests of the cap set a smaller one.
    i=0
    while read -r program sleeper 2>/dev/null <"$pids"; do
        if [ "$i" -ge "${FAKE_WINESERVER_CAP:-600}" ]; then
            echo "fake wineserver: $program still runs at the loop cap" >&2
            kill -KILL $$
        fi
        state=$(state_of "$program")
        case $? in
        0) ;;
        1) break ;;
        *)
            echo "fake wineserver: can't tell whether $program runs" >&2
            kill -KILL $$
            ;;
        esac
        # wineo reaps the program only once this returns, so a zombie is as
        # gone as it gets, the way the real wineserver sees it disconnect. The
        # pids go too: returning ends a run, and `-k` may not have got to them.
        case $state in Z*)
            recorded "$sleeper"
            case $? in
            0) kill -9 "$sleeper" 2>/dev/null ;;
            1) ;;
            *)
                unclear "$sleeper"
                kill -KILL $$
                ;;
            esac
            rm -f "$pids"
            break
            ;;
        esac
        sleep 0.1
        i=$((i + 1))
    done
    ;;
-k)
    if read -r program sleeper 2>/dev/null <"$pids"; then
        for pid in $program $sleeper; do
            recorded "$pid"
            case $? in
            0) kill -9 "$pid" 2>/dev/null ;;
            1) ;;
            *)
                unclear "$pid"
                exit 1
                ;;
            esac
        done
        rm -f "$pids"
    fi
    ;;
esac
exit 0
"#
);

/// Announces itself into the run's output, then becomes what it was asked to
/// wrap, so a test can see both that it ran and that the program still did.
pub const FAKE_GAMEMODERUN: &str = r#"#!/bin/sh
echo "gamemoderun wrapped: $1"
exec "$@"
"#;

/// Stands in for umu-launcher: it records what it was asked to do, makes `pfx/`
/// under the compatdata directory when handed an empty program, which is how umu
/// creates a prefix, and otherwise runs like the fake wine so the same programs
/// work under both kinds. Its handoff leaves something in umu's process group.
pub const FAKE_UMU: &str = concat!(
    "#!/bin/sh\n",
    fake_cmd!(),
    r#"echo "umu-run: $*"
echo "umu-run: WINEPREFIX=$WINEPREFIX PROTONPATH=$PROTONPATH"
echo "umu-run: GAMEID=${GAMEID-unset} STORE=${STORE-unset}"
if [ -z "$1" ]; then
    mkdir -p "$WINEPREFIX/pfx/drive_c"
    printf 'WINE REGISTRY Version 2\n\n#arch=win64\n' >"$WINEPREFIX/pfx/system.reg"
    # Like the real one, which makes the prefix and then fails to run the
    # empty program.
    echo "ShellExecuteEx failed: File not found."
    exit 1
fi
echo "umu-run: FAKE_VAR=${FAKE_VAR-}"
pids="$WINEPREFIX/fake-pids"
record_pids() {
    # Renamed into place, so nothing ever reads a half-written file.
    echo "$*" >"$pids.$$" && mv -f "$pids.$$" "$pids"
}
case "$1" in
cmd)
    case "$3" in *.bat)
        fake_cmd "$3"
        exit
        ;;
    esac
    ;;
winetricks)
    shift
    if [ "${1-}" = -q ]; then
        shift
        for verb in "$@"; do
            if [ "$verb" = "${WINEO_TEST_FAIL_VERB-}" ]; then
                exit 1
            fi
            printf '%s\n' "$verb" >>"$WINEPREFIX/pfx/winetricks.log"
        done
    fi
    exit 0
    ;;
reg | winecfg)
    exit 0
    ;;
exit-*)
    exit "${1#exit-}"
    ;;
stubborn)
    # Nothing outside the container can ask it to close, so only SIGKILL to
    # the process group ends this.
    trap '' TERM
    record_pids "$$ $$"
    # Gives up after a minute, so a killed test can't leave it looping.
    i=0
    while [ "$i" -lt 600 ]; do
        sleep 0.1
        i=$((i + 1))
    done
    ;;
handoff)
    # Leaves something in umu's process group after umu itself has exited.
    (sleep 2; touch "$WINEPREFIX/handoff-done") &
    exit 0
    ;;
handoff-held)
    # Like handoff, but what is left runs until the test creates
    # handoff-release, or for a minute at most. Its pid stays in the pids
    # file until then, so the fixture can kill it.
    (
        i=0
        while [ ! -e "$WINEPREFIX/handoff-release" ] && [ "$i" -lt 600 ]; do
            sleep 0.1
            i=$((i + 1))
        done
        touch "$WINEPREFIX/handoff-done"
        rm -f "$pids"
    ) &
    record_pids "$!"
    exit 0
    ;;
stubborn-child)
    # umu closes when asked, but leaves something in its group that ignores
    # the request, for a minute at most. The pids file outlives umu, so the
    # fixture can still kill what it left.
    (
        trap '' TERM
        i=0
        while [ "$i" -lt 600 ]; do
            sleep 0.1
            i=$((i + 1))
        done
    ) &
    trap 'exit 0' TERM
    record_pids "$$ $!"
    wait
    ;;
esac
# Started in the prefix, which is how macOS fixtures, seeing no environment,
# tell it from a stranger that reused its number.
(cd "$WINEPREFIX" 2>/dev/null; exec sleep 60) &
trap 'kill "$!" 2>/dev/null; rm -f "$pids"; exit 0' TERM
record_pids "$$ $!"
wait
rm -f "$pids"
"#
);

/// Defines `live ANCHOR [t=WRITTEN]`, which tells whether a bottle record's
/// program still runs: 0 if its anchor is the one recorded and runs, or is
/// gone or a zombie while a member of its group runs on; 1 if the whole
/// group is gone, or the number names a process that took it since (which
/// the system allows only once the group is empty); and 2 when it can't
/// tell, with `why` set. Needs `state_of`, `recorded`, and `$pids`.
///
/// A macro, so the fake CrossOver's scripts can include it with `concat!`.
macro_rules! bottle_live {
    () => {
        r#"# Whether anything still runs in group $1: 0 if a member that isn't a
# zombie does, 1 if none, 2 when `ps` can't say.
group_alive() {
    if ! members=$(ps -A -o pgid= -o stat= 2>/dev/null); then
        why="ps couldn't list the processes"
        return 2
    fi
    while read -r pgid stat; do
        [ "$pgid" = "$1" ] || continue
        case $stat in Z*) ;; *) return 0 ;; esac
    done <<EOF
$members
EOF
    return 1
}
live() {
    why=
    state=$(state_of "$1")
    case $? in
    0) ;;
    # A gone or zombie anchor ends nothing by itself: until no member is
    # left, its group still runs, and no other process can have the number.
    1)
        group_alive "$1"
        return
        ;;
    *)
        why="its state can't be read"
        return 2
        ;;
    esac
    case $state in Z*)
        group_alive "$1"
        return
        ;;
    esac
    recorded "$1" "${2#t=}"
}
"#
    };
}

/// CrossOver's `bin/wine` wrapper: parses `--bottle`, `--dll`, `--workdir`,
/// `--no-convert`, `--debugmsg`, and the `--` that ends them, as the real
/// one does, and refuses a folder without `cxbottle.conf` by exiting 1
/// silently. It appends each call to `BOTTLE/fake-crossover.log`, one
/// `key=value` per line and a blank line after. With `--no-convert` a Unix
/// path as the program fails, as for real, and a `Z:` path maps back to the
/// Unix one. An executable there runs detached through `fake-bottle run`,
/// with `WINEDLLOVERRIDES` and `WINEDEBUG` set from the flags, and the
/// wrapper returns its exit code. `wineboot --end-session` asks every
/// program the bottle records to close (SIGTERM to its group) only when the
/// bottle holds `fake-ends-when-asked`, and otherwise leaves them, `exit-N`
/// exits with N, and any other name exits 0.
const FAKE_CROSSOVER_WINE: &str = concat!(
    "#!/bin/sh\n",
    state_of!(),
    recorded!(),
    bottle_live!(),
    r#"bottle='' dll='' workdir='' debugmsg='' convert=1
while [ $# -gt 0 ]; do
    case $1 in
    --bottle | --dll | --workdir | --debugmsg)
        [ $# -ge 2 ] || exit 64
        case $1 in
        --bottle) bottle=$2 ;;
        --dll) dll=$2 ;;
        --workdir) workdir=$2 ;;
        --debugmsg) debugmsg=$2 ;;
        esac
        shift 2
        ;;
    --no-convert) convert= && shift ;;
    --no-gui) shift ;;
    --) shift && break ;;
    *)
        echo "fake crossover wine: unknown option $1" >&2
        exit 64
        ;;
    esac
done
[ -n "$bottle" ] && [ -f "$bottle/cxbottle.conf" ] || exit 1
log="$bottle/fake-crossover.log"
{
    printf 'dll=%s\ndebugmsg=%s\nworkdir=%s\nconvert=%s\n' "$dll" "$debugmsg" "$workdir" "$convert"
    for arg; do printf 'arg=%s\n' "$arg"; done
    printf 'env WINEPREFIX=%s CX_ROOT=%s FAKE_VAR=%s\n\n' "${WINEPREFIX-unset}" "${CX_ROOT-unset}" "${FAKE_VAR-}"
} >>"$log"
program=$1
shift
case $program in
/*)
    if [ -z "$convert" ]; then
        echo "fake crossover wine: a Unix path with --no-convert: $program" >&2
        exit 1
    fi
    unix=$program
    ;;
[Zz]:*)
    # tr reads the escaped backslash as one.
    # shellcheck disable=SC1003
    unix=$(printf '%s' "${program#??}" | tr '\\' '/')
    ;;
wineboot)
    pids="$bottle/fake-pids"
    # Measured: end-session doesn't hurry a console program, so programs are
    # left alone unless the test marks the bottle with `fake-ends-when-asked`,
    # standing in for Windows programs that close when the session ends.
    if [ "${1-}" = --end-session ] && [ -e "$bottle/fake-ends-when-asked" ] &&
        list=$(cat "$pids" 2>/dev/null); then
        while read -r anchor _ written; do
            [ -n "$anchor" ] || continue
            live "$anchor" "$written"
            case $? in
            0) "${0%/*}/fake-bottle" signal TERM "$anchor" ;;
            1) ;;
            *)
                echo "fake crossover wine: can't tell whether $anchor is the program recorded in $pids: $why" >&2
                exit 1
                ;;
            esac
        done <<EOF
$list
EOF
    fi
    exit 0
    ;;
exit-*) exit "${program#exit-}" ;;
*) exit 0 ;;
esac
if [ ! -x "$unix" ] || [ -d "$unix" ]; then
    echo "fake crossover wine: no program at $unix" >&2
    exit 1
fi
[ -z "$workdir" ] || cd "$workdir" || exit 1
# WINEPREFIX lets the fixtures' cleanup tell the program as the bottle's.
WINEPREFIX=$bottle WINEDLLOVERRIDES=$dll WINEDEBUG=${debugmsg:--all} FAKE_PIDS="$bottle/fake-pids" \
    exec "${0%/*}/fake-bottle" run "$unix" "$@"
"#
);

/// The fake CrossOver's process model, in Perl, since macOS has no `setsid`
/// command. `run PROGRAM ARGS` is what the wrapper becomes, so it keeps the
/// caller's pid and process group, as `winewrapper.exe` does: it forks an
/// anchor, which leads a new session and group, as CrossOver reparents the
/// Windows program, and starts the program in that group, where its
/// children stay. The anchor records `ANCHOR - t=SECONDS` in `$FAKE_PIDS`
/// before it starts the program, then `ANCHOR PROGRAM t=SECONDS`, one line
/// per program in the bottle, and reports the
/// program's exit code (128 plus a signal's number) back, which the wrapper
/// exits with at once, even while the program's children run on. The anchor
/// stays until nothing else is left in its group, or a minute at most, then
/// removes its line, so a record means its group may still run, and a live
/// anchor pins the group's number. `signal SIG ANCHOR` sends `SIG` to the
/// anchor's group, KILL until no member is left (for five seconds at most),
/// and `forget FILE ANCHOR...` drops lines from a record. With
/// `FAKE_RECORD_GATE` set, an anchor about to record writes its pid to
/// `GATE.ready` and waits, ten seconds at most, for `GATE` to go.
const FAKE_BOTTLE: &str = r#"use strict;
use warnings;
use Fcntl qw(:flock);
use POSIX ();

my $PS = 'PS_PATH';

sub status_code {
    my ($status) = @_;
    return $status & 127 ? 128 + ($status & 127) : $status >> 8;
}

# How many processes of group $group run, leaving out $skip: undef when ps
# can't say.
sub members {
    my ($group, $skip) = @_;
    my $ps = open(my $out, '-|', $PS, '-A', '-o', 'pid=', '-o', 'pgid=', '-o', 'stat=');
    return undef unless $ps;
    my $count = 0;
    while (my $line = <$out>) {
        my ($pid, $pgid, $stat) = split ' ', $line;
        next unless defined $stat && $pgid eq $group;
        next if $pid == $ps || (defined $skip && $pid == $skip) || $stat =~ /^Z/;
        $count++;
    }
    close $out or return undef;
    return $count;
}

# Rewrites the record under its lock, keeping the lines `keep` says to.
sub edit {
    my ($file, $add, $keep, $map) = @_;
    open(my $lock, '>>', "$file.lock") or die "fake-bottle: $file.lock: $!";
    flock($lock, LOCK_EX) or die "fake-bottle: lock: $!";
    my @lines;
    if (open(my $in, '<', $file)) {
        @lines = grep { $keep->($_) } <$in>;
        @lines = map { $map->($_) } @lines if $map;
        close $in;
    }
    push @lines, $add if defined $add;
    if (@lines) {
        open(my $new, '>', "$file.$$") or die "fake-bottle: $file.$$: $!";
        print $new @lines;
        close $new;
        rename "$file.$$", $file or die "fake-bottle: rename: $!";
    } else {
        unlink $file;
    }
    close $lock;
}

sub forget {
    my ($file, @anchors) = @_;
    my %gone = map { $_ => 1 } @anchors;
    edit($file, undef, sub { my ($anchor) = split ' ', $_[0]; !defined $anchor || !$gone{$anchor} });
}

my $command = shift @ARGV // die "fake-bottle: no command";
if ($command eq 'run') {
    my $file = $ENV{FAKE_PIDS} // die "fake-bottle: no FAKE_PIDS";
    pipe(my $read, my $write) or die "fake-bottle: pipe: $!";
    my $anchor = fork // die "fake-bottle: fork: $!";
    if (!$anchor) {
        close $read;
        POSIX::setsid();
        # Only the program and its children answer a stop; the anchor stays
        # to report, and outlives the wrapper. It's recorded before the
        # program starts, so nothing the program does goes unseen.
        $SIG{$_} = 'IGNORE' for qw(TERM INT HUP PIPE);
        my $t = time;
        # A test's way to widen the time recording takes.
        select(undef, undef, undef, $ENV{FAKE_RECORD_DELAY}) if $ENV{FAKE_RECORD_DELAY};
        # And to act on the anchor just before it records: it says its number
        # in GATE.ready once it ignores stops, then waits for GATE to go.
        if (my $gate = $ENV{FAKE_RECORD_GATE}) {
            open my $ready, '>', "$gate.tmp" or die "fake-bottle: $gate.tmp: $!";
            print $ready "$$\n";
            close $ready;
            rename "$gate.tmp", "$gate.ready" or die "fake-bottle: $gate.ready: $!";
            for (1 .. 1000) {
                last unless -e $gate;
                select(undef, undef, undef, 0.01);
            }
        }
        edit($file, "$$ - t=$t\n", sub { 1 });
        my $program = fork;
        if (!defined $program) {
            forget($file, $$);
            exit 127;
        }
        if (!$program) {
            $SIG{$_} = 'DEFAULT' for qw(TERM INT HUP PIPE);
            exec { $ARGV[0] } @ARGV or exit 127;
        }
        # The program's own number too, for the fixtures' cleanup.
        edit($file, undef, sub { 1 }, sub {
            my ($anchor) = split ' ', $_[0];
            defined $anchor && $anchor eq $$ ? "$$ $program t=$t\n" : $_[0];
        });
        waitpid $program, 0;
        my $code = status_code($?);
        my $left = members($$, $$);
        # Gone before the wrapper returns when nothing else runs, so the
        # record goes with a program that leaves nothing behind.
        if (defined $left && $left == 0) {
            forget($file, $$);
            syswrite $write, "$code\n";
            exit 0;
        }
        syswrite $write, "$code\n";
        close $write;
        for (1 .. 600) {
            my $left = members($$, $$);
            last if defined $left && $left == 0;
            select(undef, undef, undef, 0.1);
        }
        forget($file, $$);
        exit 0;
    }
    close $write;
    my $line = <$read>;
    exit $1 if defined $line && $line =~ /^(\d+)$/;
    # The anchor was killed before its program ended.
    waitpid $anchor, 0;
    exit status_code($?);
} elsif ($command eq 'signal') {
    my ($name, $anchor) = @ARGV;
    die "fake-bottle: signal SIG ANCHOR" unless defined $anchor && $anchor =~ /^\d+$/;
    # A record written by hand may name a process that leads no group, which
    # is then signalled alone.
    my $group = `'$PS' -o pgid= -p $anchor`;
    $group =~ s/\s+//g;
    if ($group eq '') {
        # The anchor is gone, but a member left in its group pins the number.
        my $left = members($anchor, undef);
        exit 1 unless defined $left;
        exit 0 if $left == 0;
        $group = $anchor;
    }
    if ($group ne $anchor) {
        kill $name, $anchor;
        exit 0;
    }
    my $target = -$anchor;
    # A test's way to have a group outlive its kills.
    if ($name eq 'KILL' && $ENV{FAKE_KILL_FAILS}) {
        print STDERR "fake-bottle: group $anchor outlived its kills\n";
        exit 1;
    }
    if ($name ne 'KILL') {
        kill $name, $target;
        exit 0;
    }
    # A group KILL can miss a member still being forked, so it goes on until
    # none is left. Until then a member pins the group's number.
    for (1 .. 100) {
        kill 'KILL', $target;
        my $left = members($anchor, undef);
        exit 0 if defined $left && $left == 0;
        select(undef, undef, undef, 0.05);
    }
    print STDERR "fake-bottle: group $anchor outlived its kills\n";
    exit 1;
} elsif ($command eq 'forget') {
    forget(@ARGV);
    exit 0;
}
die "fake-bottle: unknown command $command";
"#;

/// CrossOver's `bin/cxbottle`: `--bottle PATH --create` refuses a folder
/// that exists and writes `cxbottle.conf`, a stub `system.reg`, and
/// `drive_c`; `--bottle PATH --restored --new-uuid` gives an existing bottle
/// a new `BottleID` and sets `MenuMode` and `AssocMode` to `ignore`, keeping
/// the rest, `Description`, `WineArch`, and `Preview` among it, as the real
/// one does. Each call is appended to `PATH/fake-cxbottle.log`, and its
/// arguments to `fake-cxbottle.args` beside it. It refuses a template other
/// than `win11_64` and an arch other than `arm64`, and keeps the `BottleID`
/// unless told `--new-uuid`. It refuses to run with any variable wineo
/// strips for CrossOver's scripts set.
///
/// Tests steer it through its environment: `FAKE_CXBOTTLE_FAIL` makes a
/// create fail once the folder is there, `FAKE_CXBOTTLE_SLEEP` makes one
/// wait that many seconds first, with its pid in `fake-cxbottle.pid` beside
/// it, `FAKE_CXBOTTLE_ARCH` replaces the
/// `WineArch` written, `FAKE_CXBOTTLE_NO_PREVIEW` leaves `Preview` out,
/// `FAKE_CXBOTTLE_RESTORE_FAIL` makes `--restored` fail (`gone` removes
/// the bottle first, `stuck` makes its parent read-only so it can't go), and
/// `FAKE_CXBOTTLE_MENUS` is the `MenuMode` it leaves.
const FAKE_CXBOTTLE: &str = r#"#!/bin/sh
printf '%s\n' "$*" >>"${0%/*}/fake-cxbottle.args"
for key in CX_BOTTLE CX_BOTTLE_PATH CX_ROOT CX_ENV CX_DEBUGMSG WINEPREFIX WINELOADER \
    WINESERVER WINEDLLPATH WINEDLLOVERRIDES WINEDEBUG; do
    if eval "[ -n \"\${$key+set}\" ]"; then
        echo "fake cxbottle: $key was passed on" >&2
        exit 65
    fi
done
bottle='' action='' arch='' template='' description='' new_uuid=
while [ $# -gt 0 ]; do
    case $1 in
    --bottle | --template | --winearch | --description)
        [ $# -ge 2 ] || exit 64
        case $1 in
        --bottle) bottle=$2 ;;
        --template) template=$2 ;;
        --winearch) arch=$2 ;;
        --description) description=$2 ;;
        esac
        shift 2
        ;;
    --create) action=create && shift ;;
    --restored) action=restored && shift ;;
    --new-uuid) new_uuid=1 && shift ;;
    *)
        echo "fake cxbottle: unknown option $1" >&2
        exit 64
        ;;
    esac
done
case $bottle in
/*) ;;
*)
    echo "fake cxbottle: not an absolute bottle path: $bottle" >&2
    exit 1
    ;;
esac
conf() {
    preview='"Preview" = "1"
'
    [ -z "${FAKE_CXBOTTLE_NO_PREVIEW-}" ] || preview=
    printf '[Bottle]\n"BottleID" = "fake-%s"\n"Description" = "%s"\n"WineArch" = "%s"\n%s"MenuMode" = "ignore"\n"AssocMode" = "ignore"\n' \
        "$$" "$description" "${FAKE_CXBOTTLE_ARCH:-$arch}" "$preview" >"$bottle/cxbottle.conf"
}
case $action in
create)
    if [ "$template" != win11_64 ] || [ "$arch" != arm64 ]; then
        echo "fake cxbottle: wants --template win11_64 --winearch arm64" >&2
        exit 64
    fi
    if [ -e "$bottle" ]; then
        echo "fake cxbottle: $bottle already exists" >&2
        exit 1
    fi
    mkdir -p "$bottle/drive_c" || exit 1
    conf
    printf 'WINE REGISTRY Version 2\n\n#arch=win64\n' >"$bottle/system.reg"
    if [ -n "${FAKE_CXBOTTLE_SLEEP-}" ]; then
        echo $$ >"${0%/*}/fake-cxbottle.pid"
        sleep "$FAKE_CXBOTTLE_SLEEP"
    fi
    if [ -n "${FAKE_CXBOTTLE_FAIL-}" ]; then
        echo "fake cxbottle: the template failed" >&2
        exit 1
    fi
    ;;
restored)
    [ -f "$bottle/cxbottle.conf" ] || exit 1
    if [ -n "${FAKE_CXBOTTLE_RESTORE_FAIL-}" ]; then
        case $FAKE_CXBOTTLE_RESTORE_FAIL in
        gone) rm -rf "$bottle" ;;
        stuck) chmod 555 "${bottle%/*}" ;;
        esac
        echo "fake cxbottle: can't restore $bottle" >&2
        exit 1
    fi
    kept=
    while IFS= read -r line; do
        case $line in
        '"BottleID"'*) [ -z "$new_uuid" ] || line="\"BottleID\" = \"fake-$$\"" ;;
        '"MenuMode"'* | '"AssocMode"'*) continue ;;
        esac
        kept="$kept$line
"
    done <"$bottle/cxbottle.conf"
    printf '%s"MenuMode" = "%s"\n"AssocMode" = "ignore"\n' "$kept" "${FAKE_CXBOTTLE_MENUS:-ignore}" >"$bottle/cxbottle.conf.$$" &&
        mv -f "$bottle/cxbottle.conf.$$" "$bottle/cxbottle.conf" || exit 1
    ;;
*) exit 64 ;;
esac
printf '%s %s\n' "$action" "$description" >>"$bottle/fake-cxbottle.log"
"#;

/// CrossOver's `bin/wineserver-arm64`, over the programs `fake-bottle run`
/// records in `WINEPREFIX/fake-pids`: `-k0` exits 0 while any of them runs
/// and 1 when none does, killing nothing, `-w` waits until none runs and
/// drops what it found ended from the record, and
/// `-k` kills each one's whole group. `-k0` can't tell (exits 2) while the
/// bottle holds `fake-k0-unclear`. A record runs as long as anything in its
/// anchor's group does; a process that took a recorded number since runs
/// nothing. With `FAKE_SCAN_HOOK` set, that program runs as `HOOK read N`
/// before each try to read the record and `HOOK check N` after one fails,
/// so a test can change the record at those moments. When it can't tell, `-k0`
/// exits 2, `-k` exits 1, and `-w` ends itself with a signal, since
/// `Runner::wait_idle` takes any other exit as settled. `-w` gives up the
/// same way after a minute (`FAKE_WINESERVER_CAP` tenths of a second). Each
/// call's arguments and `WINEPREFIX` are appended to
/// `fake-wineserver-arm64.log` beside it, since a bottle's own folder may be
/// gone by the time a test looks.
const FAKE_CROSSOVER_WINESERVER: &str = concat!(
    "#!/bin/sh\n",
    state_of!(),
    recorded!(),
    bottle_live!(),
    r#"printf '%s %s\n' "$*" "${WINEPREFIX-}" >>"${0%/*}/fake-wineserver-arm64.log"
pids="$WINEPREFIX/fake-pids"
tool="${0%/*}/fake-bottle"
# Sets `running` to the anchors that still run, and `ended` to the ones
# that don't. Returns 2, with `why` set, when one can't be told.
scan() {
    running=
    ended=
    # Read in one go: an anchor that forgets the last program removes the
    # file, which may happen between a check and an open, and means empty.
    # One that's back by the check was made again meanwhile, so read again.
    tries=0
    # A test's way to change the record at those two moments.
    hook() { [ -z "${FAKE_SCAN_HOOK-}" ] || "$FAKE_SCAN_HOOK" "$1" "$tries"; }
    while hook read && ! list=$(cat "$pids" 2>/dev/null); do
        hook check
        [ -e "$pids" ] || return 0
        tries=$((tries + 1))
        if [ "$tries" -ge 50 ]; then
            why="can't read $pids"
            return 2
        fi
    done
    while read -r anchor _ written; do
        [ -n "$anchor" ] || continue
        live "$anchor" "$written"
        case $? in
        0) running="$running $anchor" ;;
        1) ended="$ended $anchor" ;;
        *)
            why="$anchor: $why"
            return 2
            ;;
        esac
    done <<EOF
$list
EOF
}
case "${1-}" in
-k0)
    # A test's way to make the probe unable to tell.
    [ -e "$WINEPREFIX/fake-k0-unclear" ] && exit 2
    scan
    case $? in 0) ;; *) exit 2 ;; esac
    [ -n "$running" ] && exit 0
    exit 1
    ;;
-w)
    i=0
    while :; do
        if ! scan; then
            echo "fake wineserver-arm64: can't tell whether $pids still runs: $why" >&2
            kill -KILL $$
        fi
        if [ -z "$running" ]; then
            # What ended stays recorded when its `-k` was itself killed
            # before it could forget it, as wineo does to one still out
            # once the bottle settles; idle drops it.
            # shellcheck disable=SC2086
            [ -z "$ended" ] || "$tool" forget "$pids" $ended
            exit 0
        fi
        if [ "$i" -ge "${FAKE_WINESERVER_CAP:-600}" ]; then
            echo "fake wineserver-arm64:$running still run at the loop cap" >&2
            kill -KILL $$
        fi
        sleep 0.1
        i=$((i + 1))
    done
    ;;
-k)
    if ! scan; then
        echo "fake wineserver-arm64: can't tell whether $pids still runs: $why" >&2
        exit 1
    fi
    status=0
    killed=
    # A group that outlived its kills stays recorded, so nothing reads the
    # bottle as idle over it.
    for anchor in $running; do
        if "$tool" signal KILL "$anchor"; then
            killed="$killed $anchor"
        else
            status=1
        fi
    done
    # shellcheck disable=SC2086
    [ -z "$killed$ended" ] || "$tool" forget "$pids" $killed $ended
    exit $status
    ;;
esac
exit 0
"#
);

/// Writes a fake CrossOver app at `app`, shaped like the real one: the
/// wrapper, `cxbottle`, the arm64 wineserver, the arm64 loader, and an
/// `Info.plist` with `version` as `CFBundleVersion`, plus `fake-bottle`,
/// which runs and tracks the bottle's programs. Tests point
/// `WINEO_TEST_CROSSOVER` at it. Its scripts need only the tools the
/// sandboxed fixtures link, plus Perl and `ps`, found now by their absolute
/// paths.
pub fn write_fake_crossover(app: &std::path::Path, version: &str) {
    use super::test_script::write_script;

    let tool = |name: &str| {
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .chain(["/usr/bin", "/bin"].map(std::path::PathBuf::from))
            .map(|dir| dir.join(name))
            .find(|tool| tool.is_file())
            .unwrap_or_else(|| panic!("the fake CrossOver needs {name}"))
    };
    let bin = app.join("Contents/SharedSupport/CrossOver/bin");
    std::fs::create_dir_all(&bin).unwrap();
    write_script(bin.join("wine"), FAKE_CROSSOVER_WINE);
    write_script(
        bin.join("fake-bottle"),
        format!(
            "#!{}
{}",
            tool("perl").display(),
            FAKE_BOTTLE.replace("PS_PATH", &tool("ps").display().to_string())
        ),
    );
    write_script(bin.join("cxbottle"), FAKE_CXBOTTLE);
    write_script(bin.join("wineserver-arm64"), FAKE_CROSSOVER_WINESERVER);
    let loader = app.join(
        "Contents/SharedSupport/CrossOver/lib/wine/aarch64-unix/wine.app/Contents/MacOS/wine",
    );
    std::fs::create_dir_all(loader.parent().unwrap()).unwrap();
    std::fs::write(&loader, "").unwrap();
    std::fs::write(
        app.join("Contents/Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleShortVersionString</key>\n\t<string>20261111</string>\n\t<key>CFBundleVersion</key>\n\t<string>{version}</string>\n</dict>\n</plist>\n"
        ),
    )
    .unwrap();
}
