# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Import canceled
import-canceled-period = Import canceled.
import-needs-terminal = guided import needs a terminal; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = Dry run, nothing was imported.
import-prefix-imported = Imported { $name }. Add targets with `wineo setup { $name }`
import-prefix-needs-terminal = guided import needs a terminal; specify a source, -n <name>, and --runner <runner> for noninteractive import
import-invalid-name = invalid environment name `{ $name }`
import-already = Already imported as { $name }.
import-imported = Imported { $name }.
# $reason is core's English.
import-failed = Failed { $name }: { $reason }
import-would-fail = { $name }: would fail: { $error }
import-imported-summary =
    { $total ->
        [one] Imported { $done } of { $total } game.
       *[other] Imported { $done } of { $total } games.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } failed: { $names }
# $names are environments, joined with commas.
import-already-summary = { $count } already imported: { $names }

## Steam. $error is core's English.

import-steam-not-portable = Steam games can't be imported into a portable folder.
import-steam-needs-terminal = guided Steam import needs a terminal; pass --game <appid> or --all --yes
import-steam-column-app-id = APP ID
import-steam-column-title = TITLE
import-steam-column-size = SIZE
import-steam-column-state = STATE
import-steam-column-imported = IMPORTED
import-steam-unreadable-manifest = unreadable manifest
import-steam-not-found = Steam wasn't found.
import-steam-key-check-failed = Couldn't check the key: { $error }
import-steam-art-failed = SteamGridDB art couldn't be fetched: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } art couldn't be fetched: { $error }.
import-steam-bulk-needs-terminal = bulk Steam import needs a terminal; pass --yes to skip the confirmation
import-steam-needs-key = Add a Steam Web API key to import uninstalled games.
import-steam-no-key = Add a Steam Web API key to see uninstalled games.
import-steam-none = Steam has no games to import.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Canceled. Kept { $name }, continue with `wineo setup { $name }`.
import-heroic-imported = Imported { $name }. Add or edit targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic runner cannot be copied: { $error }; pass --runner with a compatible host runner
import-heroic-needs-terminal = guided Heroic import needs a terminal; use --list or specify --game, -n, and --runner
import-heroic-no-config = no Heroic configuration found; pass --config-dir /path/to/heroic
import-heroic-several-configs = multiple Heroic configurations found; choose one with --config-dir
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
import-heroic-no-sideloads = Heroic has no importable sideloads in { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = could not read Heroic's playtime: { $reason }
import-heroic-playtime-not-recorded = could not import playtime from Heroic: { $reason }
import-heroic-log = Import log: { $path }
import-heroic-log-failed = could not write the import log: { $error }
import-heroic-needs-review = Heroic launch settings need review; rerun with --interactive
import-heroic-invalid-settings = Heroic has invalid launch settings that cannot be imported automatically
import-heroic-unresolved = Heroic import still has unresolved settings
import-heroic-runner-copied = Copied Heroic runner { $runner } to { $path }
import-heroic-runner-kept = This runner copy is retained if the prefix import is canceled.
# $line is core's English.
import-heroic-runner-dependency = Runner dependency: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = bulk Heroic import needs a terminal; pass --yes to skip the confirmation
import-heroic-would-offer-proton = Would offer to download the latest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not shown: it needs a Proton runner, which wineo would offer to download. Pass --runner to preview it.
       *[other] { $count } Windows games not shown: they need a Proton runner, which wineo would offer to download. Pass --runner to preview them.
    }
import-heroic-no-proton = no Proton runner is installed; pass --runner or download one first
import-heroic-checking =
    { $count ->
        [one] Checking { $count } Heroic game...
       *[other] Checking { $count } Heroic games...
    }
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games are ready to import.
import-heroic-skip-arguments = invalid launcher arguments
import-heroic-skip-proton = Proton runner, needs --runner
import-heroic-skip-wine = Wine runner, needs --runner
import-heroic-skip-taken = name `{ $name }` is already taken
import-heroic-table-heading =
    { $count ->
        [one] Import { $count } Heroic game:
       *[other] Import { $count } Heroic games:
    }
import-heroic-table-heading-runner =
    { $count ->
        [one] Import { $count } Heroic game with { $runner }:
       *[other] Import { $count } Heroic games with { $runner }:
    }
import-heroic-row-skip = skip: { $reason }
import-heroic-row-scripts = runs launch scripts
import-heroic-row-warn = warn: { $warning }
import-heroic-already = Already imported: { $names }
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game canceled.
       *[other] { $count } games canceled.
    }
import-heroic-importing = Importing { $name }...
import-heroic-importing-done = { " " }done
import-heroic-importing-canceled = { " " }canceled
import-heroic-importing-failed = { " " }failed: { $error }
import-heroic-would-backfill =
    { $count ->
        [one] Would record the Heroic id for { $count } existing environment: { $names }
       *[other] Would record the Heroic id for { $count } existing environments: { $names }
    }
# $component is a component, like DXVK.
import-heroic-latest-build = the latest { $component }
# $build is a build, or import-heroic-latest-build.
import-heroic-would-offer-build =
    { $count ->
        [one] Would offer to download { $build } for { $count } game. Declining skips it.
       *[other] Would offer to download { $build } for { $count } games. Declining skips them.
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
heroic-on = on
heroic-off = off
heroic-none = none
# $args are gamescope's arguments.
heroic-on-with = on: { $args }
heroic-variables =
    { $count ->
        [one] { $count } variable
       *[other] { $count } variables
    }
heroic-esync-fsync = esync { $esync }, fsync { $fsync }
heroic-wayland-requested = requested
heroic-wayland-not-imported = not imported
heroic-native = native
heroic-native-title = Import { $title } as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } is a native game, so { $flag } can't be used
heroic-runner-copy = { $runner } (Heroic's copy)
heroic-anticheat-short = EAC/BattlEye runtimes aren't imported
heroic-anticheat = EAC and BattlEye runtimes aren't imported
heroic-omitted =
    { $count ->
        [one] { $count } unsupported setting omitted
       *[other] { $count } unsupported settings omitted
    }
heroic-dropped =
    { $count ->
        [one] { $count } managed conflict dropped
       *[other] { $count } managed conflicts dropped
    }
heroic-needs-attention = settings need attention, see -v
# $field is a Heroic setting, like disableUMU.
heroic-field-dropped = { $field } is dropped, wineo manages it
heroic-hidden =
    { $count ->
        [one] { $count } more Heroic setting is not imported, -v lists them
       *[other] { $count } more Heroic settings are not imported, -v lists them
    }
heroic-prefix-adopted = { $path } (adopted, launches modify it)
heroic-prefix-left = { $path } (left in place)
heroic-setting = setting
heroic-stays-in-place = { $path } (stays in place)
heroic-global-gamemode = gamemode { $state }
heroic-gamemode = gamemode
# $settings are global settings, joined with commas.
heroic-global-applies = { $settings } apply unless overridden
# $place is a folder or heroic-tool.
heroic-links-into =
    { $count ->
        [one] { $count } prefix file point into { $place }
       *[other] { $count } prefix files point into { $place }
    }
heroic-tool = Heroic's { $name }

## Emulated games. $folder is a folder or file of games, $query what was
## typed, and $emulator an emulator's name.

roms-not-portable = Emulated games can't be imported into a portable folder.
# $known are emulator ids, joined with commas.
roms-unknown-emulator = Unknown emulator `{ $id }`. Known: { $known }.
roms-no-emulators = wineo found no emulators.
roms-column-found = FOUND
roms-column-core = CORE
roms-column-system = SYSTEM
roms-column-folder = FOLDER
roms-column-file = FILE
roms-cores-for = Cores for { $emulator }:
roms-cores-none = { "  " }none found
# $what is one of the roms-what messages.
roms-flag-needs = { $flag } needs { $what }
roms-needs-terminal = guided ROM import needs a terminal; pass { $what }
roms-what-core = --core with one of: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, since some games could be either
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a folder or file of games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to skip the confirmation
roms-core-retroarch-only = --core is only for RetroArch.
roms-core-ambiguous = `{ $query }` matches more than one RetroArch core: { $cores }. Pass --core with its path.
roms-no-cores = No RetroArch cores were found.
roms-no-matching-core = No installed RetroArch core plays the files in { $folder }.
roms-all-needs-folder = --all needs a folder of games, not one game.
roms-game-no-match = --game `{ $query }` doesn't match { $folder }.
roms-emulator-not-found = { $emulator } wasn't found. Install it, or pass --exe PATH.
roms-core-no-retroarch = --core is only for RetroArch, and wineo found no RetroArch.
roms-no-emulators-pass = wineo found no emulators; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games found in { $folder }.
roms-part-imported = { $count } already imported
roms-part-unusable = { $count } can't be imported
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to import in { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = can't import: { $reason }
roms-cant-import-title = Can't import { $title }: { $reason }
roms-bulk-needs-terminal = bulk ROM import needs a terminal; pass --yes to skip the confirmation
# $installed are cores, joined with commas.
roms-no-core-named = No RetroArch core named `{ $query }`. Installed: { $installed }.
roms-no-game-matches = No game in { $folder } matches `{ $query }`.
roms-game-ambiguous = `{ $query }` matches more than one game: { $files }. Pass one of those paths.
roms-unreadable-dir = couldn't read { $path }, skipped
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, core { $core }
roms-custom = custom
roms-ready = Ready to import { $name }:
roms-review-game = game
roms-review-rom = rom
roms-review-emulator = emulator
roms-review-command = command
roms-review-tags = tags
roms-review-desktop = desktop
roms-review-art = art
roms-art-top-match = SteamGridDB, top match
roms-batch-emulator = Emulator: { $emulator }
roms-batch-art = Art: SteamGridDB, top match
roms-no-new-games = No new games to import.
import-heroic-not-importable = Heroic game { $game } is not importable

## The guided prefix import's questions.

import-where = Import from where?
import-where-label = Source
import-where-prefix = An existing prefix
import-where-heroic = A manually added Heroic game
import-where-steam = A Steam game
import-where-gog = A GOG game
import-where-epic = An Epic game
import-where-roms = Emulated games
import-prefix-label = Existing prefix
import-prefix-not-a-directory = Choose an existing prefix directory
import-name-taken = `{ $name }` is already registered
import-as-question = Is it a game or software?
import-as-label = Game or software
import-as-game = Game
import-as-software = Software
import-mode-question = Copy the prefix, or use its original files?
import-mode-label = Mode
import-mode-copy = Copy into wineo
import-mode-adopt = Adopt in place (launches modify the original)
import-destination-label = Copy destination
import-cant = Can't import: { $error }
import-arch-question = The prefix has no architecture marker. Which architecture is it?
import-arch-label = Architecture
import-ready = Ready to import?
import-review-import = Import
import-review-source = Change source
import-review-name = Change name
import-review-as = Change game or software
import-review-mode = Change destination or mode
import-review-runner = Change runner
import-failed-error = Import failed: { $error }
import-download-proton = Download a Proton runner
# The review, guided or not. $kind is import-as-game or import-as-software,
# $selection the runner asked for and $runner the one it resolves to, and
# $layout and $arch core's names, like Proton and win64.
import-prefix-review-copy =
    Import { $name }
      game or software: { $kind }
      source: { $source }
      copy to: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-review-adopt =
    Import { $name }
      game or software: { $kind }
      source: { $source }
      adopt in place: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-idle = The source game and launcher must be idle. External game files and saves stay where they are.
import-prefix-adopt-note = Later launches modify the original prefix. `rm --include-prefix` moves that original to trash.
import-prefix-copy-note = The source prefix stays in place. `rm --include-prefix` moves the imported copy to trash.
import-continue-later = Imported { $name }. Continue later with `wineo setup { $name }`
import-set-up-now = Set up launch targets now?
import-kept = Kept { $name } and its prefix. Continue with `wineo setup { $name }`
import-kept-native = Kept { $name }. Continue with `wineo setup { $name }`

## The guided Heroic import's questions, and its review's rows.

heroic-which-config = Which Heroic configuration should be imported?
heroic-which-game = Which Heroic game?
heroic-game-label = Game
heroic-mode-question = How should the prefix be imported?
heroic-mode-copy = Copy it into wineo
heroic-mode-adopt = Adopt the original files in place
heroic-edit-mode = Prefix import mode
heroic-label-name = name
heroic-label-copy-to = copy to
heroic-label-desktop = desktop
heroic-label-art = art
heroic-yes = yes
heroic-no = no
heroic-review-cwd-default = default
heroic-review-adopt = adopt in place
heroic-review-close-first = Close Heroic and the game first.
# What Enter does, after "Press Enter to".
heroic-review-enter = import
heroic-edit-exe = Executable path
heroic-edit-exe-empty = Executable path cannot be empty
heroic-edit-cwd = Working directory (empty for default)
heroic-edit-args = Launch arguments
heroic-edit-env-how = Enter environment values as KEY=VALUE, one per line. An empty line keeps the current values.
# Numbered after it, like "environment 1".
heroic-edit-env-item = environment
heroic-edit-gamemode = Enable GameMode?
heroic-edit-name = Environment name
# $reason is core's English for why there are no desktop entries here.
heroic-no-desktop = { $reason }.
heroic-edit-desktop = Create a desktop entry?
heroic-correct-args = Correct launcher arguments

## Heroic's runner. $runner is a runner's name and $path a folder.

heroic-runner-missing = Heroic runner is not installed
heroic-runner-copy-named = Copy Heroic runner { $runner } from { $path }
heroic-runner-other = Choose another installed or downloaded runner
heroic-runner-selected-missing = Selected runner is not installed
heroic-runner-copy-from = Copy Heroic runner from { $path }
heroic-runner-another = Choose another runner
# $reason is core's English.
heroic-runner-not-copyable = Heroic runner cannot be copied: { $reason }. Choose a compatible host runner.
heroic-runner-name = Wineo runner name
heroic-runner-name-invalid = runner names may use letters, digits, dots, dashes, and underscores
heroic-runner-name-alias = latest aliases are managed by wineo; choose a concrete runner name
heroic-runner-name-taken = runner `{ $runner }` is already installed

## Heroic's --all. $count is how many games, and $component DXVK or
## vkd3d-proton.

heroic-bulk-desktop = Create desktop entries for these games?
heroic-bulk-import =
    { $count ->
        [one] Import { $count } game?
       *[other] Import { $count } games?
    }
heroic-bulk-art = Fetch art for these games?
heroic-bulk-ge-proton = No Proton runner is installed. Download the latest GE-Proton?
heroic-bulk-build-latest =
    { $count ->
        [one] No matching { $component } build is installed for { $count } game. Download the latest release?
       *[other] No matching { $component } build is installed for { $count } games. Download the latest release?
    }
# $versions are the builds asked for, joined with commas, and $pinned how
# many there are.
heroic-bulk-build-exact =
    { $count ->
        [one]
            { $pinned ->
                [one] { $component } is missing for { $count } game ({ $versions }). Download the exact requested version?
               *[other] { $component } is missing for { $count } game ({ $versions }). Download the exact requested versions?
            }
       *[other]
            { $pinned ->
                [one] { $component } is missing for { $count } games ({ $versions }). Download the exact requested version?
               *[other] { $component } is missing for { $count } games ({ $versions }). Download the exact requested versions?
            }
    }

## The guided Steam import's questions and review. The review's labels are
## lined up in a column.

steam-which-game = Which Steam game?
# $app_id is the game's Steam id.
steam-choice-not-installed = { $title } ({ $app_id }, not installed)
steam-review-title = Ready to import { $name }:
steam-review-game = game
steam-review-state = state
steam-review-size = size
steam-review-launcher = launcher
steam-review-tags = tags
steam-review-desktop = desktop
steam-review-art = art
steam-review-game-value = { $title } ({ $app_id })
steam-review-off = off
steam-review-art-fetch = Steam cache, then SteamGridDB
steam-review-art-cache = Steam cache
steam-import-it = Import it?
steam-bulk-import =
    { $count ->
        [one] Import { $count } game?
       *[other] Import { $count } games?
    }

## The emulated games import's questions.

roms-which-core = Which core?
# A core in the "Which core?" list, when the same core sits in several
# folders.
roms-core-in = { $core } in { $folder }
roms-core-label = Core
# $systems are the ids a game could be, joined with join-or.
roms-which-system = Some games could be { $systems }. Which are they?
roms-system-label = System
roms-which-emulator = Which emulator?
roms-emulator-label = Emulator
roms-folder-label = Folder or file of games
roms-folder-missing = { $path } doesn't exist
roms-which-game = Which game?
roms-choice-all =
    { $count ->
        [one] All { $count } game
       *[other] All { $count } games
    }
