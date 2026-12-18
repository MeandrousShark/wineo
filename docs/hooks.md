# Hooks

```toml
# environments/hades.toml
[hooks]
before = 'mount /mnt/games'
started = 'comet --username me'
after = 'rclone sync ~/Saves/Hades remote:saves/hades'
```

A hook is a shell command wineo runs before a target starts, alongside it
while it runs, or after its run ends, like mounting the drive a game lives
on, running a helper the game needs, syncing saves, or turning
notifications off while you play. Each one runs with `sh -c`, so
pipes, `&&`, and `~` work as they do in a terminal.

## Where they go

`[hooks]` goes on an environment, a target, or a template, with any of
`before`, `started`, and `after`. A target's table replaces the environment's whole table,
like [gamescope](launch-options.md#gamescope), and `hooks = false` on a
target turns them off for it:

```toml
[hooks]
before = 'mount /mnt/games'
after = 'umount /mnt/games'

[targets.editor.hooks]
after = 'notify-send "Editor closed"'   # no before hook for the editor

[targets.server]
exe = 'C:\Game\Server.exe'
hooks = false
```

From the command line:

```sh
wineo set hades 'hooks.before=mount /mnt/games'
wineo set hades 'hooks.started=comet --username me'
wineo set hades --unset hooks.after
wineo set hades targets.server.hooks=false
```

A template's hooks are copied into the environments made from it, and
`wineo new` and the desktop app's Add flow show them when you pick the
template. There are no global hooks.

In the desktop app, an environment's Settings page has a Hooks section,
after Environment variables for Wine and native games and after Tags for
Steam games, with a field for each hook: Before launch, Once started, and
After exit. A field holds one line and is saved exactly as typed; clearing
it removes that hook. A hook written over several lines in the config
shows as "Set in the config (several lines)." and is left alone by a
save. Targets with their own hooks are named in the section, with a line
on their card, and are edited in the config.

Hooks run for game launches: `start`, `run`, `restart`, desktop entries,
and the desktop app's Play. They never run for `exec`, `winetricks`,
`setup`, or installers. Wine and native environments work the same.

## When they run

```text
before   first thing, before wineo checks the exe and its folder
run      the game, as usual
started  beside the game, from when it's up until it ends
after    once the run ends and started is gone, after playtime is recorded
```

`before` runs before the exe and its folder are checked, so a hook that
mounts the drive a game lives on works. A [Steam game](steam.md) is
different: wineo first checks that Steam is there and the game is
installed, with its library folder available, so a `before` hook can't
mount the drive a Steam library is on. Every hook runs in your home
folder, since the game's folder may not exist yet; `cd` somewhere else if a
hook needs to.

While `before` or `after` runs, the environment is busy: `wineo status`
says `running its before hook` or `running its after hook`, and another
launch of it is refused with that message. A `started` hook doesn't make
it busy; the game itself does. `restart` waits for `after` to finish, then
starts again. Hook time never counts as played.

`after` runs whenever the launch got past `before`, like a `finally` block,
so a hook that turned something off gets the chance to turn it back on:

| What happened | `after` runs | `WINEO_END` |
|---|---|---|
| `before` failed or was canceled | no | |
| The launch failed after `before`, say the exe was missing | yes | `failed` |
| The game ended | yes | `exited` or `failed` |
| `wineo stop` or Stop in the app | yes | `stopped` |
| `wineo stop --force` | yes | `stopped` |
| wineo itself died, a lost run | no | |

If the game turns out to be running already, which only happens when an
older wineo started it, the launch skips `after` and leaves cleanup to
that run.

## The started hook

`started` runs alongside the game, for helpers that only make sense while
it's up, like comet for a GOG game's achievements. It starts once the
game has been spawned. For a Steam game it starts when wineo sees the
game appear, or right away when wineo takes over a game Steam started
while `before` was running.

It ends with the game. Once the run is over (for a Wine game, once its
prefix is empty; see below), the hook and everything it started get
SIGTERM, then SIGKILL after `stop_timeout`. Until it's gone,
the run is still running in `wineo status`, but the game's playtime ends
when the game did, so a slow hook adds nothing to it. `after` runs once
the hook is gone.

- If it can't start, wineo warns and the game runs on. If it exits with
  anything but 0 on its own, wineo warns; being stopped at the end doesn't
  count.
- `wineo stop` and `restart` wait for the hook's grace too. A second
  `wineo stop`, `wineo stop --force`, or a second Ctrl+C in `wineo run`
  kills it at once.
- Anything the hook starts in the background ends with it, even after the
  hook's own shell has exited. A hook that leaves its process group, say
  with `setsid`, isn't ended with the game.
- A Wine run lasts until the game's prefix is empty, so a `started` hook
  that runs a Windows program in that prefix keeps the run going after the
  game closes, until that program exits. With Proton and native games,
  only the game's own processes count.
- If wineo itself dies, the hook is dealt with when the lost run is
  cleaned up, by `wineo stop` or `wineo validate --fix`. For a Steam game,
  `wineo status`, the desktop app, and a new launch clean it up too, and
  `status` and the app put any warning in the run log. wineo kills the hook
  only once it's sure the process is the hook it started. One from before
  a reboot counts as gone, and one it can't be sure about is left alone
  with a warning. After killing it, wineo waits for its processes to go,
  for about as long as the environment's stop timeout, and warns if some
  are still running then.
- An environment with only a `started` hook takes no locks for it, and the
  hook still gets `WINEO_PREFIX`.

## Failures and stopping

A `before` hook that exits with anything but 0 cancels the launch:

```
$ wineo start hades
Launch canceled: the before hook exited with code 1.
```

The desktop app shows the same error with the hook's last lines of output.
A failing `after` hook only prints a warning; the run's own result doesn't
change.

- `wineo stop`, Ctrl+C, or Cancel in the app during `before` stops the hook
  and cancels the launch. The hook gets SIGTERM, then SIGKILL after
  `stop_timeout`, along with anything it started.
- `wineo stop` during `after` waits for it, since cutting a sync off halfway
  is worse than waiting: it prints `Waiting for the after hook.` Ctrl+C
  stops waiting and leaves the hook running. `wineo stop --force` kills it.
  The desktop app's Stop asks before killing it.
- `wineo stop --force` while the program is still running kills the program,
  but `after` still runs, so cleanup like turning notifications back on
  still happens. It says so, and a second `stop --force` kills the hook.
- In `wineo run`, the first Ctrl+C during `after` says it's waiting, and a
  second one kills the hook. If Ctrl+C already stopped the program, it says
  it's waiting as soon as `after` starts, so the next one kills it.
- A `before` or `after` hook that exits normally leaves alone anything it
  started in the background.

## Output

`before` prints to the terminal for `wineo start` and `wineo run`. The
desktop app keeps it and only shows it if the hook fails. `started` and
`after` write to the run log (`wineo logs NAME`) for `start`, and to the
terminal for `wineo run`.

## Variables

Hooks get your environment, minus `WINEPREFIX`, plus:

| Variable | Value |
|---|---|
| `WINEO_ENVIRONMENT` | The environment name |
| `WINEO_TARGET` | The target name, `steam` for a [Steam game](steam.md) |
| `WINEO_EXE` | The target's exe as configured. Not set for a Steam game |
| `WINEO_PREFIX` | The prefix the game runs in, so the `pfx` folder for Proton. For a Steam game, Steam's `compatdata/<app_id>/pfx` when it exists. Not set for native |
| `WINEO_LAUNCHER`, `WINEO_APP_ID` | Steam games only: `steam` and the game's app id |
| `WINEO_HOOK` | `before`, `started`, or `after` |
| `WINEO_END` | `after` only: `exited`, `failed`, or `stopped` |
| `WINEO_EXIT_CODE` | `after` only: the game's exit code, empty if it's unknown, which it always is for a Steam game |
| `WINEO_SECONDS` | `after` only: how long the run lasted. For a Steam game, only once the game appeared |
| `WINEO_PORTABLE_DIR` | For a [portable](portable.md) environment, so a hook that runs `wineo` sees the same folder |

Variables that don't apply are removed rather than left empty. The
environment's `env` table isn't passed, since it's for the game. A hook
that wants to run `wine` in the game's prefix can set
`WINEPREFIX="$WINEO_PREFIX"`.

## Elsewhere

- `wineo status NAME` shows a `hooks` line, and `status --json` has
  `"hooks": {"before": true, "started": false, "after": false}`, or `null`
  when none is set. The commands themselves are never printed.
- [Heroic import](downloads-and-imports.md#import-a-manually-added-heroic-game)
  carries Heroic's before and after launch scripts over as hooks, and the
  review lists them.
- `wineo validate` doesn't check hooks, since a shell command can't be
  checked without running it.
- A [dry run](dry-run.md) never runs hooks.
