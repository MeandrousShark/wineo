---
type: reference
status: active
tags: [roadmap, backlog]
---
# Features

Feature backlog and queued work. When a feature gets picked up, it gets its
own numbered plan. What has shipped is in
[`CHANGELOG.md`](../CHANGELOG.md).

## Queue

Harder Better Faster Stronger, the order the maintainer picked on
2026-10-30, played backwards, finished in 1.2.0: Stronger shipped in 1.1.1,
Faster and Better in 1.1.2, and Harder in 1.2.0. Library views parts 3 and 4,
with Bulk tagging, shipped in 1.3.0 and 1.4.0 (plan 0062), and GUI
accessibility settings with Tray icon and hide on launch in 1.5.0 (plan
0063). The new environment flow (plan 0064), publishing to the repositories
in parallel (plan 0065), and Coverflow with controller navigation, library
views part 5 (plan 0066), shipped in 1.6.0, Resizable list columns
(plan 0067) with Emulated games (plan 0068) in 1.7.0, Not so fuzzy
search (plan 0069) in 1.8.0, Settings in tabs (plan 0070) in 1.9.0,
Stable environment identity (plan 0071) with the GameCube adapter as a
controller (plan 0072) in 1.10.0, the Epic Games library (plan 0073)
with Update installed runners (plan 0074) in 1.11.0, Completion status
and notes (plan 0076) in 1.12.0, Localization (plan 0075) with Hooks
in the app and a `started` hook (plan 0077) in 1.13.0, macOS with
CrossOver (plan 0078) with Shakespearean English in 1.14.0, and Signed Mac
downloads (plan 0080), Fixed-name downloads (plan 0081), Settings from the
keyboard (plan 0082), Button hints on the game panel (plan 0083), Engwish with
core structured errors (plan 0084), and Per-game emulator settings (plan 0085)
in 1.15.0, and the game panel's other buttons from a controller (plan 0087), a
controller type with an A and B swap (plan 0088), leftover cleanup (plan
0090), and English (UK) (plan 0091) in 1.16.0. The rest get a plan when they come up, and the rows below have the
details.

For 1.17.0 (maintainer, 2026-12-27), a release about knowing your games. The
plans are approved, and building goes on in the branch `0094-1.17`:

1. Game details in the panel, with links to the store and a PCGamingWiki search
   (plan 0094), and a Library filter by genre.
2. ProtonDB ratings, in the app and the terminal, and a warning before starting
   a game whose anti-cheat doesn't work on Linux (plan 0100).
3. A `wineo list` that's readable with a large library: titles, sources,
   playtime, sorting, and more filters (plan 0102).
4. Crisper small icons and hairlines at fractional scales.
5. German, built last so it covers the new text (plan 0101).

IGDB as a source is left for later.

For 1.18.0 (maintainer, 2026-12-30): terminal views that explain themselves, so
`trash`, `desktop`, `runners`, `status`, `stats`, and `validate` get the care
`list` got (plan 0103, approved 2026-12-31).

itch.io and Amazon Games wait until someone asks for them (maintainer,
2026-12-02).

After 1.13.0, every major or minor release adds one language (maintainer,
2026-12-11): Shakespearean English rides with macOS in 1.14.0; Engwish
gets its own plan after macOS, in 1.15.0, together with core structured
errors; then English (UK), then German, then the real languages in the "More real
languages" row. The one-a-release run ends once the popular languages of
Europe and South America are in. The maintainer checks Engwish, English
(UK), and, roughly, German; the agents write the rest, and real users
fix them through issues. A real language nobody has checked says so: a
note under the Language row when it's picked, and a "Checked by" column in
`docs/languages.md`. Both come with the first real language that needs them;
Shakespearean English goes without (maintainer, 2026-12-22). Engwish is the last silly
language (maintainer, 2026-12-26); from here on the run is real languages only.

## Backlog

Sorted by the maintainer on 2026-12-28. A new row goes under the heading it fits,
next to the others with its priority, never at the end of the file.

**Priority** says how much a feature is wanted, not how big it is:

- 1 = next pick: what the next release is chosen from. Eight at most, so adding a
  ninth moves another one down. Refilled whenever a release is planned.
- 2 = want: good to have, and nothing is in the way
- 3 = maybe: nice, but nobody would miss it
- 4 = waiting: can't or shouldn't start until something happens. **Depends on**
  starts with what that is.

**Size** is a rough guess: S is a small fix that likely needs no plan, M is one
plan, and L is a big plan or several.

**Depends on** lists what a feature builds on or waits for.

### Already in a release

These have a release instead of a priority. A row goes when its release ships.

| Feature | Release | How | Why | Notes |
|---|---|---|---|---|
| Game metadata from the stores | 1.17 | plan 0094 | Show a description, genres, developer, publisher, release date, and links in the panel | GOG's and Steam's APIs, which wineo already calls, have most of it; IGDB would cover the rest. From the Playnite comparison (2026-10-14). |
| ProtonDB lookup in the CLI | 1.17 | plan 0100 | Check a game's compatibility information before launching or changing runners | Resolve a wineo environment to the right ProtonDB game, handle missing matches, and make the result reusable by the future GUI. The command shape and online behavior need a plan. |
| Crisper small icons and hairlines at fractional scales | 1.17 | small fix | Keep the filter check, the exclude x, other small marks, and 1 px dividers even on a 1.25 or 1.5 scaled display | From 0062 acceptance (2026-11-04): on a 1.25 scale the Filters popup's check and x look pixelly. Each icon goes through `library_menu::icon`, which iced 0.14 rasterizes once per physical size and draws with nearest sampling and linear-light blending, so a 12 px mark becomes a 15 px bitmap with a stroke under 2 px; a screenshot looked blockier still, not yet explained. Reproduce headless in Xvfb with `WINIT_X11_SCALE_FACTOR=1.25` before changing anything. Candidates: shapes tuned to whole pixels, drawing the marks on a `canvas`, or a fix upstream. The thinner icons (the chevron, the tab's x) may need it too; check them in the same repro (maintainer). From 0064 acceptance (2026-11-14): list dividers look unevenly bright, some twice the others. `ui::separator` is a 1 px quad, and iced's crisp snapping rounds each edge to whole physical pixels, so at 1.25 a divider becomes 1 or 2 px depending on its y; integer scales are fine. A page-local unsnapped separator was rejected for consistency; the fix is app-wide (the window scale in the separator, or upstream). |
| German | 1.17 | plan 0101 | The first real language, which the maintainer can roughly check | From the maintainer (2026-11-24); comes after English (UK) (2026-12-11). Its plan decides whether `WINEO_LANGUAGE` becomes a promised name (plan 0075, Q9). |
| More real languages | One a release after 1.17 | a plan each | One a release, written by the agents, until the popular languages of Europe and South America are in | From the maintainer (2026-12-11), in this order: Spanish (Latin American, `es-419`, not Spain's), Russian (early, so a Cyrillic script tests fonts and text layout before the rest), Brazilian Portuguese, French (France, `fr-FR`), French (Canada, `fr-CA`, mostly a pass over France's), Italian, Polish. Then the run ends. Each is marked unchecked until a native speaker reviews it. |

### Library and app

Finding, looking at, and organizing games, and getting around the desktop app.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Launch target menu | **1** | M |  | Pick which program to start in a bottle or prefix that holds several, like Steam and the games installed in it | From the maintainer (2026-12-22), during plan 0078's acceptance: install the Windows Steam in a bottle on a Mac, then easily choose what to launch. Today an environment with more than one target has a plain **Launch target:** dropdown in the game panel, and targets are added one at a time in Settings. The idea is a nicer submenu of targets. To settle when it's planned: whether it opens from Play, the card's Actions menu, or both; whether rows show each target's art; and whether games installed by a Steam inside the bottle are offered as targets. |
| Keyboard controls outside Settings | **1** | M | 0082 | Reach every switch, dropdown, and button in the flows and dialogs with Tab | Left out of plan 0082 (maintainer, 2026-12-23): about 40 controls in the Add and import flows, Run, snapshots, art, and downloads. Settings' `switch` and `choice` controls can move over as they are. The Winetricks page has no Tab handling at all. |
| Collections | **2** | L | 0062 | Gather games into named groups beyond tags, built from a multi-select in the Library | Asked for by the maintainer at the 0062 step 8 checkpoint (2026-11-06). Needs its own plan first: what a collection holds that a tag doesn't (an order, its own art, a place in the sidebar), and how it shows in the CLI. |
| A scrollbar in the notes editor | **2** | S |  | Show how much more there is in long notes | The notes editor has a fixed height while it's open so it follows the caret, which leaves it without a scrollbar; the wheel and arrow keys scroll it. Left out of plan 0076 by the maintainer (2026-12-03). |
| Heroic single-game import art after import | **2** | S | 0064 | Give Heroic's single-game import the same art as New and Import prefix | Left out of plan 0064 by the maintainer (question 18). New environment and Import prefix now have one "Fetch art using the top SteamGridDB match" checkbox, a fetch after the import with Skip, and **Choose artwork...** on the finished page. Heroic's single-game review still has the four art tiles from `artwork::Draft` (`flow/heroic/view.rs`, `flow/heroic/update.rs`, `flow/heroic/finish.rs`). Moving it over would let `artwork::Draft` and its tiles go. |
| The Library's strips from a controller | **2** | S | 0094 | Answer the strip at the top of the Library, like the new Steam games one, without a mouse or keyboard | From plan 0094 step 6 (maintainer, 2026-12-31). A controller reaches the details question's buttons only by pressing Up past the star while a game's panel is open, and the new Steam games strip not at all. Both need a route from the grid, the list, and Coverflow with no panel open. Priority set by the primary session; the maintainer may move it. |
| Ctrl+Enter on Heroic's Sources page | **3** | S | 0008 | Make Ctrl+Enter open the focused source, like every other page with no forward action | Found in plan 0068 step 6 (2026-11-18). `docs/gui-style.md` says Ctrl+Enter on a page with no forward action opens the focused row. Heroic's Sources page instead opens the typed path, or the only source when there is one, and ignores the focused row when there are several. The maintainer chose a backlog row over a patch fix. |
| Notes edited inside the panel | **3** | L | 0076 | Type notes where Add notes is, with the panel's buttons sliding down as the editor opens | From the maintainer after plan 0076's amendment (2026-12-07): today Add notes turns the whole panel into a notes view. Review of that amendment listed what an editor inside the Notes block needs: a draft-only panel when the game disappears or breaks mid-edit, the art collapsing so short windows have room, dimming each region around the panel (the top bar, banners, filter tab, action bar, toasts, hints), every panel control drawn disabled, and the panel scrolling to the editor on open, on a save problem, and after the tray. The draft, keys, and saving would carry over unchanged. Needs a plan. |
| Controller fullscreen mode | **3** | L | 0066 | A whole controller-first mode for the couch, like Playnite's Fullscreen or Steam's Big Picture | Beyond plan 0066's coverflow picker: every page reachable from a gamepad. From the Playnite comparison (2026-10-14). Plan 0066 drives only the Library from a pad. Its acceptance (2026-11-14) found the expected way in: Left from the first column moves into the sidebar, Up and Down pick a page, A opens it, and Right or B comes back, which needs every page to answer B so a pad is never stranded (maintainer: full controller support later, partial for now). |
| Achievements | **3** | L | 0052, emulated games | Earn and see achievements for GOG, Epic, and emulated games outside Steam | Parked by the maintainer (2026-10-14): GOG through comet and RetroAchievements. Details in the [sketch](sketches/achievements.md). |
| Lower CPU while scrolling the library | **3** | M |  | Keep laptop fans quiet while sweeping a big library | From the maintainer (2026-10-18). Idle CPU was roughly halved in 0.36.0 (plan 0054); scrolling wasn't. Measured then on a GPU at 4K: 12 to 30% of one core while sweeping a 300-poster grid. Measure wakeups per second and GPU power (powertop) first, not just CPU %, with the benchmark scripts from 0.36.0. Ideas: stop timers while unfocused or minimized, lay out only the visible rows plus a small buffer, decode posters off the render path at display size, cap the frame rate while scrolling, maybe a low-power renderer setting. Other launchers' big costs came from redraw loops and web views, not scrolling itself. |
| Lighter coverflow motion in the software renderer | **3** | M |  | Keep the strip smooth where there is no GPU to draw it | From plan 0066's acceptance (2026-11-14): the maintainer found a held slide okay under tiny-skia, and thought fewer animations would suit it better. Measured on a Ryzen 7 5800X: a frame takes a median 13.8 ms at 1920 x 1080 and 24.6 ms at 2560 x 1440, so about 40 fps at 1440p, and the cost follows the pixels drawn. The app can't tell which renderer it runs on yet, so that comes first. Then either treat the software renderer like Reduced motion, which snaps the strip, or keep the slide and draw less during it. Reduced motion already works for anyone it bothers. |
| Menu shadows in the software renderer | **4** | S | An iced release with the fix | Keep popup menus white when the GUI falls back to software rendering | Found in plan 0054 step 4's review (2026-10-18). iced_tiny_skia 0.14.1 draws a quad's shadow without the clip mask its fill uses, so a partial redraw (a hover or focus change) greys a menu everywhere but the changed row, darker with each redraw. The Sort, Filters, and right-click menus all show it; wgpu doesn't. Fixed upstream in iced 055355982 (2026-02-11), not in any release yet, so recheck when wineo moves to the iced release that carries it, rather than carrying a patched crate. |

### Launching and runners

Starting and stopping games, Wine and Proton, and graphics.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Proton family order | **1** | S | 0074 | Make `runner = "proton"` pick the newest Proton by version, not by name | Found in plan 0074 (Q8, 2026-11-24). `version_order` compares build names piece by piece, so every `proton-cachyos` build sorts above every `GE-Proton` build whatever their versions, and Steam's `Proton-9.0` outranks GE-Proton the same way when other launchers' builds are on. The docs say so (`downloads-and-imports.md`). Needs a decision on what "newest" means across families: compare within a family by version, then a set order between families, or something else. |
| Playtime tracking by folder or process name | **2** | M |  | Keep counting playtime when a launcher hands off to a game process it doesn't wait for | Playnite tracks the launched process, any process running from the install folder, or a process by name. wineo follows the process group, plus its handoff check for native launchers. Matters for store launchers wineo doesn't start directly; Epic games start straight from wineo (plan 0073), so it isn't needed for them. From the Playnite comparison (2026-10-14). |
| Winetricks cleanup when SIGINT starts ignored | **2** | S | winetricks | Let a cancelled winetricks run clean up its partial work even when wineo started with SIGINT ignored | A non-interactive shell can't trap a signal that was ignored when it started, and an ignored disposition survives exec. So when wineo or wineo-gui is started with SIGINT ignored (`cmd &` from a non-job-control shell, some launchers), the cancel's SIGINT never reaches winetricks' cleanup trap. Found while fixing the cancel test's flake (f9a0eaaf, 2026-11-17), which now starts its child with `env --default-signal=INT`. The proper fix resets SIGINT to default for the winetricks child itself, with a test that starts wineo with it ignored. The same cause makes a canceled Epic install or update wait for wineo's five-second kill instead of Legendary's own clean stop (found in plan 0073). |
| Global hooks | **2** | M | A plan; 0046, 0077 | Run the same commands around every game without writing them into each one | Asked for by the maintainer on 2026-12-31, to set a CPU power mode before any game and put it back after. Today hooks go on an environment, a target, or a template, so every game takes a loop of `wineo set`, imported games miss a template's hooks, and the loop replaces a game's own. Open: where they're written, whether a game's own hooks add to them or replace them, and whether `before` runs for the first game to start and `after` for the last to end, since with two games running the first to exit undoes the other's. |
| Stale shader line after Steam comes back | **3** | S |  | Keep an old "processing shaders" line from holding a new 30-minute wait | From the review of the 1.8.0 shader-pass wait (2026-11-20). A pass ends once Steam has been gone about 10 s. If Steam comes back without replacing `logs/console_log.txt`, the pass's last line still says `ProcessingShaderCache`, and wineo starts a new pass with a fresh cap. A restarted Steam normally replaces the log, so it's rare and still bounded. Marking an abandoned pass until a new `LaunchApp` line for the game arrives would close it. |
| Settling when `wineserver -w` fails | **3** | S | 0078 | Decide whether a failing `wineserver -w` should count as unsettled | Found during plan 0078 step 4 (2026-12-14). `Runner::wait_idle` (`runner.rs`) returns an error only when `wineserver -w` is ended by a signal; any other exit, including a nonzero code, counts as settled, so callers carry on as if the prefix were idle. Check what a real `wineserver -w` returns when it fails before changing it. Backlogged by the maintainer. |
| Edit Steam launch options | **3** | M | 0047 | Set environment variables and wrappers like MangoHud for a Steam game from wineo | Left out of plan 0047 by the maintainer (2026-10-07): only arguments reach a Steam game through `steam -applaunch`. Env vars and wrappers live in Steam's launch options (`VAR=1 %command%` in `localconfig.vdf`), which can only be edited while Steam is closed, and wineo stays read-only toward Steam's files. |
| Race-free process group waits | **3** | L |  | Stop installer runs, hooks, and Proton run settling from calling a process group empty while a member is still running | The `/proc` group scan can miss a member that forks and exits mid-scan; a real fix likely needs cgroups or pidfds. Parked by the maintainer. Details in the [sketch](sketches/race-free-group-waits.md). |
| HDR switch for one game | **4** | M | A monitor with real HDR | Turn HDR on for a Windows, Dolphin, or RetroArch game without knowing each one's setting | Plan 0086, a draft. First for 1.16.0 (maintainer, 2026-12-25), then moved out on 2026-12-26 with no release named: the maintainer's LG monitors report HDR but lack the black levels and brightness for it, and colors look wrong, so the hand trial can't be judged on them. It waits for their new monitor. Windows games need Wayland on, plus `PROTON_ENABLE_HDR` on GE-Proton or `DXVK_HDR` on Wine, which Heroic imports already set. Dolphin has `Graphics.Enhancements.HDROutput`, not confirmed on Linux. RetroArch 1.22.2 has `video_hdr_enable`, and newer code has `video_hdr_mode`. The desktop has to be in HDR too. Try each by hand before planning. |
| Launch variables | **4** | L | A design that holds up in review; 0046 | Write paths in targets that work anywhere | Variables like `{install_dir}` or `{prefix}` in a target's `exe`, `args`, and `cwd`. From the Playnite comparison (2026-10-14). Parked by the maintainer (2026-12-02): drafted beside the `started` hook, which is plan 0077, and taken out after review found the design unworkable as written. Details in the [sketch](sketches/launch-variables.md). |

### Stores

GOG, Epic, and other stores: logging in, installing, updating.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| umu game ids for Epic games | **1** | M | 0073 | Give Epic games umu's game id, so umu's protonfixes apply to them | Plan 0073 writes `store = "egs"`, which brings no fixes by itself; protonfixes need umu's own id for the game. |
| Epic in the desktop app, part 2 | **2** | M | 0073 | Repair an Epic game, pick its program when Legendary's is outside its folder, and recheck updates on rescans, all from the app | Left out of plan 0073 step 7. Today Repair is `wineo update NAME --repair` in the terminal, an install whose program is outside its folder gets no target and says to use `wineo setup NAME`, and update states recheck only on start, after an update, and when a card's record changes. |
| Interruptible GOG requests | **2** | M | 0049 | Make a cancel stop a GOG or SteamGridDB request already in flight | Left out of plan 0049 ("Where canceling stops"). A cancel is honored at checkpoints, so a request already sent waits for its answer: up to 30 s in the worst case, the GOG client's request timeout in `crates/wineo-gog/src/client.rs`. Canceling the blocking request itself, or running it on a thread the cancel can abandon, would make Cancel and Ctrl+C feel instant on a slow network. |
| Delete store game files from wineo | **3** | M | 0049, 0073 | Remove a GOG or Epic game's files, not just its environment | Nothing in wineo deletes game files today (plan 0073 Q13 A; GOG the same): `rm` trashes the environment and `--forget` drops Epic's records, leaving the folder. |
| Choose what an Epic install downloads | **3** | M | 0073 | Pick which parts of an Epic game, or which DLC, to download | Plan 0073 downloads the game and every DLC you own. Legendary has `--skip-dlcs` and install tags for parts. |
| Adopt Epic games installed elsewhere | **3** | M | 0073 | Move games Heroic or a standalone Legendary installed into wineo, and re-adopt a folder whose records `--forget` dropped | Left out of plan 0073 (Scope limits). Today such a folder counts as in the way. |
| Epic prerequisite installers | **3** | M | 0073 | Run an Epic game's prerequisite installers, like Epic's online services or Easy Anti-Cheat's | Plan 0073 names them in the install review and never runs them. Legendary's pre-launch command comes only from its own `config.ini`, which wineo never sets, so there's nothing to run there. |
| Epic overlay and cloud saves | **3** | L | 0073 | Show Epic's overlay and sync cloud saves for Epic games | Left out of plan 0073 (Scope limits). The probe found a real case: Rocket League sat at its title screen because its own Epic login wanted the overlay to show a "corrective action" (new terms), then fell back to a browser tab, which needs the desktop session bus. |
| Epic games from other launchers | **3** | L | 0073 | Install Epic games that Ubisoft Connect or the EA app manage, or that need an account there | Plan 0073 lists them (`third_party`, `needs_linking`) and refuses installing them (Q18 A). Would need setting up the other launcher in the prefix. |
| Epic Games Launcher setup | **3** | L |  | Install the official Epic Games Launcher into its own environment in a few steps, and let Epic games live there | From the maintainer (2026-10-09). The launcher manages its own games inside that environment, and wineo doesn't list them one by one. wineo's own Epic support (plan 0073) installs and starts games through Legendary, one environment each; this row is for running Epic's launcher itself for what Legendary can't do, like the overlay. Whether it's still wanted is the maintainer's call. Needs a plan. |
| Epic playtime | **3** | S | 0073 | Bring in the playtime Epic recorded for a game | GOG imports playtime; plan 0073 doesn't for Epic. wineo's own playtime tracking works for Epic games from their first start. |
| Epic loose ends | **3** | M | 0073 | Small accepted gaps from plan 0073 | A start from wineo's record (logged out, or no Legendary) lacks Epic's `additional_command_line`; removing and re-adding the `game` target, or restoring a snapshot with another program, gets past the main program guard (a start still runs what Legendary names); snapshot restore's owner check takes no record lock. Details in the plan's decisions. |
| Pick a template for store installs | **3** | S | 0073 | A `--template` flag for `import epic --game` and GOG installs | Plan 0073 Q21 C: new store installs use the built-in `gaming` template, `--runner` still wins, and a user `templates/gaming.toml` shadows it. No flag to pick another template yet. |
| Use Heroic's native file list | **3** | S | 0049 | Know which files a migrated native GOG game shipped before its first update | Left out of plan 0049. heroic-gogdl keeps `.gogdl-linux-manifest` (each file's name, size, CRC32, and whether it's a symlink) in the game folder. Importing it, checked against the folder, would give a migrated game winning files at once, so its first update could tell your changes from GOG's. Until then the first rebuild overwrites and lists files that differ. |
| Newer Legendary | **4** | M | Epic needing a newer one, or someone on another processor; 0073 | Keep wineo's copy of Legendary newer than the version wineo pins, and download it on machines that aren't x86_64 | Plan 0073 Q15 A pins one version with its size and SHA-256, downloaded on Linux x86_64 only; the refusal elsewhere isn't tested (it's decided at compile time). |
| Store library import: itch.io | **4** | L | Someone asking for it | Show an itch.io library in wineo and install its games, many of them native Linux builds | From the maintainer (2026-11-24), while lining up the Epic plan. itch.io has an official API with OAuth or an API key, and its games are DRM-free, so an installed game can be a normal environment, like GOG's. An upload is whatever the developer packed, so the plan decides how an archive becomes an install and which upload to pick when a game has several. Needs a plan. |
| Store library import: Amazon Games | **4** | L | Someone asking for it | Show an Amazon Games library in wineo, Prime Gaming's free games included, and install its games | From the maintainer (2026-11-24), while lining up the Epic plan. There is no official API; Heroic's `nile` shows the route: a device login, then manifests and chunked downloads, the same shape as Epic's with different formats. Most games are DRM-free Windows builds. Needs a plan, after Epic's. |

### Environments and data

Making, importing, copying, moving, and backing up environments.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Target from the only shortcut | **1** | S |  | Make an imported prefix or bottle ready to launch when it's clear what to launch | From plan 0078's acceptance (maintainer, 2026-12-22): importing CrossOver's Steam bottle with every option given set no target, though `wineo programs` lists `steam.exe` first, from its shortcut. The idea: when exactly one program in the prefix has a shortcut, set it as the target and say so. To settle when it's planned: whether `--dry-run` and the review show it first, how to turn it down, and whether installers run by `new --install-exe` get the same. Goes with the launch target menu. |
| Icons from the exe | **2** | M | 0073 | Read a desktop entry's icon straight out of the Windows exe, without Wine or a shortcut | Plan 0073 Q23. Today the exe's icon comes only through winemenubuilder and a Start Menu shortcut whose target is a Windows path, so store installs (exe saved as a Unix path) never get one: GOG relies on its icon art, Epic on a SteamGridDB key. Reading the PE's icon resources would cover store, native, and hand-made environments. |
| Move a prefix | **2** | M |  | Relocate an environment's prefix in one command | From removing Heroic (2026-10-12): Disco Elysium's prefix, adopted in place by GOG migration, still lived in Heroic's folder, and moving it took a manual `mv` plus `wineo set prefix=`. A command could check the environment is idle, rename on one filesystem or copy across, update the config, and refuse when snapshots or other environments depend on the old path. |
| Steam shortcuts | **2** | M |  | Add wineo targets to Steam as non-Steam games, for Big Picture and Steam Deck | Steam's `shortcuts.vdf` is binary and Steam must be closed while it's edited. |
| Import from Lutris/Bottles and Heroic store metadata | **2** | L | 0008 | Extends generic import and Heroic sideloaded-game import | 0008 covers manually added Heroic games only. Store integration and other launchers remain separate work. |
| Flush cloned art | **2** | S | 0078 | Clone syncs the art it copies before writing the new config, as it does the prefix | Found during plan 0078 step 2 (2026-12-13). `wineo clone` copies art through art's own `copy_tree` (`StagedArt::stage` and `publish` in `art.rs`) and writes the config without syncing it, on Linux and macOS alike, so a crash right after a clone could leave the new environment's art empty or truncated. Cosmetic and recoverable, since art can be fetched again. Backlogged by the maintainer. |
| Managed copying of portable application folders | **3** | L | 0007, 0008 | Optional organization for applications used in place today | 0008 copies prefixes but leaves external game folders where they are. Storage layout and removal semantics need a later plan. |
| Copy a portable environment back home | **3** | L | 0019 | Bring an environment made or changed in a portable folder back into the host library | Found in the review of plan 0054 (2026-10-17): `portable` copies only into a portable folder, and refuses a portable source (`portable.rs:102`, `610`), so there's no way back. A return copy needs conflict rules for a name that exists at home, and would carry the environment's `library.toml` entry (favorite, hidden, added) home with it. |
| Copy GOG game folders with snapshots, clones, and portable copies | **3** | L | 0049 | Take a GOG or Epic game's files along when its environment is snapshotted, cloned, or copied to a portable folder | Left out of plan 0049 (question 13). Today those copy the environment and prefix, and the GOG game folder stays where it is, shared by the copies and protected by its owner's folder state. Copying it needs a second folder state, its own owner, and rules for updates of the copy. Needs a plan. Epic has the same gap (plan 0073, Scope limits): a copy drops `epic_id` and shares the folder. |
| GOG games in portable roots | **3** | L | 0049 | Migrate and update GOG games inside a `WINEO_PORTABLE_DIR` folder | Left out of plan 0049 (question 17): GOG game folders and their state live in the host root, and `--portable` refuses migrating and updating. Logging in and listing already work there. Needs folder states that travel with the portable folder. Needs a plan. Epic games have the same limit (plan 0073): installing, updating, forgetting, and logging out refuse `--portable`. |
| Faster batch imports | **3** | M | 0068 | Write `library.toml` once per batch import, not once per game | Steam, Heroic, and ROM imports each parse and rewrite the whole `library.toml` for every game they import, so a batch slows as the library grows: 2000 ROMs take about 34 s, 4000 about 2 minutes (measured in plan 0068 step 3). Batching the write changes what an interrupted import leaves behind (games without their library entries until the next start), so all three importers should move together. |
| Long environment names | **3** | S |  | Make `rm` and other operations work for a name over 225 bytes | A name can be up to 250 bytes, since `NAME.toml` has to fit in 255, but the restore marker `snapshot-restore-NAME-restore.json` adds 30 around it, so most operations on a longer name fail with "File name too long". Found during plan 0076 (2026-12-02). |

### Emulators

Emulated games and their settings.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Per-game settings for more emulators | **3** | M | 0085 | The same for RPCS3, PPSSPP, and xemu | Left out of plan 0085 (maintainer, 2026-12-25). Each takes a config file for one run, but it looks like a whole config and not only the changes. Cemu, DuckStation, melonDS, and mGBA have no such option that was found, and Azahar is unchecked. |
| Per-game settings for PCSX2 | **4** | M | A stable PCSX2 with `-gamecfg`; 0085 | Give one PS2 game its own resolution or renderer, like Dolphin and RetroArch games | Left out of plan 0085 (maintainer, 2026-12-25) until a stable PCSX2 has `-gamecfg`, which is only in its 2.9 test builds. Its file replaces the game's own in PCSX2, with its memory cards and patches, so that needs an answer first. Details in the [sketch](sketches/emulated-games.md#settings-for-one-game). |

### macOS

What only a Mac needs. The Homebrew cask is under Installs and updates.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Process-table reads under fork bursts on macOS | **3** | S | 0078 | Keep stops and checks working while something forks hard | Found during plan 0078's kill fix (2026-12-17). The macOS process layer reads the whole table through `kern.proc.all` (`os/kinfo.rs`), and under a heavy fork burst (three members forking at once in a test amplifier on the maintainer's Mac) those reads failed in several tests at the same moment, likely when `read_retrying`'s four tries ran out on a growing table. wineo fails safe, so a stop or check reports it couldn't confirm ownership instead of acting, but a game that forks a lot could see that more often. Confirm the cause before changing it: more or adaptive retries, or a read sized with more headroom. Backlogged by the maintainer. |
| Say CrossOver is missing in guided import | **3** | S | 0078 | On a Mac with no usable CrossOver, guided `wineo import prefix` of a bottle says so instead of showing an empty runner menu | Found while fixing the same menu on Linux (2026-12-22), read from the code and not tried. Needs its own wording, since the problem is the missing app and not the bottle. |
| Snapshots on macOS | **3** | M | 0078 | Snapshot and restore bottles on a Mac, and make clones and portable copies fast | Left out of plan 0078 (Scope limits). APFS copies a file instantly with `clonefile`, where Linux uses reflinks. |
| Winetricks through CrossOver | **3** | M | 0078 | Install Windows components into a bottle | Left out of plan 0078 (Scope limits). |
| Graphics backend for CrossOver | **3** | M | 0078 | Pick D3DMetal, DXMT, or DXVK for a bottle in wineo's settings | Left out of plan 0078 (Q10). `CX_GRAPHICS_BACKEND` in `[env]` can work, but the bottle's own setting wins, so a typed setting has to write the bottle's `cxbottle.conf`. |
| Game launchers on macOS | **3** | M | 0078 | A small `.app` for a game, to open it from the Dock or Spotlight | Left out of plan 0078 (Q18). It's what a desktop entry does on Linux. |
| Emulated games on macOS | **3** | L | 0078 | Import ROMs and play them on a Mac | Left out of plan 0078, and backlogged by the maintainer (2026-12-21). Dolphin and RetroArch have Mac versions; RetroArch keeps its config and cores under `~/Library/Application Support/RetroArch`, not where wineo looks today. |
| GOG, Epic, Steam, and Heroic on macOS | **4** | L | Someone asking for it; 0078 | Bring store games into the library on a Mac | Left out of plan 0078 (Scope limits), each only if someone wants it. |
| Upstream Wine on macOS | **4** | L | Apple allowing it without turning off protections; 0078 | Run Windows programs on a Mac without CrossOver | Left out of plan 0078 (Scope limits). Wine has had an ARM64 macOS build since 11.23, but its loader needs an entitlement Apple restricts, so it runs only with system protections off or per-Mac signing. Waits until that changes. Wine and Proton runners and their downloads stay Linux-only until then. |

### Terminal

Help and output on the command line.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Help that knows the game | **2** | M | 0085 | `wineo set NAME --help` shows the settings that fit that game, like its emulator's option names | Asked for during plan 0085's acceptance (2026-12-26). `wineo set --help` is one text for every environment, so 1.15.0 only adds a general tip about `emulation.options` to it. Help that reads the named environment would show Dolphin's names for a Dolphin game and RetroArch's for a RetroArch game, and could do the same for Wine and Proton settings. Clap prints help before wineo reads any environment, so it needs its own handling. Backlogged by the maintainer. |
| Download progress in place | **2** | S |  | Redraw download progress on one line in a terminal instead of printing a new line about once a second | Asked for in 1.11.0 acceptance (2026-12-01) after `wineo import epic --game` printed ~60 `Downloading: N%` lines. `runners update` and the GOG installs print lines the same way. Piped or non-terminal output keeps the lines. |

### Installs and updates

Getting wineo and keeping it current.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Homebrew cask | **1** | S | 0080 | Install the Mac app and put `wineo` on the `PATH` with one `brew install` | Left out of plan 0080 (maintainer, 2026-12-23) until a release or two has gone out as a signed `.dmg`. 1.15.0 and 1.15.1 both have, so it can start. A cask can link the command inside the app, and `brew upgrade` would update both. |
| wineo updates itself | **2** | L | 0080, 0081 | Downloads outside a package manager never hear about a new version | Asked for by the maintainer (2026-12-27), to go with the one-line install script (plan 0099, a draft). In every build, and off for a copy a package manager updates. On for the `.dmg`, `.deb`, and `.rpm` from the Release, and it offers the update instead of just installing it. The install script could also install into `~/.local`, as Claude Code's does, and that copy could update with no `sudo` (maintainer, 2026-12-27). Left to simmer before it's planned. To settle: how a copy knows where it came from (the repositories build their own packages, so those can be marked at build time, but a Homebrew cask would install the same `.dmg`), the password a `.deb` or `.rpm` needs, how a download is trusted when nothing on Linux is signed, and what the terminal does. |
| Publish to the AUR | **4** | S | AUR registration reopening; 0059 | Install on Arch with an AUR helper instead of building from the repo | Left out of 0059: AUR registration has been closed to new accounts since 2026-10-30, with no reopening date. The maintainer checks once a week. The recipes are ready, `wineo` and `wineo-bin` in `packaging/aur` and `wineo-git` as the root `PKGBUILD`, and the publish script already covers them. |

### Tests

Making the test suite catch more and fail less by accident.

| Feature | Priority | Size | Depends on | Why | Notes |
|---|---:|:---:|---|---|---|
| Fake Steam with the 64-bit client layout | **1** | M |  | Test a cold Steam launch end to end the way Steam runs it now | Steam broke wineo twice in November 2026: 1.5.2 (client and reapers moved to `steamrt64/`) and 1.6.1 (pressure-vessel: a bootstrap that verifies and restarts itself, the client in a container, and games started through `srt-launcher-service` and `steam-runtime-supervisor`). Core covers both with fake process tables, and the CLI's fake Steam (`crates/wineo-cli/tests/common/steam.rs`) now writes `steam.pid` and holds `steam.pipe`, but it still builds only `ubuntu12_32` with the reaper as the client's child. Steam broke cold starts again in December 2026: its client now starts in two stages (1.15.1). The fake can start that way since, but only the two stages are real, not the container or the reaper. A variant with the real chain plus one cold-start launch-and-stop test would cover the paths that broke. |
| Tests that flake under heavy load | **1** | M |  | Make the tests that failed only under a shared machine's load pass reliably | Seen during plan 0073's stress runs, not reproduced alone: `supervisor::tests::signal_only_requests_to_close_go_through_the_same_gate`, `epic::own_copy::tests::older_copies_go_only_when_nothing_runs_from_them` (likely a lock held by a child forked from another test thread), two `gog::update::apply::tests::windows` tests, and `prompt::tests::a_signal_while_a_secret_is_read_restores_echo` (once in a full gate, 2026-12-01; passed 5 of 5 alone). Seen on a Mac with a busy disk on 2026-12-27, and reproduced there except for the last: `log::tests::the_cap_clears_during_a_run_and_once_more_at_the_end` (it needs 2 MB of small writes to take under a second), `gui_cancel_interrupts_a_real_before_hook`, and `trash::tests::canceling_removal_during_the_wine_wait_leaves_everything_untouched`. Reproduce each under load before calling it fixed. |

### Only if you really want to

Below "maybe". Nothing here is planned, and nobody should propose building it;
it's kept so the idea and the maintainer's answer aren't lost.

| Feature | Category | Depends on | Why | Notes |
|---|---|---|---|---|
| Latin | UX | 0075, core structured errors | A language nobody uses day to day, so a silly one that's also real | From the maintainer (2026-12-26), while accepting Engwish: "Latin could technically be a silly language since no one really uses it but i'm good." Nobody here could check it. Engwish is the last silly language: Pig Latin was raised and turned down in the same breath ("i never liked that one, so probably not"), and Wingdings and Ancient Egyptian were jokes. |

## 1.0

Wineo 1.0.0 shipped on 2026-10-29, once the nine criteria the maintainer
approved on 2026-10-06 were met: a written public contract
([Stability](stability.md)), exit codes and `--json` schemas documented for
every command, configs from earlier releases tested to keep loading, a
deprecation path for renames, reliable lifecycle tests, an audit for
data-loss bugs, the last big shape change settled, and a stretch of daily
use with no manual fixes on upgrade. The details are in git history.
