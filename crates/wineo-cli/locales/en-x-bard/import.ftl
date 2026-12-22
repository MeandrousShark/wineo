# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Welcoming in forborne
import-canceled-period = Welcoming in forborne.
import-needs-terminal = guided import needeth a terminal; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = Dry run, nought was welcomed in.
import-prefix-imported = Welcomed in { $name }. Add targets with `wineo setup { $name }`
import-prefix-needs-terminal = guided import needeth a terminal; specify a source, -n <name>, and --runner <runner> for noninteractive import
import-invalid-name = unfit environment name `{ $name }`
import-already = Already welcomed in as { $name }.
import-imported = Welcomed in { $name }.
# $reason is core's English.
import-failed = { $name } hath failed: { $reason }
import-would-fail = { $name }: would come to naught: { $error }
import-imported-summary =
    { $total ->
        [one] Welcomed in { $done } of { $total } game.
       *[other] Welcomed in { $done } of { $total } games.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } came to naught: { $names }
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
import-steam-unreadable-manifest = a manifest that none can read
import-steam-not-found = Steam hath not been found.
import-steam-key-check-failed = Could not look upon the key: { $error }
import-steam-art-failed = SteamGridDB art could not be fetched: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } art could not be fetched: { $error }.
import-steam-bulk-needs-terminal = bulk Steam import needeth a terminal; pass --yes to pass by the confirmation
import-steam-needs-key = Add a Steam Web API key to welcome in games not brought hither.
import-steam-no-key = Add a Steam Web API key to behold games not brought hither.
import-steam-none = Steam hath no games to welcome in.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Forborne. Kept { $name }, proceed with `wineo setup { $name }`.
import-heroic-imported = Welcomed in { $name }. Add or amend targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic runner cannot be copied out: { $error }; pass --runner with a fitting host runner
import-heroic-needs-terminal = guided Heroic import needeth a terminal; use --list or specify --game, -n, and --runner
import-heroic-no-config = no Heroic configuration hath been found; pass --config-dir /path/to/heroic
import-heroic-several-configs = multiple Heroic configurations were found; choose one with --config-dir
# $origin is where the configuration came from, like Native or Flatpak.
import-heroic-source = Heroic's source: { $path } ({ $origin })
import-heroic-label-source = source
import-heroic-label-issue = issue
import-heroic-label-unresolved = unresolved
import-heroic-list-prefix = { "  " }prefix: { $path }
# $kind is a runner kind, like Proton or Wine.
import-heroic-list-runner = { "  " }runner: { $runner } ({ $kind })
import-heroic-list-exe = { "  " }exe: { $path }
import-heroic-no-sideloads = Heroic hath no sideloads fit to welcome in within { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = could not peruse Heroic's playtime: { $reason }
import-heroic-playtime-not-recorded = could not welcome in playtime from Heroic: { $reason }
import-heroic-log = Log of the welcoming in: { $path }
import-heroic-log-failed = could not write the log of the welcoming in: { $error }
import-heroic-needs-review = Heroic's launch settings must be reviewed; rerun with --interactive
import-heroic-invalid-settings = Heroic hath unfit launch settings that cannot be welcomed in automatically
import-heroic-unresolved = Heroic import still hath unsettled settings
import-heroic-runner-copied = Copied out Heroic runner { $runner } to { $path }
import-heroic-runner-kept = This runner copy is kept if the prefix welcoming in is forborne.
# $line is core's English.
import-heroic-runner-dependency = The runner's dependency: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = bulk Heroic import needeth a terminal; pass --yes to pass by the confirmation
import-heroic-would-offer-proton = Would offer to fetch the newest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not revealed: it needeth a Proton runner, which wineo would offer to fetch. Pass --runner to preview it.
       *[other] { $count } Windows games not revealed: they need a Proton runner, which wineo would offer to fetch. Pass --runner to preview them.
    }
import-heroic-no-proton = no Proton runner hath been brought hither; pass --runner or fetch one first
import-heroic-checking =
    { $count ->
        [one] Looking upon { $count } Heroic game...
       *[other] Looking upon { $count } Heroic games...
    }
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games are ready to welcome in.
import-heroic-skip-arguments = unfit launcher arguments
import-heroic-skip-proton = Proton runner, needeth --runner
import-heroic-skip-wine = Wine runner, needeth --runner
import-heroic-skip-taken = name `{ $name }` hath already been claimed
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
        [one] Would inscribe the Heroic id for { $count } extant environment: { $names }
       *[other] Would inscribe the Heroic id for { $count } extant environments: { $names }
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

heroic-label-arguments = arguments
heroic-label-dxvk = dxvk
heroic-label-env = env
heroic-label-error = error
heroic-label-esync = esync
heroic-label-esync-fsync = esync/fsync
heroic-label-exe = exe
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
        [one] { $count } changeful value
       *[other] { $count } changeful values
    }
heroic-esync-fsync = esync { $esync }, fsync { $fsync }
heroic-wayland-requested = sought
heroic-wayland-not-imported = not welcomed in
heroic-native = native
heroic-native-title = Welcome in { $title } as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } is a native game, so { $flag } may not be used
heroic-runner-copy = { $runner } (a copy of Heroic's)
heroic-anticheat-short = EAC/BattlEye runtimes are not welcomed in
heroic-anticheat = EAC and BattlEye runtimes are not welcomed in
heroic-omitted =
    { $count ->
        [one] { $count } unsupported setting passed by
       *[other] { $count } unsupported settings passed by
    }
heroic-dropped =
    { $count ->
        [one] { $count } managed conflict cast away
       *[other] { $count } managed conflicts cast away
    }
heroic-needs-attention = Heroic's settings want heed, behold -v
# $field is a Heroic setting, like disableUMU.
heroic-field-dropped = { $field } is cast away, wineo manageth it
heroic-hidden =
    { $count ->
        [one] { $count } more Heroic setting is not welcomed in, -v listeth them
       *[other] { $count } more Heroic settings are not welcomed in, -v listeth them
    }
heroic-prefix-adopted = { $path } (adopted, launches alter it)
heroic-prefix-left = { $path } (left where it lies)
heroic-setting = tuning
heroic-stays-in-place = { $path } (abideth in place)
heroic-global-gamemode = gamemode { $state }
heroic-gamemode = gamemode
# $settings are global settings, joined with commas.
heroic-global-applies = { $settings } hold sway unless overridden
# $place is a folder or heroic-tool.
heroic-links-into =
    { $count ->
        [one] { $count } prefix file pointeth into { $place }
       *[other] { $count } prefix files point into { $place }
    }
heroic-tool = the { $name } of Heroic

## Emulated games. $folder is a folder or file of games, $query what was
## typed, and $emulator an emulator's name.

roms-not-portable = Emulated games cannot be welcomed into a portable folder.
# $known are emulator ids, joined with commas.
roms-unknown-emulator = Emulator `{ $id }`, none can tell. Known: { $known }.
roms-no-emulators = wineo hath found no emulators.
roms-column-found = FOUND
roms-column-core = CORE
roms-column-system = SYSTEM
roms-column-folder = FOLDER
roms-column-file = FILE
roms-cores-for = Cores serving { $emulator }:
roms-cores-none = { "  " }nought found
# $what is one of the roms-what messages.
roms-flag-needs = { $flag } needeth { $what }
roms-needs-terminal = guided ROM import needeth a terminal; pass { $what }
roms-what-core = --core, bearing one of: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, for some games could be either
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a folder or file that holdeth games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to pass by the confirmation
roms-core-retroarch-only = --core is for RetroArch only.
roms-core-ambiguous = `{ $query }` matcheth more than one RetroArch core: { $cores }. Pass --core bearing its path.
roms-no-cores = No RetroArch cores were to be found.
roms-no-matching-core = No RetroArch core brought hither playeth the files in { $folder }.
roms-all-needs-folder = --all needeth a folder of games, not one game.
roms-game-no-match = --game `{ $query }` doth not match { $folder }.
roms-emulator-not-found = { $emulator } hath not been found. Bring it hither, or pass --exe PATH.
roms-core-no-retroarch = --core is for RetroArch only, and wineo hath found no RetroArch.
roms-no-emulators-pass = wineo hath found no emulators; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games were to be found in { $folder }.
roms-part-imported = { $count } already welcomed in
roms-part-unusable = { $count } cannot be welcomed in
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to welcome in within { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = could not welcome in: { $reason }
roms-cant-import-title = Could not welcome in { $title }: { $reason }
roms-bulk-needs-terminal = bulk ROM import needeth a terminal; pass --yes to pass by the confirmation
# $installed are cores, joined with commas.
roms-no-core-named = No RetroArch core named `{ $query }`. Brought hither: { $installed }.
roms-no-game-matches = No game in { $folder } matcheth `{ $query }`.
roms-game-ambiguous = `{ $query }` matcheth more than one game: { $files }. Pass one of those paths.
roms-unreadable-dir = could not peruse { $path }, passed by
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, core { $core }
roms-custom = bespoke
roms-ready = Ready to welcome in { $name }:
roms-review-game = game
roms-review-rom = rom
roms-review-emulator = emulator
roms-review-command = command
roms-review-tags = tags
roms-review-desktop = desktop
roms-review-art = art
roms-art-top-match = SteamGridDB, chief match
roms-batch-emulator = Emulator: { $emulator }
roms-batch-art = Art: SteamGridDB, chief match
roms-no-new-games = No new games to welcome in.
import-heroic-not-importable = Heroic game { $game } is not fit to welcome in

## The guided prefix import's questions.

import-where = Whence shall it be welcomed in?
import-where-label = Whence
import-where-prefix = An extant prefix
import-where-heroic = A Heroic game added by hand
import-where-steam = A game of Steam
import-where-gog = A game of GOG
import-where-epic = A game of Epic
import-where-roms = Games run by emulators
import-prefix-label = Extant prefix
import-prefix-not-a-directory = Choose an extant prefix directory
import-name-taken = `{ $name }` hath already been registered
import-as-question = Be it a sport or a program?
import-as-label = Sport or program
import-as-game = Sport
import-as-software = Program
import-mode-question = Copy it out, or use its original files?
import-mode-label = Manner
import-mode-copy = Copy it out into wineo
import-mode-adopt = Adopt in place (launches alter the original)
import-destination-label = Destination of the copy
import-cant = Could not welcome in: { $error }
import-arch-question = The prefix hath no architecture marker. Which architecture is it?
import-arch-label = Bodily make
import-ready = Ready to welcome in?
import-review-import = Welcome in
import-review-source = Exchange source
import-review-name = Exchange name
import-review-as = Exchange sport or program
import-review-mode = Exchange destination or manner
import-review-runner = Exchange runner
import-failed-error = Welcoming in hath failed: { $error }
import-download-proton = Fetch a Proton runner
# The review, guided or not. $kind is import-as-game or import-as-software,
# $selection the runner asked for and $runner the one it resolves to, and
# $layout and $arch core's names, like Proton and win64.
import-prefix-review-copy =
    Welcome in { $name }
      sport or program: { $kind }
      source: { $source }
      copy to: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-review-adopt =
    Welcome in { $name }
      sport or program: { $kind }
      source: { $source }
      adopt in place: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-idle = The game and launcher at the source must be idle. External game files and saves abide where they lie.
import-prefix-adopt-note = Later launches alter the original prefix. `rm --include-prefix` moveth that original to trash.
import-prefix-copy-note = The source prefix abideth in place. `rm --include-prefix` moveth the welcomed copy to trash.
import-continue-later = Welcomed in { $name }. Proceed later with `wineo setup { $name }`
import-set-up-now = Wilt thou set up launch targets now?
import-kept = Kept { $name } and its prefix. Proceed with `wineo setup { $name }`
import-kept-native = Kept { $name }. Proceed with `wineo setup { $name }`

## The guided Heroic import's questions, and its review's rows.

heroic-which-config = Which Heroic configuration should be welcomed in?
heroic-which-game = Which Heroic game wouldst thou have?
heroic-game-label = Sport
heroic-mode-question = How should the prefix be welcomed in?
heroic-mode-copy = Copy it out into wineo
heroic-mode-adopt = Adopt the original files where they lie
heroic-edit-mode = Prefix welcome manner
heroic-label-name = name
heroic-label-copy-to = copy to
heroic-label-desktop = desktop
heroic-label-art = art
heroic-yes = yea
heroic-no = nay
heroic-review-cwd-default = customary
heroic-review-adopt = adopt where it lies
heroic-review-close-first = Shut Heroic and the game first.
# What Enter does, after "Press Enter to".
heroic-review-enter = welcome in
heroic-edit-exe = Path to the executable
heroic-edit-exe-empty = The path to the executable must not be empty
heroic-edit-cwd = Working directory (empty for customary)
heroic-edit-args = Arguments to send forth
heroic-edit-env-how = Enter environment values as KEY=VALUE, one per line. An empty line keepeth the present values.
# Numbered after it, like "environment 1".
heroic-edit-env-item = thine environment
heroic-edit-gamemode = Wilt thou turn on GameMode?
heroic-edit-name = Name of the environment
# $reason is core's English for why there are no desktop entries here.
heroic-no-desktop = { $reason }.
heroic-edit-desktop = Wilt thou forge a desktop entry?
heroic-correct-args = Amend launcher arguments

## Heroic's runner. $runner is a runner's name and $path a folder.

heroic-runner-missing = Heroic runner is not brought hither
heroic-runner-copy-named = Copy it out: Heroic runner { $runner } from { $path }
heroic-runner-other = Choose another runner, brought hither or fetched
heroic-runner-selected-missing = Selected runner is not brought hither
heroic-runner-copy-from = Copy it out: Heroic runner from { $path }
heroic-runner-another = Elect another runner
# $reason is core's English.
heroic-runner-not-copyable = Heroic runner cannot be copied out: { $reason }. Choose a fitting host runner.
heroic-runner-name = Name of the wineo runner
heroic-runner-name-invalid = runner names may bear letters, digits, dots, dashes, and underscores
heroic-runner-name-alias = newest aliases are managed by wineo; choose a concrete runner name
heroic-runner-name-taken = runner `{ $runner }` hath already been brought hither

## Heroic's --all. $count is how many games, and $component DXVK or
## vkd3d-proton.

heroic-bulk-desktop = Wilt thou forge desktop entries for these games?
heroic-bulk-import =
    { $count ->
        [one] Wilt thou welcome in { $count } game?
       *[other] Wilt thou welcome in { $count } games?
    }
heroic-bulk-art = Wilt thou fetch art for these games?
heroic-bulk-ge-proton = No Proton runner hath been brought hither. Wilt thou fetch the newest GE-Proton?
heroic-bulk-build-latest =
    { $count ->
        [one] No matching { $component } build hath been brought hither for { $count } game. Fetch the newest release?
       *[other] No matching { $component } build hath been brought hither for { $count } games. Fetch the newest release?
    }
# $versions are the builds asked for, joined with commas, and $pinned how
# many there are.
heroic-bulk-build-exact =
    { $count ->
        [one]
            { $pinned ->
                [one] { $component } hath gone missing for { $count } game ({ $versions }). Fetch the exact requested version?
               *[other] { $component } hath gone missing for { $count } game ({ $versions }). Fetch the exact requested versions?
            }
       *[other]
            { $pinned ->
                [one] { $component } hath gone missing for { $count } games ({ $versions }). Fetch the exact requested version?
               *[other] { $component } hath gone missing for { $count } games ({ $versions }). Fetch the exact requested versions?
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
steam-review-art-fetch = Steam cache, and thereafter SteamGridDB
steam-review-art-cache = The cache of Steam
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
roms-core-in = { $core }, held in { $folder }
roms-core-label = Core engine
# $systems are the ids a game could be, joined with join-or.
roms-which-system = Some games could be { $systems }. Which be they?
roms-system-label = Realm
roms-which-emulator = Which emulator wouldst thou have?
roms-emulator-label = Mimic
roms-folder-label = Folder or file that holdeth games
roms-folder-missing = { $path } doth not exist
roms-which-game = Which game wouldst thou have?
roms-choice-all =
    { $count ->
        [one] Every one of { $count } game
       *[other] Every one of { $count } games
    }
