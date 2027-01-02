# JSON output

`status`, `list`, `details`, `validate`, `stats`, `tag`, `progress`, `notes`,
`import gog --list`,
`import epic --list`, `import roms --list`, `import roms --emulators`,
`update --check`, `runners update --check`, `dxvk update --check`, and
`vkd3d update --check` accept `--json` for scripting:

```sh
wineo status hades --json
wineo status --json
wineo list --json
wineo details hades --json
wineo validate --json
wineo stats --json
wineo tag add co-op hades celeste --json
wineo progress set playing hades celeste --json
wineo notes show hades --json
wineo import gog --list --json
wineo import epic --list --json
wineo import roms ~/Games/roms/gamecube --emulator dolphin --list --json
wineo import roms --emulators --json
wineo update --check --json
wineo runners update --check --json
```

Each command writes one compact JSON document and a newline to stdout. Fields
use snake case, enum values are lowercase, optional values are `null`, arrays
remain arrays when empty, and timestamps use RFC 3339 with an offset. Saved
launch arguments and environment variables are never included.

## Compatible changes

These outputs are part of wineo's [stable contract](stability.md). A field
keeps its name, type, and meaning. Within a release series:

- New fields can appear, in any object. Scripts should ignore fields they
  don't know.
- Enum fields can gain values, so scripts should handle a value they don't
  know, for example by treating it as "other".
- Renaming a field, removing it, changing its type, or changing what a value
  means is a breaking change, and waits for the next major version.
- Validate's `code` values are stable, so new checks get new codes rather
  than reusing old ones.

Nothing in the output carries a version number; these rules are the
guarantee.

## Named status

`wineo status <name> --json` returns one object. The common status fields are:

```json
{
  "name": "hades",
  "tags": ["game"],
  "progress": "playing",
  "state": "running",
  "lost": false,
  "busy": null,
  "unresolved": false,
  "run": {
    "target": "game",
    "mode": "detached",
    "pid": 1234,
    "started_at": "2026-09-23T12:00:00Z",
    "program_exited_at": null,
    "ended_at": null,
    "exit_code": null
  }
}
```

`tags` is the environment's tags, an empty array when it has none.
`progress` is where you are with it: `playing`, `on-hold`, `plan-to-play`,
`beaten`, `completed`, or `abandoned`, and `null` when none is set, when
`library.toml` holds a value this wineo doesn't know, or when that file
can't be read (a warning on stderr says so). Named status also has `notes`,
the environment's notes as one string with `\n` between lines, or `null`;
collections leave `notes` out. `run` is
`null` when there is no saved run. Its timestamps and exit code are nullable,
and `mode` is `detached` or `attached`.

`state` reports runtime state independently of `busy` and `unresolved`:
`running`, `starting`, `exited`, `failed`, `stopped`, or `inactive` (never
started). `busy` is `null`, or the operation holding the environment:
`create`, `remove`, `winetricks`, `configure`, `launch`, `install`,
`cleanup`, `snapshot`, `copy`, `trash`, `migrate`, `update`, `hook-before`,
or `hook-after`. `unresolved` is `true` when an installer left a record that it
never finished cleanly. A run wineo lost track of is `run.lost`, not
`unresolved`; `wineo stop NAME` cleans up after either.

`hooks` is `{"before": true, "started": false, "after": false}`, saying
which [launch hooks](hooks.md) are set, or `null` when none is. The commands
themselves are never included.

Named status also includes `kind`, `wine`, `native`, or `proxied`; `runner` with
`configured`, `resolved`, and `version`; `prefix`; nullable `target_exe`, `gameid`, and `store`; `gamemode`, `gamescope`, `mangohud`, and `wayland` (see [Launch options](launch-options.md));
`winetricks`, the configured verbs, and `winetricks_missing`, those not yet in
the prefix's `winetricks.log`, both arrays (see
[Winetricks dependencies](config-files.md#winetricks-dependencies));
`desktop`, an array of target names; and nullable `dxvk` and `vkd3d` component
objects. Each component object has `configured`, nullable `resolved`,
nullable `installed`, and `current`. `configured` is also written as
`wanted`, its old name, until 2.0.

`runner.configured` is the configured value. `runner.resolved` follows the
same precedence as human status: the active operation's runner, then the
runner saved with the last run, then resolution of the configured value. It
is `null` if no runner can be resolved.

`bottle_busy` is `true` when a lost run's [CrossOver bottle](macos.md#stopping)
is still running something, and left out otherwise.

Named status also includes `played`, which is `null` for an environment
that has never been played, and otherwise has `seconds`, `sessions`, and a
nullable `last_played`. See [Playtime](stats.md).

A [native environment](native.md) has no runner or prefix, so `runner` and
`prefix` are `null`, along with `gameid`, `store`, `dxvk`, and `vkd3d`.

An [emulated game](native.md#emulated-games), a native environment with an
`[emulation]` table, keeps `"kind": "native"` and adds `emulation`:

```json
"emulation": {
  "emulator": "dolphin",
  "system": "gamecube",
  "rom": "~/Games/roms/gamecube/Metroid Prime (USA).rvz",
  "resolution": 4,
  "renderer": null,
  "aspect_ratio": null,
  "vsync": true,
  "options": { "Graphics.Settings.wideScreenHack": "True" }
}
```

`system` is `null` when the table has none, and `rom` is the path as the
config holds it. The rest are [the game's own
settings](emulators.md#settings-for-one-game) as the config holds them, even ones
the emulator would ignore: `null` for each that isn't set, and an empty `options`
when there are none. Other environments leave `emulation` out.

A [Steam game](steam.md) has `"kind": "proxied"` and more fields:
`launcher` (`steam`), `app_id`, `install`, one of `installed`, `updating`,
`installing`, `install_queued`, `uninstalling`, `not_installed`,
`unavailable`, or `unknown`, `install_progress`, and `started_by`.
`install_progress` is a whole percent from 0 to 100 while the game is
installing and Steam knows its size, otherwise `null`; Wine and native
environments don't have it. `install` is separate from `state`, which stays
the run status, so a game can be `inactive` and `installing` at once. `started_by`
is `wineo` while a wineo run is starting or running, `steam` when the game
was started from the Steam client, and `null` when it isn't running.
`install_problem` gives the reason when there is one, like `Steam's library
at /mnt/games isn't available`. Other kinds leave these fields out. `runner`,
`prefix`, `target_exe`, `gameid`, `store`, `dxvk`, and `vkd3d` are `null`,
and `desktop` is `["steam"]` when the game has a desktop entry.

`state` can also be `starting`, while Steam is asked to launch the game and
it hasn't appeared yet, with a `null` `pid`. A game started from the Steam
client is `running`, with `"started_by": "steam"`. Its `played` is Steam's
total, with `sessions` `null`, since Steam keeps no sessions, and `seconds`
`null` when Steam's playtime can't be read.

`status NAME --json` also has `details`, `protondb`, and `anticheat`, from
what's saved, each `null` when there's nothing. They're described under
[Details](#details). `status` never goes online for them.

## Details

`wineo details NAME --json` returns one object:

```json
{
  "name": "hades",
  "details": {
    "summary": "Defy the god of the dead...",
    "genres": ["action", "rpg", "indie", "hack-and-slash"],
    "other_genres": [],
    "developers": ["Supergiant Games"],
    "publishers": ["Supergiant Games"],
    "released": null,
    "on_steam_since": "2019-12-10",
    "store_url": "https://store.steampowered.com/app/1145360",
    "source": "steam",
    "language": "en"
  },
  "protondb": {
    "tier": "platinum",
    "recent_tier": "platinum",
    "reports": 2839,
    "app_id": "1145360",
    "app_id_from": "steam",
    "url": "https://www.protondb.com/app/1145360"
  },
  "anticheat": null
}
```

`details` is `null` when nothing usable is saved for the game.

| Field | Value |
|---|---|
| `summary` | The store's short description, or `null` |
| `genres` | Wineo's genre keys, maybe empty: `action`, `adventure`, `rpg`, `strategy`, `simulation`, `sports`, `racing`, `casual`, `indie`, `mmo`, `shooter`, `platformer`, `puzzle`, `fighting`, `hack-and-slash`, `arcade`, `music`, `visual-novel`, `horror`, `survival` |
| `other_genres` | The store's genres that have no key, as the store words them |
| `developers`, `publishers` | Lists of names, maybe empty |
| `released` | The release day, or `null`. Steam gives one for few games, so most Steam games have `on_steam_since` instead |
| `on_steam_since` | The day a game came to Steam, early access or not, when Steam gives no release day of its own, or `null`. At most one of this and `released` is set |
| `store_url` | The game's store page, or `null` |
| `source` | `steam` or `gamesdb` |
| `language` | The language of the text shown, `en` today |

`protondb` is `null` when no rating is saved, when the game has no Steam
number, for a game that can't be rated (native, emulated, or on macOS), and
for a tier wineo doesn't know.

| Field | Value |
|---|---|
| `tier` | `platinum`, `gold`, `silver`, `bronze`, `borked`, or `pending` while ProtonDB has too few reports. A game ProtonDB has never heard of is `pending` with `reports` `0` |
| `recent_tier` | The tier from recent reports, which can equal `tier`, or `null` |
| `reports` | How many reports, as a number |
| `app_id` | The Steam number the rating is for, as text |
| `app_id_from` | `steam` for a Steam game's own number, `match` for one found for a GOG or Epic game, `you` for one [you gave](details.md#a-steam-number-you-give-a-game) |
| `url` | The game's page on ProtonDB |

`anticheat` is `null` unless the game's anti-cheat is
[known not to work on Linux](details.md#the-anti-cheat-warning):

```json
{
  "status": "broken",
  "names": ["Easy Anti-Cheat"],
  "url": "https://areweanticheatyet.com/"
}
```

`status` is `broken` or `denied`, and `names` holds up to 10 anti-cheat names,
maybe none. It's there whether or not you chose **Start anyway** in the app.

The text in `details` and `names` comes from the stores and the list, so
unlike the rest of wineo's JSON it isn't wineo's own wording.

When there is nothing to show at all, `details --json` exits 1 with a message
on stderr and no JSON. `--json` can't be combined with `--missing` or
`--app-id`.

## Collections

Nameless `status --json` and `list --json` return the same envelope:

```json
{
  "environments": [],
  "errors": []
}
```

Each item in `environments` contains the common status fields shown above,
including `hooks`, plus `kind`, which is `null` for a config that can't be read, a Steam
game's `launcher`, `app_id`, `install`, `install_progress`, `install_problem`,
and `started_by`, and an emulated game's `emulation`. In `list` each also has:

| Field | Value |
|---|---|
| `title` | The [title](config-files.md#title) the app shows, or the environment's name |
| `source` | The store's id, or what the game runs on when it has none: `steam`, `gog`, `epic`, `amazon`, `native`, `windows`, or an emulator's id. `null` for a config that can't be read |
| `playtime_seconds` | What `stats` counts, `0` for a game never played, and `null` when it isn't known |
| `last_played` | When it was last played, or `null` |
| `added` | When it was added to the library, or `null` when that isn't known |

Every item, in `list` and in nameless `status`, also has `genres`: the game's
[genre keys](#details), empty when no details are saved.

A play log that can't be read is a warning on stderr. Its game is still
listed, isn't in `errors`, and doesn't change the exit status.

`list` includes every environment whose runtime status can be read,
`list --tag` only those with every given tag, `list --progress` only those
with any of the given values (`none` for those with no progress), and
`list SEARCH...` only those
whose title, name, or a tag matches the words, with the desktop app's search
rules ([gui.md](gui.md#the-library)). `list --source` keeps those from any of
the given sources, `list --genre` those with every given genre (`none` for
those with no genre), `list --installed` leaves out Steam games that aren't
installed, and `list --running` keeps only those running or starting. With
more than one filter, all have to match. Nameless `status` includes environments that are running,
busy, or unresolved, or whose last run was lost. Both sort by environment name. `list --sort`,
`--reverse`, and `--favorites-first` change that, and the
[saved order](config-files.md#how-list-is-ordered) never does. A config that
can't be read still appears, with empty `tags`, unless `--tag`, `--source`, `--genre`, or
`--installed` is given; a search matches it by name only.

If a runtime status cannot be read for one environment, or with one of those
filters its config can't be read, it is omitted from `environments` and an error with its
`name` and `message` is added to `errors`.
The command still prints the complete partial result and exits with status 1.
Failures before a complete collection can be gathered, and failures of named
status, exit 1 with a diagnostic on stderr and no JSON on stdout. Clap
argument errors keep their normal stderr output.

## GOG

`wineo import gog --list --json` lists the games your GOG account owns:

```json
{
  "games": [
    {
      "id": "1094900565",
      "title": "RimWorld",
      "platforms": ["linux"],
      "state": "imported",
      "environment": "rimworld",
      "track": "installer",
      "branch": null,
      "pinned": null,
      "version": "1.6.4871 rev588",
      "update": "available",
      "applicable": true,
      "reason": null,
      "dlc": [{"id": "1233017772", "title": "Royalty", "state": "unknown"}]
    }
  ],
  "errors": [],
  "warnings": []
}
```

`platforms` holds `windows`, `mac`, and `linux`, the ones GOG sells the
game for. `state` is `not_installed`, `heroic` (installed by Heroic, not
migrated yet), `unfinished` (its install stopped before it finished),
`imported` (migrated from Heroic), or `installed` (installed by wineo). An
unfinished game's `environment` is the one its install is for, which may
not exist yet, and its `unfinished` is `true`; before that environment
exists, the fields below are as for a game that isn't installed.
Otherwise only an imported or installed game has `environment`,
`track` (`installer` or `galaxy`), `version` (the installer version, or the
build id on the Galaxy track, where the table shows GOG's name for it),
`update`, and `dlc`; the rest
have `null`, `false` for `applicable`, and an empty `dlc`. An imported game
whose update check failed, or any game in a [portable folder](portable.md),
where the check is skipped, has its `environment` but `null` for the rest.

`wineo update --check --json` checks the environments that track a GOG
or Epic game. Each row's `store` is `gog` or `epic`:

```json
{
  "environments": [
    {
      "name": "rimworld",
      "id": "1094900565",
      "store": "gog",
      "track": "installer",
      "branch": null,
      "pinned": null,
      "installed": "1.6.4871 rev588",
      "available": "1.6.4900 rev600",
      "update": "available",
      "applicable": true,
      "reason": null,
      "unfinished": false,
      "dlc": [{"id": "1233017772", "title": "Royalty", "state": "available"}]
    }
  ],
  "errors": [],
  "warnings": []
}
```

`installed` and `available` are installer versions, or build ids on the
Galaxy track (the table shows GOG's names for those builds), and `null`
when they aren't known. `unfinished` is `true` when an update or install
was interrupted and has to be finished before the game starts: with
`wineo update NAME`, or for a Galaxy game's first install, by installing
it again with `wineo import gog --game ID`. `import gog --list --json` has
it too, `false` for games that aren't imported.

In both, `branch` is the Galaxy branch the game follows, and `null` for
the default branch and on the installer track. `pinned` is the build id
the game is [pinned](gog.md#branches-and-pinned-builds) to, or `null`.

In both, `update` is `available`, `none`, `galaxy`, or `cant_compare`.
`galaxy` means a Galaxy game GOG lists no generation 2 build of on the
branch it follows, which wineo can't install; `wineo update NAME --reinstall --track installer`
moves it to offline installers. `applicable` says whether this wineo can
apply the update, Galaxy updates included, and `reason` says why not:
`galaxy`, `pinned` (a newer build waits on the branch of a pinned game,
which `wineo update NAME --latest` installs), or a sentence when the
versions can't be compared, including when a private branch's password
is missing. A DLC's `state` is `none` (up to
date), `available`, `unknown` (a migrated DLC whose version Heroic never
recorded), `cant_compare`, `failed`, `unavailable`, or
`not_installed` (owned and offered, but not installed yet: bought since, or
newly offered for the platform; `wineo update` installs it), and its
`title` is `null` when GOG's details don't list it. GOG ids are strings.

A game that can't be checked goes in `errors` with its `name` (the
environment, or `null`), `id` (or `null`), and `message`; the rest still
print and the command exits 1. `warnings` holds notes like an older saved
list standing in for one GOG couldn't send, and they also go to stderr.
A failure of `update --check NAME` exits 1 with a diagnostic on stderr and
no JSON, like named status.

`wineo update NAME --builds --json` lists the builds GOG offers for a
Galaxy game:

```json
{
  "environment": "papers-please",
  "id": "1207659209",
  "track": "galaxy",
  "branch": null,
  "pinned": null,
  "installed": "56353505673715002",
  "private_branches": false,
  "builds": [
    {
      "branch": null,
      "build": "56353505673715002",
      "version": "1.4.11.124",
      "published": "2023-03-22T06:14:05+0000",
      "latest": true,
      "private": false
    },
    {
      "branch": "Legacy (64-bit)",
      "build": "55257829924550446",
      "version": "1.2.76",
      "published": "2022-03-09T16:04:40+0000",
      "latest": true,
      "private": false
    }
  ]
}
```

`branch` and `pinned` say what the game follows, as above, and
`installed` is its base game's build id, or `null` when it isn't known. `private_branches` is `true`
when GOG says the game has branches only a password lists. `builds` has
the default branch first (`branch` is `null`), then the others, each
newest first. `version` is GOG's name for the build, or `null`;
`published` is GOG's timestamp as given, or `null` when GOG gives none; `latest` marks the build an
update on that branch goes to; and `private` marks a build listed with a
saved password. A game on the installer track has no builds to list: it
exits 1 with a diagnostic on stderr and no JSON.

Epic rows have the same keys. `track`, `branch`, and `pinned` are `null`.
`installed` is the version wineo recorded and `available` the Windows
build Epic lists, `null` when unknown. `update` is `available`, `none`, or
`cant_compare`, and `reason` is `null` or a sentence, never a word like
`galaxy`. `applicable` is `true` when `update` is `available` and wineo
can apply it now, and `false` otherwise, including when Legendary wants to
check the game's files first; `wineo update NAME --repair` does that. An Epic DLC's `state`
is `none`, `available`, `not_installed` (bought since, or one that failed
to install; `wineo update` installs it), `cant_compare`, or `unavailable`
(no Windows build). An Epic game that can't be checked, like one whose
record is missing or while logged out of Epic, goes in `errors`, and the
command exits 1 with the rest still printed.

## Epic

`wineo import epic --list --json` lists the games your Epic account owns:

```json
{
  "games": [
    {
      "id": "Kestrel",
      "title": "Kestrel Rally",
      "state": "not_installed",
      "reason": null,
      "environment": null,
      "version": null,
      "update": null,
      "dlc": []
    },
    {
      "id": "Harbor",
      "title": "Harbor Tactics",
      "state": "unavailable",
      "reason": "needs_linking",
      "environment": null,
      "version": null,
      "update": null,
      "dlc": []
    }
  ],
  "errors": [],
  "warnings": []
}
```

`state` is `not_installed`, `installed`, `unfinished`, `downloaded`, or
`unavailable`. `reason` is `null`, or for an unavailable game
`third_party` (another launcher manages it), `needs_linking` (it needs an
account at another launcher), or `no_windows_build`. `environment` is the
environment that owns the game, and `version` its installed version, both
`null` when there's none. `dlc` lists the installed DLC as `{"id",
"title", "state": "installed"}`, and is `[]` for a game that isn't
installed. `update` is `available`, `none`, or `cant_compare` for an
installed game, and `null` otherwise. `warnings` holds the same lines as
stderr, like a list that couldn't be refreshed. `errors` lists records
wineo couldn't read, each as `{"name", "id", "message"}` with `name` and
`id` `null`, since an unreadable record can't say which game it's for;
`message` names its file. The command exits 1 when there are any, as
`import gog --list` does. A command that
fails prints no JSON. Epic ids are strings.

## Runner and component updates

`wineo runners update --check --json` says, for each family with a build
installed, whether a newer release is out. It asks GitHub and downloads
nothing. `--json` needs `--check`. `wineo dxvk update --check --json` and
`wineo vkd3d update --check --json` write the same document for one family.

```json
{
  "families": [
    {
      "provider": "ge-proton",
      "installed": "GE-Proton10-20",
      "available": "GE-Proton10-27",
      "update": "available",
      "download_size": 522190848
    },
    {
      "provider": "dxvk",
      "installed": "dxvk-2.7.1",
      "available": null,
      "update": "none",
      "download_size": null
    }
  ],
  "errors": []
}
```

`provider` is `ge-proton`, `proton-cachyos`, `dxvk`, or `vkd3d`, and
`families` is always in that order. `installed` is the newest build
installed and `available` the build an update would install, both as
folder names, the ones `remove` takes. `update` is `available` or `none`;
`available` and `download_size`, the archive's size in bytes, are `null`
when it is `none`. With nothing installed it prints
`{"families":[],"errors":[]}`.

A family that couldn't be checked, or one you named that isn't installed,
is left out of `families` and added to `errors` with its `provider` and a
`message`. The rest still print, and the command exits 1.

## Emulated games

`wineo import roms PATH --list --json` lists the games an
[emulated games import](emulators.md) would find:

```json
{
  "emulator": "dolphin",
  "core": null,
  "games": [
    {
      "title": "Metroid Prime",
      "file": "Metroid Prime (USA).rvz",
      "rom": "/home/me/Games/roms/gamecube/Metroid Prime (USA).rvz",
      "system": "gamecube",
      "ambiguous": true,
      "state": "imported",
      "environment": "metroid-prime",
      "reason": null
    }
  ],
  "skipped": []
}
```

`emulator` is the emulator's id, or `custom` with `--custom`. `core` is the
RetroArch core's id, otherwise `null`. `file` is the game's file or folder
name, and `rom` its full path. `system` is `null` when it isn't known;
`ambiguous` is `true` when the file type doesn't say which system the game
is for, and then `system` is what `--system` gave, or `null`. `state` is
`new`, `imported` (with `environment`), or `unusable` (with `reason`, like
a file name that isn't valid UTF-8). `skipped` lists the subfolders that
couldn't be read.

`wineo import roms --emulators --json` lists the emulators wineo found:

```json
{
  "emulators": [
    {
      "id": "retroarch",
      "name": "RetroArch",
      "installs": [
        {
          "kind": "path",
          "exe": "retroarch",
          "path": "/usr/bin/retroarch",
          "app": null,
          "cores": [
            {
              "id": "snes9x",
              "name": "Nintendo - SNES / SFC (Snes9x)",
              "file": "/usr/lib/libretro/snes9x_libretro.so",
              "system": "snes",
              "extensions": ["smc", "sfc", "swc", "fig", "bs", "st"]
            }
          ]
        }
      ]
    }
  ]
}
```

Only emulators wineo found are listed. `kind` is `path` or `flatpak`;
`exe` is the program name for a `path` install, and `app` the Flatpak's
id for a `flatpak` one, each `null` otherwise. `path` is the program or
the Flatpak's export script. Only RetroArch's installs have `cores`. A
core's `system` is `null` when wineo doesn't know it, and `extensions` is
`null` for a core without an `.info` file, which takes any file.

## Validate

`wineo validate --json` reports every problem and never asks, even at a
terminal. With `--fix`, it applies every fix first and then reports what's
left. The exception is an interrupted snapshot restore
(`snapshot_restore_interrupted`), which `wineo snapshot recover` finishes; `--fix`
leaves it in `problems`, with its `fix` label, and lists it in neither
`fixed` nor `errors`:

```json
{
  "problems": [
    {
      "environment": "zomboid",
      "area": "target",
      "level": "error",
      "code": "exe_missing",
      "message": "target zomboid: C:\\Games\\Zomboid\\ProjectZomboid64.exe not found",
      "fix": null
    },
    {
      "environment": null,
      "area": "runtime",
      "level": "warning",
      "code": "state_dir_stray",
      "message": "state dir ~/.local/state/wineo/oldb has no environment",
      "fix": "Remove oldb's leftover state"
    }
  ],
  "fixed": ["Drop zomboid's missing icon record"],
  "errors": [
    {
      "fix": "Remove oldb's leftover state",
      "message": "environment `oldb` is busy: a snapshot operation is running"
    }
  ],
  "notes": []
}
```

`environment` is `null` for the global config, templates, and anything left
behind by an environment that no longer exists. `level` is `error` or
`warning`. `fix` is the label of the fix that would solve the problem, or
`null` when there isn't one. Paths under the home dir are shown with `~`.

`notes` is always there, and it's empty unless `--fix` had something to say. Each
one is a flat string, in the order it came up: what a library repair did, which
can run to two lines, or a warning, which also goes to stderr.

`code` names the check, so a script can match on it instead of the message.
The codes are stable:

| Area | Codes |
|---|---|
| `config` | `deprecated_key` |
| `global_config` | `global_config_invalid`, `default_ignored` |
| `template` | `template_invalid`, `template_unresolved` |
| `environment_config` | `environment_config_invalid`, `title_invalid`, `unavailable_on_macos` |
| `wine` | `runner_missing`, `build_missing`, `prefix_missing`, `prefix_refused`, `prefix_nested`, `winetricks_missing`, `winetricks_unavailable`, `bottle_shared`, `runner_refused`, `env_managed`, `prefix_unowned`, `prefix_scan_skipped` |
| `target` | `exe_missing`, `cwd_missing`, `gamemode_missing`, `gamescope_missing`, `mangohud_missing`, `wayland_unsupported` |
| `native_target` | `native_exe_invalid`, `emulated_rom_missing`, `emulated_emulator_missing`, `emulated_setting_ignored` |
| `environment` | `target_ambiguous` |
| `runtime` | `lost_run`, `installer_unresolved`, `snapshot_restore_interrupted`, `state_dir_stray`, `stats_stray` |
| `desktop` | `desktop_entry_stray`, `desktop_outdated`, `desktop_portable` |
| `steam` | `steam_not_found`, `steam_install_missing`, `steam_library_unavailable`, `steam_data_unknown` |
| `trash` | `trash_interrupted`, `trash_invalid` |
| `gog` | `gog_state_invalid`, `gog_state_missing`, `gog_folder_missing`, `gog_folder_taken`, `gog_mid_update`, `gog_owner_missing`, `gog_files_stray` |
| `epic` | `epic_record_invalid`, `epic_record_missing`, `epic_record_mismatch`, `epic_folder_missing`, `epic_unfinished`, `epic_id_taken`, `epic_legendary_missing` |
| `art` | `art_config_invalid`, `art_file_missing`, `art_target_unknown`, `art_duplicates`, `art_dir_stray` |
| `library` | `library_invalid`, `library_field_invalid`, `library_key_unknown`, `library_entry_stray`, `theme_invalid` |

`prefix_unowned` is one problem however many prefixes
[no environment uses](validate.md#prefixes-no-environment-uses), and its
`message` lists them. Its `environment` and `fix` are `null`.

A native target's working dir, gamemode, gamescope, and MangoHud problems use the `target` area.

`fixed` lists the fixes that were applied, and `errors` lists the ones that
failed, each with its `fix` label and a `message`. Both are always present,
and both are empty without `--fix`. A failed fix's problem stays in
`problems`.

The command exits 1 when any error-level problem is left or any fix failed,
and 0 otherwise. A failure before the checks finish exits 1 with a diagnostic
on stderr and no JSON on stdout.

## Tag

`wineo tag add` and `wineo tag remove` (or `rm`) with `--json` report what
happened to each name, in the order given:

```json
{
  "tag": "co-op",
  "changed": ["celeste"],
  "unchanged": ["hades"],
  "errors": [
    { "name": "missing", "message": "environment `missing` does not exist" }
  ]
}
```

`changed` lists the environments whose config was written, and `unchanged`
those that already had the tag (or, for `remove`, didn't have it), whose
files weren't touched. A name whose config is missing, unreadable, or invalid
goes to `errors` with its `name` and `message`, as in a collection, and the
others still apply. The command exits 1 when `errors` isn't empty, and 0
otherwise, including when everything was unchanged. A tag that isn't valid
fails before anything is written, exiting 1 with a diagnostic on stderr and no
JSON on stdout.

## Progress

`wineo progress set VALUE` and `wineo progress clear` with `--json` report
what happened to each name, in the order given, the way `tag` does:

```json
{
  "progress": "playing",
  "changed": ["celeste"],
  "unchanged": ["hades"],
  "errors": [
    { "name": "missing", "message": "environment `missing` does not exist" }
  ]
}
```

`progress` is the value that was set, and `null` for `clear`. `changed`
lists the environments whose progress was written, and `unchanged` those
that already had that value (or, for `clear`, had none). A name that
doesn't exist goes to `errors`, and the others still apply. The command
exits 1 when `errors` isn't empty, and 0 otherwise. A value that isn't
valid, or a `library.toml` that can't be read, fails before anything is
written, exiting 1 with a diagnostic on stderr and no JSON on stdout.

## Notes

`wineo notes show NAME --json` returns the notes, `null` when there are
none:

```json
{ "name": "hades", "notes": "Stuck on the third boss.\nTry the spear." }
```

`wineo notes set NAME TEXT --json` returns the notes as stored and whether
anything was written. `wineo notes edit` has no JSON output: it needs a
terminal, so use `notes set` in scripts.

```json
{ "name": "hades", "notes": "Stuck on the third boss.", "changed": true }
```

The stored notes can differ from the text given: line endings become `\n`,
control characters are left out, and blank lines at either end are removed.
Setting empty text clears the notes, and `notes` is then `null`.

`wineo notes clear NAME... --json` takes several names and reports like
`progress clear`, without a `progress` field:

```json
{ "changed": ["hades"], "unchanged": ["celeste"], "errors": [] }
```

Every failure of `show`, `set`, and `edit` exits 1 with a diagnostic on
stderr and no JSON on stdout.

## Stats

`wineo stats NAME --json` returns one object:

```json
{
  "name": "the-sims-4",
  "seconds": 18600,
  "sessions": 3,
  "average_seconds": 6200,
  "longest": { "seconds": 17460, "started_at": "2026-09-20T19:02:11Z" },
  "first_played": "2026-09-12T20:14:00Z",
  "last_played": "2026-09-26T10:00:00Z",
  "running": false,
  "imported_seconds": 0,
  "source": "wineo",
  "targets": [
    { "target": "game", "seconds": 17820, "sessions": 2 },
    { "target": "editor", "seconds": 780, "sessions": 1 }
  ]
}
```

Durations are whole seconds. `seconds` includes `imported_seconds`, the
total carried over from Heroic, while `sessions`, `average_seconds`, and
`longest` count only wineo's own sessions. `average_seconds`, `longest`,
`first_played`, and `last_played` are `null` when there's nothing to base
them on. A running session counts its time so far, and `running` is `true`.
`targets` is sorted by time played. `source` is `wineo` for Wine and native
environments.

A [Steam game](steam.md#playtime) has `"source": "steam"`. `seconds` and
`last_played` are Steam's, or `null` when Steam's playtime can't be read.
Steam keeps no sessions, so `sessions`, `average_seconds`, `longest`, and
`first_played` are `null`, `targets` is empty, and `--sessions` adds no
`sessions_log`.

This week's and this month's totals, which `wineo stats NAME` shows, aren't
in the JSON for any environment: they depend on the local time zone and the
current time, and `sessions_log` has what a script needs to work them out.

`--sessions` adds `sessions_log`, the environment's finished sessions as
they're stored, for charts:

```json
"sessions_log": [
  {
    "target": "game",
    "started_at": "2026-09-17T19:00:00Z",
    "ended_at": "2026-09-17T22:00:00Z",
    "seconds": 10800,
    "end": "exited"
  }
]
```

`end` is `exited`, `failed`, `stopped`, or `lost`.

Nameless `wineo stats --json` returns the collection envelope, with every
environment in `environments`, played or not, sorted by name. An environment
whose log can't be read is left out and reported in `errors`, and the command
exits 1.

`wineo stats --tag TAG --json` returns the same envelope with only the
environments that have every given tag.

`wineo stats --by-tag --json` returns one row per tag:

```json
{
  "tags": [
    {
      "tag": "game",
      "seconds": 367800,
      "sessions": 15,
      "environments": 3,
      "played_environments": 2,
      "last_played": "2026-10-06T19:00:00Z"
    }
  ],
  "untagged": {
    "seconds": 10800,
    "sessions": 1,
    "environments": 1,
    "played_environments": 1,
    "last_played": "2026-09-17T22:00:00Z"
  },
  "errors": []
}
```

`tags` is sorted by `seconds`, then by tag. `seconds` includes time imported
from Heroic and Steam's totals, and `sessions` doesn't, as in the overview. `untagged` is `null`
when every environment has a tag. A config that can't be read is reported in
`errors`, and the command exits 1.
