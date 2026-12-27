# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Make a twin
flow-clone-review = Weview
flow-clone-clone = Make a twin
flow-clone-discard-title = Toss this twin?
flow-clone-discard-note = Your twin name and destination will be lost.
flow-clone-picker-title = Choose a pwefix destination
flow-clone-source = Souwce: { $source }
flow-clone-name-label = New enviwonment name
flow-clone-name-placeholder = Name
flow-clone-destination-label = Optional pwefix destination
flow-clone-name-needed = Choose a name for the twin, pwease.
flow-clone-waiting = Waiting for the souwce to become idwe...
flow-clone-cloning = Making a twin enviwonment...
flow-clone-canceled-waiting = twin cancewed whiwe waiting for the souwce to become idwe
flow-clone-cloned = Made a twin of { $source } as { $name }.
flow-clone-review-heading = Make a twin of { $source } as { $name }
flow-clone-prefix = Pwefix: { $path }
flow-clone-runner = Wunner: { $runner } | wayout: { $layout }
flow-clone-targets = Tawgets: { $targets }
flow-clone-no-targets = (none)
flow-clone-external-files = Extewnal game fiwes stay in pwace. Keep the souwce and extewnal waunchers idwe duwing the copy.
flow-clone-native-files = Native twins copy the wegistwation and awt, and shawe the same game fiwes.
flow-clone-art-copied = Awtwowk will be copied.
flow-clone-art-none = No awtwowk is wegistewed.
flow-clone-resets = Pwaytime stawts at zewo. Desktop entwies are disabwed and the Heroic id is cweawed.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = Extewnal tawget stays in pwace: { $target }
flow-clone-literal-path = Witewal souwce path needs weview: { $path }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Sewect all
flow-import-grid-select-none = Sewect none
flow-import-grid-import =
    { $count ->
        [one] Impowt { $count } game
       *[other] Impowt { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Pwepawing awt... { $done } of { $total }

## The artwork draft the Add flows share. $kind is the kind of art (icon, grid, hero, or logo), $error what went wrong, $game a SteamGridDB game's name, $title the title searched for, $name an environment, $button the flow's last button, $warning a warning from the config, and $entry what the desktop entry said.

flow-artwork-title = Awtwowk
flow-artwork-intro = Cwick a tiwe to choose an image. All four are optional.
flow-artwork-tile-hero = Hewo
flow-artwork-tile-logo = Wogo
flow-artwork-tile-icon = Icon
flow-artwork-tile-grid = Poster
flow-artwork-hint-hero = Wide backgwound
flow-artwork-hint-logo = Title gwaphic
flow-artwork-hint-icon = Smol squawe
flow-artwork-hint-grid = Cover awt
flow-artwork-choose-image = Choose image
flow-artwork-remove = Wemove
flow-artwork-select = Sewect { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk
flow-artwork-show-paths = Enter a fiwe path instead
flow-artwork-hide-paths = Hide fiwe paths
flow-artwork-path-placeholder = Image fiwe path
flow-artwork-absolute-path = Enter an absowute fiwe path
flow-artwork-fetch-missing = Fetch missing awtwowk fwom SteamGridDB
flow-artwork-fetch-top-match = Fetch awt using the top SteamGridDB match
flow-artwork-fetch-off = Awt to fetch is off in Settings.
flow-artwork-no-key = Add a SteamGridDB key in Settings to fetch awt, or choose it after { $button }.
flow-artwork-needs-key = SteamGridDB fetching needs a configuwed key. Wocal awtwowk is awways avaiwabwe :3
flow-artwork-game-title = Game title
flow-artwork-search = Seawch
flow-artwork-searching = Seawching...
flow-artwork-no-matches = No matches found
flow-artwork-choose-match = Seawch SteamGridDB and choose a match, or tuwn fetching off
flow-artwork-checking = Peeking at { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk...
flow-artwork-checking-image = Peeking at image...
flow-artwork-fetching-kind = Fetching...
flow-artwork-from-steamgriddb = Fwom SteamGridDB
flow-artwork-none-found = No { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk found
flow-artwork-none-found-for = No { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk found for { $game }
flow-artwork-no-match = No awtwowk match for { $title }
flow-artwork-kind-error = { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    }: { $error }
flow-artwork-kind-label = { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    }
flow-artwork-could-not-store = Could not stowe { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    }: { $error }
flow-artwork-could-not-fetch = Could not fetch { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    }: { $error }
flow-artwork-fetch-failed = Awt fetching faiwed: { $error }
flow-artwork-warning = Heads up: { $warning }
flow-artwork-too-big = Awtwowk exceeds { $size }
flow-artwork-unsupported = Unsuppowted image fowmat for { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    }
flow-artwork-bad-size = Invawid image dimensions

## Why art or a target wasn't stored. The first three are what wasn't done, and follow what's said about the environment.

flow-artwork-not-stored = Awtwowk wasn't stowed.
flow-artwork-not-removed = Awtwowk wasn't wemoved.
flow-artwork-target-not-added = The tawget wasn't added.
flow-artwork-replaced = `{ $name }` was wepwaced. { $outcome }
flow-artwork-changed = `{ $name }` changed. { $outcome }
flow-artwork-entries-unreadable = library.toml can't be wead. The desktop entwies for `{ $name }` weren't updated.
flow-artwork-note = Awtwowk: { $error }
flow-artwork-with-entry = { $error }; desktop entwy: { $entry }

## Importing a prefix. $name is an environment's name, $path a folder or file, $kind the word Game or Software, $selection the runner as picked, $layout and $arch how the prefix is laid out, and $count a number of files or dependencies.

flow-prefix-title = Impowt pwefix
flow-prefix-review = Weview
flow-prefix-import = Impowt
flow-prefix-use-retained = Use wetained copy in pwace
flow-prefix-set-up-targets = Set up tawgets
flow-prefix-source-label = Souwce fowder
flow-prefix-source-placeholder = Path to Wine pwefix or Proton compatdata
flow-prefix-picker-source = Choose a pwefix fowder
flow-prefix-picker-destination = Choose a copy destination
flow-prefix-kind-label = Game or softwawe
flow-prefix-game = Game
flow-prefix-game-selected = Game (sewected)
flow-prefix-software = Softwawe
flow-prefix-software-selected = Softwawe (sewected)
flow-prefix-runner-label = Compatibwe wunner
flow-prefix-runner-placeholder = Choose a wunner
flow-prefix-in-place = Use in pwace
flow-prefix-in-place-selected = Use in pwace (sewected)
flow-prefix-copy = Copy
flow-prefix-copy-default = Copy (defauwt)
flow-prefix-in-place-warning = Later waunches will modify the owiginal pwefix.
flow-prefix-destination-label = Copy destination
flow-prefix-review-heading = Impowt { $name }
flow-prefix-kind-line = Game or softwawe: { $kind }
flow-prefix-source-line = Souwce: { $path }
flow-prefix-use-in-place-line = Use in pwace: { $path }
flow-prefix-runner-line = Wunner: { $selection } -> { $name }
flow-prefix-layout-line = Wayout: { $layout }, { $arch }
flow-prefix-idle-warning = The souwce game and extewnal wauncher must stay idwe duwing impowt. Extewnal game fiwes and saves stay where they are.
flow-prefix-arch-missing = Awchitectuwe was not detected. Choose one:
flow-prefix-arch-placeholder = Choose awchitectuwe
flow-prefix-no-arch = The pwefix has no awchitectuwe mawker. Choose win64 or win32 and weview again.
flow-prefix-retained-note = A compwete copy was wetained. Weview it with Use in pwace to wegister that fowder owo
flow-prefix-fields-needed = Choose a souwce, name, and wunner befowe weviewing.
flow-prefix-arch-needed = Choose the pwefix awchitectuwe befowe impowting.
flow-prefix-inspecting = Inspecting the pwefix...
flow-prefix-importing = Impowting pwefix...
flow-prefix-refreshing = Wefweshing desktop entwies...
flow-prefix-imported = Impowted { $name } :3
flow-prefix-imported-unnamed = Impowted enviwonment :3
flow-prefix-targets-note = Scan instawwed pwogwams and choose game tawgets now, or add them later in Settings.
flow-prefix-unnamed = Enviwonment
flow-prefix-fetch-failed = { $name } was impowted, but fetching its awtwowk faiwed >w<
flow-prefix-entry-failed = { $name } was impowted, but its desktop entwy could not be wefweshed.
flow-prefix-discard-title = Toss this impowt?
flow-prefix-discard-body = Your pwefix and name will be lost.

## Adding emulated games. $name is a game's environment, $title its title, $path a file or folder, $folder a folder, $source the emulator's name, $emulator an emulator as the page names it, $core a RetroArch core, $exe a program, $system a system's name, $tags a list of tags, $reason why something failed, and $done, $total, $count, and $position how many.

flow-emulated-title = Add emuwated games
flow-emulated-title-other = Emuwator fwom a fiwe
flow-emulated-title-custom = Custom emuwator
flow-emulated-title-folder = Fowder or fiwe of games
flow-emulated-title-core = Choose a RetroArch cowe
flow-emulated-title-system = Choose a system
flow-emulated-title-games = Choose games
flow-emulated-title-review = Weview impowt
flow-emulated-title-working = Impowting games
flow-emulated-title-finished = Impowt finished
flow-emulated-next = Onwawd
flow-emulated-import = Impowt
flow-emulated-looking-emulators = Wooking for emuwators...
flow-emulated-looking-cores = Wooking for RetroArch cowes...
flow-emulated-looking-games = Wooking for games...
flow-emulated-checking = Peeking at games...
flow-emulated-importing = Impowting games...
flow-emulated-none-found = wineo found no emuwators on this computer.
flow-emulated-other = Other...
flow-emulated-other-detail = An emuwator wineo knows, wun fwom a fiwe wike an AppImage
flow-emulated-custom = Custom
flow-emulated-custom-detail = Any emuwator, with the awguments and fiwe types you give
flow-emulated-which = Which emuwator is it?
flow-emulated-which-placeholder = Choose an emuwator
flow-emulated-which-needed = Choose which emuwator it is.
flow-emulated-emulator-file = Emuwator fiwe
flow-emulated-command = Command
flow-emulated-arguments = Awguments
flow-emulated-arguments-note = {"{rom}"} stands for the game. Quote an awgument that has spaces.
flow-emulated-file-types = Fiwe types
flow-emulated-system-optional = System (optional)
flow-emulated-system-note = Each game is tagged with the system.
flow-emulated-folder-or-file = Fowder or fiwe
flow-emulated-browse-folder = Go peek fowder...
flow-emulated-browse-file = Go peek fiwe...
flow-emulated-picker-emulator-file = Emuwator fiwe
flow-emulated-picker-emulator-program = Emuwator pwogwam
flow-emulated-picker-folder = Fowder of games
flow-emulated-picker-game-file = Game fiwe
flow-emulated-cores-note = These cowes pway the fiwes in the fowder.
flow-emulated-no-system = No system
flow-emulated-which-system = Some games could be { $systems }. Which are they?
flow-emulated-either = { $first } or { $second }
flow-emulated-either-many = { $rest }, or { $last }
flow-emulated-skipped = Couldn't wead { $path }, skipped >w<
flow-emulated-no-games = No games found in { $folder }.
flow-import-already-imported-tile = Awweady impowted as { $name }
flow-emulated-fullscreen = Stawt in fuwwscween
flow-import-art-disabled = Automatic awtwowk is disabwed in Gwobal Settings
flow-emulated-needs-key = SteamGridDB needs a configuwed key. Awt can be chosen after impowt.
flow-import-games = Games
flow-emulated-plan = { $name }: { $title }
flow-emulated-plan-system = { $name }: { $title } - { $system }
flow-import-source = Souwce: { $source }
flow-import-tags = Tags: { $tags }
flow-emulated-emulator = Emuwator: { $emulator }
flow-emulated-fullscreen-on = Fuwwscween: on
flow-emulated-fullscreen-off = Fuwwscween: off
flow-import-desktop-off = Desktop: off
flow-emulated-art-top-match = Awt: SteamGridDB, top match
flow-emulated-art-none = Awt: none
flow-import-already-imported = Awweady impowted as { $name } owo
flow-import-failed = Faiwed { $what }: { $reason }
flow-import-none-ready = No games are weady to impowt.
flow-import-canceled = Compweted impowts wemain after stopping :3
flow-emulated-with-core = { $emulator }, cowe { $core }
flow-emulated-custom-emulator = Custom ({ $exe })
flow-emulated-flatpak = { $emulator } (Flatpak)
flow-emulated-core-in-folder = { $core } in { $folder }
flow-emulated-portable-refusal = Emuwated games can't be impowted into a powtabwe fowder >.<
flow-emulated-file-needed = Enter the emuwator's fiwe.
flow-emulated-file-types-needed = Give at weast one fiwe type for the emuwator's games.
flow-emulated-folder-needed = Enter a fowder or fiwe of games.
flow-emulated-missing = { $path } doesn't exist ;w;
flow-emulated-no-cores = No RetroArch cowes were found.
flow-emulated-no-matching-core = No instawwed RetroArch cowe pways the fiwes in { $folder }.
flow-import-importing-one-of = ({ $position } of { $count }) Impowting { $title }...
flow-import-importing-one = Impowting { $title }...
flow-emulated-note = { $name }: { $note }
flow-import-art-canceled = Awtwowk cancewed
flow-import-report-imported =
    { $total ->
        [one] Impowted { $done } of { $total } game.
       *[other] Impowted { $done } of { $total } games.
    }
flow-import-report-already = { $count } awweady impowted: { $names }
flow-import-report-failed = { $count } faiwed: { $names }

## Importing from Steam. $id is a Steam app id, $name an environment, $title a game, $size a size or the words for not installed, $reason why something couldn't be read, and $source and $tags what the import records.

flow-steam-title-games = Choose Steam games
flow-steam-title-details = Impowt details
flow-steam-title-review = Weview Steam impowt
flow-steam-title-working = Impowting fwom Steam
flow-steam-title-finished = Steam impowt finished
flow-steam-review = Weview
flow-steam-import = Impowt
flow-steam-refresh = Wefwesh
flow-steam-reading = Weading Steam games...
flow-steam-checking = Peeking at Steam games...
flow-steam-importing = Impowting fwom Steam...
flow-steam-getting-owned = Getting owned games...
flow-steam-no-key = Add a Steam Web API key to see uninstawwed games.
flow-steam-open-settings = Open Settings
flow-steam-none-ready = No Steam games are weady to impowt.
flow-steam-size = Size: { $size }
flow-steam-not-installed = Not instawwed
flow-steam-plan = { $name }: { $title } ({ $id }) - { $size }
flow-steam-art-cache = Awt: Steam cache
flow-steam-import-name = Steam impowt
flow-steam-portable-refusal = Steam games can't be impowted into a powtabwe fowder ;-;
flow-steam-unreadable = Steam app { $id }: { $reason }
flow-steam-note-updating = Updating in Steam
flow-steam-note-installing = Instawwing in Steam
flow-steam-note-queued = Instaww queued
flow-steam-note-uninstalling = Uninstawwing

## Importing from Heroic. $title is a game, $name an environment, $path a file or folder, $origin how a Heroic config was found, $raw Heroic's launch arguments as written, $arguments launch arguments, $reason why something can't be done, $error what went wrong, $count and $ready and $already game counts, $copied, $total, and $shown file counts, and $state, $gamemode, and $mangohud the words On, Off, or Use global default.

flow-heroic-title-sources = Impowt fwom Heroic
flow-heroic-title-games = Choose Heroic games
flow-heroic-title-details = Impowt details
flow-heroic-title-review = Weview Heroic impowt
flow-heroic-title-working = Impowting fwom Heroic
flow-heroic-title-finished = Heroic impowt finished
flow-heroic-no-config = No Heroic configuwation was found automaticawwy. Choose its config fowder, pwease.
flow-heroic-origin-native = Native
flow-heroic-origin-flatpak = Flatpak
flow-heroic-origin-folder = Fowder
flow-heroic-source = { $origin }: { $path }
flow-heroic-browse-config = Go peek for Heroic config fowder...
flow-heroic-config-path = Config fowder path
flow-heroic-open-folder = Open fowder
flow-heroic-config-needed = Enter a Heroic config fowder
flow-heroic-picker-config = Heroic configuwation fowder
flow-heroic-picker-executable = Game executabwe
flow-heroic-picker-working-directory = Wowking diwectowy
flow-heroic-batch-runner-note = Windows games use the sewected wunner. Native games need no wunner.
flow-heroic-windows-runner = Windows wunner
flow-heroic-runner = Wunner
flow-heroic-adopt-batch = Use Heroic pwefixes in pwace (othewwise copy)
flow-heroic-adopt-single = Use Heroic pwefix in pwace (othewwise copy)
flow-heroic-desktop-batch = Cweate desktop entwies
flow-heroic-batch-needs-key = SteamGridDB needs a configuwed key. Manual awtwowk is avaiwabwe in singwe-game impowt.
flow-heroic-name-exists = An enviwonment with this name awweady exists ;w;
flow-heroic-open-its-settings = Open its settings
flow-heroic-executable = Executabwe
flow-heroic-browse-executable = Go peek executabwe...
flow-heroic-arguments = Awguments
flow-heroic-arguments-unparsed = Heroic awguments need cowwection: { $raw }
flow-heroic-one-argument = One awgument
flow-heroic-no-arguments = No awguments
flow-heroic-working-directory = Wowking diwectowy
flow-heroic-browse-working-directory = Go peek wowking diwectowy...
flow-heroic-next-review = Onwawd: Weview
flow-heroic-import = Impowt
flow-heroic-discard-title = Toss this Heroic impowt dwaft?
flow-heroic-download-for-games =
    { $count ->
        [one] Downwoad { $name } for { $count } game
       *[other] Downwoad { $name } for { $count } games
    }

## The review. Lines name a setting and its value, like "Executable: path".

flow-heroic-review-runner = Wunner: { $runner }
flow-heroic-review-executable = Executabwe: { $path }
flow-heroic-review-native-executable = Native executabwe: { $path }
flow-heroic-review-arguments = Awguments: { $arguments }
flow-heroic-review-cwd = Wowking diwectowy: { $path }
flow-heroic-review-desktop-yes = Desktop entwy: yes
flow-heroic-review-desktop-no = Desktop entwy: no
flow-heroic-review-prefix = Pwefix: { $from } -> { $to }
flow-heroic-review-in-place = Use in pwace
flow-heroic-review-copy-prefix = Copy pwefix
flow-heroic-review-toggles = GameMode: { $gamemode }, MangoHud: { $mangohud }
flow-heroic-review-wayland = Wine Wayland: { $state }
flow-heroic-review-gamescope = Gamescope: { $state }
flow-heroic-gamescope-on = On { $arguments }
flow-heroic-review-environment = Enviwonment: { $entry }
flow-heroic-on = On
flow-heroic-off = Off
flow-heroic-global-default = Use gwobal defauwt
flow-heroic-hook-before = Befowe hook: { $path }
flow-heroic-hook-after = After hook: { $path }
flow-heroic-runs-scripts = wuns waunch scwipts
flow-heroic-anti-cheat = Heroic-managed anti-cheat wuntime is not impowted
flow-heroic-shares-prefix = Shawes pwefix with: { $titles }
flow-heroic-batch-summary = { $ready } weady, { $already } awweady impowted
flow-heroic-batch-already = Awweady impowted: { $name }
flow-heroic-batch-ready = Weady: { $title } -> { $name } ({ $how })
flow-heroic-how-native = native
flow-heroic-how-in-place = use in pwace
flow-heroic-how-copy = copy
flow-heroic-batch-waiting = Waiting: { $title } - { $reason }
flow-heroic-batch-skipped = Skipped { $title }: { $reason }
flow-heroic-skip-arguments = Heroic's waunch awguments couldn't be pawsed
flow-heroic-skip-proton = needs a Proton wunner
flow-heroic-skip-wine = needs a Wine wunner
flow-heroic-skip-taken = the name { $name } is taken

## Launch settings.

flow-heroic-launch-settings = Waunch settings
flow-heroic-environment-variables = Enviwonment vawiabwes (KEY=VALUE)
flow-heroic-clear-environment = Cwear enviwonment vawiabwes
flow-heroic-hdr = HDR (wequiwes Wine Wayland)
flow-heroic-gamemode = GameMode
flow-heroic-mangohud = MangoHud
flow-heroic-wine-wayland = Wine Wayland
flow-heroic-gamescope = Gamescope
flow-heroic-scope-game-width = Game width
flow-heroic-scope-game-height = Game height
flow-heroic-scope-output-width = Output width
flow-heroic-scope-output-height = Output height
flow-heroic-scope-fps = FPS wimit
flow-heroic-scope-fps-unfocused = Unfocused FPS wimit
flow-heroic-gamescope-invalid = Invawid gamescope { $field }
flow-heroic-filter = Fiwter
flow-heroic-scaler = Scawer
flow-heroic-window = Window
flow-heroic-default = Defauwt
flow-heroic-grab-cursor = Gwab cuwsor
flow-heroic-extra-arguments = Extwa gamescope awguments

## Errors and progress. $problem is why a name is refused.

flow-heroic-runner-needed-windows = Choose or downwoad a wunner for Windows games
flow-heroic-runner-needed = Choose or downwoad a wunner
flow-heroic-game-needed = Choose a Heroic game
flow-heroic-name-needed = Enter an enviwonment name
flow-heroic-name-invalid = Invawid enviwonment name: { $problem }
flow-heroic-name-taken = { $name } awweady exists >.<
flow-heroic-typed-argument = Add the typed awgument befowe weviewing
flow-heroic-typed-environment = Add the typed enviwonment vawiabwe befowe weviewing
flow-heroic-typed-gamescope = Add the typed gamescope awgument befowe weviewing
flow-heroic-arguments-unparsed-error = Heroic wauncher awguments could not be pawsed. Confiwm cowwected awgument chips or choose No awguments.
flow-heroic-finding = Finding Heroic configuwation...
flow-heroic-reading = Weading Heroic games...
flow-heroic-inspecting = Inspecting { $title }...
flow-heroic-checking-runners = Peeking at instawwed wunners...
flow-heroic-checking-choices = Peeking at impowt choices...
flow-heroic-importing = Impowting...
flow-heroic-finalizing = Finawizing desktop entwies...
flow-heroic-finished = Impowt finished
flow-heroic-art-issue = Impowted with an awtwowk issue
flow-heroic-adding-art = Impowted { $title }. Adding awtwowk...
flow-heroic-settings-changed-plan = Heroic settings changed. Weview the wefweshed pwan befowe impowting owo
flow-heroic-settings-changed-games = Heroic settings changed. Weview the wemaining games again.
flow-heroic-batch-canceled = Batch impowt cancewed. Compweted impowts wemain.
flow-heroic-batch-finished = Batch impowt finished
flow-heroic-art-registered = { $error } The enviwonment is wegistewed. Twy again or skip awtwowk.
flow-heroic-art-failed = Awtwowk faiwed: { $error }. The enviwonment is wegistewed. Twy again or skip awtwowk.
flow-heroic-poster-failed = Heroic poster: { $error }
flow-heroic-from-heroic = Fwom Heroic
flow-heroic-backfill = Heroic ID backfill: { $error }
flow-heroic-import-canceled = Impowt cancewed
flow-heroic-imported = Impowted { $name } ^w^
flow-heroic-imported-notes = Impowted { $name } (with notes) :3
flow-heroic-importing-phase = Impowting { $title }: { $phase }
flow-heroic-importing-phase-of = ({ $position } of { $count }) Impowting { $title }: { $phase }
flow-heroic-phase-art = adding awtwowk
flow-heroic-phase-entries = finawizing desktop entwies
flow-heroic-phase-copying = copying pwefix ({ $counts })
flow-heroic-phase-checking =
    { $count ->
        [one] peeking at pwefix ({ $shown } fiwe)
       *[other] peeking at pwefix ({ $shown } fiwes)
    }
flow-heroic-phase-finishing = finishing
flow-heroic-files-of =
    { $total ->
        [one] { $copied } of { $shown } fiwe
       *[other] { $copied } of { $shown } fiwes
    }
flow-heroic-playtime-unreadable = Heroic pwaytime could not be wead: { $reason }
flow-heroic-playtime-not-recorded = Heroic pwaytime could not be wecowded: { $reason }
flow-heroic-copying-runner = Copying Heroic wunner { $name }...
flow-heroic-downloading = Downwoading { $provider }...
flow-heroic-runner-copying = Copying { $name } ({ $counts })
flow-heroic-runner-checking =
    { $count ->
        [one] Peeking at { $name } ({ $shown } fiwe)
       *[other] Peeking at { $name } ({ $shown } fiwes)
    }
flow-heroic-runner-finishing = Finishing copy of { $name }
