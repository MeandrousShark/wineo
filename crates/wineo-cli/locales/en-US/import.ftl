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
import-steam-none = Steam has no games to import.

## Heroic. $path is a folder, $runner a runner's name, and $title a game's.

import-heroic-canceled-kept = Canceled. Kept { $name }, continue with `wineo setup { $name }`.
import-heroic-imported = Imported { $name }. Add or edit targets with wineo setup { $name }
import-heroic-runner-not-copyable = Heroic runner cannot be copied: { $error }; pass --runner with a compatible host runner
import-heroic-needs-terminal = guided Heroic import needs a terminal; use --list or specify --game, -n, and --runner
import-heroic-no-config = no Heroic configuration found; pass --config-dir /path/to/heroic
import-heroic-several-configs = multiple Heroic configurations found; choose one with --config-dir
# $origin is where the configuration came from, like Native or Flatpak.
import-heroic-source = Heroic source: { $path } ({ $origin })
import-heroic-label-source = source
import-heroic-label-issue = issue
import-heroic-label-unresolved = unresolved
import-heroic-list-prefix = { "  " }prefix: { $path }
# $kind is a runner kind, like Proton or Wine.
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
import-heroic-checking = Checking { $count } Heroic games...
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
