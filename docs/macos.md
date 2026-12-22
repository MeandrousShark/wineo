# macOS

wineo and its desktop app run on Apple Silicon Macs. Windows programs run
through your own copy of [CrossOver](https://www.codeweavers.com/crossover),
and Mac programs run as [native environments](native.md). Both get the same
library, targets, hooks, art, notes, and playtime as on Linux. There are no
Mac downloads yet, so you [build it yourself](#build-it).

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

A new environment gets `crossover` when that app can be used, and
`crossover-preview` otherwise. The name is written to the environment's
file, so installing the other app later never moves it. To move every
environment from one to the other:

```sh
wineo runners switch crossover-preview crossover
```

Running environments are skipped, and so is a bottle the new app can't run.
When an environment's app is gone and the other one is there, the error
names this command, and the desktop app offers a **Move to crossover** (or
**crossover-preview**) button that does the same.

## Bottles

A CrossOver environment's `prefix` is a bottle. wineo makes it in its own
prefix folder, so CrossOver's app doesn't list it.

```sh
wineo new -n hades --exe ~/Games/Hades/Hades.exe
```

- **Always `win64`.** These bottles run 32-bit and 64-bit programs.
  `win32` is refused.
- **Always a new folder.** CrossOver makes each bottle itself, so a folder
  that already exists is refused, even an empty one.
- **One environment each.** Two environments can't share a bottle.
- **No menus or file associations.** wineo keeps CrossOver from adding
  them for its bottles.

To bring in a bottle you already have, quit its programs and import it:

```sh
wineo import prefix ~/path/to/bottle -n my-game --runner crossover
```

The bottle is copied, and CrossOver gives the copy its own ID. The original
stays as it was. `--adopt` works only for a bottle already inside wineo's
prefix folder. Only arm64 bottles import, and `crossover-preview` takes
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

wineo sets some variables itself. A launch is refused when `[env]` has one
of them:
`CX_BOTTLE`, `CX_BOTTLE_PATH`, `CX_ROOT`, `CX_ENV`, `CX_DEBUGMSG`,
`WINEPREFIX`, `WINELOADER`, `WINESERVER`, and `WINEDLLPATH`.

### Stopping

`wineo stop` ends everything in the bottle, including programs a launcher
left behind. Ctrl+C on `wineo exec` does too, unless a run of the same
environment is going. Then it stops waiting, leaves the bottle alone, and
says the program may still be open. If wineo lost track of a run and its
bottle is still busy, `wineo status` says `Its bottle is still running.`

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

Your SteamGridDB key goes in your login Keychain, as service `wineo` and
account `steamgriddb`. macOS may ask before wineo reads it. A Keychain
that's locked or says no is an error, and wineo never falls back to a plain
text file then.

## The desktop app

It's the app from the [Desktop app guide](gui.md), with these differences:

- **Shortcuts use Cmd** where the guide says Ctrl: Cmd+F, Cmd+N, Cmd+S.
  Cmd-click marks a card, Cmd+wheel zooms, and Ctrl-click opens a card's
  menu, like a right click.
- **Closing the window keeps wineo running** in the Dock, and clicking its
  icon brings the window back. The icon's menu has your three most recently
  played games and **Add**. There's no tray icon. With the window closed,
  the menu can lag behind changes made in the terminal; picking a game that
  has since gone just shows the window.
- **Quitting asks first** while something is running. That holds up a
  logout or shutdown too, and choosing to keep running calls it off.
- **When something starts** can hide the window to the Dock, in Settings
  under **Desktop**.
- **Motion** follows Reduce Motion in System Settings, checked at start and
  when the window gets focus.
- **The file chooser** can't take a file or folder whose name isn't valid
  UTF-8. Type its path instead.
- Pages and settings for things macOS doesn't have aren't shown, the
  GameCube adapter included. Other controllers work.

An app opened from the Dock or Finder gets a short `PATH`, without
Homebrew's folders or anything your shell adds. [Hooks](hooks.md) see that
`PATH`, so give programs in them by full path.

## What isn't available

wineo refuses these with `Not available on macOS.`:

- Steam, GOG, and Epic games, importing from Heroic, and emulated games
- Runner, DXVK, and vkd3d-proton downloads, and builds from other launchers
- winetricks, gamemode, gamescope, MangoHud, and Wine Wayland
- Desktop entries
- Making and restoring snapshots; `snapshot list` and `snapshot remove` work

Wine and Proton runners say `Only CrossOver runs Windows programs on
macOS.` The [feature backlog](features.md) lists what may come later.
gamemode, gamescope, MangoHud, Wine Wayland, and desktop entries are Linux
software, so they won't.

A template's settings that CrossOver can't use, like the `gaming`
template's DXVK, are left out, and `new` says which.

### Sharing a library with Linux

A [portable folder](portable.md) can hold environments from both systems.
On a Mac, the Linux ones load and keep their settings, notes, tags, and
art, and `wineo rm` works on them, but they can't start, update, or
install. The app shows **Linux only** in place of Play. An environment that
turns on something from the list above, or uses a Linux runner, is an error
in [`wineo validate`](validate.md).

Global defaults macOS can't use, like `gamemode = true` or a Proton
`defaults.runner`, are ignored there. `validate` warns about them, and they
stay in the file for the Linux machine.

## Build it

You need an Apple Silicon Mac, Xcode's command line tools
(`xcode-select --install`), and a recent stable
[Rust](https://rustup.rs):

```sh
git clone https://github.com/MeandrousShark/wineo.git
cd wineo
cargo build --release -p wineo-cli -p wineo-gui
mkdir -p ~/.local/bin
cp target/release/wineo ~/.local/bin/
```

Make sure `~/.local/bin` is on your `PATH`. Then make the app and copy it
to `/Applications`:

```sh
scripts/macos-app.sh target
cp -R target/wineo.app /Applications/
```

The app is signed on your Mac, without an Apple developer account. To
update, quit wineo, run `git pull`, build again, and replace the app:

```sh
scripts/macos-app.sh --replace target
rm -r /Applications/wineo.app
cp -R target/wineo.app /Applications/
```
