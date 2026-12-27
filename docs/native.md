# Native Linux games

A native environment launches a Linux binary or script directly, with no
prefix and no runner. It shows up in `list`, `status`, desktop entries, and
art next to Wine environments.

Only what is specific to Wine or Proton is refused for a native environment.
Everything else, like gamemode, gamescope, MangoHud, `[env]`, targets, art,
and desktop entries, works the same for both kinds. `wayland` is Wine-only,
since it switches Wine's display driver; see [Launch options](launch-options.md).
So is `winetricks`, since verbs install into a prefix.

On a Mac, a native environment runs a [Mac program](macos.md#native-mac-programs),
without gamemode, gamescope, MangoHud, or desktop entries, so leave out `-d`.

## Creating one

```
$ wineo new -n rimworld --native --exe ~/Games/RimWorld/start.sh -d
Created native environment rimworld with target rimworld
Added a desktop entry for rimworld in rimworld, with no icon
```

`--native` makes the environment native. `--exe` adds the program to launch
as the default target, named after the environment, and `-d`/`--desktop`
gives that target a desktop entry. The exe is checked before anything is
written, so a bad one creates nothing. `--art` works as usual, while
`--runner`, `--arch`, `--dir`, `--template`, and `--install-exe` are
refused.

Without `--exe`, the environment starts with no targets:

```
$ wineo new -n rimworld --native
Created native environment rimworld
Add a target with: wineo setup rimworld
```

Guided `wineo new` asks first, unless `--native` already answered it:

```
What kind of environment?
  1) Windows program (Wine or Proton)
  2) Native Linux program

Press Enter to pick 1, or pick a number. Ctrl+C to cancel.
Choice:
```

On a Mac the choices are `Windows program (CrossOver)` and `Native Mac
program`, and there's no desktop entry question.

The native branch asks for the name, the executable, and art, then the
target's name and desktop entry. It skips location, runner, arch, and
installer. Esc at the Wine branch's template question goes back to this one.

A config written by hand works right away, since there's no prefix to build.
Start from [`native-environment.toml.example`](native-environment.toml.example)
(installed to `/usr/share/doc/wineo/native-environment.toml.example` by the
Arch package):

```toml
schema_version = 1
kind = "native"
gamemode = true

[targets.game]
exe = "~/Games/RimWorld/start.sh"
default = true
desktop = true
name = "RimWorld"
```

`kind = "native"` refuses the Wine-only keys `prefix`, `runner`, `arch`,
`gameid`, `store`, `dxvk`, `vkd3d`, `wayland`, and `winetricks`, plus a
target's `wayland`, each with its own line:

```
native environment dusklight can't set runner
```

A config without `kind` is a Wine environment, so existing configs are
unchanged. The kind can't be changed later with `set`; make a new environment
instead.

## What `exe` can be

| `exe` | Meaning |
|---|---|
| `/usr/bin/dusklight`, `~/Games/RimWorld/start.sh` | That file. It must exist and be executable. |
| `dusklight` (no `/`) | Looked up on `PATH` at launch |
| `C:\...`, or anything ending in `.exe`, `.msi`, `.bat`, or `.lnk` | Refused as a Windows program |
| A relative path like `bin/game` | Refused, except in a [portable folder](portable.md), where it resolves against the folder |

The file runs directly, not through `sh`, so a script needs its shebang line
and execute bit:

```
~/Games/Demo/start.sh is not executable. Run chmod +x on it.
```

A bare name is looked up on the `PATH` the game gets: the global `[env]`, the
environment's `[env]`, then `-e`, falling back to wineo's own `PATH`. Values
in `[env]` aren't expanded, so write `PATH` entries as absolute paths.

`cwd` defaults to the exe's own directory. For a bare name found on `PATH`,
it defaults to your home directory instead.

The exe is checked when `new`, `set`, `setup`, or an import writes it, and
again at launch. Reading a config never checks it, so `list` and `status`
keep working while a game's drive is unmounted.

## Launching and stopping

`start`, `run`, `restart`, `stop`, and `logs` work as they do for Wine. The
command is the exe and its arguments, wrapped in gamescope, `mangohud`, and
`gamemoderun` when those are on. The global `[env]`, the environment's `[env]`, and `-e` apply, and no
`WINE*` variables are added. `WINEPREFIX` is yours to set in `[env]` or `-e`
here, since wineo doesn't manage it for native environments.

The game runs in its own process group, and the run lasts until the whole
group is gone. A launcher script that starts the game and exits, like an
AppImage wrapper or GOG's `start.sh`, is still tracked:

```
$ wineo status rimworld
rimworld: running since 2026-09-25 20:43:05 (2 min ago)
  target     game (~/Games/RimWorld/start.sh)
  kind       native
  pid        702760, exited 1 min ago with code 0
             other processes are keeping rimworld running
```

`stop` sends SIGTERM to the group, waits `stop_timeout`, then sends SIGKILL.
A run whose supervisor died is cleaned up by `stop` the same way.

A program that leaves its process group, with `setsid` or by asking an
already running launcher like Steam to start it, isn't tracked after it
leaves.

## Other commands

| Command | Native behavior |
|---|---|
| `set` | `gamemode`, `mangohud`, `gamescope.*`, `env.*`, and `targets.*` work. Wine-only keys, including `wayland` and `winetricks`, and `kind` are refused. |
| `setup` | Skips the prefix and program scan. Adding a target goes straight to entering a path. |
| `desktop`, `art` | Work. The icon comes from art only, and an entry with no art uses the theme's generic icon. |
| `clone` | Copies the config and art under the new name, with desktop entries off. An `[emulation]` table comes along, so the copy counts as the same ROM. |
| `portable copy` | Copies the config and art. Absolute exe paths and an `[emulation] rom` outside the folder stay host paths and are listed in the review as `external path:` lines. |
| `rm` | Works and trashes config, art, and playtime. `--include-prefix` is refused because there is no prefix. |
| `exec`, `winetricks`, `programs`, `snapshot` | Refused: `dusklight is a native environment, so it has no prefix` |
| `templates`, `import` of a prefix | Wine only |

Desktop entries get `Game;` as their category when gamemode, gamescope, or
MangoHud is on, or the environment is an [emulated game](#emulated-games),
and `Utility;Software;` otherwise.

`status --json` has `"kind": "native"`, with `runner` and `prefix` set to
`null`. See [JSON output](json-output.md).

## Emulated games

A game that runs in an emulator is a native environment whose target runs
the emulator with the game, plus an `[emulation]` table saying where it came
from:

```toml
schema_version = 1
kind = "native"
title = "Metroid Prime"
tags = ["gamecube"]

[emulation]
emulator = "dolphin"
system = "gamecube"
rom = "~/Games/roms/gamecube/Metroid Prime (USA).rvz"

[targets.metroid-prime]
exe = "dolphin-emu"
args = ["-b", "-e", "/home/me/Games/roms/gamecube/Metroid Prime (USA).rvz"]
default = true
```

`wineo import roms` creates these from a folder of ROMs; see
[Emulated games](emulators.md). The target is what runs. Nothing builds
the command from `[emulation]`, so
if the two drift apart, the target wins. The game's own settings are the one
thing added to it, each time it starts. Launching, stopping, playtime,
hooks, and desktop entries work as for any native game.

| Key | Meaning |
|---|---|
| `emulator` | Required. One of `dolphin`, `retroarch`, `cemu`, `pcsx2`, `duckstation`, `ppsspp`, `rpcs3`, `melonds`, `mgba`, `xemu`, or `azahar`, or `custom` for anything else. An id wineo doesn't know is kept. |
| `system` | Optional. The game's system, like `gamecube` or `snes`. |
| `rom` | Required. The game's file or folder. `set` stores it absolute, with your home as `~`. |
| `resolution`, `renderer`, `aspect_ratio`, `vsync` | Optional. Settings for this game only, in Dolphin or RetroArch. |
| `options` | Optional. A table of any other settings, by the emulator's own names. |

Only a native environment can have the table. A Wine environment refuses it
with `dusklight isn't a native environment, so it can't set emulation.`, and
a Steam game refuses it like its other Wine and native keys. `emulator` and
`rom` can't be empty.

`set` and `unset` take `emulation.*`. A new table needs its emulator and ROM
in the same `set`:

```
$ wineo set prime emulation.emulator=dolphin emulation.rom=~/roms/prime.rvz
$ wineo set prime emulation.system=gamecube
```

Setting `emulation.system` alone before the table exists is refused with
`emulation.system needs emulation.emulator and emulation.rom in the same
set.` `unset` takes `emulation`, which removes the table,
`emulation.system`, and each of the game's own settings. `emulation.emulator` and `emulation.rom` can't be unset
on their own, since the table needs them.

The game's own settings, explained in
[Settings for one game](emulators.md#settings-for-one-game), look like this:

```toml
[emulation]
emulator = "dolphin"
rom = "~/roms/prime.rvz"
resolution = 4
vsync = true

[emulation.options]
"Graphics.Settings.wideScreenHack" = "True"
```

An option's name needs quotes when it has dots, and its value is always text.
`set` takes the name as it is, without quotes:
`emulation.options.Graphics.Settings.wideScreenHack=True`. `unset` takes one
option the same way, or `emulation.options` for all of them.

`set` refuses a setting the emulator would ignore:

```
error: emulation.resolution would be ignored: Dolphin takes 1 to 12, not `13`.
```

It checks only what you're changing, and all of them when you change
`emulation.emulator`. In a file edited by hand, such a setting stays, the game
starts without it, with a warning, and `validate` warns
`emulated_setting_ignored`.

In the desktop app, an emulated game's Source is its emulator, like
"Dolphin" or "RetroArch", so the list's Source column, sorting, grouping,
and filter chips follow it. A game with a `gog_id` stays GOG. `custom` and
ids wineo doesn't know show "Emulated". The filter offers a chip for each
emulator the library has, and emulated games no longer match the Native
chip. A [preset](gui.md#presets) names an emulator by its id, like `dolphin`, or
`emulated`. The card's button says Play.

`validate` warns `emulated_rom_missing` when the ROM is gone, and
`emulated_emulator_missing` when a target runs `flatpak run ID` and that
Flatpak isn't installed. The Flatpak check reads a target written as
`flatpak [options] run [options] ID ...` with a reverse-DNS app id, and
skips anything else rather than guess. A missing native emulator is
`native_exe_invalid`, as for any native target.

`list --json` and `status --json` add an `emulation` object. See
[JSON output](json-output.md).

### RetroArch

A RetroArch game runs with a core, the part of RetroArch that emulates
its system. wineo finds a native RetroArch's cores in the distro folders
(`/usr/lib/libretro`, `/usr/lib64/libretro`,
`/usr/lib/x86_64-linux-gnu/libretro`) and in `~/.config/retroarch/cores`,
and the Flatpak's in its own cores folder. A native RetroArch is never
offered a Flatpak core, or the reverse. A core counts when its
`*_libretro.so` file is there; an `.info` file alone doesn't. The core's
`.info` file, beside it or in RetroArch's info folders, gives its name,
the file types it takes, and its system. A core without one is offered by
file name and takes any file.

The target names the core with `-L`: a native RetroArch gets its full
path, and the Flatpak gets its file name, which RetroArch looks up in its
own cores folder:

```toml
[targets.chrono-trigger]
exe = "retroarch"
args = ["--appendconfig", "/home/me/.local/share/wineo/retroarch-quit.cfg", "-f", "-L", "/usr/lib64/libretro/snes9x_libretro.so", "/home/me/roms/snes/Chrono Trigger (USA).sfc"]
default = true
```

`validate` warns `emulated_emulator_missing` when a target's core file is
gone: a native target's `-L` path, or a Flatpak target's `-L` file name in
the Flatpak's cores folder.

A game gets its system from its core. A core that covers one system tags
every game with it; a core that covers several, like Genesis Plus GX or
mGBA, tags each game by its file type, and leaves a file that could be
for more than one system (like a `.cue` disc) without a tag. The systems
wineo knows are `nes`, `snes`, `n64`, `gamecube`, `wii`, `wiiu`, `gb`,
`gbc`, `gba`, `nds`, `3ds`, `virtualboy`, `ps1`, `ps2`, `ps3`, `psp`,
`xbox`, `mastersystem`, `gamegear`, `genesis`, `saturn`, `dreamcast`,
`pcengine` (SuperGrafx and CD games included), `atari2600`, `lynx`,
`ngp`, `ngpc`, `wonderswan`, and `wonderswancolor`.

#### Quitting with the game

On its own, RetroArch goes back to its menu when a game closes, so wineo
would keep counting playtime until RetroArch itself quits. So by default,
wineo has RetroArch quit when the game closes. Every RetroArch target
appends wineo's `retroarch-quit.cfg` (in wineo's data folder) to
RetroArch's config, and wineo writes that file each time it launches a
RetroArch game:

```
quit_on_close_content = "2"
config_save_on_exit = "false"
```

The second line stops RetroArch from saving these settings into its own
config when it quits, so it keeps behaving normally when you start it
yourself. It also means menu changes made during a game started by wineo
aren't saved on the way out. Save them with Save Current Configuration,
or with an override, which keeps them for that core or game. Save Current
Configuration also saves wineo's two lines into RetroArch's own config;
to undo that, set `config_save_on_exit = "true"` and
`quit_on_close_content = "0"` in `~/.config/retroarch/retroarch.cfg`.

To turn it off, set `quit_with_game` in the global config:

```toml
# ~/.config/wineo/config.toml
[retroarch]
quit_with_game = false # default true
```

or run `wineo set --global retroarch.quit_with_game=false`. wineo then
writes the file empty, so RetroArch behaves as it does on its own. The
setting covers every RetroArch game at once and never changes a target.
It needs RetroArch 1.9.1 or newer; older versions ignore it.

The Flatpak gets read-only access to wineo's data folder so it can read
the file. If wineo's data folder path contains a `|`, which RetroArch
reads as a separator, or can't be shared with the Flatpak, the target
leaves `--appendconfig` out, and playtime runs until RetroArch is quit.
If wineo can't write the file, the game still launches, with a warning.

## Heroic

Native games sideloaded into Heroic import as native environments. See
[Native Heroic games](downloads-and-imports.md#native-heroic-games).
