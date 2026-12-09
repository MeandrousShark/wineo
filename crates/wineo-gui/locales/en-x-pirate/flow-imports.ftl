# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Clone the environment
flow-clone-review = Inspect
flow-clone-clone = Clone it
flow-clone-discard-title = Toss this clone?
flow-clone-discard-note = Yer clone name an' destination will be lost to the deep.
flow-clone-picker-title = Pick a prefix destination
flow-clone-source = Source: { $source }
flow-clone-name-label = Name o' the new environment
flow-clone-name-placeholder = Name
flow-clone-destination-label = Prefix destination (if ye like)
flow-clone-destination-placeholder = Default be configured prefix root/name
flow-clone-name-needed = Pick a name fer the clone.
flow-clone-preparing = Preparin' the review...
flow-clone-waiting = Waitin' fer the source to settle down...
flow-clone-cloning = Clonin' the environment...
flow-clone-copied =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
flow-clone-canceled-waiting = clone belayed while waitin' fer the source to settle down
flow-clone-cloned = Made a clone o' { $source } called { $name }.
flow-clone-review-heading = Clonin' { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-copy-to = Copyin' to: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (naught)
flow-clone-external-files = External game files stay where they be. Keep the source an' external launchers idle durin' the copy.
flow-clone-native-files = Native clones copy the registration an' art, an' share the same game files.
flow-clone-art-copied = The artwork be gettin' copied.
flow-clone-art-none = No artwork be registered.
flow-clone-resets = Playtime starts at zero. Desktop entries be disabled an' the Heroic id be cleared.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = External target stays where it be: { $target }
flow-clone-literal-path = Literal source path needs a look: { $path }
flow-clone-hide-dependencies =
    { $count ->
        [one] Stow below { $count } external dependency
       *[other] Stow below { $count } external dependencies
    }
flow-clone-show-dependencies =
    { $count ->
        [one] Show me { $count } external dependency
       *[other] Show me all { $count } external dependencies
    }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Grab all
flow-import-grid-select-none = Grab none
flow-import-grid-import =
    { $count ->
        [one] Haul in { $count } game
       *[other] Haul in { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Preparin' art... { $done } o' { $total }

## The artwork draft the Add flows share. $kind is the kind of art (icon, grid, hero, or logo), $error what went wrong, $game a SteamGridDB game's name, $title the title searched for, $name an environment, $button the flow's last button, $warning a warning from the config, and $entry what the desktop entry said.

flow-artwork-title = Artwork
flow-artwork-intro = Click a tile to pick an image. All four be optional.
flow-artwork-tile-hero = Hero
flow-artwork-tile-logo = Logo
flow-artwork-tile-icon = Icon
flow-artwork-tile-grid = Poster
flow-artwork-hint-hero = Wide backdrop
flow-artwork-hint-logo = Graphic o' the title
flow-artwork-hint-icon = Wee square
flow-artwork-hint-grid = The cover o' the box
flow-artwork-choose-image = Pick an image
flow-artwork-remove = Cast off
flow-artwork-select = Pick { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
flow-artwork-show-paths = Type a file path instead
flow-artwork-hide-paths = Stow below the file paths
flow-artwork-path-placeholder = Path to the image file
flow-artwork-absolute-path = Give me an absolute file path
flow-artwork-fetch-missing = Fetch missin' artwork from SteamGridDB
flow-artwork-fetch-top-match = Fetch art usin' the top SteamGridDB match
flow-artwork-fetch-off = Art to fetch be off in Settings.
flow-artwork-no-key = Add a SteamGridDB key in Settings to fetch art, or pick it after { $button }.
flow-artwork-needs-key = SteamGridDB fetchin' needs a configured key. Local artwork be always available.
flow-artwork-game-title = Title o' the game
flow-artwork-search = Search
flow-artwork-searching = Searchin'...
flow-artwork-no-matches = Nary a match found
flow-artwork-choose-match = Search SteamGridDB an' choose a match, or turn fetchin' off
flow-artwork-checking = Checkin' { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork...
flow-artwork-checking-image = Checkin' the image...
flow-artwork-fetching = Fetchin' artwork...
flow-artwork-fetching-kind = Fetchin'...
flow-artwork-from-steamgriddb = Plundered from SteamGridDB
flow-artwork-none-found = Nary a { $kind ->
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
    } artwork found fer { $game }
flow-artwork-no-match = No artwork match fer { $title }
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
flow-artwork-could-not-store = Couldn't keep { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-could-not-fetch = Couldn't fetch { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }: { $error }
flow-artwork-fetch-failed = Art fetchin' failed: { $error }
flow-artwork-warning = Warnin': { $warning }
flow-artwork-too-big = Artwork be bigger than { $size }
flow-artwork-unsupported = Unsupported image format fer { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    }
flow-artwork-bad-size = Image dimensions be invalid

## Why art or a target wasn't stored. The first three are what wasn't done, and follow what's said about the environment.

flow-artwork-not-stored = Artwork wasn't kept.
flow-artwork-not-removed = Artwork wasn't cast off.
flow-artwork-target-not-added = The target never got added.
flow-artwork-replaced = `{ $name }` got replaced. { $outcome }
flow-artwork-changed = `{ $name }` got changed. { $outcome }
flow-artwork-entries-unreadable = library.toml can't be read. The desktop entries fer `{ $name }` weren't updated.
flow-artwork-note = About the artwork: { $error }
flow-artwork-with-entry = { $error }; the desktop entry says: { $entry }

## Importing a prefix. $name is an environment's name, $path a folder or file, $kind the word Game or Software, $selection the runner as picked, $layout and $arch how the prefix is laid out, and $count a number of files or dependencies.

flow-prefix-title = Import prefix
flow-prefix-review = Inspect
flow-prefix-import = Haul in
flow-prefix-use-retained = Use the kept copy in place
flow-prefix-set-up-targets = Set up yer targets
flow-prefix-source-label = Source folder
flow-prefix-source-placeholder = Path to the Wine prefix or Proton compatdata
flow-prefix-picker-source = Pick a prefix folder
flow-prefix-picker-destination = Choose where the copy be goin'
flow-prefix-kind-label = Game or software
flow-prefix-game = Game
flow-prefix-game-selected = Game (picked)
flow-prefix-software = Software
flow-prefix-software-selected = Software (picked)
flow-prefix-runner-label = Compatible runner
flow-prefix-runner-placeholder = Pick a runner
flow-prefix-in-place = Use where it sits
flow-prefix-in-place-selected = Use in place (picked)
flow-prefix-copy = Copy it
flow-prefix-copy-default = Copy it (default)
flow-prefix-in-place-warning = Later launches will change the original prefix.
flow-prefix-destination-label = Where the copy goes
flow-prefix-destination-placeholder = Default be configured prefix root/name
flow-prefix-preparing = Preparin' the review...
flow-prefix-review-heading = Haulin' in { $name }
flow-prefix-kind-line = Game or software: { $kind }
flow-prefix-source-line = Source: { $path }
flow-prefix-use-in-place-line = Usin' where it sits: { $path }
flow-prefix-copy-to = Copyin' to: { $path }
flow-prefix-runner-line = Runner: { $selection } -> { $name }
flow-prefix-layout-line = Layout: { $layout }, { $arch }
flow-prefix-idle-warning = The source game an' external launcher must stay idle durin' the import. External game files an' saves stay where they be.
flow-prefix-arch-missing = Architecture wasn't detected. Pick one:
flow-prefix-arch-placeholder = Pick an architecture
flow-prefix-no-arch = The prefix has no architecture marker. Choose win64 or win32 an' review again.
flow-prefix-hide-dependencies =
    { $count ->
        [one] Stow below { $count } external dependency
       *[other] Stow below { $count } external dependencies
    }
flow-prefix-show-dependencies =
    { $count ->
        [one] Show me { $count } external dependency
       *[other] Show me all { $count } external dependencies
    }
flow-prefix-retained-note = A complete copy was kept. Review it with Use in place to register that folder.
flow-prefix-fields-needed = Pick a source, name, an' runner before reviewin'.
flow-prefix-arch-needed = Pick the prefix architecture before haulin' in.
flow-prefix-inspecting = Inspectin' the prefix...
flow-prefix-importing = Haulin' in the prefix...
flow-prefix-copied =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
flow-prefix-refreshing = Refreshin' desktop entries...
flow-prefix-fetching = Fetchin' artwork...
flow-prefix-skipping = Skippin' artwork...
flow-prefix-art-skipped = Artwork be skipped
flow-prefix-imported = Hauled in { $name }.
flow-prefix-imported-unnamed = Hauled in the environment.
flow-prefix-targets-note = Scan installed programs an' choose game targets now, or add 'em later in Settings.
flow-prefix-unnamed = The environment
flow-prefix-fetch-failed = { $name } was hauled in, but fetchin' its artwork failed.
flow-prefix-entry-failed = { $name } was hauled in, but its desktop entry could not be refreshed.
flow-prefix-discard-title = Toss this import?
flow-prefix-discard-body = Yer prefix an' name will be lost to the deep.

## Adding emulated games. $name is a game's environment, $title its title, $path a file or folder, $folder a folder, $source the emulator's name, $emulator an emulator as the page names it, $core a RetroArch core, $exe a program, $system a system's name, $tags a list of tags, $reason why something failed, and $done, $total, $count, and $position how many.

flow-emulated-title = Add yer emulated games
flow-emulated-title-other = Emulator out o' a file
flow-emulated-title-custom = Custom emulator
flow-emulated-title-folder = A folder or file o' games
flow-emulated-title-core = Pick a RetroArch core
flow-emulated-title-system = Pick a system
flow-emulated-title-games = Pick yer games
flow-emulated-title-review = Inspect the haul
flow-emulated-title-working = Haulin' in games
flow-emulated-title-finished = Haul complete
flow-emulated-next = Onward
flow-emulated-import = Haul in
flow-emulated-looking-emulators = Lookin' fer emulators...
flow-emulated-looking-cores = Lookin' fer RetroArch cores...
flow-emulated-looking-games = Lookin' fer games...
flow-emulated-checking = Checkin' games...
flow-emulated-importing = Haulin' in games...
flow-import-force-requested = Cuttin' the line...
flow-emulated-none-found = wineo found nary an emulator on this computer.
flow-emulated-other = Other...
flow-emulated-other-detail = An emulator wineo knows, run off a file like an AppImage
flow-emulated-custom = Custom
flow-emulated-custom-detail = Any emulator, with the arguments an' file types ye give
flow-emulated-which = Which emulator be it?
flow-emulated-which-placeholder = Pick an emulator
flow-emulated-which-needed = Pick which emulator it be.
flow-emulated-emulator-file = Emulator file
flow-emulated-command = Command
flow-emulated-arguments = Arguments
flow-emulated-arguments-note = {"{rom}"} stands fer the game. Quote an argument that has spaces.
flow-emulated-file-types = File types
flow-emulated-system-optional = System (optional)
flow-emulated-system-note = Each game be tagged with the system.
flow-emulated-folder-or-file = Folder or file
flow-emulated-browse-folder = Rummage fer a folder...
flow-emulated-browse-file = Rummage fer a file...
flow-emulated-picker-emulator-file = Pick the emulator file
flow-emulated-picker-emulator-program = Pick the emulator program
flow-emulated-picker-folder = Pick a folder o' games
flow-emulated-picker-game-file = Pick a game file
flow-emulated-cores-note = These cores can play the files in yer folder.
flow-emulated-no-system = Nary a system
flow-emulated-which-system = Some games could be { $systems }. Which be they?
flow-emulated-either = { $first } or { $second }
flow-emulated-either-many = { $rest }, or { $last }
flow-emulated-skipped = Couldn't read { $path }, so it were skipped.
flow-emulated-no-games = Nary a game found in { $folder }.
flow-import-already-imported-tile = Already hauled in as { $name }
flow-emulated-fullscreen = Start in full screen
flow-import-art-disabled = Automatic artwork be disabled in Global Settings
flow-emulated-needs-key = SteamGridDB needs a configured key. Art can be picked after the haul.
flow-import-games = Games
flow-emulated-plan = { $name }: { $title }
flow-emulated-plan-system = { $name }: { $title } - { $system }
flow-import-source = Source: { $source }
flow-import-tags = Tags: { $tags }
flow-emulated-emulator = Emulator: { $emulator }
flow-emulated-fullscreen-on = Full screen: on
flow-emulated-fullscreen-off = Full screen: off
flow-import-desktop-off = Desktop: off
flow-emulated-art-top-match = Art: SteamGridDB, the top match
flow-emulated-art-none = Art: none
flow-import-already-imported = Already hauled in as { $name }.
flow-import-failed = Couldn't haul in { $what }: { $reason }
flow-import-none-ready = No games be ready to haul in.
flow-import-canceled = Completed hauls remain after belayin'.
flow-emulated-with-core = { $emulator }, core { $core }
flow-emulated-custom-emulator = Custom ({ $exe })
flow-emulated-flatpak = { $emulator } (Flatpak)
flow-emulated-core-in-folder = { $core } in { $folder }
flow-emulated-portable-refusal = Emulated games can't be hauled into a portable folder.
flow-emulated-file-needed = Give me the emulator's file.
flow-emulated-file-types-needed = Give at least one file type fer the emulator's games.
flow-emulated-folder-needed = Give me a folder or file o' games.
flow-emulated-missing = { $path } be nowhere to be found.
flow-emulated-no-cores = Not a single RetroArch core was found.
flow-emulated-no-matching-core = Not a RetroArch core aboard plays the files in { $folder }.
flow-import-importing-one-of = ({ $position } o' { $count }) Haulin' in { $title }...
flow-import-importing-one = Haulin' in { $title }...
flow-emulated-note = { $name }: { $note }
flow-import-art-canceled = Artwork belayed
flow-import-report-imported =
    { $total ->
        [one] Hauled in { $done } o' { $total } game.
       *[other] Hauled in { $done } o' { $total } games.
    }
flow-import-report-already = { $count } already hauled in: { $names }
flow-import-report-failed = { $count } didn't make it aboard: { $names }

## Importing from Steam. $id is a Steam app id, $name an environment, $title a game, $size a size or the words for not installed, $reason why something couldn't be read, and $source and $tags what the import records.

flow-steam-title-games = Pick Steam games
flow-steam-title-details = Haul details
flow-steam-title-review = Inspect the Steam haul
flow-steam-title-working = Haulin' in from Steam
flow-steam-title-finished = Steam haul complete
flow-steam-review = Inspect
flow-steam-import = Haul in
flow-steam-refresh = Refresh
flow-steam-reading = Readin' Steam games...
flow-steam-checking = Checkin' Steam games...
flow-steam-importing = Haulin' in from Steam...
flow-steam-getting-owned = Fetchin' the games ye own...
flow-steam-no-key = Add a Steam Web API key to see games not installed.
flow-steam-open-settings = Head to Settings
flow-steam-none-ready = No Steam games be ready to haul in.
flow-steam-size = Size: { $size }
flow-steam-not-installed = Not installed
flow-steam-plan = { $name }: { $title } ({ $id }) - { $size }
flow-steam-art-cache = Art: Steam cache
flow-steam-import-name = Steam haul
flow-steam-portable-refusal = Steam games can't be hauled into a portable folder.
flow-steam-unreadable = Steam app { $id }: { $reason }
flow-steam-note-updating = Updatin' in Steam
flow-steam-note-installing = Installin' in Steam
flow-steam-note-queued = Install be queued
flow-steam-note-uninstalling = Uninstallin'

## Importing from Heroic. $title is a game, $name an environment, $path a file or folder, $origin how a Heroic config was found, $raw Heroic's launch arguments as written, $arguments launch arguments, $reason why something can't be done, $error what went wrong, $count and $ready and $already game counts, $copied, $total, and $shown file counts, and $state, $gamemode, and $mangohud the words On, Off, or Use global default.

flow-heroic-title-sources = Haul in from Heroic
flow-heroic-title-games = Pick Heroic games
flow-heroic-title-details = Haul details
flow-heroic-title-review = Inspect the Heroic haul
flow-heroic-title-working = Haulin' in from Heroic
flow-heroic-title-finished = Heroic haul complete
flow-heroic-no-config = No Heroic configuration was found on its own. Pick its config folder.
flow-heroic-origin-native = Native
flow-heroic-origin-flatpak = Flatpak
flow-heroic-origin-folder = Folder
flow-heroic-source = { $origin }: { $path }
flow-heroic-browse-config = Rummage fer the Heroic config folder...
flow-heroic-config-path = Config folder path
flow-heroic-open-folder = Open the folder
flow-heroic-config-needed = Give me a Heroic config folder
flow-heroic-picker-config = Pick the Heroic configuration folder
flow-heroic-picker-executable = Pick the game executable
flow-heroic-picker-working-directory = Pick the working directory
flow-heroic-batch-runner-note = Windows games use the runner ye pick. Native games need no runner.
flow-heroic-windows-runner = Windows runner
flow-heroic-runner = Runner
flow-heroic-download-ge = Download the latest GE-Proton
flow-heroic-adopt-batch = Use Heroic prefixes in place (else copy 'em)
flow-heroic-adopt-single = Use the Heroic prefix in place (else copy it)
flow-heroic-desktop-batch = Nail up desktop entries
flow-heroic-batch-needs-key = SteamGridDB needs a configured key. Manual artwork be available in single-game import.
flow-heroic-name-exists = An environment with this name be already aboard.
flow-heroic-open-its-settings = Head to its settings
flow-heroic-executable = Executable
flow-heroic-browse-executable = Rummage fer the executable...
flow-heroic-arguments = Arguments
flow-heroic-arguments-unparsed = Heroic arguments need fixin': { $raw }
flow-heroic-one-argument = A single argument
flow-heroic-no-arguments = Nary an argument
flow-heroic-working-directory = Working directory
flow-heroic-browse-working-directory = Rummage fer the working directory...
flow-heroic-has-runner = Heroic has the runner { $name } at { $path }
flow-heroic-copy-runner = Copy the Heroic runner
flow-heroic-choose-proton = Pick a compatible Proton runner
flow-heroic-choose-wine = Pick a compatible Wine runner
flow-heroic-copy-blocked = The Heroic runner can't be copied: { $reason }
flow-heroic-next-review = Onward: Inspect
flow-heroic-import = Haul in
flow-heroic-discard-title = Toss this Heroic import draft?
flow-heroic-download-build = Download the { $name } build
flow-heroic-download-for-games =
    { $count ->
        [one] Download { $name } fer { $count } game
       *[other] Download { $name } fer { $count } games
    }

## The review. Lines name a setting and its value, like "Executable: path".

flow-heroic-review-runner = Runner: { $runner }
flow-heroic-review-executable = Executable: { $path }
flow-heroic-review-native-executable = Native executable: { $path }
flow-heroic-review-arguments = Arguments: { $arguments }
flow-heroic-review-cwd = Working directory: { $path }
flow-heroic-review-desktop-yes = Desktop entry: aye
flow-heroic-review-desktop-no = Desktop entry: nay
flow-heroic-review-prefix = Prefix: { $from } -> { $to }
flow-heroic-review-in-place = Use where it sits
flow-heroic-review-copy-prefix = Copy the prefix
flow-heroic-review-toggles = GameMode: { $gamemode }, MangoHud: { $mangohud }
flow-heroic-review-wayland = Wine Wayland: { $state }
flow-heroic-review-gamescope = Gamescope: { $state }
flow-heroic-gamescope-on = On { $arguments }
flow-heroic-review-environment = Environment: { $entry }
flow-heroic-on = On
flow-heroic-off = Off
flow-heroic-global-default = Use the global default
flow-heroic-hook-before = Before hook: { $path }
flow-heroic-hook-after = After hook: { $path }
flow-heroic-runs-scripts = runs scripts on launch
flow-heroic-anti-cheat = Heroic-managed anti-cheat runtime be not imported
flow-heroic-shares-prefix = Shares its prefix with: { $titles }
flow-heroic-batch-summary = { $ready } ready, { $already } already hauled in
flow-heroic-batch-already = Already hauled in: { $name }
flow-heroic-batch-ready = Ready to haul: { $title } -> { $name } ({ $how })
flow-heroic-how-native = native
flow-heroic-how-in-place = use where it sits
flow-heroic-how-copy = copy it
flow-heroic-batch-waiting = Waitin': { $title } - { $reason }
flow-heroic-batch-skipped = Passed over { $title }: { $reason }
flow-heroic-skip-arguments = Couldn't parse Heroic's launch arguments
flow-heroic-skip-proton = wants a Proton runner
flow-heroic-skip-wine = wants a Wine runner
flow-heroic-skip-taken = the name { $name } be taken

## Launch settings.

flow-heroic-launch-settings = Launch settings
flow-heroic-environment-variables = Environment variables (KEY=VALUE)
flow-heroic-clear-environment = Wipe the environment variables
flow-heroic-hdr = HDR (needs Wine Wayland)
flow-heroic-scope-game-width = Game width
flow-heroic-scope-game-height = Game height
flow-heroic-scope-output-width = Output width
flow-heroic-scope-output-height = Output height
flow-heroic-scope-fps = FPS limit
flow-heroic-scope-fps-unfocused = Unfocused FPS limit
flow-heroic-gamescope-invalid = Gamescope { $field } be invalid
flow-heroic-filter = Filter
flow-heroic-scaler = Scaler
flow-heroic-window = Window
flow-heroic-default = Default
flow-heroic-grab-cursor = Grab the cursor
flow-heroic-extra-arguments = Extra arguments fer gamescope

## Errors and progress. $problem is why a name is refused.

flow-heroic-runner-needed-windows = Pick or download a runner fer Windows games
flow-heroic-runner-needed = Pick or download a runner
flow-heroic-game-needed = Pick a Heroic game
flow-heroic-name-needed = Give the environment a name
flow-heroic-name-invalid = That environment name be invalid: { $problem }
flow-heroic-name-taken = { $name } already be aboard
flow-heroic-typed-argument = Add the typed argument before inspectin'
flow-heroic-typed-environment = Add the typed environment variable before inspectin'
flow-heroic-typed-gamescope = Add the typed gamescope argument before inspectin'
flow-heroic-arguments-unparsed-error = Heroic launcher arguments could not be parsed. Confirm the fixed argument chips or pick No arguments.
flow-heroic-finding = Findin' Heroic configuration...
flow-heroic-reading = Readin' Heroic games...
flow-heroic-inspecting = Inspectin' { $title }...
flow-heroic-checking-runners = Checkin' installed runners...
flow-heroic-checking-choices = Checkin' import choices...
flow-heroic-importing = Haulin' in...
flow-heroic-finalizing = Finalizin' desktop entries...
flow-heroic-finished = Haul complete
flow-heroic-art-issue = Hauled in with an artwork issue
flow-heroic-adding-art = Hauled in { $title }. Addin' artwork...
flow-heroic-installed = Installed { $name }. It stays installed if this haul be belayed.
flow-heroic-settings-changed-plan = Heroic settings changed. Inspect the refreshed plan before haulin' in.
flow-heroic-settings-changed-games = Heroic settings changed. Inspect the remainin' games again.
flow-heroic-batch-canceled = Batch haul belayed. Completed hauls remain.
flow-heroic-batch-finished = Batch haul complete
flow-heroic-art-registered = { $error } The environment be registered. Have another go at the artwork, or skip it.
flow-heroic-art-failed = Artwork failed: { $error }. The environment be registered. Have another go at the artwork, or skip it.
flow-heroic-desktop-entry = Desktop entry trouble: { $error }
flow-heroic-poster-failed = Trouble with the Heroic poster: { $error }
flow-heroic-from-heroic = Plundered from Heroic
flow-heroic-backfill = Heroic ID backfill trouble: { $error }
flow-heroic-import-canceled = Haul belayed
flow-heroic-imported = Hauled in { $name }
flow-heroic-imported-notes = Hauled in { $name } (with notes)
flow-heroic-importing-phase = Haulin' in { $title }: { $phase }
flow-heroic-importing-phase-of = ({ $position } o' { $count }) Haulin' in { $title }: { $phase }
flow-heroic-phase-art = addin' artwork
flow-heroic-phase-entries = finalizin' desktop entries
flow-heroic-phase-copying = copyin' prefix ({ $counts })
flow-heroic-phase-checking =
    { $count ->
        [one] checkin' prefix ({ $shown } file)
       *[other] checkin' prefix ({ $shown } files)
    }
flow-heroic-phase-finishing = finishin'
flow-heroic-files-of =
    { $total ->
        [one] { $copied } o' { $shown } file
       *[other] { $copied } o' { $shown } files
    }
flow-heroic-playtime-unreadable = Couldn't read the Heroic playtime: { $reason }
flow-heroic-playtime-not-recorded = Couldn't record the Heroic playtime: { $reason }
flow-heroic-copying-runner = Copyin' Heroic runner { $name }...
flow-heroic-downloading = Downloadin' { $provider }...
flow-heroic-runner-copying = Copyin' { $name } ({ $counts })
flow-heroic-runner-checking =
    { $count ->
        [one] Checkin' { $name } ({ $shown } file)
       *[other] Checkin' { $name } ({ $shown } files)
    }
flow-heroic-runner-finishing = Finishin' the copy o' { $name }
