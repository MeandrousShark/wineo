# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Clone environment
flow-clone-review = Review
flow-clone-clone = Clone
flow-clone-discard-title = Discard this clone?
flow-clone-discard-note = Your clone name and destination will be lost.
flow-clone-picker-title = Choose a prefix destination
flow-clone-source = Source: { $source }
flow-clone-name-label = New environment name
flow-clone-name-placeholder = Name
flow-clone-destination-label = Optional prefix destination
flow-clone-destination-placeholder = Default: configured prefix root/name
flow-clone-name-needed = Choose a name for the clone.
flow-clone-preparing = Preparing review...
flow-clone-waiting = Waiting for the source to become idle...
flow-clone-cloning = Cloning environment...
flow-clone-copied =
    { $count ->
        [one] Copied { $count } file...
       *[other] Copied { $count } files...
    }
flow-clone-canceled-waiting = clone canceled while waiting for the source to become idle
flow-clone-cloned = Cloned { $source } as { $name }.
flow-clone-review-heading = Clone { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-copy-to = Copy to: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (none)
flow-clone-external-files = External game files stay in place. Keep the source and external launchers idle during the copy.
flow-clone-native-files = Native clones copy the registration and art, and share the same game files.
flow-clone-art-copied = Artwork will be copied.
flow-clone-art-none = No artwork is registered.
flow-clone-resets = Playtime starts at zero. Desktop entries are disabled and the Heroic id is cleared.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = External target stays in place: { $target }
flow-clone-literal-path = Literal source path needs review: { $path }
flow-clone-hide-dependencies =
    { $count ->
        [one] Hide { $count } external dependency
       *[other] Hide { $count } external dependencies
    }
flow-clone-show-dependencies =
    { $count ->
        [one] Show { $count } external dependency
       *[other] Show all { $count } external dependencies
    }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Select all
flow-import-grid-select-none = Select none
flow-import-grid-import =
    { $count ->
        [one] Import { $count } game
       *[other] Import { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Preparing art... { $done } of { $total }

## The artwork draft the Add flows share. $kind is the kind of art (icon, grid, hero, or logo), $error what went wrong, $game a SteamGridDB game's name, $title the title searched for, $name an environment, $button the flow's last button, $warning a warning from the config, and $entry what the desktop entry said.

flow-artwork-title = Artwork
flow-artwork-intro = Click a tile to choose an image. All four are optional.
flow-artwork-tile-hero = Hero
flow-artwork-tile-logo = Logo
flow-artwork-tile-icon = Icon
flow-artwork-tile-grid = Poster
flow-artwork-hint-hero = Wide background
flow-artwork-hint-logo = Title graphic
flow-artwork-hint-icon = Small square
flow-artwork-hint-grid = Cover art
flow-artwork-choose-image = Choose image
flow-artwork-remove = Remove
flow-artwork-select = Select { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
flow-artwork-show-paths = Enter a file path instead
flow-artwork-hide-paths = Hide file paths
flow-artwork-path-placeholder = Image file path
flow-artwork-absolute-path = Enter an absolute file path
flow-artwork-fetch-missing = Fetch missing artwork from SteamGridDB
flow-artwork-fetch-top-match = Fetch art using the top SteamGridDB match
flow-artwork-fetch-off = Art to fetch is off in Settings.
flow-artwork-no-key = Add a SteamGridDB key in Settings to fetch art, or choose it after { $button }.
flow-artwork-needs-key = SteamGridDB fetching needs a configured key. Local artwork is always available.
flow-artwork-game-title = Game title
flow-artwork-search = Search
flow-artwork-searching = Searching...
flow-artwork-no-matches = No matches found
flow-artwork-choose-match = Search SteamGridDB and choose a match, or turn fetching off
flow-artwork-checking = Checking { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork...
flow-artwork-checking-image = Checking image...
flow-artwork-fetching = Fetching artwork...
flow-artwork-fetching-kind = Fetching...
flow-artwork-from-steamgriddb = From SteamGridDB
flow-artwork-none-found = No { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork found
flow-artwork-none-found-for = No { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork found for { $game }
flow-artwork-no-match = No artwork match for { $title }
flow-artwork-kind-error = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-kind-label = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }
flow-artwork-could-not-store = Could not store { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-could-not-fetch = Could not fetch { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-fetch-failed = Art fetching failed: { $error }
flow-artwork-warning = Warning: { $warning }
flow-artwork-too-big = Artwork exceeds { $size }
flow-artwork-unsupported = Unsupported image format for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }
flow-artwork-bad-size = Invalid image dimensions

## Why art or a target wasn't stored. The first three are what wasn't done, and follow what's said about the environment.

flow-artwork-not-stored = Artwork wasn't stored.
flow-artwork-not-removed = Artwork wasn't removed.
flow-artwork-target-not-added = The target wasn't added.
flow-artwork-replaced = `{ $name }` was replaced. { $outcome }
flow-artwork-changed = `{ $name }` changed. { $outcome }
flow-artwork-entries-unreadable = library.toml can't be read. The desktop entries for `{ $name }` weren't updated.
flow-artwork-note = Artwork: { $error }
flow-artwork-with-entry = { $error }; desktop entry: { $entry }

## Importing a prefix. $name is an environment's name, $path a folder or file, $kind the word Game or Software, $selection the runner as picked, $layout and $arch how the prefix is laid out, and $count a number of files or dependencies.

flow-prefix-title = Import prefix
flow-prefix-review = Review
flow-prefix-import = Import
flow-prefix-use-retained = Use retained copy in place
flow-prefix-set-up-targets = Set up targets
flow-prefix-source-label = Source folder
flow-prefix-source-placeholder = Path to Wine prefix or Proton compatdata
flow-prefix-picker-source = Choose a prefix folder
flow-prefix-picker-destination = Choose a copy destination
flow-prefix-kind-label = Game or software
flow-prefix-game = Game
flow-prefix-game-selected = Game (selected)
flow-prefix-software = Software
flow-prefix-software-selected = Software (selected)
flow-prefix-runner-label = Compatible runner
flow-prefix-runner-placeholder = Choose a runner
flow-prefix-in-place = Use in place
flow-prefix-in-place-selected = Use in place (selected)
flow-prefix-copy = Copy
flow-prefix-copy-default = Copy (default)
flow-prefix-in-place-warning = Later launches will modify the original prefix.
flow-prefix-destination-label = Copy destination
flow-prefix-destination-placeholder = Default: configured prefix root/name
flow-prefix-preparing = Preparing review...
flow-prefix-review-heading = Import { $name }
flow-prefix-kind-line = Game or software: { $kind }
flow-prefix-source-line = Source: { $path }
flow-prefix-use-in-place-line = Use in place: { $path }
flow-prefix-copy-to = Copy to: { $path }
flow-prefix-runner-line = Runner: { $selection } -> { $name }
flow-prefix-layout-line = Layout: { $layout }, { $arch }
flow-prefix-idle-warning = The source game and external launcher must stay idle during import. External game files and saves stay where they are.
flow-prefix-arch-missing = Architecture was not detected. Choose one:
flow-prefix-arch-placeholder = Choose architecture
flow-prefix-no-arch = The prefix has no architecture marker. Choose win64 or win32 and review again.
flow-prefix-hide-dependencies =
    { $count ->
        [one] Hide { $count } external dependency
       *[other] Hide { $count } external dependencies
    }
flow-prefix-show-dependencies =
    { $count ->
        [one] Show { $count } external dependency
       *[other] Show all { $count } external dependencies
    }
flow-prefix-retained-note = A complete copy was retained. Review it with Use in place to register that folder.
flow-prefix-fields-needed = Choose a source, name, and runner before reviewing.
flow-prefix-arch-needed = Choose the prefix architecture before importing.
flow-prefix-inspecting = Inspecting the prefix...
flow-prefix-importing = Importing prefix...
flow-prefix-copied =
    { $count ->
        [one] Copied { $count } file...
       *[other] Copied { $count } files...
    }
flow-prefix-refreshing = Refreshing desktop entries...
flow-prefix-fetching = Fetching artwork...
flow-prefix-skipping = Skipping artwork...
flow-prefix-art-skipped = Artwork skipped
flow-prefix-imported = Imported { $name }.
flow-prefix-imported-unnamed = Imported environment.
flow-prefix-targets-note = Scan installed programs and choose game targets now, or add them later in Settings.
flow-prefix-unnamed = Environment
flow-prefix-fetch-failed = { $name } was imported, but fetching its artwork failed.
flow-prefix-entry-failed = { $name } was imported, but its desktop entry could not be refreshed.
flow-prefix-discard-title = Discard this import?
flow-prefix-discard-body = Your prefix and name will be lost.

## Adding emulated games. $name is a game's environment, $title its title, $path a file or folder, $folder a folder, $source the emulator's name, $emulator an emulator as the page names it, $core a RetroArch core, $exe a program, $system a system's name, $tags a list of tags, $reason why something failed, and $done, $total, $count, and $position how many.

flow-emulated-title = Add emulated games
flow-emulated-title-other = Emulator from a file
flow-emulated-title-custom = Custom emulator
flow-emulated-title-folder = Folder or file of games
flow-emulated-title-core = Choose a RetroArch core
flow-emulated-title-system = Choose a system
flow-emulated-title-games = Choose games
flow-emulated-title-review = Review import
flow-emulated-title-working = Importing games
flow-emulated-title-finished = Import finished
flow-emulated-next = Next
flow-emulated-import = Import
flow-emulated-looking-emulators = Looking for emulators...
flow-emulated-looking-cores = Looking for RetroArch cores...
flow-emulated-looking-games = Looking for games...
flow-emulated-checking = Checking games...
flow-emulated-importing = Importing games...
flow-import-force-requested = Force stop requested...
flow-emulated-none-found = wineo found no emulators on this computer.
flow-emulated-other = Other...
flow-emulated-other-detail = An emulator wineo knows, run from a file like an AppImage
flow-emulated-custom = Custom
flow-emulated-custom-detail = Any emulator, with the arguments and file types you give
flow-emulated-which = Which emulator is it?
flow-emulated-which-placeholder = Choose an emulator
flow-emulated-which-needed = Choose which emulator it is.
flow-emulated-emulator-file = Emulator file
flow-emulated-command = Command
flow-emulated-arguments = Arguments
flow-emulated-arguments-note = {"{rom}"} stands for the game. Quote an argument that has spaces.
flow-emulated-file-types = File types
flow-emulated-system-optional = System (optional)
flow-emulated-system-note = Each game is tagged with the system.
flow-emulated-folder-or-file = Folder or file
flow-emulated-browse-folder = Browse folder...
flow-emulated-browse-file = Browse file...
flow-emulated-picker-emulator-file = Emulator file
flow-emulated-picker-emulator-program = Emulator program
flow-emulated-picker-folder = Folder of games
flow-emulated-picker-game-file = Game file
flow-emulated-cores-note = These cores play the files in the folder.
flow-emulated-no-system = No system
flow-emulated-which-system = Some games could be { $systems }. Which are they?
flow-emulated-either = { $first } or { $second }
flow-emulated-either-many = { $rest }, or { $last }
flow-emulated-skipped = Couldn't read { $path }, skipped.
flow-emulated-no-games = No games found in { $folder }.
flow-import-already-imported-tile = Already imported as { $name }
flow-emulated-fullscreen = Start in fullscreen
flow-import-art-disabled = Automatic artwork is disabled in Global Settings
flow-emulated-needs-key = SteamGridDB needs a configured key. Art can be chosen after import.
flow-import-games = Games
flow-emulated-plan = { $name }: { $title }
flow-emulated-plan-system = { $name }: { $title } - { $system }
flow-import-source = Source: { $source }
flow-import-tags = Tags: { $tags }
flow-emulated-emulator = Emulator: { $emulator }
flow-emulated-fullscreen-on = Fullscreen: on
flow-emulated-fullscreen-off = Fullscreen: off
flow-import-desktop-off = Desktop: off
flow-emulated-art-top-match = Art: SteamGridDB, top match
flow-emulated-art-none = Art: none
flow-import-already-imported = Already imported as { $name }.
flow-import-failed = Failed { $what }: { $reason }
flow-import-none-ready = No games are ready to import.
flow-import-canceled = Completed imports remain after canceling.
flow-emulated-with-core = { $emulator }, core { $core }
flow-emulated-custom-emulator = Custom ({ $exe })
flow-emulated-flatpak = { $emulator } (Flatpak)
flow-emulated-core-in-folder = { $core } in { $folder }
flow-emulated-portable-refusal = Emulated games can't be imported into a portable folder.
flow-emulated-file-needed = Enter the emulator's file.
flow-emulated-file-types-needed = Give at least one file type for the emulator's games.
flow-emulated-folder-needed = Enter a folder or file of games.
flow-emulated-missing = { $path } doesn't exist.
flow-emulated-no-cores = No RetroArch cores were found.
flow-emulated-no-matching-core = No installed RetroArch core plays the files in { $folder }.
flow-import-importing-one-of = ({ $position } of { $count }) Importing { $title }...
flow-import-importing-one = Importing { $title }...
flow-emulated-note = { $name }: { $note }
flow-import-art-canceled = Artwork canceled
flow-import-report-imported =
    { $total ->
        [one] Imported { $done } of { $total } game.
       *[other] Imported { $done } of { $total } games.
    }
flow-import-report-already = { $count } already imported: { $names }
flow-import-report-failed = { $count } failed: { $names }

## Importing from Steam. $id is a Steam app id, $name an environment, $title a game, $size a size or the words for not installed, $reason why something couldn't be read, and $source and $tags what the import records.

flow-steam-title-games = Choose Steam games
flow-steam-title-details = Import details
flow-steam-title-review = Review Steam import
flow-steam-title-working = Importing from Steam
flow-steam-title-finished = Steam import finished
flow-steam-review = Review
flow-steam-import = Import
flow-steam-refresh = Refresh
flow-steam-reading = Reading Steam games...
flow-steam-checking = Checking Steam games...
flow-steam-importing = Importing from Steam...
flow-steam-getting-owned = Getting owned games...
flow-steam-no-key = Add a Steam Web API key to see uninstalled games.
flow-steam-open-settings = Open Settings
flow-steam-none-ready = No Steam games are ready to import.
flow-steam-size = Size: { $size }
flow-steam-not-installed = Not installed
flow-steam-plan = { $name }: { $title } ({ $id }) - { $size }
flow-steam-art-cache = Art: Steam cache
flow-steam-import-name = Steam import
flow-steam-portable-refusal = Steam games can't be imported into a portable folder.
flow-steam-unreadable = Steam app { $id }: { $reason }
flow-steam-note-updating = Updating in Steam
flow-steam-note-installing = Installing in Steam
flow-steam-note-queued = Install queued
flow-steam-note-uninstalling = Uninstalling

## Importing from Heroic. $title is a game, $name an environment, $path a file or folder, $origin how a Heroic config was found, $raw Heroic's launch arguments as written, $arguments launch arguments, $reason why something can't be done, $error what went wrong, $count and $ready and $already game counts, $copied, $total, and $shown file counts, and $state, $gamemode, and $mangohud the words On, Off, or Use global default.

flow-heroic-title-sources = Import from Heroic
flow-heroic-title-games = Choose Heroic games
flow-heroic-title-details = Import details
flow-heroic-title-review = Review Heroic import
flow-heroic-title-working = Importing from Heroic
flow-heroic-title-finished = Heroic import finished
flow-heroic-no-config = No Heroic configuration was found automatically. Choose its config folder.
flow-heroic-origin-native = Native
flow-heroic-origin-flatpak = Flatpak
flow-heroic-origin-folder = Folder
flow-heroic-source = { $origin }: { $path }
flow-heroic-browse-config = Browse for Heroic config folder...
flow-heroic-config-path = Config folder path
flow-heroic-open-folder = Open folder
flow-heroic-config-needed = Enter a Heroic config folder
flow-heroic-picker-config = Heroic configuration folder
flow-heroic-picker-executable = Game executable
flow-heroic-picker-working-directory = Working directory
flow-heroic-batch-runner-note = Windows games use the selected runner. Native games need no runner.
flow-heroic-windows-runner = Windows runner
flow-heroic-runner = Runner
flow-heroic-download-ge = Download latest GE-Proton
flow-heroic-adopt-batch = Use Heroic prefixes in place (otherwise copy)
flow-heroic-adopt-single = Use Heroic prefix in place (otherwise copy)
flow-heroic-desktop-batch = Create desktop entries
flow-heroic-batch-needs-key = SteamGridDB needs a configured key. Manual artwork is available in single-game import.
flow-heroic-name-exists = An environment with this name already exists.
flow-heroic-open-its-settings = Open its settings
flow-heroic-executable = Executable
flow-heroic-browse-executable = Browse executable...
flow-heroic-arguments = Arguments
flow-heroic-arguments-unparsed = Heroic arguments need correction: { $raw }
flow-heroic-one-argument = One argument
flow-heroic-no-arguments = No arguments
flow-heroic-working-directory = Working directory
flow-heroic-browse-working-directory = Browse working directory...
flow-heroic-has-runner = Heroic has runner { $name } at { $path }
flow-heroic-copy-runner = Copy Heroic runner
flow-heroic-choose-proton = Choose a compatible Proton runner
flow-heroic-choose-wine = Choose a compatible Wine runner
flow-heroic-copy-blocked = Heroic runner cannot be copied: { $reason }
flow-heroic-next-review = Next: Review
flow-heroic-import = Import
flow-heroic-discard-title = Discard this Heroic import draft?
flow-heroic-download-build = Download { $name } build
flow-heroic-download-for-games =
    { $count ->
        [one] Download { $name } for { $count } game
       *[other] Download { $name } for { $count } games
    }

## The review. Lines name a setting and its value, like "Executable: path".

flow-heroic-review-runner = Runner: { $runner }
flow-heroic-review-executable = Executable: { $path }
flow-heroic-review-native-executable = Native executable: { $path }
flow-heroic-review-arguments = Arguments: { $arguments }
flow-heroic-review-cwd = Working directory: { $path }
flow-heroic-review-desktop-yes = Desktop entry: yes
flow-heroic-review-desktop-no = Desktop entry: no
flow-heroic-review-prefix = Prefix: { $from } -> { $to }
flow-heroic-review-in-place = Use in place
flow-heroic-review-copy-prefix = Copy prefix
flow-heroic-review-toggles = GameMode: { $gamemode }, MangoHud: { $mangohud }
flow-heroic-review-wayland = Wine Wayland: { $state }
flow-heroic-review-gamescope = Gamescope: { $state }
flow-heroic-gamescope-on = On { $arguments }
flow-heroic-review-environment = Environment: { $entry }
flow-heroic-on = On
flow-heroic-off = Off
flow-heroic-global-default = Use global default
flow-heroic-hook-before = Before hook: { $path }
flow-heroic-hook-after = After hook: { $path }
flow-heroic-runs-scripts = runs launch scripts
flow-heroic-anti-cheat = Heroic-managed anti-cheat runtime is not imported
flow-heroic-shares-prefix = Shares prefix with: { $titles }
flow-heroic-batch-summary = { $ready } ready, { $already } already imported
flow-heroic-batch-already = Already imported: { $name }
flow-heroic-batch-ready = Ready: { $title } -> { $name } ({ $how })
flow-heroic-how-native = native
flow-heroic-how-in-place = use in place
flow-heroic-how-copy = copy
flow-heroic-batch-waiting = Waiting: { $title } - { $reason }
flow-heroic-batch-skipped = Skipped { $title }: { $reason }
flow-heroic-skip-arguments = Heroic's launch arguments couldn't be parsed
flow-heroic-skip-proton = needs a Proton runner
flow-heroic-skip-wine = needs a Wine runner
flow-heroic-skip-taken = the name { $name } is taken

## Launch settings.

flow-heroic-launch-settings = Launch settings
flow-heroic-environment-variables = Environment variables (KEY=VALUE)
flow-heroic-clear-environment = Clear environment variables
flow-heroic-hdr = HDR (requires Wine Wayland)
flow-heroic-scope-game-width = Game width
flow-heroic-scope-game-height = Game height
flow-heroic-scope-output-width = Output width
flow-heroic-scope-output-height = Output height
flow-heroic-scope-fps = FPS limit
flow-heroic-scope-fps-unfocused = Unfocused FPS limit
flow-heroic-gamescope-invalid = Invalid gamescope { $field }
flow-heroic-filter = Filter
flow-heroic-scaler = Scaler
flow-heroic-window = Window
flow-heroic-default = Default
flow-heroic-grab-cursor = Grab cursor
flow-heroic-extra-arguments = Extra gamescope arguments

## Errors and progress. $problem is why a name is refused.

flow-heroic-runner-needed-windows = Choose or download a runner for Windows games
flow-heroic-runner-needed = Choose or download a runner
flow-heroic-game-needed = Choose a Heroic game
flow-heroic-name-needed = Enter an environment name
flow-heroic-name-invalid = Invalid environment name: { $problem }
flow-heroic-name-taken = { $name } already exists
flow-heroic-typed-argument = Add the typed argument before reviewing
flow-heroic-typed-environment = Add the typed environment variable before reviewing
flow-heroic-typed-gamescope = Add the typed gamescope argument before reviewing
flow-heroic-arguments-unparsed-error = Heroic launcher arguments could not be parsed. Confirm corrected argument chips or choose No arguments.
flow-heroic-finding = Finding Heroic configuration...
flow-heroic-reading = Reading Heroic games...
flow-heroic-inspecting = Inspecting { $title }...
flow-heroic-checking-runners = Checking installed runners...
flow-heroic-checking-choices = Checking import choices...
flow-heroic-importing = Importing...
flow-heroic-finalizing = Finalizing desktop entries...
flow-heroic-finished = Import finished
flow-heroic-art-issue = Imported with an artwork issue
flow-heroic-adding-art = Imported { $title }. Adding artwork...
flow-heroic-installed = Installed { $name }. It stays installed if this import is canceled.
flow-heroic-settings-changed-plan = Heroic settings changed. Review the refreshed plan before importing.
flow-heroic-settings-changed-games = Heroic settings changed. Review the remaining games again.
flow-heroic-batch-canceled = Batch import canceled. Completed imports remain.
flow-heroic-batch-finished = Batch import finished
flow-heroic-art-registered = { $error } The environment is registered. Retry or skip artwork.
flow-heroic-art-failed = Artwork failed: { $error }. The environment is registered. Retry or skip artwork.
flow-heroic-desktop-entry = Desktop entry: { $error }
flow-heroic-poster-failed = Heroic poster: { $error }
flow-heroic-from-heroic = From Heroic
flow-heroic-backfill = Heroic ID backfill: { $error }
flow-heroic-import-canceled = Import canceled
flow-heroic-imported = Imported { $name }
flow-heroic-imported-notes = Imported { $name } (with notes)
flow-heroic-importing-phase = Importing { $title }: { $phase }
flow-heroic-importing-phase-of = ({ $position } of { $count }) Importing { $title }: { $phase }
flow-heroic-phase-art = adding artwork
flow-heroic-phase-entries = finalizing desktop entries
flow-heroic-phase-copying = copying prefix ({ $counts })
flow-heroic-phase-checking =
    { $count ->
        [one] checking prefix ({ $shown } file)
       *[other] checking prefix ({ $shown } files)
    }
flow-heroic-phase-finishing = finishing
flow-heroic-files-of =
    { $total ->
        [one] { $copied } of { $shown } file
       *[other] { $copied } of { $shown } files
    }
flow-heroic-playtime-unreadable = Heroic playtime could not be read: { $reason }
flow-heroic-playtime-not-recorded = Heroic playtime could not be recorded: { $reason }
flow-heroic-copying-runner = Copying Heroic runner { $name }...
flow-heroic-downloading = Downloading { $provider }...
flow-heroic-runner-copying = Copying { $name } ({ $counts })
flow-heroic-runner-checking =
    { $count ->
        [one] Checking { $name } ({ $shown } file)
       *[other] Checking { $name } ({ $shown } files)
    }
flow-heroic-runner-finishing = Finishing copy of { $name }
