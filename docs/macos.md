# macOS

wineo and its desktop app run on Apple Silicon Macs. Windows programs run
through your own copy of [CrossOver](https://www.codeweavers.com/crossover),
and Mac programs run as [native environments](native.md). Both get the same
library, targets, hooks, art, notes, and playtime as on Linux.
[Install](#install) it from a download, or [build it yourself](#build-it).

## CrossOver

wineo doesn't include, download, or license CrossOver. Install it yourself,
in `/Applications` or `~/Applications`. wineo knows two runner names:

| Runner | App |
|---|---|
| `crossover` | `CrossOver.app` |
| `crossover-preview` | `CrossOver Preview.app` |

wineo uses arm64 bottles only, so the app needs CrossOver's arm64 loader.
wineo has been tested with CrossOver Preview 27.0. `wineo runners` lists
what it found, and says why when it skips an app. When an app's
`Info.plist` isn't XML, its version shows as `unknown version`.

Unless you, a template, or `defaults.runner` names a CrossOver runner, a new
environment gets `crossover` when that app
can be used, or else `crossover-preview`. The name is written to the environment's
file, so installing the other app later never moves it. To move every
environment from one to the other:

```sh
wineo runners switch crossover-preview crossover
```

Running environments are skipped, and so is a bottle the new app can't run.
When an environment's app is gone and the other one is there, the error
names this command, and the desktop app offers a **Move to crossover** or
**Move to crossover-preview** button that does the same.

## Bottles

A CrossOver environment's `prefix` is a bottle. wineo makes it in its own
prefix folder unless you pass `--dir`, so CrossOver's app doesn't list it.
Don't point `--dir` into CrossOver's own `Bottles` folder: stopping a game
ends everything in its bottle, even a program CrossOver's app started.

```sh
wineo new -n hades --exe ~/Games/Hades/Hades.exe
```

- **Always `win64`.** These bottles run 32-bit and 64-bit programs.
  `win32` is refused.
- **Always a new folder.** CrossOver makes each bottle itself, so a folder
  that already exists is refused, even an empty one.
- **One environment each.** Two environments can't share a bottle.
- **No menus or file associations.** wineo keeps CrossOver from adding
  them for bottles it makes or copies.

To bring in a bottle you already have, quit its programs and import it:

```sh
wineo import prefix ~/path/to/bottle -n my-game --runner crossover
```

The bottle is copied, and CrossOver gives the copy its own ID. The original
stays as it was. `--adopt` uses the bottle where it is instead, but only one
already inside wineo's prefix folder. In a portable folder, bottles have to
sit directly in `DIR/prefixes`. Only arm64 bottles import, and `crossover-preview` takes
only Preview bottles; convert others in CrossOver first. A bottle doesn't
work with a Wine or Proton runner, or a Wine prefix with CrossOver.

[Clones](clone.md) and [portable copies](portable.md) of a bottle get their
own ID the same way. They're plain copies, so they take longer and use more
space than on a Linux filesystem with reflinks.

### CrossOver's own settings win

Variables set in a bottle's own CrossOver settings
(`[EnvironmentVariables]` in its `cxbottle.conf`) override the same ones in
wineo's `[env]`. That includes the graphics backend: setting
`CX_GRAPHICS_BACKEND` in `[env]` can work, but wineo doesn't promise it.

Installers wineo runs get `FEX_X87REDUCEDPRECISION=0`, unless you set it
yourself. CrossOver's own default is faster, but it corrupts file paths in
some older installers, GOG's among them, which then fail with "Path not
found". Games keep the faster default. If a game has the same trouble, or an
installer you run with `wineo exec`, turn it off for that environment:

```sh
wineo set my-game env.FEX_X87REDUCEDPRECISION=0
```

wineo sets some variables itself. A launch is refused when `[env]` has one
of them, and `wineo validate` reports it:
`CX_BOTTLE`, `CX_BOTTLE_PATH`, `CX_ROOT`, `CX_ENV`, `CX_DEBUGMSG`,
`WINEPREFIX`, `WINELOADER`, `WINESERVER`, and `WINEDLLPATH`.

### Stopping

Stopping a run ends everything in its bottle, including programs a launcher
left behind. Ctrl+C on `wineo exec`, or Cancel in the app's Run program,
does too, unless something else is using the bottle, like a run or another
`exec`, or a run of the same environment was lost. Then it stops waiting,
leaves the bottle alone, and says the program may still be open. If wineo lost track of a run and its bottle is still busy, `wineo
status NAME` says `Its bottle is still running.`

## Native Mac programs

Name the program inside the `.app`, not the `.app` itself, which macOS
would start on its own where wineo can't follow it:

```sh
wineo new -n celeste --native --exe /Applications/Celeste.app/Contents/MacOS/Celeste
```

## Where files live

| | Folder |
|---|---|
| Config | `~/Library/Application Support/wineo/config` |
| Data, with bottles in `prefixes` | `~/Library/Application Support/wineo/data` |
| Run state and logs | `~/Library/Application Support/wineo/state` |
| Cache | `~/Library/Caches/wineo` |

The rest of these docs use the Linux folders; read `~/.config/wineo` as the
config folder here, and so on. macOS ignores the `XDG_*` variables, since
an app opened from the Dock doesn't see what your shell sets, and the
terminal and the app would end up with two libraries. To keep your library
somewhere else, use a [portable folder](portable.md).

Your SteamGridDB key goes in your default Keychain (normally `login`), as
service `wineo` and account `steamgriddb`. macOS may ask before wineo reads
it. A Keychain that's locked or says no is an error, and wineo never falls
back to a plain text file then. The file is for a Mac with no Keychain
at all, and one that's already there is read when the Keychain has no key.

## The desktop app

It's the app from the [Desktop app guide](gui.md), with these differences:

- **Shortcuts use Cmd** where the guide says Ctrl: Cmd+F, Cmd+N, Cmd+S.
  Cmd-click marks a card, Cmd+wheel zooms, and Ctrl-click opens a card's
  menu, like a right click.
- **Closing the window keeps wineo running** in the Dock, and clicking its
  icon brings the window back. The icon's menu has up to three recently
  played games and **Add to library...**. There's no tray icon. With the window closed,
  the menu can lag behind changes made in the terminal; picking a game that
  has since gone just shows the window.
- **Quitting asks first** while wineo is in the middle of something, like
  making a bottle, or has notes you haven't saved. That holds up a logout or
  shutdown too, and choosing not to quit calls it off. Games you started
  keep running after wineo quits, as on Linux.
- **When something starts** can hide the window to the Dock, in Settings
  under **Desktop**.
- **Motion** set to **Follow the system** follows Reduce Motion in System
  Settings, checked at start and when the window gets focus.
- **The file chooser** can't take a file or folder whose name isn't valid
  UTF-8.
- **Some things aren't shown:** the Downloads and Snapshots pages,
  winetricks, the Heroic, store, and emulator choices in Add, and in
  Settings the Stores tab, Launch defaults, RetroArch, the tray, the
  GameCube adapter, the runner, DXVK, and vkd3d folders, and builds from
  other launchers. An environment's Settings leave out launch options, components,
  winetricks, and desktop entries. Other controllers work.

An app opened from the Dock or Finder gets a short `PATH`, without
Homebrew's folders or anything your shell adds. [Hooks](hooks.md) see that
`PATH`, so give programs in them by full path.

## What isn't available

wineo refuses these with `Not available on macOS.`:

- Steam, GOG, and Epic games, importing from Heroic, and emulated games
- Runner, DXVK, and vkd3d-proton downloads and updates
- winetricks, gamemode, gamescope, MangoHud, and Wine Wayland
- Making desktop entries. An environment that already has them turned on
  still starts.
- Making and restoring snapshots; `snapshot list`, `remove`, and `recover`
  work

wineo doesn't look for builds from other launchers either. Wine and Proton runners say `Only CrossOver runs Windows programs on
macOS.` The [feature backlog](features.md) lists what may come later.
gamemode, gamescope, MangoHud, Wine Wayland, and desktop entries are Linux
software, so they won't.

[Game details](details.md) work for a game you give a Steam number. ProtonDB
ratings and the anti-cheat warning are about Linux, so a Mac shows neither
and never asks for them.

A template's settings that CrossOver can't use, like the `gaming`
template's DXVK, are left out, and `new` says so.

### Sharing a library with Linux

A [portable folder](portable.md) can hold environments from both systems.
On a Mac, ones that use a Linux runner or need something in the list above load
and keep their settings, notes, tags, and art, and `wineo rm` works on them,
but they can't start, update, or install. A native environment starts if its
program runs on a Mac. The app shows **Linux only** in place of Play. They're
errors in [`wineo validate`](validate.md).

Global defaults macOS can't use, like `gamemode = true` or a Proton
`defaults.runner`, are ignored there. `validate` warns about them, and they
stay in the file for the Linux machine.

## Install

You need an Apple Silicon Mac with macOS 26.5 or later.

1. Get `wineo-X.Y.Z-arm64-macos.dmg` from the newest
   [release](https://github.com/MeandrousShark/wineo/releases) that has one.
   It's added a little after the Linux files.
2. Open it, and drag wineo to Applications.
3. Open wineo from Applications, not from the disk image.

That's the whole install. The app is signed and notarized by Apple, so macOS
only asks whether to open something from the internet. For Windows programs,
[install CrossOver](#crossover) too.

To update, stop your games, quit wineo, and replace the app with the new one.

### The command

The app holds the `wineo` command too. It's optional. To use it in a
terminal, link it. Look first at what's already there:

```sh
ls -l ~/.local/bin/wineo
```

A link to `/Applications/wineo.app/Contents/MacOS/wineo` is already right. If
it's a `wineo` you built and copied there before, remove it with
`rm ~/.local/bin/wineo`. Then make the link:

```sh
mkdir -p ~/.local/bin
ln -s /Applications/wineo.app/Contents/MacOS/wineo ~/.local/bin/wineo
```

A new Mac doesn't look in `~/.local/bin`. Add it once, and open a new
terminal:

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zprofile
```

`command -v wineo` then prints the link. Replacing the app updates the command
with it.

With the link in place, don't `cp` a `wineo` to `~/.local/bin/`, as this page
once said to: it writes into the installed app and breaks its signature. If
that happens, install the app again. Before going back to a wineo older than
1.15.0, remove the link.

### Moving from an app you built

Quit wineo and replace the app the same way. Your library stays. Keychain
may ask about your SteamGridDB key once for the app and once for the command.
Choose Always Allow, and later downloads don't ask again.

## Build it

You need an Apple Silicon Mac with macOS 26.5 or later (which CrossOver's
arm64 bottles need), Xcode's command line tools
(`xcode-select --install`), and a recent stable
[Rust](https://rustup.rs):

```sh
git clone https://github.com/MeandrousShark/wineo.git
cd wineo
cargo build --release -p wineo-cli -p wineo-gui
scripts/macos-app.sh /Applications
```

The app is signed on your Mac, without an Apple developer account. It holds
the `wineo` command too, and [linking it](#the-command) works the same. A
`wineo` you copied to `~/.local/bin` for an older version has to go first.

To update, stop your games, quit wineo, and replace the app:

```sh
git pull
cargo build --release -p wineo-cli -p wineo-gui
scripts/macos-app.sh --replace /Applications
```

The old app stays until the new one is ready. If macOS blocks your terminal
from changing apps, allow it in System Settings, under Privacy & Security,
App Management. Keychain sees each new build as a different program, so
expect it to ask about your SteamGridDB key again, even after Always Allow.
