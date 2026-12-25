# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Haulin' in belayed
import-canceled-period = Haulin' in belayed.
import-needs-terminal = a guided haul-in needs a terminal at the helm; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = A dry run, nothin' was hauled in.
import-prefix-imported = Hauled in { $name }. Add targets with `wineo setup { $name }`
import-prefix-needs-terminal = a guided haul-in needs a terminal at the helm; name a source, -n <name>, and --runner <runner> to haul in without questions
import-invalid-name = `{ $name }` ain't a fit name for an environment
import-already = Already hauled in as { $name }.
import-imported = Hauled in { $name }.
# $reason is core's English.
import-failed = { $name } ran aground: { $reason }
import-would-fail = { $name }: would run aground: { $error }
import-imported-summary =
    { $total ->
        [one] Hauled in { $done } o' { $total } game.
       *[other] Hauled in { $done } o' { $total } games.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } ran aground: { $names }
# $names are environments, joined with commas.
import-already-summary = { $count } already hauled in: { $names }

## Steam. $error is core's English.

import-steam-not-portable = Steam games can't be hauled into a portable folder.
import-steam-needs-terminal = a guided Steam haul-in needs a terminal at the helm; pass --game <appid> or --all --yes
import-steam-column-app-id = APP ID
import-steam-column-title = TITLE
import-steam-column-size = SIZE
import-steam-column-state = STATE
import-steam-column-imported = IMPORTED
import-steam-unreadable-manifest = manifest can't be made out
import-steam-not-found = Steam be nowhere to be found.
import-steam-key-check-failed = Couldn't test the key's mettle: { $error }
import-steam-art-failed = SteamGridDB art couldn't be fetched aboard: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } art couldn't be fetched aboard: { $error }.
import-steam-bulk-needs-terminal = a bulk Steam haul-in needs a terminal at the helm; pass --yes to skip the askin'
import-steam-needs-key = Add a Steam Web API key to haul in games not yet installed.
import-steam-no-key = Add a Steam Web API key to spy games not yet aboard.
import-steam-none = Steam has no games to haul in.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Belayed. Kept { $name }, carry on with `wineo setup { $name }`.
import-heroic-imported = Hauled in { $name }. Add or mend targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic's runner can't be copied over: { $error }; pass --runner with a fit runner from this ship
import-heroic-needs-terminal = a guided Heroic haul-in needs a terminal at the helm; use --list or name --game, -n, and --runner
import-heroic-no-config = no Heroic configuration be found; pass --config-dir /path/to/heroic
import-heroic-several-configs = more than one Heroic configuration be found; pick one with --config-dir
# Where a Heroic configuration came from.
import-heroic-origin-native = Native
import-heroic-origin-explicit = Explicit
# What a game Heroic lists is, and what kind its runner is.
import-heroic-kind-native = Native
import-heroic-kind-browser = Browser
import-heroic-kind-system = System
import-heroic-kind-unknown = Unknown
# $origin is one of the origins above, or Flatpak.
import-heroic-source = Heroic's port o' call: { $path } ({ $origin })
import-heroic-label-source = source
import-heroic-label-issue = issue
import-heroic-label-unresolved = unresolved
import-heroic-list-prefix = { "  " }prefix: { $path }
# $kind is Wine, Proton, or one of the kinds above.
import-heroic-list-runner = { "  " }runner: { $runner } ({ $kind })
import-heroic-list-exe = { "  " }exe: { $path }
import-heroic-no-sideloads = Heroic has no sideloads fit to haul in at { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = couldn't make out Heroic's playtime: { $reason }
import-heroic-playtime-not-recorded = couldn't bring the playtime over from Heroic: { $reason }
import-heroic-log = Haul-in log: { $path }
import-heroic-log-failed = couldn't write the haul-in log: { $error }
import-heroic-needs-review = Heroic's launch settings need a look; run again with --interactive
import-heroic-invalid-settings = Heroic has busted launch settings that can't be hauled in on their own
import-heroic-unresolved = the Heroic haul-in still has settings nobody's settled
import-heroic-runner-copied = Copied Heroic's runner { $runner } to { $path }
import-heroic-runner-kept = This runner copy stays put even if the prefix haul-in be belayed.
# $line is core's English.
import-heroic-runner-dependency = The runner leans on: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = a bulk Heroic haul-in needs a terminal at the helm; pass --yes to skip the askin'
import-heroic-would-offer-proton = Would offer to haul down the latest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not shown: it needs a Proton runner, which wineo would offer to haul down. Pass --runner to have a look at it.
       *[other] { $count } Windows games not shown: they need a Proton runner, which wineo would offer to haul down. Pass --runner to have a look at 'em.
    }
import-heroic-no-proton = no Proton runner be aboard; pass --runner or haul one down first
import-heroic-checking =
    { $count ->
        [one] Havin' a look at { $count } Heroic game...
       *[other] Havin' a look at { $count } Heroic games...
    }
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games be ready to haul in.
import-heroic-skip-arguments = busted launcher arguments
import-heroic-skip-proton = Proton runner, wants --runner
import-heroic-skip-wine = Wine runner, wants --runner
import-heroic-skip-taken = the name `{ $name }` be taken already
import-heroic-table-heading =
    { $count ->
        [one] Haul in { $count } Heroic game:
       *[other] Haul in { $count } Heroic games:
    }
import-heroic-table-heading-runner =
    { $count ->
        [one] Haul in { $count } Heroic game with { $runner }:
       *[other] Haul in { $count } Heroic games with { $runner }:
    }
import-heroic-row-skip = passin' over: { $reason }
import-heroic-row-scripts = fires its own launch scripts
import-heroic-row-warn = mark ye: { $warning }
import-heroic-already = Already hauled in: { $names }
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game belayed.
       *[other] { $count } games belayed.
    }
import-heroic-importing = Haulin' in { $name }...
import-heroic-importing-done = { " " }hauled in
import-heroic-importing-canceled = { " " }belayed
import-heroic-importing-failed = { " " }ran aground: { $error }
import-heroic-would-backfill =
    { $count ->
        [one] Would log the Heroic id for { $count } environment already in the hold: { $names }
       *[other] Would log the Heroic id for { $count } environments already in the hold: { $names }
    }
# $component is a component, like DXVK.
import-heroic-latest-build = the newest { $component }
# $build is a build, or import-heroic-latest-build.
import-heroic-would-offer-build =
    { $count ->
        [one] Would offer to haul down { $build } for { $count } game. Sayin' nay passes it over.
       *[other] Would offer to haul down { $build } for { $count } games. Sayin' nay passes 'em over.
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
heroic-on = aye
heroic-off = nay
heroic-none = nary a one
# $args are gamescope's arguments.
heroic-on-with = aye: { $args }
heroic-variables =
    { $count ->
        [one] { $count } variable aboard
       *[other] { $count } variables aboard
    }
heroic-esync-fsync = esync { $esync }, fsync { $fsync }
heroic-wayland-requested = asked for
heroic-wayland-not-imported = not hauled in
heroic-native = native
heroic-native-title = Haul in { $title } as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } be a native game, so { $flag } be no use
heroic-runner-copy = { $runner } (Heroic's own copy)
heroic-anticheat-short = EAC/BattlEye runtimes don't get hauled in
heroic-anticheat = EAC and BattlEye runtimes don't get hauled in
heroic-omitted =
    { $count ->
        [one] { $count } unsupported settin' left ashore
       *[other] { $count } unsupported settin's left ashore
    }
heroic-dropped =
    { $count ->
        [one] { $count } managed quarrel thrown overboard
       *[other] { $count } managed quarrels thrown overboard
    }
heroic-needs-attention = settings need a look, see -v
# $field is a Heroic setting, like disableUMU.
heroic-field-dropped = { $field } be thrown overboard, wineo minds it
heroic-hidden =
    { $count ->
        [one] { $count } more Heroic settin' be left ashore, -v lists 'em
       *[other] { $count } more Heroic settin's be left ashore, -v lists 'em
    }
heroic-prefix-adopted = { $path } (adopted, launches change it)
heroic-prefix-left = { $path } (left where she lies)
heroic-setting = nameless settin'
heroic-stays-in-place = { $path } (stays where she lies)
heroic-global-gamemode = gamemode { $state }
heroic-gamemode = gamemode
# $settings are global settings, joined with commas.
heroic-global-applies = { $settings } hold unless overridden
# $place is a folder or heroic-tool.
heroic-links-into =
    { $count ->
        [one] { $count } prefix file points into { $place }
       *[other] { $count } prefix files point into { $place }
    }
heroic-tool = Heroic's own { $name }

## Emulated games. $folder is a folder or file of games, $query what was
## typed, and $emulator an emulator's name.

roms-not-portable = Emulated games can't be hauled into a portable folder.
# $known are emulator ids, joined with commas.
roms-unknown-emulator = No emulator called `{ $id }` sails these seas. Known ones: { $known }.
roms-no-emulators = wineo found nary an emulator.
roms-column-found = FOUND
roms-column-core = CORE
roms-column-system = SYSTEM
roms-column-folder = FOLDER
roms-column-file = FILE
roms-cores-for = Cores aboard { $emulator }:
roms-cores-none = { "  " }nary a one found
# $what is one of the roms-what messages.
roms-flag-needs = { $flag } be no use without { $what }
roms-needs-terminal = a guided ROM haul-in needs a terminal at the helm; pass { $what }
roms-what-core = --core with one o' these: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, since some games could be either one
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a folder or file o' games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to skip the askin'
roms-core-retroarch-only = --core be for RetroArch only.
roms-core-ambiguous = `{ $query }` be matchin' more than one RetroArch core: { $cores }. Hand over --core with its path.
roms-no-cores = Nary a RetroArch core was found.
roms-no-matching-core = No RetroArch core aboard plays the files in { $folder }.
roms-all-needs-folder = --all needs a folder o' games, not a lone game.
roms-game-no-match = --game `{ $query }` don't match { $folder }.
roms-emulator-not-found = { $emulator } be nowhere to be found. Install it, or pass --exe PATH.
roms-core-no-retroarch = --core be for RetroArch only, an' wineo found no RetroArch.
roms-no-emulators-pass = wineo found nary an emulator; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games found in { $folder }, not a one.
roms-part-imported = { $count } already hauled in
roms-part-unusable = { $count } can't be hauled in
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to haul in at { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = can't be hauled in: { $reason }
roms-cant-import-title = Can't haul in { $title }: { $reason }
roms-bulk-needs-terminal = a bulk ROM haul-in needs a terminal at the helm; pass --yes to skip the askin'
# $installed are cores, joined with commas.
roms-no-core-named = No RetroArch core called `{ $query }`. Aboard: { $installed }.
roms-no-game-matches = No game in { $folder } be matchin' `{ $query }`.
roms-game-ambiguous = `{ $query }` matches more than one game: { $files }. Pass one o' those paths.
roms-unreadable-dir = couldn't make out { $path }, passed it over
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, core { $core }
roms-custom = homemade
roms-ready = Ready to haul in { $name }:
roms-review-game = game
roms-review-rom = rom
roms-review-emulator = emulator
roms-review-command = command
roms-review-tags = tags
roms-review-desktop = desktop
roms-review-art = art
roms-art-top-match = SteamGridDB, the best match
roms-batch-emulator = Emulator: { $emulator }
roms-batch-art = Art: SteamGridDB, the best match
roms-no-new-games = No new games to haul in.
import-heroic-not-importable = Heroic game { $game } can't be hauled in

## The guided prefix import's questions.

import-where = Haul in from where?
import-where-label = From where
import-where-prefix = A prefix already there
import-where-heroic = A Heroic game added by hand
import-where-steam = A game from Steam
import-where-gog = A game from GOG
import-where-epic = A game from Epic
import-where-roms = Emulated games, a whole hold of 'em
import-prefix-label = The prefix already there
import-prefix-not-a-directory = Pick a prefix directory that's already there
import-name-taken = `{ $name }` be spoken for already
import-as-question = Be it a game or software?
import-as-label = Game or software, then
import-as-game = A game fer playin'
import-as-software = Some software
import-mode-question = Copy the prefix, or use its own files where they lie?
import-mode-label = Which way
import-mode-copy = Copy it into wineo
import-mode-adopt = Take it where it lies (launches change the original)
import-destination-label = Where the copy goes
import-cant = Can't haul it in: { $error }
import-arch-question = The prefix carries no architecture marker. Which architecture be it?
import-arch-label = Which architecture
import-ready = Ready to haul it in?
import-review-import = Haul in
import-review-source = Swap where it's from
import-review-name = Swap the name
import-review-as = Swap whether it be a game or software
import-review-mode = Swap where it goes, or how
import-review-runner = Swap the runner
import-failed-error = The haul came to grief: { $error }
import-download-proton = Haul down a Proton runner
# The review, guided or not. $kind is import-as-game or import-as-software,
# $selection the runner asked for and $runner the one it resolves to, and
# $layout and $arch core's names, like Proton and win64.
import-prefix-review-copy =
    Haul in { $name }
      game or software: { $kind }
      from: { $source }
      copy to: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-review-adopt =
    Haul in { $name }
      game or software: { $kind }
      from: { $source }
      take where it lies: { $destination }
      runner: { $selection } -> { $runner }
      layout: { $layout }, { $arch }
import-prefix-idle = The game it comes from and its launcher must lie quiet. Game files kept elsewhere, and saves, stay where they be.
import-prefix-adopt-note = Later launches change the original prefix. `rm --include-prefix` sends that original to the trash.
import-prefix-copy-note = The prefix it comes from stays where it be. `rm --include-prefix` sends the copy hauled in to the trash.
import-continue-later = Hauled in { $name }. Carry on later with `wineo setup { $name }`
import-set-up-now = Set up the launch targets now, then?
import-kept = Kept { $name } and its prefix. Carry on with `wineo setup { $name }`
import-kept-native = Kept { $name }. Carry on with `wineo setup { $name }`

## The guided Heroic import's questions, and its review's rows.

heroic-which-config = Which Heroic configuration should be hauled in?
heroic-which-game = Which Heroic game, then?
heroic-game-label = Which game
heroic-mode-question = How should the prefix come aboard?
heroic-mode-copy = Copy it aboard wineo
heroic-mode-adopt = Take the original files where they lie
heroic-edit-mode = How the prefix comes aboard
heroic-label-name = name
heroic-label-copy-to = copy to
heroic-label-desktop = desktop
heroic-label-art = art
heroic-yes = aye
heroic-no = nay
heroic-review-cwd-default = standard
heroic-review-adopt = take it where it lies
heroic-review-close-first = Close Heroic and the game first, matey, the both of 'em.
# What Enter does, after "Press Enter to".
heroic-review-enter = haul it in
heroic-edit-exe = The executable's path
heroic-edit-exe-empty = The executable's path can't be empty
heroic-edit-cwd = Working directory (nothin' for the standard one)
heroic-edit-args = Arguments to launch with
heroic-edit-env-how = Give environment values as KEY=VALUE, one to a line. An empty line keeps the ones there now.
# Numbered after it, like "environment 1".
heroic-edit-env-item = environment no.
heroic-edit-gamemode = Turn on GameMode?
heroic-edit-name = The environment's name
# $reason is core's English for why there are no desktop entries here.
heroic-no-desktop = No desktop entries here: { $reason }.
heroic-edit-desktop = Build a desktop entry?
heroic-correct-args = Mend the launcher arguments

## Heroic's runner. $runner is a runner's name and $path a folder.

heroic-runner-missing = Heroic's runner ain't aboard
heroic-runner-copy-named = Copy Heroic's runner { $runner } from { $path }
heroic-runner-other = Pick another runner, aboard or hauled down
heroic-runner-selected-missing = The runner ye picked ain't aboard
heroic-runner-copy-from = Copy Heroic's runner from { $path }
heroic-runner-another = Pick another runner
# $reason is core's English.
heroic-runner-not-copyable = Heroic's runner can't be copied: { $reason }. Pick a host runner that fits.
heroic-runner-name = The runner's name in wineo
heroic-runner-name-invalid = runner names may use letters, digits, dots, dashes, an' underscores, nothin' else
heroic-runner-name-alias = wineo minds the latest aliases itself; pick a runner's own name
heroic-runner-name-taken = runner `{ $runner }` be aboard already

## Heroic's --all. $count is how many games, and $component DXVK or
## vkd3d-proton.

heroic-bulk-desktop = Build desktop entries for these games?
heroic-bulk-import =
    { $count ->
        [one] Haul in { $count } game?
       *[other] Haul in { $count } games?
    }
heroic-bulk-art = Fetch art for these games, then?
heroic-bulk-ge-proton = No Proton runner be aboard. Haul down the latest GE-Proton?
heroic-bulk-build-latest =
    { $count ->
        [one] No { $component } build that fits be aboard for { $count } game. Haul down the latest release?
       *[other] No { $component } build that fits be aboard for { $count } games. Haul down the latest release?
    }
# $versions are the builds asked for, joined with commas, and $pinned how
# many there are.
heroic-bulk-build-exact =
    { $count ->
        [one]
            { $pinned ->
                [one] { $component } be missin' for { $count } game ({ $versions }). Haul down the very version asked for?
               *[other] { $component } be missin' for { $count } game ({ $versions }). Haul down the very versions asked for?
            }
       *[other]
            { $pinned ->
                [one] { $component } be missin' for { $count } games ({ $versions }). Haul down the very version asked for?
               *[other] { $component } be missin' for { $count } games ({ $versions }). Haul down the very versions asked for?
            }
    }

## The guided Steam import's questions and review. The review's labels are
## lined up in a column.

steam-which-game = Which Steam game, then?
# $app_id is the game's Steam id.
steam-choice-not-installed = { $title } ({ $app_id }, not aboard)
steam-review-title = Ready to haul in { $name }:
steam-review-game = game
steam-review-state = state
steam-review-size = size
steam-review-launcher = launcher
steam-review-tags = tags
steam-review-desktop = desktop
steam-review-art = art
steam-review-game-value = { $title } ({ $app_id })
steam-review-off = nay
steam-review-art-fetch = Steam's cache, then SteamGridDB
steam-review-art-cache = Steam's cache
steam-import-it = Haul it in?
steam-bulk-import =
    { $count ->
        [one] Haul in { $count } game?
       *[other] Haul in { $count } games?
    }

## The emulated games import's questions.

roms-which-core = Which core, then?
# A core in the "Which core?" list, when the same core sits in several
# folders.
roms-core-in = { $core } holed up in { $folder }
roms-core-label = Which core
# $systems are the ids a game could be, joined with join-or.
roms-which-system = Some games could be { $systems }. Which be they?
roms-system-label = Which system
roms-which-emulator = Which emulator, then?
roms-emulator-label = Which emulator
roms-folder-label = A folder or file o' games
roms-folder-missing = { $path } be nowhere to be found
roms-which-game = Which game, then?
roms-choice-all =
    { $count ->
        [one] The whole { $count } game
       *[other] All { $count } games, the whole hold
    }
