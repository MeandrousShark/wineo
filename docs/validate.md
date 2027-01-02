# Validate

```sh
wineo validate
wineo validate zomboid
wineo validate --fix
wineo validate --json
```

`wineo validate` looks for config mistakes and leftover state before a launch
trips over them. It checks the global config, every template, every
environment, and anything left behind by an environment that no longer exists.
Give a name to check only that environment: its config, targets, runtime
state, desktop entries, and art.

The desktop app runs the same checks from an environment's
[Check for problems](gui.md#checking-for-problems) and its
[Checkup page](gui.md#checkup).

Nothing is launched. Validate never runs wine or a program, so it's fast and
safe on a running environment.

## The report

Healthy environments aren't listed. A clean run prints one line:

```
$ wineo validate
No problems in 6 environments.
```

Otherwise problems are grouped by environment, or by file for the global
config and templates, with a level on each line:

```
$ wineo validate
zomboid
  error    target zomboid: C:\Games\Zomboid\ProjectZomboid64.exe not found
  warning  art: icon.png is recorded but missing
oldgame
  warning  desktop entry wineo-oldgame-oldgame.desktop has no environment

1 error, 2 warnings.
```

An **error** means something will fail: a command refuses the config, or a
launch can't work. A **warning** is leftover or odd state that doesn't stop
anything. `-v` also lists everything that was checked, with `ok` on the clean
ones.

A config that fails to parse shows its first error only. Fix it and run
validate again to see the next one. Its other checks are skipped until it
parses.

## Fixes

Some problems have a safe fix. At a terminal, validate lists them after the
report and asks once:

```
  1) Drop zomboid's missing icon record
  2) Remove oldgame's desktop entry
Numbers skip those fixes, like 1 3 4.

Press Enter to fix them, or pick numbers. Ctrl+C to cancel.
Choice:
Fixed 2 problems. 1 error left.
```

Enter applies every fix listed. Type one or more numbers, like `1 3 4`,
`1,3,4`, or a range like `2-4`, to take those off the list. It's shown again
with what's left.
Ctrl+C cancels without fixing anything.

With no terminal, validate only reports. `--fix` applies every fix without
asking, for scripts.

Fixes never touch an art file, and the only fix that
touches a prefix installs missing [winetricks verbs](config-files.md#winetricks-dependencies),
the same way `start` would. A fix edits a config in two cases: dropping an
`art.toml` record whose file or target is gone, and renaming
[deprecated keys](config-files.md#deprecated-keys) to their new names, like
`Rename hades's deprecated keys`. Both keep comments, formatting, and order,
and change nothing else. A missing prefix or an unsupported
`schema_version` is reported, never rewritten.

A fix never removes something because wineo couldn't read what would say it's
still needed, such as a config folder on a disk that isn't plugged in.

A fix takes the same lock as the command it stands in for. If an environment
is busy, say with a snapshot restore, its fix fails with the usual busy error
and the others still run.

Interrupted trash removal, restoration, or pruning is reported as an error.
Recovery is explicit: review with `wineo validate`, then use
`wineo validate --fix` to recover the reported operation. Do not use
conflicting commands until recovery is complete. Invalid or unavailable trash
storage is reported for attention rather than recovered by ordinary commands. A
trash entry wineo can't verify is reported as `trash_invalid`, naming the
entry, why, and what it blocks: only its own environment when its manifest
still reads and its paths match its name, or every environment otherwise.
When everything the entry kept is inside its folder, the issue says to delete
it with `wineo prune ID`; otherwise it names the folder to inspect and remove
by hand. `validate --fix` never deletes it.

A broken [`library.toml`](config-files.md#library-state) is the one file a
fix rewrites. The repair first copies it to
`library.toml.broken-<time>` beside it and makes sure that copy is on disk,
then writes a new file with every entry and setting it can still read, and
says how much came back:

```
Recovered 38 of 40 recognized entries fully and 2 partly. Some data could
not be recovered. Sort settings recovered. Presets recovered.
Original saved as library.toml.broken-2026-10-17T19-20-05.
```

A file a newer wineo wrote is never repaired, even when it's also damaged,
since that would throw away what the newer release saved.

Problems with `library.toml` as a whole are listed under its own heading,
right after `config.toml`, and so are [custom theme files](config-files.md#custom-themes)
that don't parse. One environment's entry is listed with that
environment.

## Prefixes no environment uses

`wineo rm` keeps a prefix unless you ask for it to go too, so one can be left
behind that no environment uses. validate lists those in wineo's own
`prefixes` folder:

```
warning: no environment here uses the prefix ~/.local/share/wineo/prefixes/old-game
         Use it again: wineo import prefix ~/.local/share/wineo/prefixes/old-game -n old-game --adopt
         Move it to the trash: wineo rm --leftover old-game
```

`--fix` never touches a prefix. Pick one of the two commands instead; see
[Removing a leftover prefix](trash.md#removing-a-leftover-prefix) for the
second.

A prefix isn't listed when anything in wineo could still use it: an
environment, a trash entry, an unfinished install, or a run. The folder's name
anywhere in a config, a template, `config.toml`, or a file kept beside your
configs counts too, so a hook that names it keeps it off the list. So does a
word that only happens to match, like a tag. A hook that builds the name from
pieces, calls a script, or gets there through a link isn't seen.

A prefix whose name can't be printed safely is listed without commands.

If playtime, art, or saved state is left for a prefix, `wineo rm` didn't remove
its environment, so its config was lost some other way. validate says "its
config is missing" and only offers to use it again, and `--fix` leaves those
traces alone.

When wineo can't tell, it lists none and says what's in the way
(`prefix_scan_skipped`): a config or trash entry that can't be read, or a
prefix that isn't where a game or trash entry says. An empty folder there counts
as a disk that isn't plugged in. Plug it in, or remove that environment or empty
that trash entry. A prefix you deleted yourself from wineo's own folder doesn't
get in the way.

A `prefix_root` you chose isn't looked at, since other programs may keep
prefixes there. CrossOver bottles never count, so on macOS nothing is listed.

## What it checks

| Area | Check | Level | Fix |
|---|---|---|---|
| `config.toml` | Syntax, unknown keys, bad values, unsupported `schema_version` | error | |
| `config.toml` | On macOS, a default it can't use, like `gamemode` or a Linux runner | warning | |
| Any config | A key under a deprecated name | warning | rename it |
| Templates | Same parse checks | error | |
| Templates | Runner or DXVK/vkd3d build that doesn't resolve | warning | |
| Environment config | Same parse checks | error | |
| Environment config | On macOS, something set that [isn't available there](macos.md#what-isnt-available) | error | |
| Wine environment | On macOS, a runner other than CrossOver | error | |
| Wine environment | CrossOver bottle used by another environment too | error | |
| Wine environment | CrossOver bottle its runner can't run | error | convert it in CrossOver first |
| Wine environment | A variable wineo [sets for CrossOver](macos.md#crossovers-own-settings-win) in the environment's or the global `[env]` | error | remove it |
| Wine environment | Runner doesn't resolve | error | hint: `wineo runners download`, except on macOS |
| Wine environment | DXVK or vkd3d build doesn't resolve | error | download it |
| Wine environment | `winetricks` verbs missing from the prefix's `winetricks.log` | warning | install them, like `start` does |
| Wine environment | `winetricks` verbs listed, but a Wine runner can't find `winetricks` on `PATH` | error | |
| Wine environment | Prefix missing, but `start` would build it | warning | |
| Wine environment | Prefix `start` would refuse, or one with the other layout | error | |
| Wine environment | Prefix inside another environment's prefix | error | |
| Target | Exe missing (a Unix path, or a `C:\` path in an existing prefix) | error | |
| Target | Unix working dir missing | error | |
| Target | `gamemode` on, but gamemode isn't installed | error | |
| Target | gamescope on, but gamescope isn't installed | error | |
| Target | `mangohud` on, but `mangohud` (or `mangoapp` under gamescope) isn't installed | error | |
| Target | `wayland` on, but the runner has no Wayland support | error | |
| Native target | Exe missing, not executable, or a Windows path | error | |
| Emulated game | `[emulation] rom` doesn't exist | warning | |
| Emulated game | A target's Flatpak emulator isn't installed | warning | |
| Emulated game | A RetroArch target's core file is gone | warning | |
| Emulated game | One of its own settings can't be used, or its default target has no place for them | warning | |
| Environment | Several targets and no default, so `start` needs `--target` | warning | |
| Runtime | Lost run | warning | clean it up, like `wineo stop` |
| Runtime | Unfinished installer | warning | clean it up, like `wineo stop` |
| Runtime | Interrupted snapshot restore | error | hint: `wineo snapshot recover` |
| Trash | Interrupted removal, restoration, or prune | error | recover with `wineo validate --fix` |
| Trash | Trash storage cannot be inspected | error | |
| Runtime | State dir for an environment that no longer exists | warning | remove it |
| Runtime | [Playtime log](stats.md) for an environment that no longer exists | warning | remove it |
| Desktop | Entry for an environment that no longer exists | warning | remove it and its icons |
| Desktop | An environment's entries out of date with its config | warning | rewrite them, like `start` does |
| Desktop | Portable config with `desktop = true` | warning | |
| Steam game | Steam isn't installed, or the chosen install is missing | error | |
| Steam game | A Steam library is unavailable | warning | |
| Steam game | A Steam file can't be read | error | |
| GOG game | A GOG folder state can't be read | error | |
| GOG game | `gog_id` set, but no folder state names the environment | error | hint: migrate it again, or `--unset gog_id` |
| GOG game | The environment's folder is owned by another environment | error | |
| GOG game | The game folder is mid-update | error | hint: `wineo update` |
| GOG game | Game folder missing or can't be checked | warning | forget it, only when surely deleted |
| GOG game | A folder's owner no longer exists | warning | clear the owner, and forget the folder when it's surely deleted |
| GOG game | Files wineo keeps for a game folder, with no record of it | warning | remove them |
| Wine environment | A prefix in wineo's folder [no environment uses](#prefixes-no-environment-uses) | warning | hint: use it again, or `wineo rm --leftover` |
| Wine environment | wineo couldn't look for those | warning | hint: what's in the way |
| Epic game | wineo's record of a game can't be read | error | |
| Epic game | `epic_id` set, but no record | error | hint: `wineo update NAME --repair` |
| Epic game | The record and Legendary's installed games disagree (not there, another folder, or another version), or Legendary's record can't be read | error | hint: `wineo update NAME --repair`, or `wineo import epic --forget APP` when no environment owns it |
| Epic game | Game folder missing or can't be checked | warning | |
| Epic game | An install, update, or repair didn't finish | error | hint: the command that finishes it |
| Epic game | Two environments have one `epic_id` | error | hint: `wineo rm` the copy |
| Epic game | No usable Legendary, once an Epic game exists | warning | wineo offers the download when needed, or set `[epic] legendary` |
| Art | `art.toml` fails to parse | error | |
| Art | Recorded file missing, or a target that no longer exists | warning | drop the record |
| Art | Duplicate files for one kind | warning | |
| Art | Art dir for an environment that no longer exists | warning | |
| Library | `library.toml` can't be read, doesn't parse, or has an unsupported `schema_version` | error | repair it, keeping a copy |
| Library | `library.toml` from a newer wineo | error | hint: update wineo |
| Library | A bad value, like `favorite = "yes"` or an unknown sort | warning | |
| Library | A key it doesn't know | warning | |
| Library | `[appearance]` names a theme that doesn't exist or can't be read, or a light theme as the dark one (or the reverse) | warning | |
| Library | A file in `themes/` doesn't parse | warning | |
| Library | An entry for an environment that no longer exists | warning | remove it, unless it holds notes or a [Steam number you gave](details.md#a-steam-number-you-give-a-game) |
| Library | An `app_id` that isn't a Steam number in quotes with no `0` in front, or one on a Steam, native, or emulated game | warning | |
| Library | An `anticheat_accepted` that isn't a list of text | warning | |
| Library | A `[details]` value that isn't `true` or `false` | warning | |
| Library | A preset's `genres` or `not_genres` with a key wineo doesn't know | warning | |

Some things are left out on purpose:

- The templates wineo ships aren't checked.
- DXVK and vkd3d builds aren't checked for Proton runners, which bring their
  own, or when the prefix already holds the pinned builds.
- When a prefix is missing, its `C:\` exe checks are skipped, since the prefix
  error covers them.
- When the runner doesn't resolve, a missing prefix isn't reported, since
  whether `start` would build it depends on the runner.
- On macOS, the checks for a feature that isn't available there are skipped,
  since one error already covers it. That goes for winetricks, launch
  wrappers, builds, Steam, GOG, Epic, and emulators.
- An interrupted snapshot restore skips the rest of that environment's
  checks. Recover it first.
- A leftover state dir that still records a lost run or an unfinished
  installer has no fix, because `wineo stop` can't reach it once the
  environment is gone. Remove it by hand once nothing from it is running.
- Runner downloads are a hint, not a fix, since runners are big.
- A missing GOG game folder may be on an unmounted drive, so its state is
  forgotten only when it has no owner and no journal, and the folder's
  nearest existing parent is on the filesystem the state recorded. Anything
  less certain is only reported. A game in the trash keeps its state until the
  entry is gone.

Locks aren't checked. Every wineo lock is released by the kernel when its
holder exits, so a stale one can't exist.

## Scope

Only the active root is checked: the standard locations, or the folder given
by `--portable` or `WINEO_PORTABLE_DIR`. Portable environments never get
desktop entries, so desktop checks are skipped there, apart from the warning
about a hand-edited `desktop = true`. GOG and Epic games live in the host
library only, so their checks are skipped in a portable root.

Shared-prefix discovery is also limited to registrations in the selected root;
idle registrations in other roots may not be detected.

## Exit status

Validate exits 1 when errors are left after any fixes, or when a fix failed,
and 0 otherwise, so warnings alone don't fail a script. Ctrl+C at the review
exits 130.

`--json` output is described in [JSON output](json-output.md#validate).
