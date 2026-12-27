# import: prefixes, Heroic, Steam, GOG, Epic, and emulated games, outside
# their questions. $name is an environment.

import-canceled = Impowt cancewed
import-canceled-period = Impowt cancewed.
import-needs-terminal = guided impowt needs a tewminal; use `wineo import prefix <path> -n <name> --runner <runner>` or wist games with `wineo import heroic --list` or `wineo import steam --list`
import-dry-run = Dwy wun, nothing was impowted ^w^
import-prefix-imported = Impowted { $name }. Add tawgets with `wineo setup { $name }`
import-prefix-needs-terminal = guided impowt needs a tewminal; specify a souwce, -n <name>, and --runner <runner> for nonintewactive impowt
import-invalid-name = invawid enviwonment name `{ $name }`
import-already = Awweady impowted as { $name } owo
import-imported = Impowted { $name } :3
# $reason is core's English.
import-failed = Faiwed { $name }: { $reason }
import-would-fail = { $name }: would fail: { $error }
import-imported-summary =
    { $total ->
        [one] Impowted { $done } of { $total } game.
       *[other] Impowted { $done } of { $total } games.
    }
# $names are environments, joined with commas.
import-failed-summary = { $count } faiwed: { $names }
# $names are environments, joined with commas.
import-already-summary = { $count } awweady impowted: { $names }

## Steam. $error is core's English.

import-steam-not-portable = Steam games can't be impowted into a powtabwe fowder >.<
import-steam-needs-terminal = guided Steam impowt needs a tewminal; pass --game <appid> or --all --yes
import-steam-column-app-id = APP ID
import-steam-column-title = TITLE
import-steam-column-size = SIZE
import-steam-column-state = STATE
import-steam-column-imported = IMPOWTED
import-steam-unreadable-manifest = unweadabwe manifest
import-steam-not-found = Steam wasn't found ;w;
import-steam-key-check-failed = Couldn't check the key: { $error }
import-steam-art-failed = SteamGridDB awt couldn't be fetched: { $error }.
# $kind is an art kind, like cover.
import-steam-kind-art-failed = { $kind } awt couldn't be fetched: { $error }.
import-steam-bulk-needs-terminal = buwk Steam impowt needs a tewminal; pass --yes to skip the confiwmation
import-steam-needs-key = Add a Steam Web API key to impowt uninstawwed games.
import-steam-no-key = Add a Steam Web API key to see uninstawwed games.
import-steam-none = Steam has no games to impowt owo

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Cancewed. Kept { $name }, continue with `wineo setup { $name }`.
import-heroic-imported = Impowted { $name }. Add or edit tawgets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic wunner cannot be copied: { $error }; pass --runner with a compatibwe host wunner
import-heroic-needs-terminal = guided Heroic impowt needs a tewminal; use --list or specify --game, -n, and --runner
import-heroic-no-config = no Heroic configuwation found; pass --config-dir /path/to/heroic
import-heroic-several-configs = muwtipwe Heroic configuwations found; choose one with --config-dir
# Where a Heroic configuration came from.
import-heroic-origin-native = Native
import-heroic-origin-explicit = Expwicit
# What a game Heroic lists is, and what kind its runner is.
import-heroic-kind-native = Native
import-heroic-kind-browser = Bwowser
import-heroic-kind-system = System
import-heroic-kind-unknown = Dunno
# $origin is one of the origins above, or Flatpak.
import-heroic-source = Heroic souwce: { $path } ({ $origin })
import-heroic-label-source = souwce
import-heroic-label-issue = issue
import-heroic-label-unresolved = unwesowved
import-heroic-list-prefix = { "  " }pwefix: { $path }
# $kind is Wine, Proton, or one of the kinds above.
import-heroic-list-runner = { "  " }wunner: { $runner } ({ $kind })
import-heroic-list-exe = { "  " }exe: { $path }
import-heroic-no-sideloads = Heroic has no impowtabwe sidewoads in { $path }
# $reason is core's English.
import-heroic-playtime-unreadable = could not wead Heroic's pwaytime: { $reason }
import-heroic-playtime-not-recorded = could not impowt pwaytime fwom Heroic: { $reason }
import-heroic-log = Impowt log: { $path }
import-heroic-log-failed = could not wite the impowt log: { $error }
import-heroic-needs-review = Heroic waunch settings need weview; wewun with --interactive
import-heroic-invalid-settings = Heroic has invawid waunch settings that cannot be impowted automaticawwy ;w;
import-heroic-unresolved = Heroic impowt still has unwesowved settings
import-heroic-runner-copied = Copied Heroic wunner { $runner } to { $path }
import-heroic-runner-kept = This wunner copy is wetained if the pwefix impowt is cancewed owo
# $line is core's English.
import-heroic-runner-dependency = Wunner dependency: { $line }

## Heroic's --all.

import-heroic-bulk-needs-terminal = buwk Heroic impowt needs a tewminal; pass --yes to skip the confiwmation
import-heroic-would-offer-proton = Would offer to downwoad the watest GE-Proton.
import-heroic-hidden-windows =
    { $count ->
        [one] { $count } Windows game not shown: it needs a Proton wunner, which wineo would offer to downwoad. Pass --runner to pweview it.
       *[other] { $count } Windows games not shown: they need a Proton wunner, which wineo would offer to downwoad. Pass --runner to pweview them.
    }
import-heroic-no-proton = no Proton wunner is instawwed; pass --runner or downwoad one fiwst
import-heroic-checking =
    { $count ->
        [one] Peeking at { $count } Heroic game...
       *[other] Peeking at { $count } Heroic games...
    }
import-heroic-mode-adopt = adopt
import-heroic-mode-copy = copy
import-heroic-none-ready = No Heroic games are weady to impowt.
import-heroic-skip-arguments = invawid wauncher awguments
import-heroic-skip-proton = Proton wunner, needs --runner
import-heroic-skip-wine = Wine wunner, needs --runner
import-heroic-skip-taken = name `{ $name }` is awweady taken
import-heroic-table-heading =
    { $count ->
        [one] Impowt { $count } Heroic game:
       *[other] Impowt { $count } Heroic games:
    }
import-heroic-table-heading-runner =
    { $count ->
        [one] Impowt { $count } Heroic game with { $runner }:
       *[other] Impowt { $count } Heroic games with { $runner }:
    }
import-heroic-row-skip = skip: { $reason }
import-heroic-row-scripts = wuns waunch scwipts
import-heroic-row-warn = wawn: { $warning }
import-heroic-already = Awweady impowted: { $names }
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game cancewed.
       *[other] { $count } games cancewed.
    }
import-heroic-importing = Impowting { $name }...
import-heroic-importing-done = { " " }done
import-heroic-importing-canceled = { " " }cancewed
import-heroic-importing-failed = { " " }faiwed: { $error }
import-heroic-would-backfill =
    { $count ->
        [one] Would wecowd the Heroic id for { $count } existing enviwonment: { $names }
       *[other] Would wecowd the Heroic id for { $count } existing enviwonments: { $names }
    }
# $component is a component, like DXVK.
import-heroic-latest-build = the watest { $component }
# $build is a build, or import-heroic-latest-build.
import-heroic-would-offer-build =
    { $count ->
        [one] Would offer to downwoad { $build } for { $count } game. Decwining skips it.
       *[other] Would offer to downwoad { $build } for { $count } games. Decwining skips them.
    }

## Heroic's review blocks. Labels are names of settings.

heroic-label-after-hook = after hook
heroic-label-before-hook = befowe hook
heroic-label-arguments = awguments
heroic-label-dxvk = dxvk
heroic-label-env = env
heroic-label-error = ewwor
heroic-label-esync = esync
heroic-label-esync-fsync = esync/fsync
heroic-label-exe = exe
heroic-label-external-files = extewnal fiwes
heroic-label-fsync = fsync
heroic-label-game-dir = game dir
heroic-label-gamemode = gamemode
heroic-label-gamescope = gamescope
heroic-label-global = gwobal
heroic-label-kind = kind
heroic-label-links = links
heroic-label-mangohud = mangohud
heroic-label-prefix = pwefix
heroic-label-review = weview
heroic-label-runner = wunner
heroic-label-runner-links = wunner links
heroic-label-shared-prefix = shawed pwefix
heroic-label-vkd3d = vkd3d
heroic-label-warning = wawning
heroic-label-wayland = wayland
heroic-label-working-dir = wowking dir
heroic-on = on
heroic-off = off
heroic-none = none
# $args are gamescope's arguments.
heroic-on-with = on: { $args }
heroic-variables =
    { $count ->
        [one] { $count } vawiabwe
       *[other] { $count } vawiabwes
    }
heroic-esync-fsync = esync { $esync }, fsync { $fsync }
heroic-wayland-requested = wequested
heroic-wayland-not-imported = not impowted
heroic-native = native
heroic-native-title = Impowt { $title } as { $name }
# $flag is a flag, like --runner.
heroic-native-flag = { $title } is a native game, so { $flag } can't be used owo
heroic-runner-copy = { $runner } (Heroic's copy)
heroic-anticheat-short = EAC/BattlEye wuntimes aren't impowted
heroic-anticheat = EAC and BattlEye wuntimes aren't impowted
heroic-omitted =
    { $count ->
        [one] { $count } unsuppowted setting omitted
       *[other] { $count } unsuppowted settings omitted
    }
heroic-dropped =
    { $count ->
        [one] { $count } managed confwict dwopped
       *[other] { $count } managed confwicts dwopped
    }
heroic-needs-attention = settings need attention, see -v
# $field is a Heroic setting, like disableUMU.
heroic-field-dropped = { $field } is dwopped, wineo manages it
heroic-hidden =
    { $count ->
        [one] { $count } mowe Heroic setting is not impowted, -v wists them
       *[other] { $count } mowe Heroic settings are not impowted, -v wists them
    }
heroic-prefix-adopted = { $path } (adopted, waunches modify it)
heroic-prefix-left = { $path } (left in pwace)
heroic-setting = setting
heroic-stays-in-place = { $path } (stays in pwace)
heroic-global-gamemode = gamemode { $state }
heroic-gamemode = gamemode
# $settings are global settings, joined with commas.
heroic-global-applies = { $settings } appwy unwess ovewwidden
# $place is a folder or heroic-tool.
heroic-links-into =
    { $count ->
        [one] { $count } pwefix fiwe point into { $place }
       *[other] { $count } pwefix fiwes point into { $place }
    }
heroic-tool = Heroic's { $name }

## Emulated games. $folder is a folder or file of games, $query what was
## typed, and $emulator an emulator's name.

roms-not-portable = Emuwated games can't be impowted into a powtabwe fowder >.<
# $known are emulator ids, joined with commas.
roms-unknown-emulator = Unknown emuwator `{ $id }`. Known: { $known }.
roms-no-emulators = Oh noes, wineo found no emuwators.
roms-column-found = FOUND
roms-column-core = COWE
roms-column-system = SYSTEM
roms-column-folder = FOWDER
roms-column-file = FIWE
roms-cores-for = Cowes for { $emulator }:
roms-cores-none = { "  " }none found
# $what is one of the roms-what messages.
roms-flag-needs = { $flag } needs { $what }
roms-needs-terminal = guided ROM impowt needs a tewminal; pass { $what }
roms-what-core = --core with one of: { $cores }
# $systems are system ids, joined with " or --system ".
roms-what-system = --system { $systems }, since some games could be either
roms-what-emulator = --emulator ID or --custom EXE
roms-what-folder = a fowder or fiwe of games
roms-what-game-dry-run = --game NAME or --all
roms-what-game = --game NAME, --all, or --list
roms-what-yes = --yes to skip the confiwmation
roms-core-retroarch-only = --core is onwy for RetroArch.
roms-core-ambiguous = `{ $query }` matches mowe than one RetroArch cowe: { $cores }. Pass --core with its path.
roms-no-cores = No RetroArch cowes were found ;-;
roms-no-matching-core = No instawwed RetroArch cowe pways the fiwes in { $folder }.
roms-all-needs-folder = --all needs a fowder of games, not one game >w<
roms-game-no-match = --game `{ $query }` doesn't match { $folder }.
roms-emulator-not-found = { $emulator } wasn't found. Instaww it, or pass --exe PATH.
roms-core-no-retroarch = --core is onwy for RetroArch, and wineo found no RetroArch.
roms-no-emulators-pass = wineo found no emuwators; pass --emulator ID --exe PATH or --custom EXE
roms-no-games = No games found in { $folder }.
roms-part-imported = { $count } awweady impowted
roms-part-unusable = { $count } can't be impowted
# $parts are roms-part messages, joined with commas.
roms-nothing-to-import = No games to impowt in { $folder }: { $parts }.
# $reason is core's English.
roms-cant-import = can't impowt: { $reason }
roms-cant-import-title = Can't impowt { $title }: { $reason }
roms-bulk-needs-terminal = buwk ROM impowt needs a tewminal; pass --yes to skip the confiwmation
# $installed are cores, joined with commas.
roms-no-core-named = No RetroArch cowe named `{ $query }`. Instawwed: { $installed }.
roms-no-game-matches = No game in { $folder } matches `{ $query }`.
roms-game-ambiguous = `{ $query }` matches mowe than one game: { $files }. Pass one of those paths.
roms-unreadable-dir = couldn't wead { $path }, skipped
# $core is a RetroArch core's name.
roms-emulator-core = { $emulator }, cowe { $core }
roms-custom = custom
roms-ready = Weady to impowt { $name }:
roms-review-game = game
roms-review-rom = wom
roms-review-emulator = emuwator
roms-review-command = command
roms-review-tags = tags
roms-review-desktop = desktop
roms-review-art = awt
roms-art-top-match = SteamGridDB, top match
roms-batch-emulator = Emuwator: { $emulator }
roms-batch-art = Awt: SteamGridDB, top match
roms-no-new-games = No new games to impowt owo
import-heroic-not-importable = Heroic game { $game } is not impowtabwe

## The guided prefix import's questions.

import-where = Impowt fwom where?
import-where-label = Souwce
import-where-prefix = An existing pwefix
import-where-heroic = A manuawwy added Heroic game
import-where-steam = A Steam game
import-where-gog = A GOG game
import-where-epic = An Epic game
import-where-roms = Emuwated games
import-prefix-label = Existing pwefix
import-prefix-not-a-directory = Choose an existing pwefix diwectowy
import-name-taken = `{ $name }` is awweady wegistewed >.<
import-as-question = Is it a game or softwawe?
import-as-label = Game or softwawe
import-as-game = Game
import-as-software = Softwawe
import-mode-question = Copy the pwefix, or use its owiginal fiwes?
import-mode-label = Mode
import-mode-copy = Copy into wineo
import-mode-adopt = Adopt in pwace (waunches modify the owiginal)
import-destination-label = Copy destination
import-cant = Can't impowt: { $error }
import-arch-question = The pwefix has no awchitectuwe mawker. Which awchitectuwe is it?
import-arch-label = Awchitectuwe
import-ready = Weady to impowt?
import-review-import = Impowt
import-review-source = Change souwce
import-review-name = Change name
import-review-as = Change game or softwawe
import-review-mode = Change destination or mode
import-review-runner = Change wunner
import-failed-error = Impowt faiwed: { $error }
import-download-proton = Downwoad a Proton wunner
# The review, guided or not. $kind is import-as-game or import-as-software,
# $selection the runner asked for and $runner the one it resolves to, and
# $layout and $arch core's names, like Proton and win64.
import-prefix-review-copy =
    Impowt { $name }
      game or softwawe: { $kind }
      souwce: { $source }
      copy to: { $destination }
      wunner: { $selection } -> { $runner }
      wayout: { $layout }, { $arch }
import-prefix-review-adopt =
    Impowt { $name }
      game or softwawe: { $kind }
      souwce: { $source }
      adopt in pwace: { $destination }
      wunner: { $selection } -> { $runner }
      wayout: { $layout }, { $arch }
import-prefix-idle = The souwce game and wauncher must be idwe. Extewnal game fiwes and saves stay where they are.
import-prefix-adopt-note = Later waunches modify the owiginal pwefix. `rm --include-prefix` moves that owiginal to twash.
import-prefix-copy-note = The souwce pwefix stays in pwace. `rm --include-prefix` moves the impowted copy to twash.
import-continue-later = Impowted { $name }. Continue later with `wineo setup { $name }`
import-set-up-now = Set up waunch tawgets now?
import-kept = Kept { $name } and its pwefix. Continue with `wineo setup { $name }`
import-kept-native = Kept { $name }. Continue with `wineo setup { $name }`

## The guided Heroic import's questions, and its review's rows.

heroic-which-config = Which Heroic configuwation should be impowted?
heroic-which-game = Which Heroic game?
heroic-game-label = Game
heroic-mode-question = How should the pwefix be impowted?
heroic-mode-copy = Copy it into wineo
heroic-mode-adopt = Adopt the owiginal fiwes in pwace
heroic-edit-mode = Pwefix impowt mode
heroic-label-name = name
heroic-label-copy-to = copy to
heroic-label-desktop = desktop
heroic-label-art = awt
heroic-yes = yes
heroic-no = no
heroic-review-cwd-default = defauwt
heroic-review-adopt = adopt in pwace
heroic-review-close-first = Cwose Heroic and the game fiwst, pwease.
# What Enter does, after "Press Enter to".
heroic-review-enter = impowt
heroic-edit-exe = Executabwe path
heroic-edit-exe-empty = Executabwe path cannot be empty
heroic-edit-cwd = Wowking diwectowy (empty for defauwt)
heroic-edit-args = Waunch awguments
heroic-edit-env-how = Enter enviwonment vawues as KEY=VALUE, one per line. An empty line keeps the cuwwent vawues.
# Numbered after it, like "environment 1".
heroic-edit-env-item = enviwonment
heroic-edit-gamemode = Enabwe GameMode?
heroic-edit-name = Enviwonment name
# $reason is core's English for why there are no desktop entries here.
heroic-no-desktop = { $reason }.
heroic-edit-desktop = Cweate a desktop entwy?
heroic-correct-args = Cowwect wauncher awguments

## Heroic's runner. $runner is a runner's name and $path a folder.

heroic-runner-missing = Heroic wunner is not instawwed
heroic-runner-copy-named = Copy Heroic wunner { $runner } fwom { $path }
heroic-runner-other = Choose another instawwed or downwoaded wunner
heroic-runner-selected-missing = Sewected wunner is not instawwed
heroic-runner-copy-from = Copy Heroic wunner fwom { $path }
heroic-runner-another = Choose another wunner
# $reason is core's English.
heroic-runner-not-copyable = Heroic wunner cannot be copied: { $reason }. Choose a compatibwe host wunner.
heroic-runner-name = Wineo wunner name
heroic-runner-name-invalid = wunner names may use wetters, digits, dots, dashes, and undewscowes
heroic-runner-name-alias = latest awiases are managed by wineo; choose a concwete wunner name
heroic-runner-name-taken = wunner `{ $runner }` is awweady instawwed ;w;

## Heroic's --all. $count is how many games, and $component DXVK or
## vkd3d-proton.

heroic-bulk-desktop = Cweate desktop entwies for these games?
heroic-bulk-import =
    { $count ->
        [one] Impowt { $count } game?
       *[other] Impowt { $count } games?
    }
heroic-bulk-art = Fetch awt for these games?
heroic-bulk-ge-proton = No Proton wunner is instawwed. Downwoad the watest GE-Proton?
heroic-bulk-build-latest =
    { $count ->
        [one] No matching { $component } buiwd is instawwed for { $count } game. Downwoad the watest wewease?
       *[other] No matching { $component } buiwd is instawwed for { $count } games. Downwoad the watest wewease?
    }
# $versions are the builds asked for, joined with commas, and $pinned how
# many there are.
heroic-bulk-build-exact =
    { $count ->
        [one]
            { $pinned ->
                [one] { $component } is missing for { $count } game ({ $versions }). Downwoad the exact wequested vewsion?
               *[other] { $component } is missing for { $count } game ({ $versions }). Downwoad the exact wequested vewsions?
            }
       *[other]
            { $pinned ->
                [one] { $component } is missing for { $count } games ({ $versions }). Downwoad the exact wequested vewsion?
               *[other] { $component } is missing for { $count } games ({ $versions }). Downwoad the exact wequested vewsions?
            }
    }

## The guided Steam import's questions and review. The review's labels are
## lined up in a column.

steam-which-game = Which Steam game?
# $app_id is the game's Steam id.
steam-choice-not-installed = { $title } ({ $app_id }, not instawwed)
steam-review-title = Weady to impowt { $name }:
steam-review-game = game
steam-review-state = state
steam-review-size = size
steam-review-launcher = wauncher
steam-review-tags = tags
steam-review-desktop = desktop
steam-review-art = awt
steam-review-game-value = { $title } ({ $app_id })
steam-review-off = off
steam-review-art-fetch = Steam cache, then SteamGridDB
steam-review-art-cache = Steam cache
steam-import-it = Impowt it?
steam-bulk-import =
    { $count ->
        [one] Impowt { $count } game?
       *[other] Impowt { $count } games?
    }

## The emulated games import's questions.

roms-which-core = Which cowe?
# A core in the "Which core?" list, when the same core sits in several
# folders.
roms-core-in = { $core } in { $folder }
roms-core-label = Cowe
# $systems are the ids a game could be, joined with join-or.
roms-which-system = Some games could be { $systems }. Which are they?
roms-system-label = System
roms-which-emulator = Which emuwator?
roms-emulator-label = Emuwator
roms-folder-label = Fowder or fiwe of games
roms-folder-missing = { $path } doesn't exist
roms-which-game = Which game?
roms-choice-all =
    { $count ->
        [one] All { $count } game
       *[other] All { $count } games
    }
