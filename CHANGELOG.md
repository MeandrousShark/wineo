# Changelog

A finished plan bumps the minor version and fixes between plans bump the
patch version. A plan released in parts bumps the minor version for each
part. See `AGENTS.md` for the rule.

## 1.16.2 - 2027-01-02

Fixes:

- On a Mac, the trash on an APFS disk no longer reads as unverifiable after the disk is unplugged and plugged back in, so its entries can be restored and emptied again. Other disk formats keep the full check. See [Trash](docs/trash.md).

## 1.16.1 - 2027-01-01

The first published build of 1.16. The 1.16.0 tag was never published: a new advisory stopped its release build.

Fixes:

- zbus is updated for a deadlock that could stop the tray and other D-Bus services from answering (RUSTSEC-2026-0752).

## 1.16.0 - 2027-01-01

The game panel's buttons from a controller (plan 0087, done), a controller type and an A and B swap (plan 0088, done), leftover prefix cleanup (plan 0090, done), and English (UK) (plan 0091, done).

New in this release:

- English (UK), with British spelling and dates. See [Languages](docs/languages.md).
- Press the game panel's buttons, like Stop, Log, and Actions, from a controller with the right stick.
- `wineo validate` and Checkup find prefixes no game uses anymore, and offer to use one again or move it to the trash. See [Trash](docs/trash.md#removing-a-leftover-prefix).
- A controller type for when wineo guesses the button icons wrong, and a switch to confirm with the bottom button on Nintendo controllers.
- Clicking the Update available badge on a poster or list row opens the update.

Behavior changes:

- A computer or a saved language set to the UK, Ireland, Australia, New Zealand, South Africa, India, or Canada gets English (UK).
- The panel's Actions menu opens under its button, and takes the arrow keys.

Fixes:

- Unplugging the controller used last no longer leaves its icons up while another one is connected.
- When removing a game fails, the app gives the whole reason.
- `wineo validate --fix` no longer removes a game's leftovers, such as playtime, menu entries, or GOG files, when it can't read what would say they're still needed, such as a config folder on a disk that isn't plugged in.
- `wineo validate --fix` clears a GOG record whose game and folder are both gone in one run, and removes files left behind for a game folder with no record.
- Two `wineo rm` at once no longer makes one of them report an error after it worked.
- zbus and zvariant are updated for two more D-Bus advisories (RUSTSEC-2026-0740 and RUSTSEC-2026-0741).

## 1.15.1 - 2026-12-27

Fixes:

- A Steam game starts again when Steam wasn't running. Steam's client now starts in two stages, and wineo could send the launch to the first one, where it was lost.
- A malformed D-Bus message can no longer cut wineo off from the keyring, the tray, and other desktop services (RUSTSEC-2026-0724).

## 1.15.0 - 2026-12-26

Signed Mac downloads (plan 0080, done), and Engwish, with every error ready to translate (plan 0084, done).

New in this release:

- wineo for Apple Silicon Macs as a signed download, so there's nothing to build. See [macOS](docs/macos.md).
- English (Engwish) in the desktop app and the terminal, picked in Settings or with `wineo set --global language=en-x-engwish`. It's the first language with wineo's errors translated too. See [Languages](docs/languages.md).
- One Dolphin or RetroArch game can have its own resolution (Dolphin), renderer, aspect ratio, VSync, or any other setting of the emulator's, in its Settings or with `wineo set` (plan 0085, done). See [Settings for one game](docs/emulators.md#settings-for-one-game).
- Downloads with names that never change, for installing or updating with the same link every time (plan 0081, done).
- All of Settings works from the keyboard: Tab, Space, and the arrows reach every switch, dropdown, and button (plan 0082, done).
- The game panel's buttons show the controller button that presses them while you're using a controller (plan 0083, done).

Behavior changes:

- `import gog --list` lists a half-finished install as unfinished.
- An error the app shows changes with the language, along with the rest of the page.
- Many error and progress messages are reworded: counts of one read right ("1 second", "1 file"), and none names a piece of wineo's code. Scripts that match message text may need a look; fields and issue codes are unchanged.
- The app's Extra options and `wineo set --help` say how to name an emulator's own setting.
- Engwish has more faces: errors pout, and things kept safe or finished get a happy one. Messages about losing something still have none.

Fixes:

- A failed snapshot rollback names the right place for your original prefix.
- A GOG install retried in another folder gives one direction, not two.
- A GOG update that needs a login first also says how to finish it afterwards.
- Starting an Epic update while another runs only says the game is in use.
- Recover on an interrupted permanent delete says "Deleted", since that's what it did.
- The app shows a failed after hook's warning.
- Refusing a GOG Galaxy build with a bad link names the right link.
- A DLC named like its base game no longer shows the base game's change in a Galaxy review.
- A portable copy's warning about rescued notes isn't lost, and its list of what it left behind misses nothing.
- A clone that can't take a lock at the end says what it left behind.
- A portable folder's GOG list no longer shows the host library's unfinished installs.
- On a Mac, a hook's last output is kept when it leaves something running.
- A held arrow key in Settings stays with the control it started on.
- Stopping a game wineo lost track of no longer gives up when an unrelated program exits at the same moment.

## 1.14.0 - 2026-12-22

wineo on Apple Silicon Macs, with your own copy of CrossOver (plan 0078, done), and Shakespearean English.

New in this release:

- wineo and the desktop app run on Apple Silicon Macs, built from source for now. See [macOS](docs/macos.md).
  - Windows programs run in CrossOver bottles that wineo makes, imports, clones, and removes.
  - Native Mac programs work too.
  - The desktop app has a Dock menu, Mac shortcuts, and its key in Keychain.
  - Store games, emulated games, snapshots, and winetricks aren't available on a Mac yet.
- English (Shakespearean) in the desktop app and the terminal, picked in Settings or with `wineo set --global language=en-x-bard`.
- `wineo runners switch FROM TO` moves every environment from one runner to another.

Behavior changes:

- On Linux, an arm64 CrossOver bottle is refused as a prefix, since Wine and Proton can't run it there.
- `unresolved` in `status --json` is only about installers. A run wineo lost track of is `run.lost`, and `status` words the two differently.
- Quotes in a `prefix=`, runner, `dxvk=`, or `vkd3d=` value are taken literally, so a quoted runner or build name is refused.
- A keyring that fails on the Art page isn't asked again on a timer.
- Guided `wineo new` reads the SteamGridDB key only when it fetches art.
- Stopping a lost `started` hook waits for its processes to go, and warns if some are still running.

Fixes:

- Library and Checkup keys work while the search field isn't on screen.
- A quit prompt that comes up while the window is hidden in the tray shows the window.
- Settings can replace a SteamGridDB key it can't read.

## 1.13.3 - 2026-12-16

1.13.2 was tagged but never published, because its release build couldn't download its build images. Its fix ships here.

Fixes:

- GOG updates and installs of RimWorld 1.7 and its DLC work again: wineo reads the new setup script GOG ships with them.
- Release builds download their build images from each publisher's registry instead of Docker Hub, whose download limits stopped the 1.13.2 build.

## 1.13.2 - 2026-12-16

Not published; its fix ships in 1.13.3.

Fixes:

- GOG updates and installs of RimWorld 1.7 and its DLC work again: wineo reads the new setup script GOG ships with them.

## 1.13.1 - 2026-12-13

Two small additions to the desktop app, and fixes.

- The art page's **Fetch missing** fills every kind of art an environment doesn't have yet from its SteamGridDB game, and keeps the art it already has.
- The game panel's **Update available** is a button that opens the update for GOG and Epic games, like **Update** in the Actions menu.

Behavior changes:

- While the Actions menu is open, keys that would act on the library behind it (Tab, Enter, arrows, letter shortcuts) do nothing, and Esc closes it.

Fixes:

- Enter can no longer press a focused panel button for the game behind another game's Actions menu.
- The Epic interrupt tests say SIGINT is ignored in the shell running them, instead of failing on a timeout.

## 1.13.0 - 2026-12-11

Localization (plan 0075, done) and hooks in the app, with a `started` hook (plan 0077, done).

New in this release:

- wineo speaks English (Pirate) in the desktop app and the terminal, picked under **Settings**, **Appearance**, **Language** or with `wineo set --global language=en-x-pirate`, and follows the system language by default.
- `WINEO_LANGUAGE` picks a language for one run, and the unlisted `en-x-pseudo` brackets and lengthens every message for testing.
- The terminal's yes or no questions take the language's own answers, like Pirate's `[A/n]`, as well as English ones.
- A `started` hook runs beside the game from when it's up and ends with it, for helpers like comet.
- The desktop app's Settings page for an environment has a Hooks section for the `before`, `started`, and `after` hooks, Steam games included.

Behavior changes:

- Core's error messages, `--json` output, logs, and anything scripts read stay English in every language.
- `hooks` in `status --json` and `list --json` has a `started` key.
- A wineo older than 1.13.0 refuses a config with a `started` hook and says it's from a newer wineo.
- The list view's State column grows to fit the language's longest state word, never narrower than before.
- `wineo set --global language=X --unset language` in one call is refused.

Fixes:

- "Import 1 game?", "Checking 1 Heroic game...", and "1 trash entry still needs attention" read right for one.
- The hooks docs now say a Steam game's `before` hook runs after wineo checks the game is installed.

## 1.12.0 - 2026-12-08

Completion status and notes (plan 0076, done).

New in this release:

- Progress for each game (Playing, On hold, Plan to play, Beaten, Completed, Abandoned), through `wineo progress` and the panel's **Progress** row.
- Notes for each environment, through `wineo notes` and a notes view that takes the panel's place.
- The Library filters, groups, and saves presets by progress, and the action bar sets it for every marked game.
- `wineo list --progress` and `progress` in `status --json` and `list --json`; `notes` in named `status --json`.

Behavior changes:

- Store, Heroic, and emulated games say Play and get the Progress row without the `game` tag.
- Copies of games made by `clone` and `portable` keep the `game` tag.
- `import prefix` asks whether it's a game or software, with `--as` to answer ahead.
- The window's minimum width is 500, up from 400, so the action bar always fits.

Fixes:

- Restoring over a stray folder keeps the stray's notes in a `.restore-notes` file and says so.
- A failed undo says which game it couldn't restore and why.
- A key held down after it picks from or closes a Library menu no longer acts on the Library.
- Long notes in the panel end in `...`.
- A download is retried on a 5xx, and download errors name the URL once.
- The notes editor no longer scrolls past the end of its text (cosmic-text is built from a patched copy in `third_party/`).
- serde_json updated to 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650, and RUSTSEC-2026-0659.

## 1.11.0 - 2026-12-02

The Epic Games library (plan 0073, done) and updating installed runners
(plan 0074, done).

New in this release:

- Epic Games Store games, through `wineo import epic` and **Import from Epic** in the desktop app.
  - Log in, list the games the account owns, install one into a wineo environment, and start it the way Epic's launcher would.
  - `wineo update` updates and repairs Epic games.
  - wineo downloads its own pinned copy of Legendary when first needed, which needs Python 3.10 or newer.
  - With a SteamGridDB key set, Epic installs fill artwork Epic lacks, icons included.
- `wineo runners update`, `wineo dxvk update`, `wineo vkd3d update`, and **Update all** on the desktop app's Downloads page get the newest build of everything already downloaded.
- `wineo runners download`, `wineo dxvk download`, and `wineo vkd3d download` replace `wineo download`.

Behavior changes:

- `wineo download` is hidden and warns with the new spelling, but still works.
- New Windows installs from GOG and Epic start from the `gaming` template, fitted to the runner; `--runner` and `--arch` still win.
- On Wine, a new store install downloads the DXVK and vkd3d-proton builds it needs, named in the review.
- A new store install turns gamemode off when gamemode isn't installed.
- **Emulated games** moved from 5 to 6 in `wineo import`'s menu, and from 6 to 7 in the desktop app's Add.

## 1.10.1 - 2026-11-26

A fix for Proton games on Gentoo.

- Proton games start again where `umu-run` is a symlink to a wrapper that picks its program by name, like Gentoo's python-exec.

## 1.10.0 - 2026-11-24

Stable environment identity (plan 0071, done) and the GameCube adapter as a
controller (plan 0072, done).

New in this release:

- GameCube controllers on Nintendo's USB adapter navigate the Library, behind **Use a GameCube adapter** in Settings (`[input] gamecube_adapter` in `library.toml`), off by default.
- The button hint bar draws each button in its controller's own shape and colors, and adds hints for Page, Layout, and Full screen.
- **Show button hints**, a new switch in Settings (`[input] hint_bar` in `library.toml`), turns the hint bar off.
- Each environment gets an `id` in `library.toml` that tells it apart from a later one with the same name.

Behavior changes:

- Editing an environment while its artwork is fetched no longer stops the artwork from being stored; only an environment that was removed and created again is skipped.
- `wineo art fetch`, `art set`, and `art rm` change nothing when `library.toml` can't be read.
- The artwork step of the New and import flows offers only **Skip artwork** for an environment that was replaced meanwhile.
- The hint bar sits beside an open game panel and drops hints from the right in a narrow window.

## 1.9.0 - 2026-11-22

Settings in tabs (plan 0070, done).

New in this release:

- Settings is split into five tabs: General, Appearance, Controller, Stores, and Advanced.
- **Show advanced settings**, a new switch on the Advanced tab (`[view] advanced_settings` in `library.toml`), is off by default and hides the advanced settings in Settings and on Wine environment pages.
- Ctrl+Enter opens the focused source in the Heroic import.

Behavior changes:

- `wineo new --art` asks which art to use before creating the environment and downloads it after.
- Artwork is stored only in the environment an operation began with; one that was replaced meanwhile is skipped with a message.

Fixes:

- `wineo new --art` no longer holds the environment and runner build locks during the art download.
- `wineo new --art` checks `--install-exe` before asking for art, and says when art wasn't fetched after an unfinished installer.
- Adding a folder the Heroic import already lists opens its row instead of adding a duplicate.
- `url` updated to 2.5.9 for RUSTSEC-2026-0592.

## 1.8.0 - 2026-11-20

Not so fuzzy search (plan 0069, done).

New in this release:

- Library search finds a game by the way people say its name, like `gta`, `civ 6`, or `sf2`, as well as by any part of it.
- `wineo list` searches titles, names, and tags with the words after it, like `wineo list gta`.

Behavior changes:

- A number in a search also finds it zero-padded, so `game-1` finds `game-01`.

Fixes:

- A Steam launch now waits while Steam processes shaders before starting the game, instead of ending with "Steam didn't start NAME." while the game starts later.

## 1.7.0 - 2026-11-19

Emulated games and resizable list columns (plans 0067 and 0068, done).

New in this release:

- **Emulated games**: games from Dolphin, RetroArch, PCSX2, DuckStation, Cemu, and six more emulators join the library with art, playtime, tags, and desktop entries.
  - **Add emulated games** in the desktop app and `wineo import roms` in the terminal import a folder or a single ROM.
  - wineo finds installed emulators, on `PATH` or as Flatpaks, and RetroArch's cores.
  - **Quit RetroArch when its game closes**, a new global setting (`[retroarch] quit_with_game`), is on by default.
  - Native environments have a new `[emulation]` table, shown in `status`, `--json`, and Source.
- List view columns can be dragged wider or narrower; the widths are saved in `library.toml` under `[view.list_columns]`.
- Clicking a list header a third time goes back to sorting by title.
- openSUSE Leap 16.1 packages are published alongside 16.0.

Fixes:

- A refused top-level `desktop` setting now says to set it on a target instead.
- `docs/native.md` lists all nine Wine-only keys a native environment refuses.

## 1.6.1 - 2026-11-17

A fix for Steam games after Steam's November client update.

- Steam launches work again with Steam's pressure-vessel client, and a Steam that updates itself on start no longer fails the launch.

## 1.6.0 - 2026-11-15

Coverflow with controller navigation, a simpler New environment flow, and
publishing to the repositories in parallel (plans 0064, 0065, and 0066,
done).

New in this release:

- **Coverflow** is a third library layout beside the grid and the list: one
  strip of covers with the selected game in the middle and up to four
  tilted neighbors on each side. It keeps the same sort, filters, search,
  presets, and grouping, glides from game to game, and shows a collapsed
  section as one stacked card. The layout switch has a third segment, and
  Ctrl+L cycles list, grid, coverflow. A preset saves it as
  `layout = "coverflow"`.
- **Full screen**: F11 makes the window full screen in any layout and back.
  **Open coverflow in full screen** in Global settings, saved as
  `coverflow_fullscreen`, goes full screen whenever the library switches to
  coverflow.
- **Controllers** drive the Library in every layout. Xbox, PlayStation, and
  Nintendo controllers work, and so does Steam's virtual controller. The
  D-pad and left stick move, A opens and plays, B goes back, and the other
  buttons favorite, mark, page, jump to the ends, switch layouts, go full
  screen, and pick at random. A bar at the bottom of the Library shows the
  main buttons in the controller's own symbols.
- Global settings has a **Controller** section: **Use a controller in the
  Library**, on by default, the connected controllers, and a row per action
  to move it to another button. They save to a new `[input]` table in
  `library.toml`.
- Home and End go to the first and last game in the Library, and PageUp and
  PageDown move a screenful.
- **New environment** opens on a choice page with five rows: Run an
  installer, Existing install, or Empty for Windows, and Existing install
  or Empty for Native Linux. Details is titled with the pick, and Back
  returns to the choice page with the draft kept.
- New environment has no separate review page. A **Summary** at the bottom
  of Details shows what Create will do and checks itself as you type, and
  Create says beside it why it's off.
- When the chosen runner isn't installed, the Summary offers **Download
  GE-Proton** or **Download Proton-CachyOS**. When the name belongs to an
  existing environment, **Open existing environment settings** opens it.
- New environment and Import prefix have one **Fetch art using the top
  SteamGridDB match** checkbox instead of art tiles. The fetch runs once
  the environment is registered and can be skipped, and the finished page's
  **Choose artwork...** opens the new card's Art page.
- The architecture list in New environment starts with **Use template or
  global default**, which clears an override.

Behavior changes:

- With a SteamGridDB key and at least one kind on under Art to fetch, the
  desktop app's New environment fetches art unless you turn the checkbox
  off. `wineo new --art` and Heroic's batch import stay opt-in.
- New environment and Import prefix no longer take local art files. Pick
  them afterward with **Choose artwork...** and the Art page's
  **Browse...**. Heroic's single-game import keeps its art tiles.
- The Art page's search starts from the title the card shows, or the
  environment name when it has none.
- Holding a number key, Esc, or Ctrl+Enter in Add or an import flow acts
  once, so it can't run on through the following pages.
- Building wineo needs the udev headers (`libudev-dev` on Ubuntu,
  `systemd-devel` on Fedora, part of `systemd-libs` on Arch), and the
  packages depend on libudev.
- An older wineo reads a `coverflow` preset as `grid` with a `validate`
  warning, and writes `grid` into one it updates. Its `validate` warns
  about `[input]`, and its repair of a broken file drops that table.

For packagers:

- `scripts/publish-packages.sh` signs the PPA upload first, then publishes
  the overlay, the AUR, COPR, and OBS at the same time, with one prefixed
  line per step, a log per destination, and a summary at the end. Two runs
  of the same version skip what the other holds. The overlay and the AUR
  use the host's tools where it has them and a container otherwise.

Known limits:

- A controller drives only the Library. Pages, flows, settings, and menus
  stay keyboard and mouse.
- With Steam running, Steam's desktop layout can turn controller presses
  into keys, which moves twice for each press. Turn that off in Steam's
  controller settings.
- In the software renderer, a held coverflow slide runs at about 40 frames
  a second on a 2560 by 1440 window. Reduced motion snaps the strip
  instead.

## 1.5.2 - 2026-11-13

A fix for Steam games after Steam's 64-bit client update.

- Steam's updated client runs from `steamrt64/` instead of `ubuntu12_32/`,
  and wineo stopped seeing it and the games it starts. A Steam launch
  waited a full minute, then said Steam didn't start the game even when it
  was running, and Stop couldn't reach it. wineo now finds the client and
  its games in either folder.

## 1.5.1 - 2026-11-12

Two fixes in the desktop app's Add flows.

- Esc on a "Discard this draft?" prompt now keeps editing, like the Keep
  editing button, in New environment, Import prefix, Clone, Heroic import,
  and GOG import. Before, it did nothing or asked again. Clicking Back
  while the prompt shows does the same.
- In Import prefix, Retry artwork after a failed art copy finishes instead
  of staying on the working page, and a retry that fails again shows its
  error with Retry and Skip.

## 1.5.0 - 2026-11-11

Accessibility settings, a tray icon, and hiding the window while a game runs
(plan 0063, done).

New in this release:

- Settings, Appearance has an Accessibility section. **Interface size**
  scales the whole window from 100% to 200%, applied live and saved as
  `interface_size` under `[appearance]` in `library.toml`. **Font** sets the
  app's text to any installed family, saved as `font`. **Motion** follows
  the desktop's animation setting or is always full or reduced, saved as
  `motion`; reduced snaps the grid, zoom, panels, and layout switch and
  keeps the fades.
- When the window runs out of room, the library toolbar folds its right end
  into a **More** menu and search into an icon, and settings rows fold their
  controls under the label instead of squeezing them. The window keeps at
  least 400 by 300 interface pixels.
- A tray icon, on by default and saved as `tray` under a new `[desktop]`
  table, shows or brings forward the window. Its menu opens the app, adds to
  the library, plays up to three recent games, stops what's running,
  and quits.
- **Closing the window** can keep the app running in the tray (`close`).
  **When something starts** can hide the window to the tray and bring it
  back where it was once everything stops (`on_start`), and **When
  everything stops** can also bring back a window you closed yourself
  (`on_stop`).
- Global settings show the version as the last line of the General tab,
  with the commit for a build between releases.
- A new environment's title is the Name you typed, and a Name over the
  120-character title limit is refused on the form.
- The import grid's selection check is drawn as an icon, so it shows in any
  font.

Behavior changes:

- One app runs at a time for each library. Starting wineo-gui again shows
  the one that's running, from the tray too, and the new launch exits. A
  portable folder or a custom `XDG_CONFIG_HOME` or `XDG_DATA_HOME` runs its
  own app.
- After any of the new settings are saved, an older wineo still reads
  `library.toml`, but its `validate` warns about the new keys and its repair
  of a broken file drops them.

Known limits:

- A click on the tray icon shows the window, but some compositors, like
  Hyprland, don't focus it.
- Some compositors, like Hyprland, don't enforce the minimum window size.

## 1.4.1 - 2026-11-08

A layout fix in the desktop app's menus.

- The Group by submenu lines its first row up with the Group by row, where
  it sat 6 px lower. The Sort menu and a game's menu no longer leave a few
  pixels of empty space at the bottom.

## 1.4.0 - 2026-11-08

Multi-select, the list view, grouping, and saved presets (plan 0062, part 2
of 2, done).

New in this release:

- Ctrl+click, Shift+click, Space, and Ctrl+A mark several games, and a bar
  tags, favorites, or hides them all at once.
- The library shows as posters or a sortable list, switched from the toolbar
  or with Ctrl+L, and saved as `layout` under `[view]` in `library.toml`.
- Sort by Source or Tags too, from the menu or the list's headers.
- Group by tag, source, or state, with collapsible headers, a Hidden section
  while hidden games show, and a copy of a game with several tags in each of
  its sections. Group by Recently played shows what you played last above
  the whole library. The choice is saved as `group` under `[view]`.
- Presets save the filters, Show hidden, the sort, grouping, and layout under
  a name in the Filters popup, kept under `[presets]` in `library.toml`.
  Applying one changes nothing saved, and changing what it set offers
  **Update**.
- `wineo validate` checks `layout`, `group`, and `[presets]`, and its repair
  of a broken file keeps every preset setting that still reads correctly.

Behavior changes:

- After a layout, grouping, or preset is saved, an older wineo still reads
  `library.toml`, but its `validate` warns about the new keys and its repair
  of a broken file drops them.

## 1.3.0 - 2026-11-04

Exclude filters, a random pick, and tagging many environments at once (plan
0062, part 1 of 3).

New in this release:

- The Filters popup can exclude a store, platform, or tag: right-click it, or
  focus it and press X. An excluded entry shows an x in the theme's danger
  color, its chip in the filter tab reads **Not co-op**, and the library shows
  only games that match none of the excluded entries. Any press on a chosen
  entry turns it off.
- A dice button in the toolbar picks a random game from what's shown, selects
  it, opens its panel, and scrolls to it; R does the same outside the search
  box. It never starts anything and skips the selected game while there's
  another choice. Right-click it, or press Shift+F10 or the Menu key, for
  **Only games that can launch**, on by default and saved as `random` under
  `[view]` in `library.toml`.
- `wineo tag add TAG ENV...` and `wineo tag remove` (or `rm`) add or remove a
  tag on many environments at once, keep the comments in each `tags` array,
  and support `--json`. Completion offers tags, then names.

Fixes:

- `wineo snapshot` completion skips flags and honors `--`, so
  `snapshot restore --yes NAME <Tab>` offers that environment's labels.

Behavior changes:

- After the dice's setting is saved, an older wineo still reads
  `library.toml` but its `validate` warns about the unknown `random` key.

## 1.2.0 - 2026-11-02

Steam games land where they belong, and the library notices new ones (plan
0061, "Harder").

New in this release:

- wineo reads Steam's `appinfo.vdf` to tell native games from Windows ones, so
  every installed Steam game sits under Native or Windows, even before its first
  run. One shared rule now drives both the platform filter and the panel's
  Proton row.
- The desktop app notices games Steam installs after the upgrade and offers
  them in a banner above the grid, with **Import** and **Dismiss**. Soundtracks,
  demos, tools, DLC, and Steam's runtimes aren't offered, and neither is
  anything you already had. A dismissed or removed game is never offered again,
  even after a reinstall.
- **Import new Steam games automatically** in Settings imports new installs on
  its own, with `import steam --all`'s defaults. It's off by default. A note at
  the bottom of the Library names what it brought in, and clicking it opens a
  single game's details.
- `library.toml` gains a `[steam]` table: a baseline of each Steam library's
  games, and what's been dismissed, imported, or claimed by auto-import. Every
  Steam import joins it, the CLI included.

Fixes:

- Opening or closing the details panel keeps the clicked card in place, the
  way a zoom does, instead of letting the column change reflow it out of view.
- The removal bar with **Undo** and a feature notice no longer draw on top of
  each other; short-lived notes stack at the bottom.

Behavior changes:

- A native Steam game no longer shows a Proton row, and a Windows game shows
  one before its first run, from its own setting or Steam's default.
- An uninstalled Steam game has no platform and no Proton row, so it no longer
  shows under the Windows filter from an old Proton setting.
- The first launch of 1.2.0 records the games you already have without
  offering them. Running an older wineo's `validate --fix` afterward drops the
  unknown `[steam]` table and, with it, that record, so the next 1.2.0 launch
  starts a fresh baseline.

## 1.1.2 - 2026-11-01

The last two of three small batches: less repeated work behind the scenes, and
prompts that all ask the same way (plan 0060).

New in this release:

- `wineo validate --json` gains `notes`, so a script can see what a fix
  reported, like a `library.toml` repair, along with any warnings. Warnings
  still go to stderr too.
- The library's refresh does less: each environment's config is read once
  instead of three times, and `config.toml` and Steam's install discovery once
  instead of twice. With no Steam game, those two aren't read at all.
- `wineo import gog --list` reads folder states twice per run instead of once
  per game.

Fixes:

- `n` at "Save and run the installer?" now declines it.
- Ctrl+Enter on a runner offer's No or Yes submits the flow without also
  answering the offer.

Behavior changes:

- `wineo new` and `wineo import steam` ask their final question as `[Y/n]`, with
  the keys line `Esc to go back, Ctrl+C to cancel.` in place of the old "Press
  Enter to ..." line. `n` at `wineo new` cancels the whole flow with exit 130,
  as `q` does.
- "Save and run the installer?" shows `[Y/n]` and the same keys line, and an
  unrecognized answer asks again.
- At `wineo prune`, `wineo snapshot restore`, and `wineo runners remove`, an
  unrecognized answer asks again instead of declining, and Ctrl+C exits 130 with
  the Canceled line instead of dying on the signal. All three still default to
  no.

## 1.1.1 - 2026-10-31

The first of three small batches, this one about things that hang, get
replaced, or quietly go wrong (plan 0060).

New in this release:

- `wineo validate` and Checkup report nested prefixes as `prefix_nested`, one
  error per pair, filed under the inner environment. This catches hand edits
  and any nesting a library already has. It has no fix.
- Configs that are symlinks stay symlinks. wineo follows the whole chain and
  rewrites the real file, so a config kept in a dotfiles repo stays live.

Fixes:

- zsh completions now load on Debian and Ubuntu. Every `.deb` installed them to
  a directory Debian's zsh doesn't read.
- A hung `wineserver -k` no longer freezes a run: heartbeats and later stop
  requests keep working, and it can't outlive the run and hit the next one in
  that prefix. A slow `wineboot --end-session` can't outlive it either.
- `winetricks` under Proton now waits for what a verb left running, and the
  first Ctrl+C during that wait works.
- `wineo-gui` no longer stays running forever after closing with work stuck.

Behavior changes:

- Force stop in the close prompt now closes the app right away instead of
  waiting for cleanup.
- `wineo-gui` ends within about 10 seconds of closing, even if work is stuck.
  It prints `wineo-gui: gave up after 10 s on` and what it left, and exits 0. Work
  ended this way doesn't clean up. While something is stuck the window stays
  on screen, frozen, until then.
- Rewriting a config keeps the permissions it already had. A `0600` config used
  to widen, and a read-only one now stays read-only.
- A config symlink with a missing target is refused, and nothing gets created.
  So is one repointed during a write. A link into a read-only place, such as a
  Nix store, now fails with a write error instead of being replaced.
- `wineo snapshot recover` refuses when the config's link moved after the
  restore began, and changes nothing until it's pointed back.

## 1.1.0 - 2026-10-30

Wineo now installs through your distro's package manager (plan 0059). See
[Install](README.md#install) for each distro's steps.

New in this release:

- Package repositories: a Launchpad PPA for Ubuntu 22.04, 24.04, 26.04, and
  26.10, COPR for Fedora 43, 44, and 45, OBS for openSUSE Tumbleweed, Leap
  16.0, and Leap 15.6, and a Gentoo overlay. Each builds from source with
  that distro's own Rust.
- Each release also has a `.deb`, an `.rpm`, a source tarball with every
  dependency vendored, and `SHA256SUMS`. The `.deb` and `.rpm` need glibc
  2.35 or newer and refuse to install on anything older.
- The release tarball has an `install.sh` that puts everything under
  `~/.local` without root, including the menu entry, completions, and man
  pages. `install.sh --uninstall` removes it.
- The AUR packages are ready, but they wait for AUR registration to reopen.

Security:

- 1.0.0 and 1.0.1 shipped with 12 known vulnerability or unsoundness
  advisories in their dependencies. All 12 are fixed here, so please update.
  CI now checks for advisories every week, and a known one blocks a release.

Behavior changes:

- The release tarball's layout changed. `wineo` and `wineo-gui` moved from
  the top level to `usr/bin/`, and `THIRD_PARTY.md` moved to
  `usr/share/licenses/wineo/`. Anything that unpacks the tarball needs the
  new paths.
- HTTPS now trusts the system's certificates instead of a built-in list, so
  `ca-certificates` is a runtime dependency. The packages pull it in, and
  tarball and source installs need it installed.
- Restoring a retained prefix no longer refuses on filesystems that don't
  record birth times. On those, a new directory that reuses the old one's
  inode at the same path can pass as the original. See
  [Trash](docs/trash.md).

## 1.0.1 - 2026-10-29

Fixes for loose ends found while getting CI running on Ubuntu.

- On ext4, removing an environment and creating one with the same name
  could look like nothing changed to the desktop app, which then kept the
  old one's art page open. wineo now tells a config file from a newer one
  by its birth time as well, where the filesystem records one. The same
  check guards the Heroic id that `import heroic` writes into a config.
- Behavior changes:
  - Installing or updating a Windows GOG game without a graphical session,
    such as over SSH, now gives the real answer first when nothing would
    run: no Galaxy build, no Windows installer, already up to date, or a
    branch or password problem. Before, it asked you to run it from your
    desktop, where you'd only then learn there was nothing to do. Anything
    that runs an installer or setup still needs a desktop.
  - `wineo update NAME` without a graphical session says "Updating a
    Windows game needs a graphical session", like `wineo update --all`,
    instead of "Installing".

## 1.0.0 - 2026-10-29

Wineo is now considered stable (plan 0058). See
[Stability](docs/stability.md) for what's promised to stay stable until
the next major release.

New in this release:

- Wineo's source is public at
  [github.com/MeandrousShark/wineo](https://github.com/MeandrousShark/wineo),
  and pull requests there run CI. See
  [Contributing](README.md#contributing).
- Each release from 1.0 has prebuilt `wineo` and `wineo-gui` binaries for
  x86_64 Linux, built for Ubuntu 22.04 and newer (glibc 2.35) and checked
  in a clean Ubuntu 22.04 before they're published. The README lists the
  packages the desktop app needs on Ubuntu or Debian.
- The `PKGBUILD` builds from the GitHub repository over HTTPS, so anyone
  can run `makepkg` without access to the maintainer's server.
- [Stability](docs/stability.md) now names the desktop app's own files,
  `library.toml` and `themes/`, and `wineo-gog`'s Rust API as not
  promised.
- The test suite passes on Ubuntu and ext4 as well as Arch and btrfs. Tests
  no longer lean on the host's display, `wine`, gamescope, MangoHud,
  winetricks, fonts, or reflink support.

## 0.39.1 - 2026-10-28

A fix for Steam's library window opening on a cold launch.

- Behavior changes:
  - When Steam isn't running, launching a Steam game starts it with
    `steam -silent` first and sends `-applaunch` once its client is up, up
    to a minute later. Steam ignores `-silent` when `-applaunch` comes in
    the same cold start, so 0.39.0's single command still opened the library
    window. `wineo start` returns once the request is handed off. A launch
    with Steam already running is sent right away, as before.

## 0.39.0 - 2026-10-28

Color themes for the desktop app, from
plan 0057.

- Behavior changes:
  - Global Settings has two tabs, General and Appearance. Everything that
    was there before is on General, unchanged.
  - Midnight's danger red is a touch lighter (`#ec625a`), so error text
    passes 4.5:1 on panels.
  - `wineo validate` warns about an `[appearance]` table that names a
    missing, unreadable, or wrong-kind theme, and about a theme file in
    `themes/` that doesn't parse (`theme_invalid`).
  - Launching a Steam game starts Steam with `-silent`, so a launch that
    has to start Steam no longer opens its library window. A Steam that's
    already open stays as it is.
- Eight built-in themes: Midnight and Daylight (the old dark and light),
  Cellar and Cellar Light, High contrast, Dracula, Catppuccin Macchiato, and
  Catppuccin Latte. Following the system's light or dark mode stays on by
  default, with a dark and a light theme picked separately; turning it off
  picks one theme for both.
- Picking a theme previews it right away. Save keeps it, Revert or Discard
  puts back what was saved, and one Save covers both tabs.
- Improve readability, off by default, nudges any color that misses its
  contrast target until it passes, keeping its hue. It works on custom
  themes too.
- Custom themes: copy any theme, then change its colors with a hex field
  per role, rename it, or delete it. Each is a file in the config root's
  `themes/` folder, and a theme that's missing a color takes it from the
  theme it was copied from.
- Appearance settings live in an `[appearance]` table in `library.toml`.
  Older wineo versions ignore it.
- `crates/wineo-gui/THIRD_PARTY.md` credits the Dracula, Catppuccin, and
  Ember colors.

## 0.38.1 - 2026-10-27

Fixes for a reboot that made wineo distrust its own trash, and a small touch
to hidden cards.

- Behavior changes:
  - A trash entry wineo can't verify no longer stops every environment from
    loading. It blocks only its own environment when its manifest still
    reads and its paths match its name, and every environment otherwise.
    `wineo validate`, Checkup, the blocked card's panel, and a banner above
    the grid say what it blocks and why.
  - `wineo trash` lists unreadable entries instead of failing, and
    `wineo prune ID` can delete one, after its confirmation, when everything
    it kept is inside its trash folder. The app's Trash page and Checkup
    offer the same **Delete this entry**. `validate --fix`, `--older-than`,
    and `--all` never delete them.
  - A hidden card's eye moved to the poster's bottom-left corner, so the
    star has the top-right to itself. In poster-only, the title leaves room
    for it.
- Trash entries, snapshot restore recovery, and GOG folder records survive a
  reboot that renumbers a btrfs subvolume's device. wineo now tells
  filesystems apart by their statfs ID, which also keeps a btrfs snapshot
  from passing for the original. Records written before this keep the old
  checks.
- Identity checks read every field through one file handle, so a path
  swapped partway through a check can't mix two objects.

## 0.38.0 - 2026-10-26

Small touches to the desktop app, from
plan 0056.

- Behavior changes:
  - A Wine or native environment can have a `title`, the name its card
    shows. `wineo set` and the Settings page take it, `wineo clone` copies
    it, and `wineo validate` warns about one that breaks the rules
    (`title_invalid`). wineo 0.37.0 and older refuse to load a Wine or
    native environment with a `title`.
  - The grid is centered, so leftover width splits evenly on both sides.
  - A hidden card's eye now always sits in the second mark slot, below
    the star's.
  - Every poster keeps room for the star in its corner, so a GOG update
    pill turns into the round badge a little sooner on narrow cards.
  - New environment, Import prefix, and Clone put Back at the top and
    their Next, Review, Create, Import, or Clone in a strip pinned at the
    bottom, like the Heroic, Steam, and GOG pages.
- Star a game from its poster: an outline star shows on hover, and a
  favorite's filled star is always shown. Clicking it toggles the favorite
  without opening the panel. The star lights up under the pointer and pops
  when it favorites a game.
- The hover star and the poster-only title fade in and out.
- A card's details fade and drift in and out when the zoom crosses 90%,
  instead of popping in.
- Card titles: the card, the panel, and the poster-only overlay show your
  title, then a Steam game's name, then the desktop entry's name, then the
  environment name. Search matches the title and the name, and Sort by
  name uses the title.
- The choice lists on Add, New's program list, Heroic's and GOG's lists,
  and the version picker take keyboard focus: Up and Down move, Enter
  chooses, and the focused row scrolls into view.
- The zoom slider's 100% snap is easier to hit.
- Fixed: the discard prompt on New and Import from Heroic no longer resets
  the form's scroll position and focus, and a card stays hovered when the
  pointer jumps straight onto it.

## 0.37.0 - 2026-10-22

Grid zoom and a poster-only view in the desktop app's library, part 2 of
the library views work, from
plan 0055.

- Behavior changes:
  - **Add** moved to the toolbar's far left, before search, and now takes
    focus first, so Tab walks the toolbar in the order it's drawn. Search
    shrinks to about half its width before it clips.
  - A re-sort, filter, search, or Show hidden change used to snap the
    cards to their new places. They now spring there, new cards fade in,
    and leaving ones fade out. A window resize and the background rescan
    still snap.
  - `library.toml` gains `zoom` and `poster_only` under `[view]`.
    `wineo validate` and Checkup know both. An older wineo reports them as
    unknown keys, a warning only. A library that never changes them writes
    no file.
- Zoom the grid from 60% to 200% with the new slider, `Ctrl+=`, `Ctrl+-`,
  or Ctrl with the mouse wheel; `Ctrl+0` goes back to 100%. Keys and
  wheel notches step by 10 and the slider snaps to 100% near it. The app
  never shows a percentage, and remembers the zoom.
- Zooming keeps your place: the selected card, or the first visible one,
  stays where it was on screen.
- The poster-only toggle beside the slider hides the titles under the
  posters. Hover or selection shows the title over the art. Games that are
  running, installing, or broken show a status dot in the poster's corner.
- A GOG update pill turns into a round badge when its words don't fit a
  small poster.
- Cards only load art while they are in view.

## 0.36.0 - 2026-10-19

Sorting, filters, and favorites in the desktop app's library, part 1 of the
library views work, from
plan 0054. What the app
remembers about each environment lives in a new, lenient
`~/.config/wineo/library.toml`.

- Behavior changes:
  - wineo keeps `library.toml` up to date from the CLI too. Creating or
    importing an environment records when it was added, `rm` drops its
    entry and keeps it with the environment in the trash, `restore` brings
    it back, a clone starts with a fresh entry, and a portable copy takes
    its entry along.
  - `wineo validate` checks `library.toml` and lists problems with the
    whole file under its own heading. `--fix` repairs a file that can't be
    read, keeping the original as `library.toml.broken-<time>`, and removes
    entries for environments that no longer exist. A file from a newer
    wineo is refused with a hint to update. Checkup in the app does the
    same.
  - Problems updating library entries while migrating GOG games show as
    warnings in the CLI and the app.
- Sort the library by name, last played, playtime, or date added. Each key
  starts in its natural direction, the arrow flips it, and **Favorites
  first** puts favorites ahead. The sort is saved.
- **Filters** narrows the library by store (Steam, GOG, Epic, Amazon),
  platform (Native, Windows), and tag. While any are on, a tab under the
  button shows each with an x, plus one x that clears them all. Search
  matches tags too.
- A Steam game counts as Windows once Steam shows it runs through Proton.
- Star favorites from the panel, the right-click menu, or `F`, and hide
  games you don't want to see; **Show hidden** brings them back dimmed.
  Posters mark both.
- Empty states for no matches and for everything hidden, and a banner with
  **Open Checkup** when `library.toml` has a problem.
- The Sort menu and Filters popup work from the keyboard.
- The library's refresh reads stats logs and `library.toml` only when they
  change, roughly halving the app's idle CPU.
- The right-click menu grows to 600 px before it scrolls, and Enter no
  longer acts on a card while the menu is open.
- Scripts to generate a benchmark library and measure the app's idle CPU
  and scrolling.

## 0.35.1 - 2026-10-17

Loose ends from plan 0051's possible bugs
and a flaky process scan.

- Behavior changes:
  - A Proton run stays running until everything in umu's process group has
    exited, not just umu. A launcher that hands off to the game and exits no
    longer ends the run while the game plays, and a stop keeps escalating
    until those processes are gone. Snapshots, clones, portable copies, and
    winetricks wait for them too.
  - After such a handoff, `wineo status` shows the program as exited with
    other processes keeping the prefix running, and `status --json` has
    `run.program_exited_at`, as Wine runs already did.
- Process-group checks no longer fail with "process-group members could not
  be inspected" when any process on the machine has a name that isn't valid
  UTF-8.
- The app's Art page keeps its previews when the library refreshes instead
  of decoding them again, and an image that can't be decoded says "Can't
  show this image" instead of loading forever.
- Settings shows default folders as `~/Games` and similar, the form a config
  accepts.
- Tests no longer leave fake Wine or winetricks processes running after a
  failure.
- A `release-fast` Cargo profile for quicker optimized local builds.

## 0.35.0 - 2026-10-16

The config contract, from plan 0053:
configs and state from earlier releases are tested to keep loading, renamed
keys and flags get a warning period, and wineo never quietly swaps a config
it can't use for defaults. This closes 1.0 criteria 4 and 5.

- A key wineo doesn't know is refused with a hint: `A newer version of wineo
  may have written it; update wineo or remove the key.` An unsupported
  `schema_version` adds `A newer version of wineo wrote it; update wineo to
  use this file.`
- Deprecated config keys: a key renamed in 1.x keeps working under its old
  name until 2.0. `wineo validate` reports it as `deprecated_key` (in the new
  JSON area `config`), `--fix` renames it in place, and commands print
  `warning: N configs use deprecated keys; see wineo validate`. Nothing is
  deprecated yet.
- Renames before 1.0, with the old spellings still working:
  `wineo rm --include-prefix` (was `--delete-prefix`, which now warns),
  `snapshot remove` (was `snapshot delete`, which now warns), and every
  removal command takes both `rm` and `remove`. `status NAME --json`'s
  `dxvk` and `vkd3d` objects add `configured`, still also written as
  `wanted`.
- Upgrade tests run against configs and state written by seven earlier
  releases, from v0.2.0 on.
- GOG folder states and Galaxy records accept fields from newer releases,
  and redistributable cleanup removes nothing when a record can't be read.
- Behavior changes:
  - An unknown key or unsupported version in `config.toml` makes commands
    that act on settings refuse (`set`, `new`, `start`, removals, portable
    copies, and more) instead of quietly using the defaults. Other damage
    still uses the defaults, now with `warning: using default settings:
    ...`. `status`, `stop`, and finishing an interrupted restore warn and
    carry on.
  - Removing a runner, DXVK, or vkd3d build refuses when an environment or
    template config can't be read, instead of warning and removing it.
  - While `art.toml` can't be read, desktop entries keep their icon and say
    why, instead of losing it.
  - `wineo status` warns about any problem with the global config, not only
    an unsupported version.
  - JSON: the validate code `restore_interrupted` is now
    `snapshot_restore_interrupted`.
- Fixed: one unreadable trash manifest was reported as an art problem for
  every environment. It's now reported once, as `trash_invalid`.

## 0.34.1 - 2026-10-16

Import logs no longer share a name with environments.

- Heroic import logs (written with `-v`) moved from
  `~/.local/state/wineo/imports/` to `~/.local/state/wineo/.imports/`.
  Before, an environment named `imports` used the same folder for its
  state, so `wineo rm imports` deleted every game's import log.
- Logs written before this release stay in the old folder, and
  `wineo validate` doesn't offer to remove it.

## 0.34.0 - 2026-10-16

GOG Galaxy builds, part B, which finishes
plan 0052: Galaxy games can follow a beta
or legacy branch, roll back to an older build and stay there, and use
private branches.

- `wineo update NAME --builds` lists the builds GOG offers by branch, with
  `--json`. `--branch NAME` follows a branch, `--default-branch` returns to
  the default one, `--build ID` (an id or a version name) installs a build
  and pins the game to it, and `--latest` unpins. `import gog --game` takes
  `--branch` and `--build` too.
- A pinned game stays on its build: `update --all` leaves it alone, plain
  `wineo update NAME` says how to unpin and exits 0, and `update --check`
  shows `pinned`. Newly owned DLC still installs from the pinned build.
- Private branches ask for their password at a terminal, or read
  `--password-stdin`, and save it in the keyring for the account that
  entered it. Logging out or switching accounts removes them.
- The desktop app has a Version row and picker in a GOG game's panel:
  branches, builds, pinning, Repair, and moving between Galaxy and offline
  installers. A branch or pin change that moves no files reviews with
  **Switch**. The update page asks for a missing private branch password
  instead of pointing at the CLI, and its button names what it does.
- JSON: `update --check --json` and `import gog --list --json` add `branch`
  and `pinned`, and `reason` can be `pinned`.
- Behavior changes: the app's Update row checks the game again after an
  update, so it shows **Up to date** instead of disappearing; `update --all
  --track galaxy` is now a usage error instead of ignoring `--track`; and a
  native game's branch flags say only `Only Galaxy games have branches.`
- Fixed: switching to an older Galaxy build whose manifest has no build id
  (like The Witcher 1.5) failed with "GOG's answer isn't shaped as
  expected".
- A new app logo: a window with a glass of wine.
- Packaging: release builds no longer warn about unused imports, and the
  PKGBUILD skips makepkg's debug package, which the stripped binaries left
  empty.

## 0.33.0 - 2026-10-15

GOG Galaxy builds, part A (plan 0052):
Windows GOG games install and update from GOG Galaxy's builds, file by
file, so updates download only what changed.

- `wineo import gog --game` installs Windows games on the Galaxy track
  when GOG has a Galaxy build; `--track installer` keeps the offline
  installers. Setup (GOG's script interpreter, redistributables) runs in
  the prefix, and redistributables are shared between games.
- Galaxy games update with `wineo update`, including ones Heroic or the
  GOG Galaxy client installed. Disco Elysium no longer says "Update on GOG".
- `wineo update NAME --repair` checks every file of a Galaxy game and
  fixes damaged ones, saving the damaged copy aside.
- `--reinstall --track galaxy|installer` moves a game between tracks,
  keeping files that already match.
- The desktop app installs and updates on either track, with a Track
  picker in the install review.
- `update --check` and `import gog --list` show GOG's version names for
  Galaxy builds; JSON keeps build ids, and Galaxy updates are `applicable`.
- Every failure that leaves an unfinished operation ends with the command
  that finishes it.

## 0.32.1 - 2026-10-14

Safer GOG installer updates.

- Installing or updating a GOG game from its installer never overwrites or
  deletes a file in the game folder that wineo hasn't checked first. Before,
  a file another program created or changed while wineo was publishing
  could be replaced or removed. wineo now places files with a rename that
  refuses to replace, and moves its own old files aside before checking and
  deleting them. Anything that isn't wineo's is kept or saved as
  `<name>.wineo-saved`.
- Files the game's previous version shipped are still updated in place, as
  before.
- On filesystems that can't rename without replacing (like NFS), installs
  keep working as before.
- A folder that appears where a new file goes is saved aside instead of
  failing the update.

## 0.32.0 - 2026-10-14

Lean and simple (plan 0051): wineo does
less while nothing is happening, uses less memory, and its code is easier
to read. Everything you see works as before, except where noted.

- The desktop app does nothing in the background: no rescans and no
  redraws while it isn't focused, and when focused it only redraws when
  something changed. On a real GPU, background CPU went from 1.6% to 0%.
  Refocusing refreshes at once.
- The app holds less art in memory (a 96 MiB budget for posters, one copy
  per card), about 210 MB less on a 300-game library. A closing panel keeps
  its art through the fade.
- Import pages decode posters at most 8 at a time (half your cores),
  shrunk to the tile and cached on disk: peak memory on a 300-game page
  went from about 1 GB to 150 MB, and reopening a page is near instant. A
  progress bar shows while art is still being prepared.
- `wineo list` and `status` are about 2.5x faster and use about 25% less
  memory (one `/proc` pass for Steam, the time zone read only when shown,
  the trash read once), and about 10x faster with a full trash. Bulk
  Heroic imports parse Heroic's library once instead of once per game, and bulk imports share one HTTP client and one GOG login.
- Copies and snapshots read your prefix one fewer time (snapshot create on
  a 376 MB prefix: 0.87 s to 0.63 s), keeping every safety check.
- Stopping a game or tool goes through one helper. It fixes two places
  that could signal a recycled process group, and a stop it can't confirm
  now says so instead of reporting success. A force-stop kills at once; a
  cancelled tool waits until its whole process group is gone.
- Toasts, scrollbars, the hook output reader, and the art picker no longer
  poll; the supervisor still wakes about once a second during a game.
- The keyring uses the `secret-service` crate on zbus, the D-Bus library
  the app already uses, so building wineo no longer needs libdbus.
  Removing a key from a locked keyring asks you to unlock it first.
- Release builds use full LTO: the app's binary is 44.2 to 34.8 MB, and
  `wineo` 17.4 to 16.9 MB including the new keyring library.
- Steam launches are checked 4 times a second for the first 10 seconds,
  then once a second.
- The app's prefix import review now refuses what the CLI refuses (a
  destination another environment names, nested prefixes when adopting).
  Portable copies say "destination appeared during review/publication"
  instead of a raw rename error, and clone's final check can be cancelled.
- CLI tables line up accented and CJK titles.
- JSON: `windows_installer`, which 0.31.0 stopped reporting as an update
  `reason`, is gone from the vocabulary and the docs.
- `wineo trash` with an empty trash and `wineo list` with no environments
  say so on stderr (`Trash is empty`, `No environments. Create one with:
  wineo new`), like `status`'s `Nothing is running`. Piped output stays
  empty.
- Building with tests from a terminal, as `makepkg` does, no longer hangs
  on two `art fetch` tests waiting for input.

## 0.31.1 - 2026-10-13

First fixes from plan 0051, which trims
what wineo does while nothing is happening.

- A running game costs almost nothing to supervise. The background
  supervisor woke about 100 times a second for the whole session; it now
  wakes about once a second. An attached `wineo run` went from 50 wakeups a
  second to none.
- A native game whose launcher hands off to another process and exits is
  checked once a second instead of 10 times, so the end of such a session
  is noticed up to a second later. Steam launches and after hooks waiting
  on another launch also stop polling.
- A run that is lost in the middle of a long stop keeps an accurate end
  time in its play log.
- The desktop app does about half the work while the mouse moves over it,
  and spinners only animate while they're on screen.

## 0.31.0 - 2026-10-13

- GOG installs (plan 0050). `wineo import gog
  --game ID` now installs a game you own that isn't in wineo yet, natively
  or from its Windows installer, with the DLC you own, into
  `defaults.games_root` (default `~/Games`). `--platform`, `--language`,
  `--runner`, `--arch`, and `--dir` choose how, and `--dry-run` shows the
  review. A new `gog.language` setting takes a locale tag like `fr-FR`.
  An interrupted install resumes from where it stopped when you install
  again or run `wineo update NAME`, even offline. See [GOG
  games](docs/gog.md).
- `wineo update` now updates Windows installer games and `--reinstall`
  repairs them, installs DLC bought since the game was installed, and
  retries DLC that failed or wasn't offered before.
- The desktop app's **Import from GOG** shows every game you own with its
  poster, installs any of them through a review like the CLI's, and
  finishes an install that didn't. Settings has the games folder and GOG
  language.
- Settings shows only the key button that applies for SteamGridDB and the
  Steam Web API: **Set key...** with no key, **Remove key** with one.
- Behavior change: `new --install-exe`, guided `new`, and the desktop app's
  installer step now behave the same. Each sets up DXVK and vkd3d-proton
  before the installer runs, and each asks which program to use afterwards
  whatever the installer's exit code. A canceled installer keeps the
  environment and points to `wineo setup NAME`.
- JSON: `import gog --list --json` says `installed` for games wineo
  installed (`imported` stays for migrated ones), a DLC's `state` can be
  `not_installed`, and `update --check --json` no longer reports
  `windows_installer` as a reason.

## 0.30.1 - 2026-10-12

- The library loads faster with Steam games in it: wineo checks running
  processes once for all of them instead of once per game, which took
  `wineo list` from about 120 ms to 20 ms on a library of 22.
- Data-loss fixes from an audit of trash, snapshots, clone, imports, and
  portable copies:
  - Restoring a snapshot, deleting one, and pruning trash never reach into
    a mount: a prefix with something mounted inside it, or a folder that is
    itself a mount point, is refused instead of having the mounted files
    deleted.
  - Recovering an interrupted removal whose files sat on another
    filesystem no longer throws away the complete copy in the trash when
    the original was half deleted. If the original was changed or replaced
    instead, it stays as it is and the earlier copy becomes a normal trash
    entry you can restore or prune.
  - Removing an environment whose files sit on another filesystem checks
    the copy in the trash file by file before deleting the original, not
    only by a digest that two different folders could share.
  - Copies, imports, clones, and runner copies are flushed to disk before
    they're registered, and first-time configs are written atomically.
  - A failed copy no longer leaves its staging folder behind when the
    source has read-only folders.
- Behavior change: a prefix inside another environment's prefix, or one
  that contains another's, is refused by `new`, clone, import (including
  `--adopt`), `set prefix=`, portable copy, snapshot restore, trash restore,
  and `rm --delete-prefix`. Sharing the exact same prefix still works.
- Behavior change: clone and import refuse a `--dir` another environment
  already names as its prefix, even when that folder is missing (an
  unmounted drive, say), and portable copy refuses to replace an existing
  play log in the target folder.
- Ctrl+C or `wineo stop` during a Steam game's start no longer fails with
  "Interrupted system call" or records the run as `failed`, and a failed
  lock acquire releases what it took right away.
- JSON: `update --check --json` and `import gog --list --json` have
  `unfinished`, true when an interrupted update has to be finished.
  Behavior change: `stats --json` no longer has `this_week_seconds` and
  `this_month_seconds` for Steam games; those totals are text-only for every
  environment. [JSON output](docs/json-output.md) now documents every field
  and which changes count as compatible.
- `snapshot recover` names the config it can't read when that blocks it.

## 0.30.0 - 2026-10-12

- GOG account, migration, and updates
  (plan 0049), without Heroic. `wineo import gog
  --login` logs in through GOG's login page in your browser and keeps the
  login in the keyring; `--list` shows the games you own, `--game ID` and
  `--all` move games Heroic installed into wineo in place, and `--logout`
  removes the login. See [GOG games](docs/gog.md).
- New `wineo update`: `--check` compares GOG games and their DLC with GOG's
  current versions (`--json` too), `wineo update NAME` updates a native
  game from GOG's packages, `--reinstall` rebuilds it to repair changed or
  missing files, and `--all` updates every game with an update. An update
  writes down what it's doing first, so an interrupted one never leaves a
  half-updated game that runs: `wineo start` refuses until `wineo update
  NAME` finishes it, from the packages already downloaded.
- Migrated games keep their Heroic prefix and settings, and pick up GOG
  playtime and art wineo doesn't have yet.
- Behavior change: an environment migrated from GOG gets a `gog_id` key,
  which only `import gog` sets. `rm`, trash, restore, snapshot restore,
  clone, and `validate` keep the game folder's record consistent, and
  `wineo start` refuses an environment whose game folder is mid-update.
- The desktop app has a **GOG** section in Settings to log in and out,
  **Import from GOG** for migrating, an **Update** status row on GOG games,
  and **Finish update** for an interrupted one.
- DLC are shown as `NAME (ID)`, like every other title and ID, and the
  logged-in account shows its GOG username.

## 0.29.1 - 2026-10-10

- In the desktop app, the art page and the art picker work in narrow and
  short windows. Change, Find, Browse, Remove, Filters, and Cancel stay
  whole instead of shrinking to nothing; their rows move underneath or wrap
  when there isn't room.
- The art picker's title and filters scroll with the images, and only the
  progress line and **Use** stay pinned at the bottom, so images still show
  in a short window. Arrow keys scroll to the selected image's real row, even
  when badges make rows taller.
- A new [Stability](docs/stability.md) page lists what wineo will promise
  not to break from 1.0 on, and what can change in any release.

## 0.29.0 - 2026-10-10

- Owned Steam games (plan 0048). With a
  Steam Web API key (`wineo import steam --key`, kept in the keyring like the
  SteamGridDB key), `import steam --list` also shows games you own but
  haven't installed, and they import like installed ones. `--all --owned`
  imports every one. The owned list is cached for an hour; `--refresh`
  fetches it again. See [Owned games](docs/steam.md#owned-games).
- `wineo install` and `wineo uninstall` hand a Steam game to Steam's own
  dialog. `-f` stays and shows progress until Steam is done. The game is
  playable once Steam finishes, with no re-import.
- Behavior change: `install` in `status --json` and `list --json` has new
  values (`installing`, `install_queued`, `uninstalling`) and a new
  `install_progress` percent. `state` stays the run status, so a game can be
  `inactive` and `installing` at once.
- Behavior change: `wineo validate` no longer reports a Steam game that isn't
  installed, since owned games are allowed to be. The
  `steam_game_not_installed` code is gone.
- The desktop app lists owned games in **Import from Steam**, shows install
  progress on cards, and has **Install**, **Uninstall**, and **Remove key**.
- Desktop app polish: every button uses the shared styles, every scrollbar is
  the thin rail, choice lists are quiet grouped rows, import tiles have
  balanced two-line titles and a keyboard-only focus ring, and art loads
  lazily by real row height.
- Short windows: import pages keep Back at the top and pin each step's
  action row at the bottom while the content scrolls, so a game grid shows
  even in a 240 px tall dialog.
- The desktop app bundles Noto Sans, so titles no longer fall back to a
  monospace font on systems without a semibold Noto Sans.
- Concurrent saves of the same file, including the SteamGridDB and Steam Web
  API key files, can no longer clobber each other. Removing a key also
  removes any temporary copy a crash left behind.

## 0.28.0 - 2026-10-09

- Steam games (plan 0047). `wineo import
  steam` brings installed Steam games into the library as a new proxied
  environment kind: tagged, counted in `wineo stats` with Steam's own
  playtime, started and stopped from the CLI or the desktop app, with hooks
  around wineo's launches. Steam keeps owning the game and its prefix, and
  wineo never writes to Steam's files. Games started from the Steam client
  show as running, and Stop works on them. See [Steam games](docs/steam.md).
- Steam games take arguments, tags, a title, hooks, and a desktop entry.
  Snapshots, winetricks, `exec`, clone, portable copies, env vars, and
  runner settings are refused with one short line.
- The global `steam` setting (`wineo set --global steam=flatpak`) picks
  Flatpak Steam over a native install.
- Import copies Steam's cached art, and `art fetch` and `--art` look Steam
  games up on SteamGridDB by app id instead of by title.
- `status --json` and `list --json` have `kind` for every environment, and
  Steam games add `launcher`, `app_id`, `install`, and `started_by`. A Steam
  game's `played.sessions` is `null`, and `played.seconds` is `null` when
  Steam's playtime is unknown.
- `wineo validate` checks Steam games: Steam missing, the game not
  installed, or a library that can't be read.
- The desktop app gets **Add**, **Import from Steam**, a Steam mark on
  cards, grayscaled cards for games that aren't installed, and
  **Waiting for Steam...** while a game starts.

## 0.27.1 - 2026-10-07

- In the desktop app, Stop turns into Force stop when a game is still
  running 3 seconds after you pressed it. Force stop kills it right away,
  like `wineo stop --force`. The wait keeps a double-click on Stop from
  killing a game that was about to close.

## 0.27.0 - 2026-10-07

- Launch hooks (plan 0046). `[hooks]` with
  `before` and `after` shell commands goes on an environment, a target, or
  a template, and runs around `start`, `run`, `restart`, desktop entries,
  and Play in the desktop app. `before` runs ahead of the exe check, so it
  can mount the drive a game lives on, and a failing `before` cancels the
  launch. `after` runs however the run ended, with `WINEO_END`,
  `WINEO_EXIT_CODE`, and `WINEO_PREFIX` for Wine games. See
  [Hooks](docs/hooks.md).
- `wineo stop` waits for a running `after` hook, and `--force` kills it.
  `stop --force` on a running game still runs `after` and says how to kill
  it. In `wineo run`, Ctrl+C during `after` offers to kill it, right away
  if Ctrl+C already stopped the game.
- `wineo status` shows an environment's hooks and when it's running one,
  and `status --json` and `list --json` have `hooks` with `before` and
  `after` booleans. The desktop app shows a hook's state, shows a failed
  `before` hook's output with the error, and asks before killing an
  `after` hook.
- Heroic import carries a game's before and after launch scripts over as
  hooks, and template summaries in `wineo new` and the Add flow list them.

## 0.26.0 - 2026-10-07

- Playtime by tag (plan 0045).
  `wineo stats --tag game` limits the overview, its total, and the "never
  played" count to environments with that tag; give `--tag` more than once
  to require every tag. `--by-tag` shows one row per tag, most played
  first, with `(untagged)` last. An environment with several tags counts
  under each, and the output says so. Both work with `--json`. See
  [By tag](docs/stats.md#by-tag).
- Playtime under a minute shows as `< 1 m` instead of `0 m`, in `wineo
  stats` and the desktop app. `--json` still has exact seconds.

## 0.25.0 - 2026-10-07

- `--dry-run` for `wineo new` and `wineo import`
  (plan 0044). It prints the same review a real
  run would, then stops without writing, downloading, starting Wine, or
  asking anything, so it works without a terminal. Errors match the real
  run's. A Windows path `--exe` shows `(checked once the prefix exists)`.
  See [Dry runs](docs/dry-run.md).
- `import heroic --all --dry-run` previews what the same flags would do.
  Without `--yes` it assumes every download offer is accepted, and with
  `--yes` it mirrors the real run, including `skip:` lines.
- Reviews in `import prefix`, `clone`, `portable copy`, and `snapshot
  create` count links that point outside the prefix instead of listing
  them: `external links: 26, kept in place (-v to list them)`. `-v` lists
  each one. Clone used to list the first 12.
- Behavior change: exit codes are consistent across commands. See
  [Exit codes](docs/exit-codes.md).
  - 130 for anything canceled, including answering no at a final
    confirmation, canceling a Heroic import, and Esc at the first question
    of a guided flow, which now cancels. The key hint says `Esc or Ctrl+C
    to cancel.`
  - 2 for usage errors, including `prune` without a selector.
  - 141, quietly, when whatever reads wineo's output goes away, like
    `wineo list | head -1`.
- Heroic import checks DXVK and vkd3d-proton builds again under their lock
  before registering them.

## 0.24.0 - 2026-10-06

- Runners from Steam, Heroic, and Lutris
  (plan 0043). With
  `external_runners = true` in global config, environments can use Proton
  and Wine builds those launchers already installed, read in place. When a
  name exists in several places, wineo's own runners root wins, then Steam,
  then Heroic, then Lutris. Portable folders never use external builds.
- The setting is offered once: in guided `wineo new` and the GUI Add flow
  when the picked template is tagged `game`, and in Heroic import. GUI
  Settings has a switch for it under New environments, and
  `wineo set --global external_runners=` changes it from the CLI.
- `wineo runners` has a new source column (`wineo`, `Steam`, `Heroic`, or
  `Lutris`), with a note when a hidden copy of a name is a different build.
  Guided `new` shows the source in the runner row, like
  `GE-Proton11-3 (Proton, Steam)`.
- With the setting on, Heroic import uses Heroic's build in place instead of
  copying it, and the review shows `GE-Proton11-1 (Heroic)`.
- `wineo runners remove` and GUI Downloads refuse builds wineo didn't
  install: "GE-Proton11-3 belongs to Steam." This also covers a
  `runner_root` that points inside a launcher's folder, even with the
  setting off.
- GUI Downloads lists other launchers' builds in a read-only "From Steam,
  Heroic, and Lutris" section, and runner pickers label them by launcher.

## 0.23.1 - 2026-10-05

- `wineo manpages DIR` writes a man page for `wineo` and each subcommand.
  The Arch package installs them, so `man wineo-new` works.
- In the desktop app, the mouse Back button does what Esc does on every
  page. Forward does nothing.
- Canceling winetricks, an installer, prefix creation, or Run program no
  longer leaves a core dump and a crash notification behind. Those child
  processes get a soft core size limit of 1, which makes the kernel skip
  systemd-coredump. Game launches keep normal limits.
- CLI `wineo exec` gets the same treatment.
- Fixed three lifecycle tests that could read `status` or the play log
  before the supervisor finished, which failed under load.

## 0.23.0 - 2026-10-04

- GUI visual polish (plan 0042), following
  the new [GUI style guide](docs/gui-style.md).
- Library posters are smaller, at 160 x 240 px. Opening, closing, and
  switching the detail panel moves cards between slots with a short spring.
- Cards show the default target's enabled desktop entry name, with the
  environment name as muted context, and search matches both.
- Environments tagged `game` show Play; others show Launch.
- Detail actions, dropdowns, and menus share compact rounded controls. The
  context menu stays inside small windows, and long busy reasons scroll.
  Clicking unused Library space closes the panel.
- New-environment reviews group their fields and warnings with a fixed
  Back/Create footer. Settings, Snapshots, Downloads, Checkup, and Trash use
  the same grouped layout.
- Trash entries stay valid when the Linux mount ID of their filesystem
  changes, such as after a reboot. Previously `wineo trash`, restore, prune,
  and portable or copy recovery could report an invalid or unsupported trash
  manifest. Replacement and mount boundary checks are unchanged.

## 0.22.1 - 2026-10-02

- Process cleanup handles processes disappearing during a `/proc` scan,
  including Linux's `ESRCH` and dead tasks with cleared group fields,
  instead of treating them as inspection failures and leaving an installer
  unresolved. Permission errors still refuse cleanup.
- The crashed Proton installer test checks for no live group members,
  allowing an orphaned zombie leader to wait for the system to reap it.

## 0.22.0 - 2026-10-02

- Snapshots, portable copies, exec, and winetricks in `wineo-gui`
  (plan 0041).
- The [Snapshots](docs/gui.md#snapshots) page creates, restores, deletes,
  and recovers snapshots with frozen reviews and cancellable preparation.
  Reports scroll inside selectable text panels with Copy controls.
- [Portable copies](docs/gui.md#copy-to-a-portable-folder) support Wine,
  Proton, and native environments, with destination reviews, progress, and
  cancellation.
- [Exec](docs/gui.md#run-program-and-winetricks) runs programs with exact
  arguments and temporary environment variables, live output, cancellation,
  and exit results.
- [Winetricks](docs/gui.md#run-program-and-winetricks) installs missing
  declared verbs or runs one-off commands, with live logs and Cancel or Force
  stop. Install missing can build a missing prefix without opening the
  external picker.
- Snapshot rollback is a separately confirmed fix in Checkup. CLI
  `wineo validate --fix` and GUI batch fixes leave it for explicit recovery.
- Filesystem and tool operations survive navigation; closing waits for
  active workers and lets publishing or restore swaps finish safely.

## 0.21.0 - 2026-10-02

- Art and downloads in `wineo-gui`
  (plan 0040).
- An environment's [Art](docs/gui.md#art) page sets each kind from a file,
  removes it, or picks from SteamGridDB's ranked results in a thumbnail
  picker, sized per art kind. Global settings manages the SteamGridDB key.
- The [Downloads](docs/gui.md#downloads) page lists installed runners, DXVK,
  and vkd3d-proton builds with the environments using each, downloads new
  releases with progress, and deletes unused builds.
- `wineo runners remove`, `wineo dxvk remove`, and `wineo vkd3d remove`
  delete unused builds, and builds are locked while in use. See
  [Remove a runner or graphics component](docs/downloads-and-imports.md#remove-a-runner-or-graphics-component).
- The sidebar pins Trash, Checkup, and Downloads to the bottom, above
  Settings.
- Opening a menu or dialog no longer resets the library's scroll position.

## 0.20.2 - 2026-10-01

- Global settings in `wineo-gui` drops its **Back** button and no longer
  closes on Esc, like the other sidebar sections.

## 0.20.1 - 2026-10-01

- `wineo-gui`'s sidebar groups Trash and Checkup below Library and pins
  **Settings** at the bottom, replacing the top bar's gear. Ctrl+, opens it.
  See [Settings](docs/gui.md#settings).

## 0.20.0 - 2026-10-01

- Remove, trash, and validate from `wineo-gui`
  (plan 0039). A sidebar holds
  Library, Trash, and Checkup.
- Remove an environment from its panel, with or without its prefix, and
  Undo from the toast. See [Removing](docs/gui.md#removing).
- The [Trash](docs/gui.md#trash) page restores, deletes forever, empties,
  and prunes old entries, and recovers interrupted removals.
- Check one environment for problems from its panel, or everything from the
  [Checkup](docs/gui.md#checkup) page, and apply fixes with live progress.
- Trash removal's wine wait can be canceled, and validate fixes log
  winetricks output.

## 0.19.1 - 2026-09-30

- `wineo-gui` shrinks art bigger than it's shown once and keeps the copy in
  `$XDG_CACHE_HOME/wineo/art`, so later starts skip decoding huge files and
  use far less memory. See [The library](docs/gui.md#the-library).
- The library decodes at most two images at a time, so a first pass over
  large art no longer spikes memory.

## 0.19.0 - 2026-09-30

- Add, import, and clone from `wineo-gui`: new environments from an
  installer, an existing install, or an empty registration, plus prefix
  imports, Heroic imports, and Wine and native clones
  (plan 0038). See
  [Add, import, and clone](docs/gui.md#add-import-and-clone).
- Heroic import picks one or many games from a poster grid built from
  Heroic's cached posters.
- Clickable art tiles for local files and SteamGridDB matches, and a new
  environment previews its library page as you fill it in.
- Missing runners and components can be downloaded inline, with progress,
  cancel, and live installer and winetricks logs.
- `wineo art fetch` prefers logos about 1200 px wide and heroes about
  1920 px over the biggest image, and uses images over 4096 px only when
  nothing smaller exists.
- Import sources are checked by metadata instead of content, with progress
  and cancel. Import, snapshot, clone, and portable refuse a folder that
  holds other prefixes.

## 0.18.0 - 2026-09-29

- Environment and global settings pages in `wineo-gui`, including targets,
  launch options, components, winetricks, tags, and environment variables
  (plan 0037).
- Save and Revert, unsaved-change prompts, config reloads, and keyboard
  shortcuts. Settings writes share the CLI's core validation and preserve
  TOML comments.
- Independent Icon, Grid, Hero, and Logo switches for automatic art fetching.
  All off disables fetching; existing all/icon configurations still work.
- Consistent scrolling, default storage paths shown when unset, and long
  runner labels shortened with full names on hover.

## 0.17.0 - 2026-09-28

- `wineo-gui`, wineo's first desktop app, built with iced
  (plan 0036). See
  [Desktop app](docs/gui.md).
- A library of every environment with its art, state, and playtime, with
  search and a live refresh that picks up changes made from the CLI.
- A detail panel with Play, Stop, a target picker, start progress with Cancel
  and Force stop, a live log, and Clean up for lost runs and unfinished
  installers. Double-click a card to play it.
- Keyboard navigation, and light and dark themes that follow the desktop.
- The Arch package installs `wineo-gui` with a desktop entry and icon.
- Time and duration formatting moved into `wineo-core`, and
  `launch::default_target` tells frontends which target a launch uses.

## 0.16.0 - 2026-09-28

- Heroic import's decisions now live in `wineo-core`: planning a game,
  resolving its settings, planning a whole library for `--all`, and applying
  a plan (plan 0035). See
  [Heroic import](docs/core-api.md#heroic-import). CLI output is unchanged.
- Fixed: choosing "copy" in a guided Heroic import's final review and then
  going back left the new config's exe and working directory pointing into
  Heroic's original prefix instead of the copy.
- All GUI entry criteria are met, so wineo-gui (iced) is next.

## 0.15.1 - 2026-09-28

- Canceling `new` into an existing empty `--dir` now leaves the directory
  empty instead of keeping wineboot's partial files.
- A canceled prefix build stops the new prefix's wineserver before cleaning
  up, so Wine can no longer refill or recreate the directory afterwards.
- Ctrl+C at guided `wineo download`'s release prompts cancels like any other
  prompt.

## 0.15.0 - 2026-09-28

- Launch, stop, environment creation, winetricks, settings checks, status
  views, stats, and log tailing now live in `wineo-core` as operations a GUI
  can call, with progress events and a cancel token
  (plan 0034). See
  [Core API for frontends](docs/core-api.md).
- Winetricks and wineboot run in their own process group. Ctrl+C goes to
  wineo, which stops them, and a second Ctrl+C forces it.
- Canceling prefix creation prints "Canceled. Nothing was created." and exits
  with 130.

## 0.14.0 - 2026-09-28

- `tags` groups environments, like `game` or `work`, on Wine and native
  environments and in templates (plan 0033). See
  [Tags](docs/config-files.md#tags).
- `wineo list --tag` filters by tag. Several `--tag` flags list only
  environments with all of them.
- `status NAME` and its JSON show tags, and `--tag` completes the tags in use.

## 0.13.0 - 2026-09-28

- `winetricks` lists the verbs an environment needs, and `start`, `run`, and
  `restart` install the missing ones first in one unattended call
  (plan 0032). See
  [Winetricks dependencies](docs/config-files.md#winetricks-dependencies).
- What counts as installed is the prefix's own `winetricks.log`, so verbs
  installed by hand count too. A failed install fails the launch and the
  next one retries only the missing verbs.
- `status NAME` lists the verbs and marks missing ones, and
  `wineo validate --fix` installs them ahead of time.
- The winetricks runner moved into core.

## 0.12.0 - 2026-09-27

- `wayland`, `mangohud`, and a `[gamescope]` table are launch settings on the
  global config, environments, targets, and templates
  (plan 0031). See
  [Launch options](docs/launch-options.md).
- Launches run under `gamescope [flags] -- mangohud gamemoderun`, in Heroic's
  order. Under gamescope, MangoHud becomes `--mangoapp`, and Wayland adds
  `--expose-wayland`.
- On Wine, gamescope stays open until the prefix is idle, so a launcher that
  hands off to the game and exits still works.
- `status`, its JSON, and `validate` report the new settings and missing
  binaries. Runners without Wayland support are an error at launch.
- Heroic imports carry over gamescope, MangoHud, Wine Wayland, and HDR (as
  an `[env]` entry when Wayland is on).
- Docs note the `--backend sdl` workaround for gamescope's window vanishing
  on Hyprland.

## 0.11.1 - 2026-09-26

- `wineo trash` no longer mentions a prefix for entries that had none at
  removal, like native environments.

## 0.11.0 - 2026-09-26

- `wineo rm` moves an environment to recoverable trash instead of deleting
  it, and `--delete-prefix` trashes the prefix and snapshots too
  (plan 0030). See [Trash and removal](docs/trash.md).
- `wineo trash` lists entries, `wineo restore ID` brings one back under its
  original name and paths, and `wineo prune` permanently deletes by ID,
  `--older-than 30d`, or `--all`.
- Interrupted removal, restore, or prune shows up in `wineo validate`, and
  `validate --fix` recovers it.
- Portable folders keep their trash when moved on the same filesystem.

## 0.10.0 - 2026-09-26

- `wineo stats [NAME]` shows playtime, session counts, and per-target totals,
  including running sessions, with JSON output and optional session history
  (plan 0029). See [Playtime statistics](docs/stats.md).
- `status` includes playtime, and lost runs count through their last heartbeat.
- Heroic imports carry over playtime; `stats --import-heroic` updates existing
  environments from Heroic's totals.
- Portable copies carry playtime, clones start fresh, and `validate` finds
  stray stats logs.

## 0.9.0 - 2026-09-26

- `wineo validate [NAME]` finds config mistakes and leftover state before a
  launch trips over them, and offers the fixes that are safe
  (plan 0028). See [Validate](docs/validate.md).
- At a terminal, one review lists every fix. Enter applies them all, and
  numbers like `1 3 4` skip some. `--fix` applies them without asking.
- `--json` reports each problem with a stable `code`, plus `fixed` and
  `errors` for what `--fix` did.
- `wineo desktop` points stray entries at `wineo validate`.

## 0.8.0 - 2026-09-26

- `wineo new --native` is now a plain flag that picks the kind, and
  `--exe PATH` adds a default target named after the environment, for Wine
  and native environments alike
  (plan 0027).
- The old `--native <EXE>` form is gone. Use `--native --exe <EXE>` instead.
- `--native` without `--exe` makes an empty native environment and points at
  `wineo setup`.
- `-d`/`--desktop` on `new` gives the `--exe` target a desktop entry, and
  `import heroic` gains `-d` as the short form of `--desktop`.
- `wineo setup` picks the only target by default when editing, and the edit
  card says `Press Enter to finish editing`.

## 0.7.1 - 2026-09-25

- SteamGridDB pick lists in `art fetch`, guided `new`, and `import heroic`
  have a `Search for something else` entry, and a search with no matches
  asks for another term instead of failing when there's a terminal.
- Shell completion offers paths for path arguments like `new --native`,
  `--install-exe`, and `--dir`, which completed nothing before.

## 0.7.0 - 2026-09-25

- Native Linux games: `kind = "native"` environments launch a Linux binary
  or script directly, with no prefix or runner
  (plan 0026). See
  [Native Linux games](docs/native.md).
- `wineo new --native <EXE>`, and guided `new` asks what kind of environment
  first.
- Native runs are tracked through their process group, so launcher scripts
  that hand off to the game stay tracked, and `stop` ends the whole group.
- `import heroic` imports native Heroic games, and skips one whose executable
  is missing.
- `status` shows the kind, and `status --json` has a `kind` field, with
  `runner` and `prefix` `null` for native environments.
- `docs/native-environment.toml.example` is a commented native config, and
  the Arch package installs it.

## 0.6.1 - 2026-09-25

- `snapshot create`, `snapshot restore`, `clone`, `portable copy`, and
  `rm --delete-prefix` wait for wine to exit in the prefix first, since
  wineserver lingers a few seconds after the last program and keeps writing
  the registry. A snapshot right after `exec` no longer fails with "reviewed
  environment changed".

## 0.6.0 - 2026-09-25

- `wineo new` and `wineo import heroic` offer to fetch SteamGridDB art for
  the environment they create, with `--art` for the unguided flows
  (plan 0025).
- `[art] fetch = "icon"` in the global config limits those flows to the icon.
- Prompts spell out their keys, like `Press Enter to create it, Esc to go
  back, Ctrl+C to cancel.`, and a review with no rows asks `Create it?`
  instead of `Choice:`.
- Guided `new` no longer lists "Download a runner or graphics tool" twice.

## 0.5.0 - 2026-09-25

- Desktop entries use icon art, the target's first, then the environment's,
  then the exe's (plan 0024).
- Art icons are converted to one PNG of up to 256x256, since some launchers
  never look in `512x512`. SVG is installed as is.
- `art set`, `art rm`, and `art fetch` update the affected desktop entries
  right away.

## 0.4.0 - 2026-09-24

- `start`, `run`, `exec`, `winetricks`, and `restart` build a missing prefix
  from a hand-written config, and `setup` offers to
  (plan 0023).
- Launch checks that need no prefix run before the build, so a bad config
  fails fast.
- An example environment config, installed to
  `/usr/share/doc/wineo/environment.toml.example` by the Arch package.
- A relative `prefix` is refused outside portable mode instead of resolving
  against the current directory.

## 0.3.0 - 2026-09-24

- Review menus say what Enter does in the keys line, above a plain
  `Choice: ` prompt, instead of listing the accept action as `1)`
  (plan 0022).
- Adding a target returns to the menu that opened the program list.
- `setup`'s Finish and the installer path save without a second confirm.
- A README, and docs for creating an environment from a template.

## 0.2.0 - 2026-09-24

- Artwork store and `wineo art key`, `set`, `list`, `rm`, and `fetch`, with
  SteamGridDB fetching and the key kept in the system keyring
  (plan 0021, [docs](docs/art.md)).
- `wineo art fetch --asset` skips the fetch filters for an image you pick.
- The Arch package now depends on `dbus`.
- `stop` no longer gives up on a lost Proton run when the killed group's
  leader exits before the rest.
- Unit tests pass when run from a terminal, so `makepkg` builds without
  workarounds.

## 0.1.0

Everything from plans 0001 through 0020, before versions were tracked.
