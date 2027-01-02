# Config file versioning

Global config, environment configs, templates, and art.toml carry a
top-level `schema_version` so a file can outlive the wineo version that
wrote it.
Snapshot manifests and internal metadata (component installs, runtime
records) have their own separate formats and are not covered here.

```toml
schema_version = 1
prefix = "~/prefixes/notepad"
runner = "wine-tkg"
arch = "win64"
```

## Which files are versioned

- `config.toml` (global config)
- `environments/<name>.toml`
- `templates/<name>.toml`, including the built-in `gaming` template
- `art/<env>/art.toml` (see [art.toml](#arttoml))

## Prefixes inside prefixes

Two environments may share the exact same prefix, but one environment's
prefix can't sit inside another's or contain it, since restoring, removing,
or copying the outer one would take the inner one along. `new`, `clone`,
imports, `set prefix=`, portable copies, snapshot restore, trash restore,
and `rm --include-prefix` refuse it: `b's prefix is inside a's prefix. Move
one of them first.` A hand edit can still nest two prefixes, and so can two
`wineo new` runs at the same moment. `wineo validate` reports any that
exist, filed under the inner environment; it has no fix, since fixes don't
edit environment configs.

## Symlinked configs

A config can be a symlink, say into a dotfiles repo, and stays one. wineo
follows the whole chain of links, writes a temp file beside the real file,
and replaces that. This covers `config.toml`, environment configs,
`library.toml`, `art.toml`, and themes. State, cache, and trash files aren't
configs, so they're replaced as before.

Any config that already exists keeps its permissions when wineo rewrites it,
link or not.

A link whose target is missing is refused and nothing gets created. A global
config error names the link; a dangling environment config just reads as an
environment that doesn't exist. A link repointed during a write is refused too,
so nothing is written; try again. A link into a read-only place, such as a Nix
store, fails with a write error.

## Creating an environment by hand

Write `environments/<name>.toml` yourself, or restore one from a dotfiles
repo, and `wineo start`, `run`, `exec`, `winetricks`, or `restart` builds the
missing prefix from the config's `runner` and `arch` before it does anything
else. `docs/environment.toml.example` in the repo (installed to
`/usr/share/doc/wineo/environment.toml.example` by the Arch package) is a
commented starting point with every key.

```
$ wineo start palworld
Creating a Proton prefix for palworld in ~/Games/prefixes/palworld, this takes a while
Started palworld
```

The config file itself is never written; DXVK, vkd3d, and desktop entries
come from the normal start that follows. Checks that fail fast, like an
unknown target or winetricks missing from PATH, still run before the build.
`programs`, `set`, `clone`, `snapshot`, and `portable copy` keep refusing a
missing prefix, since they read or copy one and a fresh empty prefix gives
them nothing to work with. `rm` can remove a registration without a prefix;
see [Trash and removal](trash.md).

Building is refused when the prefix path isn't safely empty, mainly to avoid
hiding a real prefix on an unmounted drive:

| What's at the prefix path | Result |
|---|---|
| A prefix of the runner's own layout | Nothing to build, already there |
| A prefix of the other layout (Wine vs. Proton) | Refused |
| On macOS, a CrossOver bottle (a folder with `cxbottle.conf`) with any other runner | Refused, and so is a Wine or Proton prefix with CrossOver |
| On Linux, an arm64 CrossOver bottle | Refused, since Wine and Proton can't run it there. Any other bottle counts as the Wine or Proton prefix it holds |
| Missing, but its parent exists and isn't empty | Built |
| Missing, under wineo's prefix root | Built, making parent dirs if needed |
| Missing, outside the prefix root, and its parent is missing too | Refused |
| Missing, outside the prefix root, and its parent is empty | Refused, with a hint to use `wineo setup` |
| An empty dir under the prefix root | Built in it |
| An empty dir outside the prefix root | Refused, with a hint to use `wineo setup` |
| Anything else non-empty | Refused as not a prefix |

A new [CrossOver bottle](macos.md#bottles) needs a path that doesn't exist
yet, so an empty dir is refused there too.

An empty dir looks exactly like an unmounted drive's mount point, so those
rows with a hint are left to `wineo setup`, which asks first. It offers to build any
missing prefix that isn't refused outright:

```
Its prefix doesn't exist yet.
  1) Skip for now

Press Enter to create it, or pick a number. Ctrl+C to cancel.
Choice:
```

Enter builds it and moves on to the setup menu with the new prefix's
programs; `Skip for now` leaves things as they are. When the path itself is
refused (the wrong prefix layout, say), `setup` prints the reason and
continues with no offer.

## Native environments

A top-level `kind = "native"` makes an environment launch a Linux program
directly, with no prefix or runner. A config without `kind` is a Wine
environment, so adding the key needed no schema bump: an older wineo refuses
a native config with `unknown field kind` rather than misreading it, and Wine
configs never get the key written. `docs/native-environment.toml.example`
(installed next to the Wine example) lists every key a native config can
hold. See [Native Linux games](native.md).

An emulated game is a native config with an `[emulation]` table
(`emulator`, `rom`, and an optional `system`). It needed no schema bump
either: a wineo before 1.7.0 refuses the file for its unknown key
rather than misreading it, and nothing else gets the table
written. A Wine config refuses it with its own line, and a proxied one like
its other refused keys. `emulator` ids aren't checked against wineo's list,
so a newer wineo's emulator reads and `set`s fine in an older one that has
the table. See [Emulated games](native.md#emulated-games).

The table's optional settings for one game (`resolution`, `renderer`,
`aspect_ratio`, `vsync`, and `options`) must be the right type. A value or an
option the emulator doesn't have still loads: `validate` warns, and the game
starts without it. An older wineo refuses a file that has any of them.

## Proxied environments

`kind = "proxied"` makes an environment a game another launcher installs,
launches, and owns. `launcher` names the launcher, only `steam` for now, and
`app_id` is the game's id there, as a string. A proxied config can also hold
`title` (see [Title](#title)), `tags`, `[hooks]`, and a top-level `desktop` switch, which defaults
to `false`. Every Wine and native key is refused, as is `[targets]`:

```
bg3 is a Steam game, so it can't set runner.
```

`launcher`, `app_id`, and a top-level `desktop` are refused the other way
around, on Wine and native configs (`hades isn't a Steam game, so it can't
set app_id.`). The `desktop` refusal adds `Set it on a target instead.`,
since every kind's targets take `desktop`. An empty
`app_id` is `Invalid app_id: empty.` A new `kind` value needed no schema
bump, for the same reason as `native`. Install state, size, and Proton build
are read from the launcher each time and never stored.
`docs/proxied-environment.toml.example` lists every key. See
[Steam games](steam.md).

The global config's `steam` key picks the Steam install for games when both
native and Flatpak Steam are installed: `"native"`, the default, or
`"flatpak"`. It needed no schema bump either.

```sh
wineo set --global steam=flatpak
wineo set --global --unset steam
```

An environment that owns an Epic game has a top-level `epic_id`, the
game's Epic app name, and it needed no schema bump: an older wineo refuses
the file for its unknown key rather than misreading it. Only `wineo import
epic` sets it, and `wineo set` refuses to change or remove it (`epic_id is
set by wineo import epic.`). It's valid on a Wine or Proton environment only,
never with `gog_id` or `heroic_id`, and must be non-empty, with no control
characters and no space at either end. See
[docs/environment.toml.example](environment.toml.example).

One global key is for Epic games (plan 0073), and needed no schema bump:
`[epic] legendary`, the path of the Legendary program to use. wineo talks
to Epic through Legendary, and looks for it here first, then for its own
downloaded copy, then for `legendary` on `PATH`. Leave it unset unless you
want a particular copy. `wineo set --global epic.legendary=PATH` saves
the path made absolute, so give a path, not a bare program name. A path
that isn't there, can't be run, or is older than 0.21.1 is an error that
names it, and wineo doesn't fall back to another copy.

```toml
[epic]
legendary = "~/.local/bin/legendary"
```

Two global keys are for installing GOG games, and needed no schema bump:

- `defaults.games_root`, where new GOG and Epic games install, each in a
  folder named after its title. Default `~/Games`. Store games live in the
  host library, so it's stored as `~/...` or an absolute path, never relative to
  a portable folder.
- `gog.language`, the language to install in, as a locale tag like `en-US`,
  `fr-FR`, or `pt-BR` (the default is `en-US`). wineo maps it to GOG's own
  language codes. A tag needs a 2 or 3 letter language; script, region,
  variant, and extension parts are fine. `english` or `en_US` is refused:
  `invalid value for gog.language: use a locale tag like en-US`.

```sh
wineo set --global defaults.games_root=~/Spiele
wineo set --global gog.language=de-DE
```

Three more global keys say where downloaded builds live:
`defaults.runner_root`, `defaults.dxvk_root`, and `defaults.vkd3d_root`.
They default to `runners`, `dxvk`, and `vkd3d` in wineo's data directory.
Downloads, `runners update`, the `*-Latest` aliases, and `remove` all work
in whichever folders these name.

```sh
wineo set --global defaults.runner_root=/mnt/fast/wineo/runners
wineo set --global --unset defaults.runner_root
```

## Launch options

`mangohud`, `wayland`, and `[gamescope]` needed no schema bump either, for
the same reason: an older wineo refuses a config using them with
`unknown field` instead of launching without them. They can also go in a
template. See [Launch options](launch-options.md).

## Hooks

`[hooks]` with `before`, `started`, and `after` shell commands, on an
environment, a target, or a template. A target's table replaces the environment's, and
`hooks = false` on a target turns them off. An empty command is refused.
Like the launch options, it needed no schema bump, and neither did
`started` (1.13.0): a release before it refuses a config with a `started`
hook as one from a newer wineo. See [Hooks](hooks.md).

## Tags

`tags` groups environments, like `game`, `work`, or `creative`. Tags use the
same characters as environment names (letters, digits, `-`, and `_`), match
exactly, and can't repeat. They work on Wine and native environments and in
templates, and needed no schema bump for the same reason as the launch
options.

The GUI uses **Play** for a game and **Launch** otherwise: the exact `game`
tag, a store, a Heroic import, or an emulator makes a game. This changes the
label, not launch behavior. Future creations from the built-in `gaming`
template receive the tag; existing environments are not retagged.

```sh
wineo set hades 'tags=["game", "co-op"]'
wineo list --tag game
wineo list --tag game --tag co-op   # both tags
wineo set hades --unset tags
```

Several `--tag` flags list only environments with all of them. When nothing
matches, `list` prints `No environments are tagged game` and exits 0.
`status NAME` shows a `tags` line, and `--tag` completes the tags in use.

## Title

`title` is the name a game's card shows in the desktop app. It works on every
kind of environment and needed no schema bump. A Wine or native environment
has none until you set one; a Steam environment gets one at import, as the
fallback for when Steam no longer knows the game.

The card, the details panel, and the poster-only overlay show, in order, your
`title`, a Steam game's name from Steam, the default target's desktop entry
name, and then the environment name. The desktop entry keeps its own name, so
a card's title can differ from it. Search matches the title and the
environment name, and sorting by name uses the shown title. The CLI keeps
using the environment name, which is what commands take.

Wineo writes a title for you in two places: the Steam import's fallback, and
the desktop app's new environment flow, which saves the typed Name. A title
is trimmed, can't be empty, can't hold control characters, and is at most
120 characters (counted as characters, not bytes). Any other Unicode is
fine. `wineo set`, the Settings page, and the new environment flow enforce
those rules. A title written by hand that breaks them still loads, and
`wineo validate` warns about it (`title_invalid`) without changing the file.

```sh
wineo set rimworld title=RimWorld
wineo set rimworld --unset title
```

On a Steam game, Settings shows the key read-only, and the card keeps using
Steam's own name. A released wineo from before this key only knew `title` as a
Steam-only key and refuses it on a Wine or native config, so going back to an
older release means removing the key first (see
[Unknown keys](#unknown-keys)). Templates don't take a `title`, since one
template serves many games.

## Winetricks dependencies

`winetricks` lists the verbs an environment needs. Before each `start`,
`run`, or `restart`, wineo installs the ones missing from the prefix, in
order, in one unattended `winetricks -q` call. A launch with nothing missing
starts no extra process.

```sh
wineo set hades 'winetricks=["vcrun2022", "corefonts"]'
```

```
$ wineo start hades
Installing vcrun2022, corefonts with winetricks
...
Started hades
```

- What counts as installed is winetricks' own record,
  `winetricks.log` in the prefix (`pfx/` for Proton). Verbs installed by hand
  with `wineo winetricks` count too, and the log travels with the prefix
  through clone, snapshots, and portable copies.
- If winetricks fails, the launch fails and names the verbs still missing.
  The next launch retries only those.
- A running environment isn't touched; `start` on one that's already running
  skips the install.
- `-e` overrides from the launch reach winetricks too.
- Removing a verb from the list only stops wineo from installing it again.
  winetricks can't uninstall.
- Settings verbs like `win10` or `renderer=vulkan` apply once. If the setting
  is changed by hand later, wineo won't put it back.
- Verbs are checked for shape only (no spaces, no leading `-`, no
  duplicates). An unknown verb fails when winetricks runs, with its own error.
- It's Wine-only, works in templates, and needed no schema bump, for the same
  reason as the launch options.

On Proton, umu runs its own winetricks, so nothing extra is needed. On Wine,
`winetricks` has to be on `PATH`, and a launch that needs it fails before
anything runs when it isn't. `status NAME` lists the verbs and marks missing
ones, and `wineo validate --fix` installs them ahead of time.

## Runners from other launchers

`external_runners` in the global config lets environments use Proton and
Wine builds that Steam, Heroic, and Lutris installed, read in place. It's
unset until wineo asks, and setting it to `true` or `false` records the
answer. It needed no schema bump: an older wineo refuses the file with
`unknown field` instead of ignoring the setting.

```sh
wineo set --global external_runners=true
wineo set --global --unset external_runners
```

When a name exists in several places, the first folder that has it owns it,
in this order: wineo's runners root, Steam, Heroic, Lutris. That holds even
when the first copy is broken, so a damaged wineo build reports an error
instead of quietly running another launcher's copy. The setting does nothing
while a portable folder is active.

## Creating an environment from a template

To reuse the same settings across environments instead of writing each one by
hand, write a template and create from it. A user template lives in
`templates/<name>.toml` in the config directory and can set:

```toml
schema_version = 1
runner = "proton"      # a runner name, or "proton" for the newest Proton installed
arch = "win64"         # or "win32"
gamemode = true
tags = ["game"]
dxvk = "latest"        # left out on Proton, which bundles its own
vkd3d = "latest"
gameid = "umu-12345"
store = "steam"

[env]
DXVK_HUD = "fps"
```

Then create an environment from it, optionally running an installer:

```sh
wineo new -n palworld -t mygame --install-exe ~/Downloads/setup.exe
```

Wineo builds the prefix with the template's runner and arch, then writes
the rest of its settings into `environments/palworld.toml`. Flags like
`--runner` and `--arch` win over the template, and a template without a
runner uses the global default. `wineo templates` lists the templates, and
the built-in `gaming` template can be shadowed by a file of the same name.
Its built-in settings include the `game` tag. A custom template named
`gaming` keeps its own settings and tags.
Targets come from the installer, `wineo setup`, or `wineo set` afterwards.

## Legacy files

A missing `schema_version` means a legacy, unversioned file. Wineo reads it
with the current parser and does not touch it just for reading: no bytes and
no modification time change. Wineo adds `schema_version = 1` only when it
also makes a real change to the file, in that same atomic write. A no-op edit
leaves a legacy file exactly as it is.

User templates have no wineo edit command, so a legacy template stays
unversioned until the user edits it themselves or a future command writes it.

## Unsupported versions

`schema_version = 0` written explicitly, a version newer than 1, or a value
of the wrong type are all refused with:

```
error: unsupported schema_version 2 in ~/.config/wineo/config.toml
A newer version of wineo wrote it; update wineo to use this file.
```

Wineo never rewrites or downgrades a version it doesn't recognize, and
nothing acts on a config in this state. A few commands that only finish or
show something carry on with defaults instead (see [A global config wineo
can't use](#a-global-config-wineo-cant-use)).

## Unknown keys

Every config refuses a key it doesn't know, so a typo like `gamemod = true`
fails instead of launching without GameMode:

```
error: invalid config ~/.config/wineo/environments/hades.toml: TOML parse error at line 4, column 1
  |
4 | gamemod = true
  | ^^^^^^^
unknown field `gamemod`, expected one of `schema_version`, `kind`, `prefix`, ...
A newer version of wineo may have written it; update wineo or remove the key.
```

The same happens when an older wineo opens a file a newer one wrote, say a
portable folder from another machine or a config after going back to an
earlier release. Only the files that use the newer key are refused; other
environments keep working. Reading an older file in a newer wineo always
works, but going the other way isn't promised.

Settings that only change how the desktop app shows your library, like
favorites or the sort order, stay out of these files, so that going back to
an older release only loses those preferences. The one exception is
[`title`](#title), which is the game's own name and lives in its config. They live in `library.toml`
(see [Library state](#library-state)), which ignores keys it doesn't know.

## Library state

`~/.config/wineo/library.toml` holds how the desktop app shows each
environment: favorites, hidden games, when it was added, the saved sort
and grid view, saved views (presets), the app's theme, the controller's
buttons, the order of `wineo list`, and which Steam games it has dealt with. It also holds each
environment's `id`, which `wineo` and the desktop app both use to store
artwork in the right environment.
It's written for you, one field at a time, and never stops anything from
launching. A bad value, like `favorite = "yes"`, counts as unset for that
field only and stays in the file until you fix it or change that setting.

```toml
schema_version = 1

[view]
sort = "playtime"         # name, last-played, playtime, added, source, or tags
descending = true
favorites_first = true
zoom = 125                # grid size in percent, 60 to 200
poster_only = true
random = "any"            # launchable (default) or any
layout = "list"           # grid (default), list, or coverflow
group = "tag"             # none (default), recent, tag, source, state, or progress
coverflow_fullscreen = true
advanced_settings = true  # show Settings' advanced sections, default false

[list]
sort = "last-played"      # wineo list's own order, name by default
favorites_first = true

[details]
lookup = true             # the answer to "look up game details?", no key until answered

[view.list_columns]       # list view column widths, only the ones moved off their default
state = 96
tags = 104

[appearance]
follow_system = true
dark = "cellar"
light = "daylight"
theme = "midnight"        # used when follow_system is false
improve_readability = false
motion = "system"         # system (default), full, or reduced
interface_size = 125      # percent, 100 (default) to 200
font = "Inter"            # no key means the built-in Noto Sans
language = "en-x-pirate"  # no key means follow the system

[desktop]
tray = true               # show a tray icon (default)
close = "quit"            # quit (default) or tray
on_start = "keep"         # keep (default) or hide
on_stop = "restore"       # restore (default) or show

[input]
controller = false        # read game controllers (default true)
gamecube_adapter = true   # read Nintendo's GameCube adapter (default false)
hint_bar = false          # show the bar of button hints (default true)
type = "nintendo"         # what's printed on the buttons (no key means automatic)
nintendo_swap_ab = true   # confirm with a Nintendo pad's bottom button (default false)

[input.buttons]
favorite = "rb"           # only the actions moved off their default
page_right = "y"

[environments.hades]
favorite = true
added = 2026-10-18T19:30:00Z
id = "3f9c2a6d0b7e4c1895a2d4e6f8a1b3c5"

[environments.my-old-disc]
app_id = "1145360"        # a Steam number you gave the game
anticheat_accepted = ["some-online-game"]  # started with Start anyway

[environments.old-demo]
hidden = true

[presets."Couch co-op"]
sort = "last-played"
descending = true
favorites_first = false
stores = ["steam"]
tags = ["co-op"]
not_tags = ["vr"]
progress = ["playing", "on-hold"]
not_progress = ["none"]
genres = ["rpg"]
not_genres = ["horror"]
show_hidden = false
group = "tag"
layout = "list"

[steam]
auto_import = false
baselined = ["/home/me/.local/share/Steam"]

[steam.games]
1145360 = "imported"
413150 = "baseline"
620 = "dismissed"
```

`[view]` holds the desktop app's saved view and a few of its display
choices: `sort` defaults to
`name`, and `descending` and `favorites_first` to `false`. `zoom` is the
grid's size in whole percent, any integer from 60 to 200, and defaults to
100. `poster_only` hides titles under the posters and defaults to `false`.
`random` is what the random picker draws from: `launchable`, the default,
skips shown games that can't start right now unless none can, and `any`
draws from every shown game. Either way the selected game is skipped while
there's another choice. An unknown `random` reads as `launchable`, and
`validate` warns about it. `layout` is how the library shows, `grid`, the
default, `list`, or `coverflow` (plan 0066); an unknown value reads as
`grid`, and `validate` warns about it. An older wineo reads `coverflow` the
same way, as `grid` with a warning, and one that updates a coverflow preset
writes `grid` into it. Repair keeps any string `layout`, so a layout from a
newer wineo survives it. `coverflow_fullscreen` makes the window fill the
screen whenever the library switches to coverflow, and defaults to
`false`. `advanced_settings` shows the advanced sections of Settings and
of an environment's page (plan 0070), and defaults to `false`; the app
writes it as soon as the switch is flipped. Anything but a boolean reads as
`false` with a `validate` warning, and repair drops it. An older wineo
ignores the key, `validate` there reports it as unknown, and repair keeps
it. `group` is how the library
splits into sections, `none`, the default, `recent`, `tag`, `source`, `state`, or `progress`; collapsed sections aren't
saved. Text that isn't one of these reads as `none` with a `validate`
warning, and repair keeps it, as it keeps an unknown `layout`. The
window's filters and Show hidden aren't saved in `[view]`, only in a preset.

`[view.list_columns]` (plan 0067) holds the widths the list view's columns
were dragged to, in whole logical pixels from 56 to 480, so the interface
size setting scales them with everything else. The keys are `state`,
`playtime`, `last_played`, `source`, and `tags`; Title takes what's left and
has none. Only a column moved off its default is written (`state` 128,
`playtime` 96, `last_played` 112, `source` 80, `tags` 176), so the table is
absent until you resize one, and saving a column at its default or resetting
it removes the key, and the table goes with its last key. The widths are one
setting for the whole library, not part of a preset, and they're read when
the app starts. A value that isn't a whole number in range counts as unset
for that column only and stays in the file, and `validate` warns about it,
as it does about a `list_columns` that isn't a table; unknown keys under the
table are ignored. An older wineo reads the file as if the table weren't
there, so the columns keep their default widths, and its `validate` warns
`view.list_columns: unknown key, ignored`. Its repair keeps the table when
it comes before the broken line and drops it when it comes after. A
repair from this version on keeps each good width and drops each bad one,
whether the table comes before or after the broken line.

Each `[presets."<name>"]` table is a saved view the desktop app can apply: a
sort and direction, `favorites_first`, the filters, `show_hidden`, `group`,
and `layout`. The filters are lists of ids: `stores` and `not_stores` take
`steam`, `gog`, `epic`, and `amazon`; `platforms` and `not_platforms` take
`native`, `windows`, an emulator id like `dolphin`, and `emulated` for a
custom or unknown emulator; `tags` and `not_tags` take tag names; `progress`
and `not_progress` take `playing`, `on-hold`, `plan-to-play`, `beaten`,
`completed`, and `abandoned`, plus `none` for a game with no progress;
`genres` and `not_genres` take wineo's
[genre keys](json-output.md#details), plus `none` for a game with no genre. A
progress or genre key wineo doesn't know is skipped with a `validate` warning
and kept when the preset is updated. A `not_` list
excludes what it names, and an empty or missing list filters nothing. A
preset doesn't hold the search, zoom, titles, or random setting, and
applying one doesn't change `[view]`. Names are up to 60 characters, not
empty, without control characters or space at either end, and two names
can't differ only in case; `validate` reports a hand-written name that
breaks these rules. A name that something else under `[presets]` already
uses, in any case, is taken too, so a save or rename never replaces it.
wineo writes every setting of a new preset except empty lists, edits a
changed one a field at a time, and keeps comments, unknown keys, and ids it
doesn't know. A bad value counts as unset for that field only, and
`validate` reports it. An older wineo warns about this table in `validate`,
leaves it alone when it writes the file, and its repair drops it.

`[appearance]` is the desktop app's theme (plan
0057). With `follow_system` on, the default,
the app shows `dark` or `light` as the desktop's mode changes; with it off,
it shows `theme` either way. Each names a built-in theme (`midnight`,
`daylight`, `cellar`, `cellar-light`, `high-contrast`, `dracula`,
`catppuccin-macchiato`, `catppuccin-latte`) or a custom one as
`custom:<id>` (see [Custom themes](#custom-themes)). The defaults are
`midnight` for `dark` and `theme`, and `daylight` for `light`. An unknown
theme, a custom one whose file is gone or doesn't parse, or a light theme in
`dark` (or a dark one in `light`) shows the default instead, and `validate`
warns about it; picking a theme for that slot in Settings writes a good value.
`improve_readability` raises the contrast of text colors that need it and
defaults to `false`. `motion` (plan 0063) is how much the app moves:
`system`, the default, follows the desktop's animation switch (GNOME's
`enable-animations` through the desktop portal, picked up while the app
runs; no portal means full motion), `full` always animates, and `reduced`
snaps movement and keeps fades. An unknown value reads as `system`, isn't
rewritten when the app saves, and `validate` reports it; repair keeps any
string and drops other types.

`interface_size` (plan 0063) scales the whole window, in percent on top of
the desktop's own scale. It defaults to `100`; Settings offers 100, 110,
125, 150, 175, and 200, and any whole number from 100 to 200 works. A
number outside that range clamps to it, a value that isn't a whole number
reads as `100`, and `validate` reports both. `font` is the family the app
draws its text in, by name. Without the key, it uses the built-in Noto
Sans, and picking that in Settings removes the key. A family that isn't
installed when the app starts falls back to the built-in font without
rewriting the file; an empty or non-string value does the same, and
`validate` reports that. Repair keeps any integer `interface_size` and any
string `font` and drops other types.

`language` (plan 0075) is the language tag wineo speaks in the app and the
terminal, like `en-US` or `en-x-pirate`. Without the key, wineo follows the
system's locale. Choosing Follow the system in Settings removes it, and so
does `wineo set --global --unset language`; `wineo set --global
language=TAG` writes it, refusing a malformed tag and warning about one this
version has no catalog for. `WINEO_LANGUAGE` overrides it. A tag this
version has no catalog for is kept as written and wineo falls back as if it
were unset, so a newer wineo's choice survives an older one. A string that
isn't a well-formed tag is kept too, and wineo falls back the same way; the
app shows it in Settings as "<value> (not a language tag)". An empty value
or one that isn't a string reads as unset. `validate` reports a malformed
tag or a non-string, and repair keeps any string and drops other types. See
[Languages](languages.md).

`[desktop]` (plan 0063) is how the desktop app sits on the desktop. `tray`
shows a tray icon and defaults to `true`. `close` is what the window's close
button does: `quit`, the default, quits, and `tray` closes the window and
keeps the app running in the tray. With no tray icon, or no tray on the
desktop to show it in, `tray` quits anyway, so the app is never left running
where you can't reach it. `on_start` is what the window does when the app
starts something: `keep`, the default, leaves it open, and `hide` closes it
to the tray and opens it again, where it was, once everything it hid for
has stopped. Only a run wineo starts itself hides it, not one that was
already running, a Steam launch, or a start from the CLI. Like `close =
"tray"`, it needs the tray, and if the tray goes away while the window is
hidden, the window comes back at once. `on_stop` is what happens once
everything started from the app has stopped: `restore`, the default,
brings back only a window that `hide` closed, and `show` also opens a
window you closed yourself with `close = "tray"`, but leaves an open window
where it is. It needs the tray too, and opening the window yourself in
between ends either. A value of the wrong type, or an unknown
`close`, `on_start`, or `on_stop`, reads as the default, isn't rewritten
when the app saves, and `validate` reports it; repair keeps any boolean
`tray` and any string `close`, `on_start`, or `on_stop` and drops other
types. An older wineo warns about this table in `validate`, and its repair
drops it. wineo 1.6 to 1.9 ignore `gamecube_adapter` and `hint_bar`, keep
them on edits, and call each an unknown key in `validate`.

`[input]` (plan 0066) is how the desktop app reads game controllers.
`controller` defaults to `true`, and turning it off in Settings writes
`false`. `gamecube_adapter` (1.10.0, plan 0072) defaults to `false`, unlike
`controller`: it's absent until turned on in Settings, which writes `true`,
and turning it back off writes `false`. It does nothing while `controller`
is off. A value of the wrong type reads as off. `hint_bar` (1.10.0, plan
0072) defaults to `true`: turning the Library's bar of button hints off in
Settings writes `false`, and a value of the wrong type reads as on. It
does nothing while `controller` is off. `type` (1.16.0, plan 0088) is
`xbox`, `playstation`, or `nintendo`, and says what's printed on every
controller but those on a GameCube adapter. No key means wineo tells by who
made it. An unknown value reads as no key, stays in the file, and
`validate` reports it. `nintendo_swap_ab` (1.16.0, plan 0088) defaults to
`false`, and makes A and B trade places on Nintendo controllers; a value of the
wrong type reads as off. `[input.buttons]` moves pad actions to other buttons, one key per
action that isn't on its default, so it's absent until you remap
something. The actions and their default buttons are `confirm` (`a`),
`back` (`b`), `favorite` (`y`), `mark` (`x`), `page_left` (`lb`),
`page_right` (`rb`), `first` (`lt`), `last` (`rt`), `layout` (`view`),
`fullscreen` (`start`), `random` (`ls`), and `panel` (`rs`, 1.16.0, plan
0087). A file that already gives `rs` to another action keeps that, and
`panel` has no button. The buttons are `a`, `b`,
`x`, `y`, `lb`, `rb`, `lt`, `rt`, `view`, `start`, `ls`, and `rs`, named
by their Xbox labels, so `a` is the button printed A on any pad, which a
Nintendo pad has on the right. They're stored as if `nintendo_swap_ab` were
off, so with it on, `a` is the button printed B there. The D-pad and left stick always move. An
unknown action or button counts as unset for that key only. When two
actions name one button, the earlier one in the list above keeps it, and
the later one goes back to its default button if that's free or has no
button otherwise; `validate` reports all three. Repair keeps any boolean
`controller`, `gamecube_adapter`, `hint_bar`, or `nintendo_swap_ab`, and any
string `type` or under `[input.buttons]`, and drops other types. An older wineo warns about this table in `validate`, and its repair
drops it.

`[steam]` is how the desktop app remembers what it has
[offered](steam.md#new-installs). `auto_import` imports new installs without
asking and defaults to `false`. `baselined` lists the Steam libraries whose
games have been recorded, by the path `libraryfolders.vdf` gives. `[steam.games]`
is keyed by app id, and an entry there is never offered again: `baseline` was
installed when its library was first read, `dismissed` you said no to, `imported`
has been imported, and `claimed` is an import in progress. Delete an entry to have
a game offered again. An older wineo warns about this table in `validate`, and its
repair drops it.

Each `[environments.<name>]` entry is keyed by the
environment's name. `favorite` and `hidden` default to `false`. `added` is
when wineo created or imported it, a TOML datetime in UTC; environments
made before wineo recorded it have none and sort last by date added. A
clone starts with a fresh entry, a removed environment's entry is dropped
(and kept with it in the trash), and a portable copy takes its entry along.

`app_id` is a [Steam number you gave the game](details.md#a-steam-number-you-give-a-game),
written by `wineo details NAME --app-id` or the app's **Steam number** field.
It's text: digits, with no `0` in front. Only a Wine or Proton game that
isn't a Steam game can have one, and a damaged or misplaced one is ignored
and never stops a game from starting. `anticheat_accepted` lists the
[anti-cheat list](details.md#the-anti-cheat-warning) entries the game was
started under with **Start anyway**; wineo removes one when its entry leaves
the list. A clone starts without either.

`[details]` holds `lookup`, the answer to the app's question about
[looking up game details](details.md#what-wineo-sends-where): `true`, `false`,
or no key until it's answered. Beside it, `strip_done = true` records that
the first lookup's progress strip was hidden or finished, so it isn't shown
again. The answers themselves are in wineo's cache,
not here: see [where it's saved](details.md#where-its-saved).

`id` is wineo's own: 32 lowercase hex characters, written when an
environment is created, imported, or cloned. It tells an environment apart
from a later one with the same name, so artwork that was being fetched for
one is never stored in the other, while editing an environment keeps its
id. Don't edit it. An environment from before 1.10.0 gets one the first
time artwork is written for it, and removing the key only makes wineo
write a new one then. Anything but 32 lowercase hex characters reads as no
id with a `validate` warning, and repair drops it. An older wineo ignores
the key and keeps it, and `validate` there reports it as unknown, once for
each environment that has one. While `library.toml` can't be written,
wineo tells environments apart by their config file instead, as 1.9.0
did, so an edit made while artwork is being fetched stops that artwork
from being stored.

When the file doesn't parse, or has a `schema_version` this wineo doesn't
support, favorites and hidden games are off and every write to it is refused,
so the file stays exactly as it is. `wineo validate --fix` or Checkup can
repair it: the original is copied to `library.toml.broken-<time>` (with
`-2`, `-3` if that name is taken), and that copy is synced to disk before
the new file replaces it. The repair keeps each setting whose line still
reads correctly on its own, under an entry, `[view]` (and
`[view.list_columns]`), `[appearance]`,
`[desktop]`, `[input]`, `[steam]`, `[list]`, `[details]`, or a preset, and reports what it couldn't keep. A
file from a newer wineo is never repaired;
update wineo instead. The fix that removes entries for environments that no
longer exist adds `schema_version = 1` if the file had none.

The desktop app notices an edit to `library.toml` or a playtime log by its
times, size, and inode, without reading it again every two seconds. On a
filesystem that keeps coarse times, like FAT on a portable drive (2 s), two
same-size edits made in place within one tick can look like one, so the
second shows up with the next change or a restart. wineo's own writes
replace the file or grow the log, so this only affects hand edits.

### How list is ordered

`[list]` holds the order `wineo list` uses when you don't give one, apart from
the desktop app's in `[view]`:

```sh
wineo set --global list.sort=last-played
wineo set --global list.favorites_first=true
wineo set --global --unset list.sort
```

`sort` is `name` (the title, A to Z, and the default), `last-played`,
`playtime`, `added`, `source`, or `tags`. `favorites_first` lists your
favorites before the rest, each part in that order, and is `false` by default.
For one run, `--sort` and `--favorites-first` (or `--favorites-first=false`)
win over both. `--reverse` turns the order around: favorites still lead, games
with nothing to sort by stay last, and ties stay in the order of their titles.

`list --json` ignores both, so what a script gets doesn't change with them. An
unknown `sort` counts as `name`, and a `favorites_first` that isn't `true` or
`false` counts as `false`; `validate` reports either. Repair keeps any text in
`sort`, since a newer wineo may know it. wineo 1.16.0 doesn't know `[list]`:
`validate` there says so, and its repair drops the table.

### Custom themes

Each custom theme is a file in `~/.config/wineo/themes/`, which the
portable folder overrides like the rest of the config. Settings makes and
edits them, but they're plain TOML you can copy between machines or write
by hand:

```toml
schema_version = 1
name = "My Cellar"
kind = "dark"             # dark or light
based_on = "cellar"       # a built-in theme

[colors]
background = "#191513"
surface = "#231d1a"
border = "#3a302a"
foreground = "#eee6df"
muted = "#a8988c"
primary = "#e08060"
success = "#5fcb8c"
warning = "#e9c25a"
danger = "#f26d6d"
```

The file name is the theme's id, so `my-cellar.toml` is
`custom:my-cellar` in `library.toml`. Settings picks the id once, when it
creates the theme, from the name it starts with, adding `-2`, `-3` if that
file exists. Renaming a theme only changes `name`, so the id and every
reference to it stay put. Two custom themes can't share a name, ignoring
case.

A theme file is read leniently, like `library.toml`, so it never stops the
app. An unknown key is ignored. A missing or unknown `kind` counts as dark.
`based_on` must name a built-in theme; otherwise the default for the kind
(Midnight or Daylight) stands in. A missing color, or one that isn't
`#rrggbb`, comes from `based_on`. A file that doesn't parse is left out of
the theme lists, anything pointing at it shows the default, and `validate`
warns about it. Settings adds `schema_version = 1` when it edits a file
that had none, and won't edit one from a newer wineo.

## A global config wineo can't use

When `config.toml` has an unknown key or an unsupported version, commands
that act on settings refuse with the errors above: `set`, `new`, `start`,
removing a runner, portable copies, and the rest. When it's broken in
another way, like bad TOML or a value of the wrong type, they use the
default settings and say so:

```
warning: using default settings: invalid config ~/.config/wineo/config.toml: TOML parse error at line 2, column 10
```

A few commands carry on with defaults and that warning even for an unknown
key or an unsupported version, since refusing would leave something half
done:

- `wineo status`, which only shows things.
- `wineo stop`. The stop timeout is the only global setting it reads, so a
  wrong guess costs seconds, and refusing would leave a game you can't stop.
- Finishing an interrupted snapshot restore or trash removal.

`wineo validate` reports the problem as `global_config_invalid`, with the
same hint.

## Deprecated keys

Nothing is deprecated yet. When a 1.x release renames a key, the old name
keeps working until 2.0. wineo reads it as the new one without touching the
file, and a command prints one line for the whole library:

```
warning: 3 configs use deprecated keys; see wineo validate
```

`wineo validate` reports each one as `deprecated_key`, like
``~/.config/wineo/environments/hades.toml: `old_name` is deprecated since wineo 1.4; use `new_name` ``,
and its fix renames the key in place, keeping comments and order. Until
then, `wineo set` and `--unset` take either name and edit the key the file
already has, so a file stays readable by releases from before the rename.
Setting both names in one file is an error that names both.

## Version bumps

New keys never change `schema_version`. A 1.x release may raise it only
when an existing value starts to mean something different, and then only in
the files that use the new meaning; every other file keeps
`schema_version = 1`, so an older 1.x can still read it. Every later 1.x
reads every older version by that version's rules, and 2.0 migrates older
files instead of refusing them. When settings from files with different
versions combine, each value follows the version of the file it came from.

## Snapshots

Restoring a snapshot brings back the exact config text that was saved,
version key and all. A snapshot of a legacy config restores as legacy, and
only gets `schema_version = 1` on its next edit.

## art.toml

Each environment's art store keeps its own `art/<env>/art.toml`, versioned
under the same `schema_version = 1` rules. It is not part of the
environment config, so adding art does not bump that config's schema.

A top-level `game` holds the SteamGridDB game ID once picked. Each kind is a
table with `file`, the stored file name, and exactly one source key:
`steamgriddb` with the asset ID, `manual` with the original file name,
`gog` with the GOG game ID the art came from, or `epic` with the Epic game
id.
Target overrides live in the same file as `[targets.<target>.<kind>]` with
the same fields, so the game ID is shared across the environment and its
targets:

```toml
schema_version = 1
game = 5247

[icon]
file = "icon.png"
steamgriddb = 36952

[grid]
file = "grid.jpg"
manual = "poster final.jpg"

[targets.server.icon]
file = "icon.svg"
manual = "server.svg"
```

Unknown keys are refused, like other configs, and a bad value invalidates
the whole file. While art.toml can't be read, desktop entries keep the icon
they already have and wineo says why, instead of treating the environment
as having no art. wineo keeps the rest of art.toml as it was when it writes
the file, so hand-added comments survive. See [Artwork](art.md) for the
commands that read and write it.
