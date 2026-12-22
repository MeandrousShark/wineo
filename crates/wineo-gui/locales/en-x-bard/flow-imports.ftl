# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Make an environment's twin
flow-clone-review = Peruse
flow-clone-clone = Make its twin
flow-clone-discard-title = Cast away this clone?
flow-clone-discard-note = The clone's name and destination shall be lost.
flow-clone-picker-title = Choose where the prefix shall go
flow-clone-source = Source: { $source }
flow-clone-name-label = Name of the new environment
flow-clone-name-placeholder = Name
flow-clone-destination-label = Prefix destination, if thou wouldst
flow-clone-name-needed = Thou must choose a name for the twin.
flow-clone-waiting = Waiting for the source to grow idle...
flow-clone-cloning = Making an environment's twin...
flow-clone-canceled-waiting = twin forborne whilst waiting for the source to grow idle
flow-clone-cloned = Made a twin of { $source } as { $name }.
flow-clone-review-heading = Make a twin of { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (nought)
flow-clone-external-files = External game files shall stay in place. Keep thou the source and external launchers idle during the copy.
flow-clone-native-files = Native twins copy the registration and the art, and share the same game files.
flow-clone-art-copied = Artwork shall be copied.
flow-clone-art-none = No artwork hath been registered.
flow-clone-resets = Playtime startheth at zero. Desktop entries are disabled, and the Heroic id is cleared.
flow-clone-changed = Altered: { $change }
flow-clone-external-target = External target shall stay in place: { $target }
flow-clone-literal-path = The literal source path must be perused: { $path }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Elect all
flow-import-grid-select-none = Elect nought
flow-import-grid-import =
    { $count ->
        [one] Welcome in { $count } game
       *[other] Welcome in { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Readying art... { $done } of { $total }

## The artwork draft the Add flows share. $kind is the kind of art (icon, grid, hero, or logo), $error what went wrong, $game a SteamGridDB game's name, $title the title searched for, $name an environment, $button the flow's last button, $warning a warning from the config, and $entry what the desktop entry said.

flow-artwork-title = Artwork
flow-artwork-intro = Click a tile to choose an image. All four may be passed by.
flow-artwork-tile-hero = Hero
flow-artwork-tile-logo = Logo
flow-artwork-tile-icon = Icon
flow-artwork-tile-grid = Poster
flow-artwork-hint-hero = A broad backdrop
flow-artwork-hint-logo = The title's picture
flow-artwork-hint-icon = A little square
flow-artwork-hint-grid = Art for the cover
flow-artwork-choose-image = Elect image
flow-artwork-remove = Banish
flow-artwork-select = Elect { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
flow-artwork-show-paths = Instead, enter a file path
flow-artwork-hide-paths = Cloak file paths
flow-artwork-path-placeholder = Path to the image file
flow-artwork-absolute-path = Thou must enter an absolute file path
flow-artwork-fetch-missing = Fetch such artwork as is missing from SteamGridDB
flow-artwork-fetch-top-match = Fetch art by the foremost SteamGridDB match
flow-artwork-fetch-off = Art to fetch is set nay in thy settings.
flow-artwork-no-key = Thou must add a SteamGridDB key in thy settings to fetch art, or choose it after { $button }.
flow-artwork-needs-key = SteamGridDB fetching needeth a configured key. Local artwork is ever at hand.
flow-artwork-game-title = Title of the game
flow-artwork-search = Seek
flow-artwork-searching = Seeking...
flow-artwork-no-matches = No match hath been found
flow-artwork-choose-match = Seek SteamGridDB and choose a match, or cease fetching
flow-artwork-checking = Looking over { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork...
flow-artwork-checking-image = Looking over the image...
flow-artwork-fetching-kind = Fetching it...
flow-artwork-from-steamgriddb = Taken from SteamGridDB
flow-artwork-none-found = No { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork hath been found
flow-artwork-none-found-for = No { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork hath been found for { $game }
flow-artwork-no-match = No artwork doth match { $title }.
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
flow-artwork-could-not-store = Could not inscribe { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-could-not-fetch = Could not procure { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-fetch-failed = Art fetching hath failed: { $error }
flow-artwork-warning = Beware: { $warning }
flow-artwork-too-big = Artwork exceedeth { $size }
flow-artwork-unsupported = An image format doth not suit { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }
flow-artwork-bad-size = Unfit image dimensions

## Why art or a target wasn't stored. The first three are what wasn't done, and follow what's said about the environment.

flow-artwork-not-stored = Artwork was not inscribed.
flow-artwork-not-removed = Artwork was not banished.
flow-artwork-target-not-added = The target hath not been added.
flow-artwork-replaced = `{ $name }` hath been exchanged. { $outcome }
flow-artwork-changed = `{ $name }` hath changed. { $outcome }
flow-artwork-entries-unreadable = library.toml cannot be read. The desktop entries for `{ $name }` were not mended.
flow-artwork-note = Note on artwork: { $error }
flow-artwork-with-entry = { $error }; the desktop entry saith: { $entry }

## Importing a prefix. $name is an environment's name, $path a folder or file, $kind the word Game or Software, $selection the runner as picked, $layout and $arch how the prefix is laid out, and $count a number of files or dependencies.

flow-prefix-title = Welcome in prefix
flow-prefix-review = Peruse
flow-prefix-import = Welcome in
flow-prefix-use-retained = Use the kept copy in place
flow-prefix-set-up-targets = Ready the targets
flow-prefix-source-label = Source folder
flow-prefix-source-placeholder = Path unto the Wine prefix or Proton compatdata
flow-prefix-picker-source = Choose the folder of the prefix
flow-prefix-picker-destination = Choose the destination of the copy
flow-prefix-kind-label = Game or software
flow-prefix-game = Game
flow-prefix-game-selected = Game (elected)
flow-prefix-software = Software
flow-prefix-software-selected = Software (elected)
flow-prefix-runner-label = Compatible runner
flow-prefix-runner-placeholder = Elect a runner
flow-prefix-in-place = Use it in its place
flow-prefix-in-place-selected = Use it in its place (elected)
flow-prefix-copy = Copy it out
flow-prefix-copy-default = Copy it out (customary)
flow-prefix-in-place-warning = Later launches shall alter the original prefix.
flow-prefix-destination-label = Destination of the copy
flow-prefix-review-heading = Welcome in { $name }
flow-prefix-kind-line = Game or software: { $kind }
flow-prefix-source-line = Source: { $path }
flow-prefix-use-in-place-line = Use it in its place: { $path }
flow-prefix-runner-line = Runner: { $selection } -> { $name }
flow-prefix-layout-line = Layout: { $layout }, { $arch }
flow-prefix-idle-warning = The source game and external launcher must stay idle during the import. External game files and saves shall stay where they dwell.
flow-prefix-arch-missing = Architecture could not be discerned. Choose one:
flow-prefix-arch-placeholder = Elect an architecture
flow-prefix-no-arch = The prefix hath no architecture marker. Choose win64 or win32 and peruse once more.
flow-prefix-retained-note = A complete copy was kept. Peruse it with Use it in its place to register that folder.
flow-prefix-fields-needed = Choose a source, name, and runner ere thou perusest.
flow-prefix-arch-needed = Choose the prefix architecture ere thou welcomest it in.
flow-prefix-inspecting = Looking into the prefix...
flow-prefix-importing = Welcoming in prefix...
flow-prefix-refreshing = Freshening desktop entries...
flow-prefix-imported = Welcomed in { $name }.
flow-prefix-imported-unnamed = Welcomed in an environment.
flow-prefix-targets-note = Seek out installed programs and choose game targets now, or add them later in thy settings.
flow-prefix-unnamed = Nameless environment
flow-prefix-fetch-failed = { $name } was welcomed in, but fetching its artwork hath failed.
flow-prefix-entry-failed = { $name } was welcomed in, but its desktop entry could not be freshened.
flow-prefix-discard-title = Cast away this import?
flow-prefix-discard-body = Thy prefix and name shall be lost.

## Adding emulated games. $name is a game's environment, $title its title, $path a file or folder, $folder a folder, $source the emulator's name, $emulator an emulator as the page names it, $core a RetroArch core, $exe a program, $system a system's name, $tags a list of tags, $reason why something failed, and $done, $total, $count, and $position how many.

flow-emulated-title = Add games of emulation
flow-emulated-title-other = Emulator drawn from a file
flow-emulated-title-custom = Custom emulator
flow-emulated-title-folder = A folder or file that holdeth games
flow-emulated-title-core = Elect a RetroArch core
flow-emulated-title-system = Elect a system
flow-emulated-title-games = Elect games
flow-emulated-title-review = Peruse the import
flow-emulated-title-working = Welcoming in games
flow-emulated-title-finished = Welcome in hath ended
flow-emulated-next = Proceed
flow-emulated-import = Welcome in
flow-emulated-looking-emulators = Seeking emulators...
flow-emulated-looking-cores = Seeking RetroArch cores...
flow-emulated-looking-games = Seeking games...
flow-emulated-checking = Looking over games...
flow-emulated-importing = Welcoming in games...
flow-emulated-none-found = No emulators did wineo find on this computer.
flow-emulated-other = Other...
flow-emulated-other-detail = An emulator that wineo knoweth, run from a file like an AppImage
flow-emulated-custom = Custom
flow-emulated-custom-detail = Any emulator, with the arguments and file types thou dost give
flow-emulated-which = Which emulator dost thou name?
flow-emulated-which-placeholder = Elect an emulator
flow-emulated-which-needed = Choose which emulator it be.
flow-emulated-emulator-file = Emulator file
flow-emulated-command = Command
flow-emulated-arguments = Arguments
flow-emulated-arguments-note = {"{rom}"} standeth for the game. Quote an argument that hath spaces.
flow-emulated-file-types = File types
flow-emulated-system-optional = System (optional)
flow-emulated-system-note = Each game shall be marked with the system.
flow-emulated-folder-or-file = Folder or file
flow-emulated-browse-folder = Seek it out: a folder...
flow-emulated-browse-file = Seek it out: a file...
flow-emulated-picker-emulator-file = File of the emulator
flow-emulated-picker-emulator-program = Program of the emulator
flow-emulated-picker-folder = Folder where games dwell
flow-emulated-picker-game-file = File of a game
flow-emulated-cores-note = These cores shall play the files that dwell in the folder.
flow-emulated-no-system = System: nought
flow-emulated-which-system = Some games might be { $systems }. Which be they?
flow-emulated-either = { $first } or else { $second }
flow-emulated-either-many = { $rest }, or else { $last }
flow-emulated-skipped = Could not read { $path }, passed by.
flow-emulated-no-games = In { $folder }, no games were found.
flow-import-already-imported-tile = Already welcomed in as { $name }
flow-emulated-fullscreen = Begin in fullscreen
flow-import-art-disabled = Automatic artwork is set nay in thy global settings
flow-emulated-needs-key = SteamGridDB needeth a configured key. Art may be chosen after the welcoming in.
flow-import-games = Games
flow-emulated-plan = { $name }: { $title }
flow-emulated-plan-system = { $name }: { $title } - { $system }
flow-import-source = Source: { $source }
flow-import-tags = Tags: { $tags }
flow-emulated-emulator = Emulator: { $emulator }
flow-emulated-fullscreen-on = Fullscreen: yea
flow-emulated-fullscreen-off = Fullscreen: nay
flow-import-desktop-off = Desktop: nay
flow-emulated-art-top-match = Art: SteamGridDB, foremost match
flow-emulated-art-none = Art: nought
flow-import-already-imported = Already welcomed in as { $name }.
flow-import-failed = { $what } hath failed: { $reason }
flow-import-none-ready = No games stand ready to welcome in.
flow-import-canceled = Imports already welcomed in remain after forbearing.
flow-emulated-with-core = { $emulator }, with the core { $core }
flow-emulated-custom-emulator = Custom ({ $exe })
flow-emulated-flatpak = { $emulator } (Flatpak)
flow-emulated-core-in-folder = { $core }, dwelling in { $folder }
flow-emulated-portable-refusal = Emulated games cannot be welcomed into a portable folder.
flow-emulated-file-needed = Thou must enter the emulator's file.
flow-emulated-file-types-needed = Thou must give at least one file type for the emulator's games.
flow-emulated-folder-needed = Thou must enter a folder or file of games.
flow-emulated-missing = { $path } doth not exist.
flow-emulated-no-cores = RetroArch cores were nowhere found.
flow-emulated-no-matching-core = No installed RetroArch core doth play the files in { $folder }.
flow-import-importing-one-of = ({ $position } of { $count }) Welcoming in { $title }...
flow-import-importing-one = Welcoming in { $title }...
flow-emulated-note = { $name }: { $note }
flow-import-art-canceled = Artwork forborne
flow-import-report-imported =
    { $total ->
        [one] Welcomed in { $done } of { $total } game.
       *[other] Welcomed in { $done } of { $total } games.
    }
flow-import-report-already = { $count } already welcomed in: { $names }
flow-import-report-failed = { $count } did fail: { $names }

## Importing from Steam. $id is a Steam app id, $name an environment, $title a game, $size a size or the words for not installed, $reason why something couldn't be read, and $source and $tags what the import records.

flow-steam-title-games = Elect Steam games
flow-steam-title-details = Welcome in: details
flow-steam-title-review = Peruse the Steam welcome in
flow-steam-title-working = Welcoming in from Steam
flow-steam-title-finished = Steam welcome in hath ended
flow-steam-review = Peruse
flow-steam-import = Welcome in
flow-steam-refresh = Freshen
flow-steam-reading = Reading out Steam games...
flow-steam-checking = Looking over Steam games...
flow-steam-importing = Welcoming in from Steam...
flow-steam-getting-owned = Gathering owned games...
flow-steam-no-key = Add a Steam Web API key, that thou mayst see uninstalled games.
flow-steam-open-settings = Unfold thy settings
flow-steam-none-ready = No Steam games stand ready to welcome in.
flow-steam-size = Size: { $size }
flow-steam-not-installed = Not installed
flow-steam-plan = { $name }: { $title } ({ $id }) - { $size }
flow-steam-art-cache = Art: Steam cache
flow-steam-import-name = Steam welcome in
flow-steam-portable-refusal = Steam games cannot be welcomed into a portable folder.
flow-steam-unreadable = Steam app { $id }: { $reason }
flow-steam-note-updating = Mending in Steam
flow-steam-note-installing = Bringing hither in Steam
flow-steam-note-queued = Queued to bring hither
flow-steam-note-uninstalling = Banishing

## Importing from Heroic. $title is a game, $name an environment, $path a file or folder, $origin how a Heroic config was found, $raw Heroic's launch arguments as written, $arguments launch arguments, $reason why something can't be done, $error what went wrong, $count and $ready and $already game counts, $copied, $total, and $shown file counts, and $state, $gamemode, and $mangohud the words On, Off, or Use global default.

flow-heroic-title-sources = Welcome in from Heroic
flow-heroic-title-games = Elect Heroic games
flow-heroic-title-details = Welcome in: details
flow-heroic-title-review = Peruse the Heroic welcome in
flow-heroic-title-working = Welcoming in from Heroic
flow-heroic-title-finished = Heroic welcome in hath ended
flow-heroic-no-config = No Heroic configuration hath been found by itself. Choose its config folder.
flow-heroic-origin-native = Native
flow-heroic-origin-flatpak = Flatpak
flow-heroic-origin-folder = Folder
flow-heroic-source = { $origin }: { $path }
flow-heroic-browse-config = Seek it out: Heroic config folder...
flow-heroic-config-path = Config folder path
flow-heroic-open-folder = Unfold folder
flow-heroic-config-needed = Thou must enter a Heroic config folder.
flow-heroic-picker-config = The folder of Heroic configuration
flow-heroic-picker-executable = Executable of a game
flow-heroic-picker-working-directory = Directory of work
flow-heroic-batch-runner-note = Windows games use the elected runner. Native games want no runner.
flow-heroic-windows-runner = Windows runner
flow-heroic-runner = Runner
flow-heroic-adopt-batch = Use Heroic prefixes in their place (otherwise copy it out)
flow-heroic-adopt-single = Use the Heroic prefix in its place (otherwise copy it out)
flow-heroic-desktop-batch = Forge desktop entries
flow-heroic-batch-needs-key = SteamGridDB needeth a configured key. Artwork set by hand is at hand when welcoming in a single game.
flow-heroic-name-exists = An environment with this name already existeth.
flow-heroic-open-its-settings = Unfold its settings
flow-heroic-executable = Executable
flow-heroic-browse-executable = Seek it out: executable...
flow-heroic-arguments = Arguments
flow-heroic-arguments-unparsed = Heroic arguments want correcting: { $raw }
flow-heroic-one-argument = A lone argument
flow-heroic-no-arguments = Nought of arguments
flow-heroic-working-directory = Working directory
flow-heroic-browse-working-directory = Seek it out: directory of work...
flow-heroic-next-review = Proceed: Peruse
flow-heroic-import = Welcome in
flow-heroic-discard-title = Cast away this Heroic welcome-in draft?
flow-heroic-download-for-games =
    { $count ->
        [one] Fetch { $name } for { $count } game
       *[other] Fetch { $name } for { $count } games
    }

## The review. Lines name a setting and its value, like "Executable: path".

flow-heroic-review-runner = Runner: { $runner }
flow-heroic-review-executable = Executable: { $path }
flow-heroic-review-native-executable = Native executable: { $path }
flow-heroic-review-arguments = Arguments: { $arguments }
flow-heroic-review-cwd = Working directory: { $path }
flow-heroic-review-desktop-yes = Desktop entry: yea
flow-heroic-review-desktop-no = Desktop entry: nay
flow-heroic-review-prefix = Prefix: { $from } -> { $to }
flow-heroic-review-in-place = Use it in its place
flow-heroic-review-copy-prefix = Copy it out: prefix
flow-heroic-review-toggles = GameMode: { $gamemode }, MangoHud: { $mangohud }
flow-heroic-review-wayland = Wine Wayland: { $state }
flow-heroic-review-gamescope = Gamescope: { $state }
flow-heroic-gamescope-on = Yea, { $arguments }
flow-heroic-review-environment = Environment: { $entry }
flow-heroic-on = Yea
flow-heroic-off = Nay
flow-heroic-global-default = Use the global customary
flow-heroic-hook-before = Before hook: { $path }
flow-heroic-hook-after = After hook: { $path }
flow-heroic-runs-scripts = runneth launch scripts
flow-heroic-anti-cheat = Heroic-managed anti-cheat runtime hath not been welcomed in
flow-heroic-shares-prefix = Shareth prefix with: { $titles }
flow-heroic-batch-summary = { $ready } ready, { $already } already welcomed in
flow-heroic-batch-already = Already welcomed in: { $name }
flow-heroic-batch-ready = Stands ready: { $title } -> { $name } ({ $how })
flow-heroic-how-native = native
flow-heroic-how-in-place = use it in its place
flow-heroic-how-copy = copy it out
flow-heroic-batch-waiting = Awaiting: { $title } - { $reason }
flow-heroic-batch-skipped = Passed by { $title }: { $reason }
flow-heroic-skip-arguments = Heroic's launch arguments could not be unravelled
flow-heroic-skip-proton = needeth a Proton runner
flow-heroic-skip-wine = needeth a Wine runner
flow-heroic-skip-taken = the name { $name } hath been taken

## Launch settings.

flow-heroic-launch-settings = Launch settings
flow-heroic-environment-variables = Environment variables (KEY=VALUE)
flow-heroic-clear-environment = Cleanse environment variables
flow-heroic-hdr = HDR (requireth Wine Wayland)
flow-heroic-gamemode = GameMode
flow-heroic-mangohud = MangoHud
flow-heroic-wine-wayland = Wine Wayland
flow-heroic-gamescope = Gamescope
flow-heroic-scope-game-width = Game width
flow-heroic-scope-game-height = Game height
flow-heroic-scope-output-width = Output width
flow-heroic-scope-output-height = Output height
flow-heroic-scope-fps = FPS limit
flow-heroic-scope-fps-unfocused = Unfocused FPS limit
flow-heroic-gamescope-invalid = Unfit gamescope { $field }
flow-heroic-filter = Filter
flow-heroic-scaler = Scaler
flow-heroic-window = Window
flow-heroic-default = Customary
flow-heroic-grab-cursor = Seize cursor
flow-heroic-extra-arguments = Extra arguments for gamescope

## Errors and progress. $problem is why a name is refused.

flow-heroic-runner-needed-windows = Choose or fetch a runner for Windows games
flow-heroic-runner-needed = Choose or fetch a runner
flow-heroic-game-needed = Thou must choose a Heroic game
flow-heroic-name-needed = Thou must enter an environment name
flow-heroic-name-invalid = Unfit environment name: { $problem }
flow-heroic-name-taken = { $name } already existeth
flow-heroic-typed-argument = Add the typed argument ere thou perusest
flow-heroic-typed-environment = Add the typed environment variable ere thou perusest
flow-heroic-typed-gamescope = Add the typed gamescope argument ere thou perusest
flow-heroic-arguments-unparsed-error = Heroic launcher arguments could not be unravelled. Confirm corrected argument chips or choose Nought of arguments.
flow-heroic-finding = Seeking Heroic configuration...
flow-heroic-reading = Reading out Heroic games...
flow-heroic-inspecting = Looking over { $title }...
flow-heroic-checking-runners = Looking over the installed runners...
flow-heroic-checking-choices = Looking over the welcome-in choices...
flow-heroic-importing = Welcoming in...
flow-heroic-finalizing = Sealing desktop entries...
flow-heroic-finished = Welcome in hath ended
flow-heroic-art-issue = Welcomed in, with a fault in the artwork
flow-heroic-adding-art = Welcomed in { $title }. Laying on artwork...
flow-heroic-settings-changed-plan = Heroic's settings have changed. Peruse the freshened plan ere the welcoming in.
flow-heroic-settings-changed-games = Heroic's settings have changed. Peruse the remaining games once more.
flow-heroic-batch-canceled = Batch welcome in forborne. Imports already welcomed in remain.
flow-heroic-batch-finished = Batch welcome in hath ended
flow-heroic-art-registered = { $error } The environment hath been registered. Once more, or pass by the artwork.
flow-heroic-art-failed = Artwork hath failed: { $error }. The environment hath been registered. Once more, or pass by the artwork.
flow-heroic-poster-failed = Poster of Heroic: { $error }
flow-heroic-from-heroic = Taken from Heroic
flow-heroic-backfill = Backfill of Heroic ID: { $error }
flow-heroic-import-canceled = Welcome in forborne
flow-heroic-imported = Welcomed in { $name }
flow-heroic-imported-notes = Welcomed in { $name } (with notes)
flow-heroic-importing-phase = Welcoming in { $title }: { $phase }
flow-heroic-importing-phase-of = ({ $position } of { $count }) Welcoming in { $title }: { $phase }
flow-heroic-phase-art = laying on artwork
flow-heroic-phase-entries = sealing desktop entries
flow-heroic-phase-copying = copying out the prefix ({ $counts })
flow-heroic-phase-checking =
    { $count ->
        [one] looking over prefix ({ $shown } file)
       *[other] looking over prefix ({ $shown } files)
    }
flow-heroic-phase-finishing = sealing
flow-heroic-files-of =
    { $total ->
        [one] { $copied } out of { $shown } file
       *[other] { $copied } out of { $shown } files
    }
flow-heroic-playtime-unreadable = Heroic playtime could not be perused: { $reason }
flow-heroic-playtime-not-recorded = Heroic playtime could not be inscribed: { $reason }
flow-heroic-copying-runner = Copying out Heroic runner { $name }...
flow-heroic-downloading = Fetching { $provider }...
flow-heroic-runner-copying = Copying out { $name } ({ $counts })
flow-heroic-runner-checking =
    { $count ->
        [one] Looking over { $name } ({ $shown } file)
       *[other] Looking over { $name } ({ $shown } files)
    }
flow-heroic-runner-finishing = Sealing the copy of { $name }
