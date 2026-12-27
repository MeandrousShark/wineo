# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Import forborne
import-canceled-period = Import forborne.
import-needs-terminal = guided import needeth a terminal; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = Dry run, nought was welcomed in.
import-prefix-imported = Welcomed in { $name }. Add targets with `wineo setup { $name }`
import-prefix-needs-terminal = guided import needeth a terminal; specify a source, -n <name>, and --runner <runner> for noninteractive import
import-invalid-name = unfit environment name `{ $name }`
import-already = Already welcomed in as { $name }.
import-imported = Welcomed in { $name }.
# $reason is core's English.
import-failed = { $name } hath failed: { $reason }
import-would-fail = { $name }: would fail: { $error }
import-imported-summary =
    { $total ->
        [one] Welcomed in { $done } of { $total } game.
       *[other] Welcomed in { $done } of { $total } games.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } did fail: { $names }
# $names are environments, joined with commas.
import-already-summary = { $count } already welcomed in: { $names }

## Steam. $error is core's English.

import-steam-not-portable = Steam games cannot be welcomed into a portable folder.
import-steam-needs-terminal = guided Steam import needeth a terminal; pass --game <appid> or --all --yes
import-steam-column-app-id = APP ID
import-steam-column-title = TITLE
import-steam-column-size = SIZE
import-steam-column-state = STATE
import-steam-column-imported = IMPORTED
import-steam-unreadable-manifest = unreadable manifest
import-steam-not-found = Steam was nowhere found.
import-steam-key-check-failed = Could not look over the key: { $error }
import-steam-art-failed = SteamGridDB art could not be fetched: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } art could not be fetched: { $error }.
import-steam-bulk-needs-terminal = bulk Steam import needeth a terminal; pass --yes to pass by the confirmation
import-steam-needs-key = Add a Steam Web API key to welcome in uninstalled games.
import-steam-no-key = Add a Steam Web API key to behold uninstalled games.
import-steam-none = Steam hath no games to welcome in.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Forborne. Kept { $name }, proceed with `wineo setup { $name }`.
import-heroic-imported = Welcomed in { $name }. Add or amend targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic runner cannot be copied out: { $error }; pass --runner with a compatible host runner
import-heroic-needs-terminal = guided Heroic import needeth a terminal; use --list or specify --game, -n, and --runner
import-heroic-no-config = no Heroic configuration was found; pass --config-dir /path/to/heroic
import-heroic-several-configs = multiple Heroic configurations were found; choose one with --config-dir
# Where a Heroic configuration came from.
import-heroic-origin-native = Native
import-heroic-origin-explicit = Explicit
# What a game Heroic lists is, and what kind its runner is.
import-heroic-kind-native = Native
import-heroic-kind-browser = Browser
import-heroic-kind-system = System
import-heroic-kind-unknown = Unknown
# $origin is one of the origins above, or Flatpak.
import-heroic-source = Heroic source: { $path } ({ $origin })
import-heroic-label-source = source
import-heroic-label-issue = issue
import-heroic-label-unresolved = unresolved
import-heroic-list-prefix = { "  " }prefix: { $path }
# $kind is Wine, Proton, or one of the kinds above.
import-heroic-list-runner = { "  " }runner: { $runner } ({ $kind })
import-heroic-list-exe = { "  " }exe: { $path }
import-heroic-no-sideloads = Heroic hath no sideloads that can be welcomed in at { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = none could read Heroic's playtime: { $reason }
import-heroic-playtime-not-recorded = could not welcome in playtime from Heroic: { $reason }
import-heroic-log = Import log: { $path }
import-heroic-log-failed = could not inscribe the import log: { $error }
import-heroic-needs-review = Heroic's launch settings must be perused; rerun with --interactive
import-heroic-invalid-settings = Heroic hath unfit launch settings that cannot be welcomed in automatically
import-heroic-unresolved = Heroic import still hath unresolved settings
import-heroic-runner-copied = Copied out Heroic runner { $runner } to { $path }
import-heroic-runner-kept = This runner copy is kept, though the prefix import be forborne.
# $line is core's English.
import-heroic-runner-dependency = Runner dependency: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = bulk Heroic import needeth a terminal; pass --yes to pass by the confirmation
import-heroic-would-offer-proton = Would offer to fetch the newest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not revealed: it needeth a Proton runner, which wineo would offer to fetch. Pass --runner to preview it.
       *[other] { $count } Windows games not revealed: they need a Proton runner, which wineo would offer to fetch. Pass --runner to preview them.
    }
import-heroic-no-proton = no Proton runner is brought hither; pass --runner or fetch one first
import-heroic-checking =
    { $count ->
        [one] Looking over { $count } Heroic game...
       *[other] Looking over { $count } Heroic games...
    }
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games stand ready to be welcomed in.
import-heroic-skip-arguments = unfit launcher arguments
import-heroic-skip-proton = Proton runner, needeth --runner
import-heroic-skip-wine = Wine runner, needeth --runner
import-heroic-skip-taken = name `{ $name }` hath been taken already
import-heroic-table-heading =
    { $count ->
        [one] Welcome in { $count } Heroic game:
       *[other] Welcome in { $count } Heroic games:
    }
import-heroic-table-heading-runner =
    { $count ->
        [one] Welcome in { $count } Heroic game with { $runner }:
       *[other] Welcome in { $count } Heroic games with { $runner }:
    }
import-heroic-row-skip = pass by: { $reason }
import-heroic-row-scripts = runneth launch scripts
import-heroic-row-warn = beware: { $warning }
import-heroic-already = Already welcomed in: { $names }
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game forborne.
       *[other] { $count } games forborne.
    }
import-heroic-importing = Welcoming in { $name }...
import-heroic-importing-done = { " " }'tis done
import-heroic-importing-canceled = { " " }forborne
import-heroic-importing-failed = { " " }hath failed: { $error }
import-heroic-would-backfill =
    { $count ->
        [one] Would inscribe the Heroic id for { $count } environment already there: { $names }
       *[other] Would inscribe the Heroic id for { $count } environments already there: { $names }
    }
# $component is a component, like DXVK.
import-heroic-latest-build = the newest { $component }
# $build is a build, or import-heroic-latest-build.
import-heroic-would-offer-build =
    { $count ->
        [one] Would offer to fetch { $build } for { $count } game. Declining passes it by.
       *[other] Would offer to fetch { $build } for { $count } games. Declining passes them by.
    }

## Heroic's review blocks. Labels are names of settings.

heroic-label-after-hook = after hook
heroic-label-before-hook = before hook
heroic-label-arguments = arguments
heroic-label-dxvk = dxvk
heroic-label-env = env
heroic-label-error = error
heroic-label-esync = esync
heroic-label-esync-fsync = esync/fsync
heroic-label-exe = exe
heroic-label-external-files = external files
heroic-label-fsync = fsync
heroic-label-game-dir = game dir
heroic-label-gamemode = gamemode
heroic-label-gamescope = gamescope
heroic-label-global = global
heroic-label-kind = kind
heroic-label-links = links
heroic-label-mangohud = mangohud
heroic-label-prefix = prefix
heroic-label-review = review
heroic-label-runner = runner
heroic-label-runner-links = runner links
heroic-label-shared-prefix = shared prefix
heroic-label-vkd3d = vkd3d
heroic-label-warning = warning
heroic-label-wayland = wayland
heroic-label-working-dir = working dir
heroic-on = yea
heroic-off = nay
heroic-none = nought
# $args are gamescope's arguments.
heroic-on-with = yea: { $args }
heroic-variables =
    { $count ->
        [one] { $count } variable
       *[other] { $count } variables
    }
heroic-esync-fsync = esync { $esync }, fsync { $fsync }
heroic-wayland-requested = requested
heroic-wayland-not-imported = not welcomed in
heroic-native = native
heroic-native-title = Welcome in { $title } as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } is a native game, so { $flag } cannot be used
heroic-runner-copy = { $runner } (Heroic's copy)
heroic-anticheat-short = EAC/BattlEye runtimes are not welcomed in
heroic-anticheat = EAC and BattlEye runtimes are not welcomed in
heroic-omitted =
    { $count ->
        [one] { $count } unsupported setting left out
       *[other] { $count } unsupported settings left out
    }
heroic-dropped =
    { $count ->
        [one] { $count } managed conflict cast away
       *[other] { $count } managed conflicts cast away
    }
heroic-needs-attention = settings need thine attention, see -v
# $field is a Heroic setting, like disableUMU.
heroic-field-dropped = { $field } is cast away, wineo manageth it
heroic-hidden =
    { $count ->
        [one] { $count } further Heroic setting is not welcomed in, -v calleth their roll
       *[other] { $count } further Heroic settings are not welcomed in, -v calleth their roll
    }
heroic-prefix-adopted = { $path } (adopted, launches alter it)
heroic-prefix-left = { $path } (left where it lay)
heroic-setting = setting
heroic-stays-in-place = { $path } (stayeth in place)
heroic-global-gamemode = gamemode { $state }
heroic-gamemode = gamemode
# $settings are global settings, joined with commas.
heroic-global-applies = { $settings } apply, unless aught override them
# $place is a folder or heroic-tool.
heroic-links-into =
    { $count ->
        [one] { $count } prefix file pointeth into { $place }
       *[other] { $count } prefix files point into { $place }
    }
heroic-tool = Heroic's { $name }

## Emulated games. $folder is a folder or file of games, $query what was
## typed, and $emulator an emulator's name.

roms-not-portable = Emulated games cannot be welcomed into a portable folder.
# $known are emulator ids, joined with commas.
roms-unknown-emulator = Emulator `{ $id }` is unknown. Known: { $known }.
roms-no-emulators = wineo hath found no emulators.
roms-column-found = FOUND
roms-column-core = CORE
roms-column-system = SYSTEM
roms-column-folder = FOLDER
roms-column-file = FILE
roms-cores-for = Cores for { $emulator }:
roms-cores-none = { "  " }none to be found
# $what is one of the roms-what messages.
roms-flag-needs = { $flag } needeth { $what }
roms-needs-terminal = guided ROM import needeth a terminal; pass { $what }
roms-what-core = --core with one of: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, for some games could be either
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a folder or file of games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to pass by the confirmation
roms-core-retroarch-only = --core is for RetroArch only.
roms-core-ambiguous = `{ $query }` matcheth more than one RetroArch core: { $cores }. Pass --core with its path.
roms-no-cores = No RetroArch cores were to be found.
roms-no-matching-core = No installed RetroArch core playeth the files in { $folder }.
roms-all-needs-folder = --all needeth a folder of games, not one game.
roms-game-no-match = --game `{ $query }` doth not match { $folder }.
roms-emulator-not-found = { $emulator } was nowhere found. Bring it hither, or pass --exe PATH.
roms-core-no-retroarch = --core is for RetroArch only, and wineo hath found no RetroArch.
roms-no-emulators-pass = wineo hath found no emulators; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games were found in { $folder }.
roms-part-imported = { $count } already welcomed in
roms-part-unusable = { $count } cannot be welcomed in
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to welcome in from { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = cannot welcome in: { $reason }
roms-cant-import-title = Cannot welcome in { $title }: { $reason }
roms-bulk-needs-terminal = bulk ROM import needeth a terminal; pass --yes to pass by the confirmation
# $installed are cores, joined with commas.
roms-no-core-named = There is no RetroArch core named `{ $query }`. Installed: { $installed }.
roms-no-game-matches = No game in { $folder } matcheth `{ $query }`.
roms-game-ambiguous = `{ $query }` matcheth more than one game: { $files }. Pass one of those paths.
roms-unreadable-dir = could not read { $path }, passed by
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, core { $core }
roms-custom = custom
roms-ready = Ready to welcome in { $name }:
roms-review-game = game
roms-review-rom = rom
roms-review-emulator = emulator
roms-review-command = command
roms-review-tags = tags
roms-review-desktop = desktop
roms-review-art = art
roms-art-top-match = SteamGridDB, foremost match
roms-batch-emulator = Emulator: { $emulator }
roms-batch-art = Art: SteamGridDB, foremost match
roms-no-new-games = No new games to welcome in.
import-heroic-not-importable = Heroic game { $game } cannot be welcomed in

## The guided prefix import's questions.

import-where = Whence shall it be welcomed in?
import-where-label = Source
import-where-prefix = A prefix already there
import-where-heroic = A Heroic game added by hand
import-where-steam = A Steam game
import-where-gog = A GOG game
import-where-epic = An Epic game
import-where-roms = Emulated games
import-prefix-label = Prefix already there
import-prefix-not-a-directory = Choose a prefix directory that is already there
import-name-taken = `{ $name }` hath already been registered
import-as-question = Be it a game or software?
import-as-label = Game or software
import-as-game = Game
import-as-software = Software
import-mode-question = Copy the prefix out, or use its original files?
import-mode-label = Mode
import-mode-copy = Copy it out into wineo
import-mode-adopt = Adopt in place (launches alter the original)
import-destination-label = Copy destination
import-cant = Cannot welcome in: { $error }
import-arch-question = The prefix hath no architecture marker. Which architecture be it?
import-arch-label = Architecture
import-ready = Ready to welcome it in?
import-review-import = Welcome in
import-review-source = Exchange source
import-review-name = Exchange name
import-review-as = Exchange game or software
import-review-mode = Exchange destination or mode
import-review-runner = Exchange runner
import-failed-error = Import hath failed: { $error }
import-download-proton = Fetch a Proton runner
# The review, guided or not. $kind is import-as-game or import-as-software,
# $selection the runner asked for and $runner the one it resolves to, and
# $layout and $arch core's names, like Proton and win64.
import-prefix-review-copy =
    Welcome in { $name }
      game or software: { $kind }
      source: { $source }
      copy to: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-review-adopt =
    Welcome in { $name }
      game or software: { $kind }
      source: { $source }
      adopt in place: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-idle = The source game and launcher must needs be idle. External game files and saves stay where they lie.
import-prefix-adopt-note = Later launches alter the original prefix. `rm --include-prefix` moveth that original to trash.
import-prefix-copy-note = The source prefix stayeth in place. `rm --include-prefix` moveth the welcomed copy to trash.
import-continue-later = Welcomed in { $name }. Proceed hereafter with `wineo setup { $name }`
import-set-up-now = Wilt thou set up launch targets now?
import-kept = Kept { $name } and its prefix. Proceed with `wineo setup { $name }`
import-kept-native = Kept { $name }. Proceed with `wineo setup { $name }`

## The guided Heroic import's questions, and its review's rows.

heroic-which-config = Which Heroic configuration should be welcomed in?
heroic-which-game = Which Heroic game wouldst thou have?
heroic-game-label = Game
heroic-mode-question = How should the prefix be welcomed in?
heroic-mode-copy = Copy it out into wineo
heroic-mode-adopt = Adopt the original files where they lie
heroic-edit-mode = Prefix import mode
heroic-label-name = name
heroic-label-copy-to = copy to
heroic-label-desktop = desktop
heroic-label-art = art
heroic-yes = yea
heroic-no = nay
heroic-review-cwd-default = customary
heroic-review-adopt = adopt in place
heroic-review-close-first = Shut Heroic and the game first.
# What Enter does, after "Press Enter to".
heroic-review-enter = welcome in
heroic-edit-exe = Executable path
heroic-edit-exe-empty = Executable path must not be empty
heroic-edit-cwd = Working directory (empty for default)
heroic-edit-args = Launch arguments
heroic-edit-env-how = Give environment values as KEY=VALUE, one per line. An empty line keepeth the current values.
# Numbered after it, like "environment 1".
heroic-edit-env-item = environment
heroic-edit-gamemode = Wilt thou enable GameMode?
heroic-edit-name = Environment name
# $reason is core's English for why there are no desktop entries here.
heroic-no-desktop = { $reason }.
heroic-edit-desktop = Wilt thou forge a desktop entry?
heroic-correct-args = Set right the launcher arguments

## Heroic's runner. $runner is a runner's name and $path a folder.

heroic-runner-missing = Heroic runner is not brought hither
heroic-runner-copy-named = Copy out Heroic runner { $runner } from { $path }
heroic-runner-other = Elect another runner, installed or fetched
heroic-runner-selected-missing = Chosen runner is not brought hither
heroic-runner-copy-from = Copy out Heroic runner from { $path }
heroic-runner-another = Elect another runner
# $reason is core's English.
heroic-runner-not-copyable = Heroic runner cannot be copied out: { $reason }. Choose a compatible host runner.
heroic-runner-name = Wineo runner name
heroic-runner-name-invalid = runner names may hold letters, digits, dots, dashes, and underscores
heroic-runner-name-alias = latest aliases are wineo's to manage; choose a concrete runner name
heroic-runner-name-taken = runner `{ $runner }` is already brought hither

## Heroic's --all. $count is how many games, and $component DXVK or
## vkd3d-proton.

heroic-bulk-desktop = Wilt thou forge desktop entries for these games?
heroic-bulk-import =
    { $count ->
        [one] Wilt thou welcome in { $count } game?
       *[other] Wilt thou welcome in { $count } games?
    }
heroic-bulk-art = Wilt thou fetch art for these games?
heroic-bulk-ge-proton = No Proton runner is brought hither. Wilt thou fetch the newest GE-Proton?
heroic-bulk-build-latest =
    { $count ->
        [one] No matching { $component } build is brought hither for { $count } game. Fetch the newest release?
       *[other] No matching { $component } build is brought hither for { $count } games. Fetch the newest release?
    }
# $versions are the builds asked for, joined with commas, and $pinned how
# many there are.
heroic-bulk-build-exact =
    { $count ->
        [one]
            { $pinned ->
                [one] { $component } is absent for { $count } game ({ $versions }). Fetch the exact requested version?
               *[other] { $component } is absent for { $count } game ({ $versions }). Fetch the exact requested versions?
            }
       *[other]
            { $pinned ->
                [one] { $component } is absent for { $count } games ({ $versions }). Fetch the exact requested version?
               *[other] { $component } is absent for { $count } games ({ $versions }). Fetch the exact requested versions?
            }
    }

## The guided Steam import's questions and review. The review's labels are
## lined up in a column.

steam-which-game = Which Steam game wouldst thou have?
# $app_id is the game's Steam id.
steam-choice-not-installed = { $title } ({ $app_id }, not brought hither)
steam-review-title = Ready to welcome in { $name }:
steam-review-game = game
steam-review-state = state
steam-review-size = size
steam-review-launcher = launcher
steam-review-tags = tags
steam-review-desktop = desktop
steam-review-art = art
steam-review-game-value = { $title } ({ $app_id })
steam-review-off = nay
steam-review-art-fetch = Steam cache, then to SteamGridDB
steam-review-art-cache = Steam cache
steam-import-it = Wilt thou welcome it in?
steam-bulk-import =
    { $count ->
        [one] Wilt thou welcome in { $count } game?
       *[other] Wilt thou welcome in { $count } games?
    }

## The emulated games import's questions.

roms-which-core = Which core wouldst thou have?
# A core in the "Which core?" list, when the same core sits in several
# folders.
roms-core-in = { $core } in { $folder }
roms-core-label = Core
# $systems are the ids a game could be, joined with join-or.
roms-which-system = Some games could be { $systems }. Which be they?
roms-system-label = System
roms-which-emulator = Which emulator wouldst thou have?
roms-emulator-label = Emulator
roms-folder-label = Folder or file of games
roms-folder-missing = { $path } doth not exist
roms-which-game = Which game wouldst thou have?
roms-choice-all =
    { $count ->
        [one] All { $count } game
       *[other] All { $count } games
    }
