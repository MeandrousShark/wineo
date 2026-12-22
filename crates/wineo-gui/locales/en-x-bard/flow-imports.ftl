# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Make an environment's twin
flow-clone-review = Peruse
flow-clone-clone = Make its twin
flow-clone-discard-title = Cast away this twin?
flow-clone-discard-note = The twin's name and destination shall be lost.
flow-clone-picker-title = Elect a prefix destination
flow-clone-source = Source: { $source }
flow-clone-name-label = New environment name
flow-clone-name-placeholder = Name
flow-clone-destination-label = Prefix destination, if thou wouldst
flow-clone-name-needed = Thou must choose a name for the twin.
flow-clone-waiting = Awaiting an idle source...
flow-clone-cloning = Making an environment's twin...
flow-clone-canceled-waiting = twin forborne whilst awaiting an idle source
flow-clone-cloned = Made a twin of { $source } as { $name }.
flow-clone-review-heading = Make a twin of { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (nought)
flow-clone-external-files = External game files stay where they lie. Keep the source and external launchers idle during the copy.
flow-clone-native-files = Native twins copy the registration and art, and share the same game files.
flow-clone-art-copied = Artwork shall be copied.
flow-clone-art-none = No artwork hath been registered.
flow-clone-resets = Playtime beginneth at zero. Desktop entries are disabled and the Heroic id is cleared.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = External target stayeth in place: { $target }
flow-clone-literal-path = Literal source path must be perused: { $path }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Elect all
flow-import-grid-select-none = Elect nought
flow-import-grid-import =
    { $count ->
        [one] Welcome in { $count } game
       *[other] Welcome in { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Making ready the art... { $done } of { $total }

## The artwork draft the Add flows share. $kind is the kind of art (icon, grid, hero, or logo), $error what went wrong, $game a SteamGridDB game's name, $title the title searched for, $name an environment, $button the flow's last button, $warning a warning from the config, and $entry what the desktop entry said.

flow-artwork-title = Artwork
flow-artwork-intro = Click a tile to choose an image. All four are at thy pleasure.
flow-artwork-tile-hero = Hero
flow-artwork-tile-logo = Logo
flow-artwork-tile-icon = Icon
flow-artwork-tile-grid = Poster
flow-artwork-hint-hero = Broad background
flow-artwork-hint-logo = The title, drawn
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
flow-artwork-show-paths = Give a file path instead
flow-artwork-hide-paths = Cloak file paths
flow-artwork-path-placeholder = Image file path
flow-artwork-absolute-path = Give an absolute file path
flow-artwork-fetch-missing = Fetch absent artwork from SteamGridDB
flow-artwork-fetch-top-match = Fetch art by the foremost SteamGridDB match
flow-artwork-fetch-off = Art to fetch standeth off in thy settings.
flow-artwork-no-key = Add a SteamGridDB key in thy settings to fetch art, or choose some after { $button }.
flow-artwork-needs-key = SteamGridDB fetching needeth a configured key. Local artwork is ever at hand.
flow-artwork-game-title = Game title
flow-artwork-search = Seek
flow-artwork-searching = Seeking...
flow-artwork-no-matches = No matches were found
flow-artwork-choose-match = Seek in SteamGridDB and choose a match, or turn fetching off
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
    } artwork was found
flow-artwork-none-found-for = No { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork was found for { $game }
flow-artwork-no-match = No artwork matcheth { $title }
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
flow-artwork-could-not-store = Could not stow { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-could-not-fetch = The fetching hath failed for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-fetch-failed = Art fetching hath failed: { $error }
flow-artwork-warning = Beware: { $warning }
flow-artwork-too-big = Artwork exceedeth { $size }
flow-artwork-unsupported = Image format unfit for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }
flow-artwork-bad-size = Unfit image dimensions

## Why art or a target wasn't stored. The first three are what wasn't done, and follow what's said about the environment.

flow-artwork-not-stored = Artwork was not stowed.
flow-artwork-not-removed = Artwork was not banished.
flow-artwork-target-not-added = The target was not added.
flow-artwork-replaced = `{ $name }` hath been replaced. { $outcome }
flow-artwork-changed = `{ $name }` hath changed. { $outcome }
flow-artwork-entries-unreadable = library.toml cannot be read. The desktop entries for `{ $name }` were not mended.
flow-artwork-note = Artwork: { $error }
flow-artwork-with-entry = { $error }; desktop entry: { $entry }

## Importing a prefix. $name is an environment's name, $path a folder or file, $kind the word Game or Software, $selection the runner as picked, $layout and $arch how the prefix is laid out, and $count a number of files or dependencies.

flow-prefix-title = Welcome in prefix
flow-prefix-review = Peruse
flow-prefix-import = Welcome in
flow-prefix-use-retained = Employ the kept copy in place
flow-prefix-set-up-targets = Make ready the targets
flow-prefix-source-label = Source folder
flow-prefix-source-placeholder = Path unto a Wine prefix or Proton compatdata
flow-prefix-picker-source = Elect a prefix folder
flow-prefix-picker-destination = Elect a copy destination
flow-prefix-kind-label = Game or software
flow-prefix-game = Game
flow-prefix-game-selected = Game (chosen)
flow-prefix-software = Software
flow-prefix-software-selected = Software (chosen)
flow-prefix-runner-label = Compatible runner
flow-prefix-runner-placeholder = Elect a runner
flow-prefix-in-place = Employ in place
flow-prefix-in-place-selected = Employ in place (chosen)
flow-prefix-copy = Copy it out
flow-prefix-copy-default = Copy it out (customary)
flow-prefix-in-place-warning = Later launches shall alter the original prefix.
flow-prefix-destination-label = Copy destination
flow-prefix-review-heading = Welcome in { $name }
flow-prefix-kind-line = Game or software: { $kind }
flow-prefix-source-line = Source: { $path }
flow-prefix-use-in-place-line = Employ in place: { $path }
flow-prefix-runner-line = Runner: { $selection } -> { $name }
flow-prefix-layout-line = Layout: { $layout }, { $arch }
flow-prefix-idle-warning = The source game and external launcher must stay idle during the import. External game files and saves stay where they lie.
flow-prefix-arch-missing = Architecture could not be detected. Choose one:
flow-prefix-arch-placeholder = Elect an architecture
flow-prefix-no-arch = The prefix hath no architecture marker. Choose win64 or win32 and peruse once more.
flow-prefix-retained-note = A complete copy was kept. Peruse it with Employ in place to register that folder.
flow-prefix-fields-needed = Choose a source, name, and runner ere thou perusest.
flow-prefix-arch-needed = Choose the prefix architecture ere thou importest.
flow-prefix-inspecting = Looking into the prefix...
flow-prefix-importing = Welcoming in prefix...
flow-prefix-refreshing = Freshening desktop entries...
flow-prefix-imported = Welcomed in { $name }.
flow-prefix-imported-unnamed = Welcomed in an environment.
flow-prefix-targets-note = Seek out installed programs and choose game targets now, or add them hereafter in thy settings.
flow-prefix-unnamed = Environment
flow-prefix-fetch-failed = { $name } was welcomed in, but fetching its artwork hath failed.
flow-prefix-entry-failed = { $name } was welcomed in, but its desktop entry could not be freshened.
flow-prefix-discard-title = Cast away this import?
flow-prefix-discard-body = Thy prefix and name shall be lost.

## Adding emulated games. $name is a game's environment, $title its title, $path a file or folder, $folder a folder, $source the emulator's name, $emulator an emulator as the page names it, $core a RetroArch core, $exe a program, $system a system's name, $tags a list of tags, $reason why something failed, and $done, $total, $count, and $position how many.

flow-emulated-title = Add emulated games
flow-emulated-title-other = Emulator from a file
flow-emulated-title-custom = Custom emulator
flow-emulated-title-folder = Folder or file of games
flow-emulated-title-core = Elect a RetroArch core
flow-emulated-title-system = Elect a system
flow-emulated-title-games = Elect games
flow-emulated-title-review = Peruse the import
flow-emulated-title-working = Welcoming in games
flow-emulated-title-finished = Import ended
flow-emulated-next = Proceed
flow-emulated-import = Welcome in
flow-emulated-looking-emulators = Seeking emulators...
flow-emulated-looking-cores = Seeking RetroArch cores...
flow-emulated-looking-games = Seeking games...
flow-emulated-checking = Looking over games...
flow-emulated-importing = Welcoming in games...
flow-emulated-none-found = wineo hath found no emulators on this computer.
flow-emulated-other = Other...
flow-emulated-other-detail = An emulator wineo knoweth, run from a file like an AppImage
flow-emulated-custom = Custom
flow-emulated-custom-detail = Any emulator, with the arguments and file types thou givest
flow-emulated-which = Which emulator be it?
flow-emulated-which-placeholder = Elect an emulator
flow-emulated-which-needed = Choose which emulator it be.
flow-emulated-emulator-file = Emulator file
flow-emulated-command = Command
flow-emulated-arguments = Arguments
flow-emulated-arguments-note = {"{rom}"} standeth for the game. Quote an argument that hath spaces.
flow-emulated-file-types = File types
flow-emulated-system-optional = System (optional)
flow-emulated-system-note = Each game shall be tagged with the system.
flow-emulated-folder-or-file = Folder or file
flow-emulated-browse-folder = Seek out a folder...
flow-emulated-browse-file = Seek out a file...
flow-emulated-picker-emulator-file = Emulator file
flow-emulated-picker-emulator-program = Emulator program
flow-emulated-picker-folder = Folder of games
flow-emulated-picker-game-file = Game file
flow-emulated-cores-note = These cores can play the files that lie in the folder.
flow-emulated-no-system = Sans system
flow-emulated-which-system = Some games could be { $systems }. Which be they?
flow-emulated-either = { $first } or { $second }
flow-emulated-either-many = { $rest }, or { $last }
flow-emulated-skipped = Could not read { $path }, passed by.
flow-emulated-no-games = No games were found in { $folder }.
flow-import-already-imported-tile = Already welcomed in as { $name }
flow-emulated-fullscreen = Begin in fullscreen
flow-import-art-disabled = Automatic artwork standeth disabled in thy global settings
flow-emulated-needs-key = SteamGridDB needeth a configured key. Art may be chosen after the import.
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
flow-import-none-ready = No games stand ready to be welcomed in.
flow-import-canceled = Completed imports remain, though thou forbear.
flow-emulated-with-core = { $emulator }, core { $core }
flow-emulated-custom-emulator = Custom ({ $exe })
flow-emulated-flatpak = { $emulator } (Flatpak)
flow-emulated-core-in-folder = { $core } in { $folder }
flow-emulated-portable-refusal = Emulated games cannot be welcomed into a portable folder.
flow-emulated-file-needed = Give the emulator's file.
flow-emulated-file-types-needed = Thou must give at least one file type for the emulator's games.
flow-emulated-folder-needed = Give a folder or file of games.
flow-emulated-missing = { $path } doth not exist.
flow-emulated-no-cores = No RetroArch cores were to be found.
flow-emulated-no-matching-core = No installed RetroArch core playeth the files in { $folder }.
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
flow-steam-title-details = Import details
flow-steam-title-review = Peruse Steam import
flow-steam-title-working = Welcoming in from Steam
flow-steam-title-finished = Steam import ended
flow-steam-review = Peruse
flow-steam-import = Welcome in
flow-steam-refresh = Freshen
flow-steam-reading = Reading o'er the Steam games...
flow-steam-checking = Looking over Steam games...
flow-steam-importing = Welcoming in from Steam...
flow-steam-getting-owned = Gathering owned games...
flow-steam-no-key = Add a Steam Web API key to behold uninstalled games.
flow-steam-open-settings = Unfold thy settings
flow-steam-none-ready = No Steam games stand ready to be welcomed in.
flow-steam-size = Size: { $size }
flow-steam-not-installed = Not installed
flow-steam-plan = { $name }: { $title } ({ $id }) - { $size }
flow-steam-art-cache = Art: Steam cache
flow-steam-import-name = Steam import
flow-steam-portable-refusal = Steam games cannot be welcomed into a portable folder.
flow-steam-unreadable = Steam app { $id }: { $reason }
flow-steam-note-updating = Updating in Steam
flow-steam-note-installing = Installing in Steam
flow-steam-note-queued = Install queued
flow-steam-note-uninstalling = Uninstalling

## Importing from Heroic. $title is a game, $name an environment, $path a file or folder, $origin how a Heroic config was found, $raw Heroic's launch arguments as written, $arguments launch arguments, $reason why something can't be done, $error what went wrong, $count and $ready and $already game counts, $copied, $total, and $shown file counts, and $state, $gamemode, and $mangohud the words On, Off, or Use global default.

flow-heroic-title-sources = Welcome in from Heroic
flow-heroic-title-games = Elect Heroic games
flow-heroic-title-details = Import details
flow-heroic-title-review = Peruse Heroic import
flow-heroic-title-working = Welcoming in from Heroic
flow-heroic-title-finished = Heroic import ended
flow-heroic-no-config = No Heroic configuration was found automatically. Thou must choose its config folder.
flow-heroic-origin-native = Native
flow-heroic-origin-flatpak = Flatpak
flow-heroic-origin-folder = Folder
flow-heroic-source = { $origin }: { $path }
flow-heroic-browse-config = Seek out the Heroic config folder...
flow-heroic-config-path = Config folder path
flow-heroic-open-folder = Unfold folder
flow-heroic-config-needed = Give a Heroic config folder
flow-heroic-picker-config = Heroic configuration folder
flow-heroic-picker-executable = Game executable
flow-heroic-picker-working-directory = Working directory
flow-heroic-batch-runner-note = Windows games use the chosen runner. Native games need none.
flow-heroic-windows-runner = Windows runner
flow-heroic-runner = Runner
flow-heroic-adopt-batch = Use Heroic prefixes in place (else copy them out)
flow-heroic-adopt-single = Use Heroic prefix in place (else copy it out)
flow-heroic-desktop-batch = Forge desktop entries
flow-heroic-batch-needs-key = SteamGridDB needeth a configured key. Manual artwork is at hand in single-game import.
flow-heroic-name-exists = An environment with this name already existeth.
flow-heroic-open-its-settings = Unfold its settings
flow-heroic-executable = Executable
flow-heroic-browse-executable = Seek out the executable...
flow-heroic-arguments = Arguments
flow-heroic-arguments-unparsed = Heroic arguments must be corrected: { $raw }
flow-heroic-one-argument = A single argument
flow-heroic-no-arguments = Sans arguments
flow-heroic-working-directory = Working directory
flow-heroic-browse-working-directory = Seek out the working directory...
flow-heroic-next-review = Proceed: Peruse
flow-heroic-import = Welcome in
flow-heroic-discard-title = Cast away this Heroic import draft?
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
flow-heroic-review-in-place = Employ in place
flow-heroic-review-copy-prefix = Copy out the prefix
flow-heroic-review-toggles = GameMode: { $gamemode }, MangoHud: { $mangohud }
flow-heroic-review-wayland = Wine Wayland: { $state }
flow-heroic-review-gamescope = Gamescope: { $state }
flow-heroic-gamescope-on = Yea, { $arguments }
flow-heroic-review-environment = Environment: { $entry }
flow-heroic-on = Yea
flow-heroic-off = Nay
flow-heroic-global-default = Employ the global default
flow-heroic-hook-before = Before hook: { $path }
flow-heroic-hook-after = After hook: { $path }
flow-heroic-runs-scripts = runneth launch scripts
flow-heroic-anti-cheat = Heroic-managed anti-cheat runtime is not welcomed in
flow-heroic-shares-prefix = Shareth prefix with: { $titles }
flow-heroic-batch-summary = { $ready } ready, { $already } already welcomed in
flow-heroic-batch-already = Already welcomed in: { $name }
flow-heroic-batch-ready = Ready: { $title } -> { $name } ({ $how })
flow-heroic-how-native = native
flow-heroic-how-in-place = employ in place
flow-heroic-how-copy = copy it out
flow-heroic-batch-waiting = Waiting: { $title } - { $reason }
flow-heroic-batch-skipped = Passed by { $title }: { $reason }
flow-heroic-skip-arguments = Heroic's launch arguments could not be parsed
flow-heroic-skip-proton = needeth a Proton runner
flow-heroic-skip-wine = needeth a Wine runner
flow-heroic-skip-taken = the name { $name } is already taken

## Launch settings.

flow-heroic-launch-settings = Launch settings
flow-heroic-environment-variables = Environment variables (KEY=VALUE)
flow-heroic-clear-environment = Clear environment variables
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
flow-heroic-extra-arguments = Extra gamescope arguments

## Errors and progress. $problem is why a name is refused.

flow-heroic-runner-needed-windows = Choose or fetch a runner for Windows games
flow-heroic-runner-needed = Choose or fetch a runner
flow-heroic-game-needed = Thou must choose a Heroic game
flow-heroic-name-needed = Give an environment name
flow-heroic-name-invalid = Unfit environment name: { $problem }
flow-heroic-name-taken = { $name } already existeth
flow-heroic-typed-argument = Add the typed argument ere thou perusest
flow-heroic-typed-environment = Add the typed environment variable ere thou perusest
flow-heroic-typed-gamescope = Add the typed gamescope argument ere thou perusest
flow-heroic-arguments-unparsed-error = Heroic launcher arguments could not be parsed. Affirm the corrected argument chips or choose Sans arguments.
flow-heroic-finding = Seeking Heroic configuration...
flow-heroic-reading = Reading o'er the Heroic games...
flow-heroic-inspecting = Looking over { $title }...
flow-heroic-checking-runners = Looking over the installed runners...
flow-heroic-checking-choices = Looking over the import choices...
flow-heroic-importing = Welcoming in...
flow-heroic-finalizing = Completing desktop entries...
flow-heroic-finished = Import ended
flow-heroic-art-issue = Welcomed in, but the artwork hath a problem
flow-heroic-adding-art = Welcomed in { $title }. Now adding artwork...
flow-heroic-settings-changed-plan = Heroic's settings have changed. Peruse the freshened plan ere thou importest.
flow-heroic-settings-changed-games = Heroic's settings have changed. Peruse the remaining games once more.
flow-heroic-batch-canceled = Batch import forborne. Completed imports remain.
flow-heroic-batch-finished = Batch import ended
flow-heroic-art-registered = { $error } The environment is registered. Try artwork once more or pass by artwork.
flow-heroic-art-failed = Artwork hath failed: { $error }. The environment is registered. Try artwork once more or pass by artwork.
flow-heroic-poster-failed = Heroic poster: { $error }
flow-heroic-from-heroic = Taken from Heroic
flow-heroic-backfill = Heroic ID backfill: { $error }
flow-heroic-import-canceled = Import forborne
flow-heroic-imported = Welcomed in { $name }
flow-heroic-imported-notes = Welcomed in { $name } (with notes)
flow-heroic-importing-phase = Welcoming in { $title }: { $phase }
flow-heroic-importing-phase-of = ({ $position } of { $count }) Welcoming in { $title }: { $phase }
flow-heroic-phase-art = now adding artwork
flow-heroic-phase-entries = completing desktop entries
flow-heroic-phase-copying = copying out the prefix ({ $counts })
flow-heroic-phase-checking =
    { $count ->
        [one] looking over prefix ({ $shown } file)
       *[other] looking over prefix ({ $shown } files)
    }
flow-heroic-phase-finishing = ending
flow-heroic-files-of =
    { $total ->
        [one] { $copied } of { $shown } file
       *[other] { $copied } of { $shown } files
    }
flow-heroic-playtime-unreadable = None could read Heroic's playtime: { $reason }
flow-heroic-playtime-not-recorded = Could not set down Heroic's playtime: { $reason }
flow-heroic-copying-runner = Copying out Heroic runner { $name }...
flow-heroic-downloading = Fetching { $provider }...
flow-heroic-runner-copying = Copying out { $name } ({ $counts })
flow-heroic-runner-checking =
    { $count ->
        [one] Looking over { $name } ({ $shown } file)
       *[other] Looking over { $name } ({ $shown } files)
    }
flow-heroic-runner-finishing = Ending the copy of { $name }
