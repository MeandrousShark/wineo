# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Boardin' belayed
import-canceled-period = Boardin' belayed.
import-needs-terminal = a guided boardin' needs a terminal at the helm; use `wineo import prefix <path> -n <name> --runner <runner>` or list games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = A dry run, nothin' was brought aboard.
import-prefix-imported = Brought { $name } aboard. Add targets with `wineo setup { $name }`
import-prefix-needs-terminal = a guided boardin' needs a terminal at the helm; name a source, -n <name>, and --runner <runner> to board without questions
import-invalid-name = `{ $name }` ain't a fit name for an environment
import-already = Already aboard as { $name }.
import-imported = Brought { $name } aboard.
# $reason is core's English.
import-failed = { $name } ran aground: { $reason }
import-would-fail = { $name }: would run aground: { $error }
import-imported-summary =
    { $total ->
        [one] Brought { $done } o' { $total } game aboard.
       *[other] Brought { $done } o' { $total } games aboard.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } ran aground: { $names }
# $names are environments, joined with commas.
import-already-summary = { $count } already aboard: { $names }

## Steam. $error is core's English.

import-steam-not-portable = Steam games can't be brought aboard a portable folder.
import-steam-needs-terminal = a guided Steam boardin' needs a terminal at the helm; pass --game <appid> or --all --yes
import-steam-column-app-id = APP ID
import-steam-column-title = TITLE
import-steam-column-size = SIZE
import-steam-column-state = STATE
import-steam-column-imported = IMPORTED
import-steam-unreadable-manifest = manifest can't be made out
import-steam-not-found = Steam be nowhere to be found.
import-steam-key-check-failed = Couldn't test the key's mettle: { $error }
import-steam-art-failed = SteamGridDB art couldn't be hauled in: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } art couldn't be hauled in: { $error }.
import-steam-bulk-needs-terminal = a bulk Steam boardin' needs a terminal at the helm; pass --yes to skip the askin'
import-steam-needs-key = Add a Steam Web API key to bring aboard games not yet installed.
import-steam-none = Steam has no games to bring aboard.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Belayed. Kept { $name }, carry on with `wineo setup { $name }`.
import-heroic-imported = Brought { $name } aboard. Add or mend targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic's runner can't be copied aboard: { $error }; pass --runner with a fit runner from this ship
import-heroic-needs-terminal = a guided Heroic boardin' needs a terminal at the helm; use --list or name --game, -n, and --runner
import-heroic-no-config = no Heroic configuration be found; pass --config-dir /path/to/heroic
import-heroic-several-configs = more than one Heroic configuration be found; pick one with --config-dir
# $origin is where the configuration came from, like Native or Flatpak.
import-heroic-source = Heroic's port o' call: { $path } ({ $origin })
import-heroic-label-source = source
import-heroic-label-issue = issue
import-heroic-label-unresolved = unresolved
import-heroic-list-prefix = { "  " }prefix: { $path }
# $kind is a runner kind, like Proton or Wine.
import-heroic-list-runner = { "  " }runner: { $runner } ({ $kind })
import-heroic-list-exe = { "  " }exe: { $path }
import-heroic-no-sideloads = Heroic has no sideloads fit to bring aboard in { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = couldn't make out Heroic's playtime: { $reason }
import-heroic-playtime-not-recorded = couldn't bring the playtime over from Heroic: { $reason }
import-heroic-log = Boardin' log: { $path }
import-heroic-log-failed = couldn't write the boardin' log: { $error }
import-heroic-needs-review = Heroic's launch settings need a look; run again with --interactive
import-heroic-invalid-settings = Heroic has busted launch settings that can't be brought aboard on their own
import-heroic-unresolved = the Heroic boardin' still has settings nobody's settled
import-heroic-runner-copied = Copied Heroic's runner { $runner } to { $path }
import-heroic-runner-kept = This runner copy stays aboard even if the prefix boardin' be belayed.
# $line is core's English.
import-heroic-runner-dependency = The runner leans on: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = a bulk Heroic boardin' needs a terminal at the helm; pass --yes to skip the askin'
import-heroic-would-offer-proton = Would offer to haul down the latest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not shown: it needs a Proton runner, which wineo would offer to haul down. Pass --runner to have a look at it.
       *[other] { $count } Windows games not shown: they need a Proton runner, which wineo would offer to haul down. Pass --runner to have a look at 'em.
    }
import-heroic-no-proton = no Proton runner be aboard; pass --runner or haul one down first
import-heroic-checking = Checkin' { $count } Heroic games...
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games be ready to come aboard.
import-heroic-skip-arguments = busted launcher arguments
import-heroic-skip-proton = Proton runner, wants --runner
import-heroic-skip-wine = Wine runner, wants --runner
import-heroic-skip-taken = the name `{ $name }` be taken already
import-heroic-table-heading =
    { $count ->
        [one] Bring { $count } Heroic game aboard:
       *[other] Bring { $count } Heroic games aboard:
    }
import-heroic-table-heading-runner =
    { $count ->
        [one] Bring { $count } Heroic game aboard with { $runner }:
       *[other] Bring { $count } Heroic games aboard with { $runner }:
    }
import-heroic-row-skip = passin' over: { $reason }
import-heroic-row-scripts = fires its own launch scripts
import-heroic-row-warn = mark ye: { $warning }
import-heroic-already = Already aboard: { $names }
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game belayed.
       *[other] { $count } games belayed.
    }
import-heroic-importing = Bringin' { $name } aboard...
import-heroic-importing-done = { " " }aboard
import-heroic-importing-canceled = { " " }belayed
import-heroic-importing-failed = { " " }ran aground: { $error }
import-heroic-would-backfill =
    { $count ->
        [one] Would log the Heroic id for { $count } environment already aboard: { $names }
       *[other] Would log the Heroic id for { $count } environments already aboard: { $names }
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
heroic-wayland-not-imported = not brought aboard
heroic-native = native-born
heroic-native-title = Bring { $title } aboard as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } be a native game, so { $flag } be no use
heroic-runner-copy = { $runner } (Heroic's own copy)
heroic-anticheat-short = EAC/BattlEye runtimes don't come aboard
heroic-anticheat = EAC and BattlEye runtimes don't come aboard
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
heroic-setting = settin'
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

roms-not-portable = Emulated games can't be brought aboard a portable folder.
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
roms-needs-terminal = a guided ROM boardin' needs a terminal at the helm; pass { $what }
roms-what-core = --core with one o' these: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, since some games could be either one
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a folder or file o' games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to skip the askin'
roms-core-retroarch-only = --core be for RetroArch only.
roms-core-ambiguous = `{ $query }` matches more than one RetroArch core: { $cores }. Pass --core with its path.
roms-no-cores = Nary a RetroArch core was found.
roms-no-matching-core = No RetroArch core aboard plays the files in { $folder }.
roms-all-needs-folder = --all needs a folder o' games, not a lone game.
roms-game-no-match = --game `{ $query }` don't match { $folder }.
roms-emulator-not-found = { $emulator } be nowhere to be found. Install it, or pass --exe PATH.
roms-core-no-retroarch = --core be for RetroArch only, an' wineo found no RetroArch.
roms-no-emulators-pass = wineo found nary an emulator; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games found in { $folder }, not a one.
roms-part-imported = { $count } already aboard
roms-part-unusable = { $count } can't come aboard
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to bring aboard in { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = can't come aboard: { $reason }
roms-cant-import-title = Can't bring { $title } aboard: { $reason }
roms-bulk-needs-terminal = a bulk ROM boardin' needs a terminal at the helm; pass --yes to skip the askin'
# $installed are cores, joined with commas.
roms-no-core-named = No RetroArch core called `{ $query }`. Aboard: { $installed }.
roms-no-game-matches = No game in { $folder } be matchin' `{ $query }`.
roms-game-ambiguous = `{ $query }` matches more than one game: { $files }. Pass one o' those paths.
roms-unreadable-dir = couldn't make out { $path }, passed it over
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, core { $core }
roms-custom = homemade
roms-ready = Ready to bring { $name } aboard:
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
roms-no-new-games = No new games to bring aboard.
import-heroic-not-importable = Heroic game { $game } can't come aboard
