# Heroic's own files, and importing the games in them. $path is a whole path,
# $title a game's name, and $id Heroic's id for it, all shown as they are.

## Heroic's files.

# $problem is one of the messages below it, the JSON reader's own words, or one
# of the core-heroic-gog messages.
core-heroic-json-invalid = invalid Heroic JSON { $path }: { $problem }
core-heroic-json-object = expected an object
core-heroic-json-games = expected a games array
core-heroic-json-installed = expected an installed array
core-heroic-json-game-id = invalid game id
core-heroic-json-game-version = unsupported Heroic game config version { $version }
core-heroic-json-global-version = unsupported Heroic global config version { $version }

# $problem is one of the messages below it, up to the metadata one, which
# comes after it.
core-heroic-missing = { $path }: { $problem }
core-heroic-missing-file = file does not exist
core-heroic-missing-game = game id is not in sideload library
core-heroic-missing-executable = sideload entry has no executable
core-heroic-missing-prefix = Heroic has no winePrefix for this game
core-heroic-missing-runner = Heroic has no usable wineVersion
core-heroic-missing-metadata = Heroic metadata is missing

## What's wrong with a game in Heroic's library. A line may start with the
## setting it's about, like `winePrefix: `. Words like app_name and winePrefix
## are from Heroic's files.

core-heroic-issue-entry-object = library entry is not an object
core-heroic-issue-entry-id = library entry has no string app_name
core-heroic-issue-id = game id contains a path separator, traversal, control character, or is empty
core-heroic-issue-linux-list = only Linux native games can be imported
core-heroic-issue-linux = only Linux native games import as native environments
core-heroic-issue-windows = only Windows sideloads can be imported
core-heroic-issue-browser = browser games do not have a Wine prefix
core-heroic-issue-platform = Heroic did not identify this as a Windows game
core-heroic-issue-sideload-list = only manually added sideloaded games are supported
core-heroic-issue-sideload = only manually added sideloaded games can be imported
core-heroic-issue-exe-relative = executable path was relative and was resolved against Heroic config
# $error is one of the core-heroic-args messages.
core-heroic-issue-quoting = invalid Heroic quoting: { $error }
core-heroic-issue-gamescope-quoting = gamescope additionalOptions has invalid quoting: { $error }
# $field is one of gamescope's settings in Heroic, like gameWidth.
core-heroic-issue-gamescope-number = gamescope { $field } is not a number; skipped
core-heroic-issue-prefix-missing = prefix { $path } does not exist
core-heroic-issue-prefix-incomplete = prefix is missing system.reg or drive_c
core-heroic-issue-prefix-holds-others = prefix holds other prefixes; choose the game's own prefix
core-heroic-issue-prefix-both = prefix contains both direct and nested Proton registry markers
core-heroic-issue-runner-layout = Heroic runner kind does not match prefix layout
# $word is what Heroic wrote, like crossover.
core-heroic-issue-runner-type = Heroic runner type { $word } is not Wine or Proton
core-heroic-issue-runner-path = Proton runner metadata has no executable path
core-heroic-issue-umu = Heroic disabled umu; wineo uses umu for Proton
core-heroic-issue-nvapi = Wine NVAPI requires dxvk-nvapi DLLs; enabling variables does not install them
core-heroic-issue-external = game files or saves remain outside the imported prefix
core-heroic-issue-env-array = expected an array of environment objects
core-heroic-issue-env-object = entry is not an object
core-heroic-issue-env-key = environment entry has no string key
core-heroic-issue-env-value = environment entry has no string value
core-heroic-issue-env-name = invalid environment variable name
core-heroic-issue-env-managed = Heroic setting conflicts with a wineo-managed variable
core-heroic-issue-fps-cap = FPS limit is enabled but no cap was stored
core-heroic-issue-wrapper = Heroic wrappers require manual setup
core-heroic-issue-hdr = HDR handling is runner-specific
core-heroic-issue-wow64 = the runner's build decides WoW64
core-heroic-issue-anti-cheat = Heroic-managed anti-cheat runtime is not imported
core-heroic-issue-steam-runtime = Heroic runtime selection conflicts with wineo runner selection
core-heroic-issue-components = Heroic component installation is not imported
core-heroic-issue-system-libs = Heroic system library selection is not imported
core-heroic-issue-msync = Heroic msync selection is not represented in wineo settings
core-heroic-issue-crossover = Heroic CrossOver bottle selection needs manual setup
core-heroic-issue-rosetta = Heroic Rosetta AVX setting is not imported
core-heroic-issue-quick-saves = Heroic quick save menu setting is not imported
core-heroic-issue-unknown = unknown Heroic launch-affecting setting requires manual review
# $runner is a build's name, like Proton-GE-10-4.
core-heroic-issue-wayland = { $runner } does not support Wine Wayland; skipped

## What a review says about one setting, after its name.

# $arguments is what Heroic kept, in quotes.
core-heroic-review-arguments = { $arguments } could not be parsed
core-heroic-review-runner = runner is currently stored outside wineo at { $path }
core-heroic-review-files = external game files remain at { $path }
core-heroic-review-saves = external saves remain at { $path }
core-heroic-review-env = value retained
# $key is an environment variable's name.
core-heroic-review-env-key = { $key } retained
core-heroic-review-prime = DRI_PRIME=1 and NVIDIA offload variables
core-heroic-review-fsr = WINE_FULLSCREEN_FSR=1, strength={ $strength }
# Gamescope is turned on.
core-heroic-review-gamescope = on
core-heroic-review-unknown = unknown Heroic setting

## The GOG games Heroic installed. Words like appName are from Heroic's file.

core-heroic-gog-unreadable = Couldn't read its GOG games: { $error }
core-heroic-gog-entry-object = installed entry is not an object
core-heroic-gog-entry-name = installed entry has no appName
core-heroic-gog-entry-platform = installed entry has no platform
core-heroic-gog-entry-path = installed entry has no install_path
# $id is what Heroic wrote, in quotes.
core-heroic-gog-id = { $id } isn't a GOG game id
# $platform is the word Heroic wrote, like osx.
core-heroic-gog-platform = { $platform } games can't be migrated
# $value is what Heroic wrote where a DLC's number belongs.
core-heroic-gog-dlc = installedDLCs has { $value }, not a GOG id

## Planning an import and changing the plan.

core-heroic-plan-inspect = inspect Heroic prefix
core-heroic-plan-runner-needed = a runner is needed to import Windows games
# $problem says what a name can't have.
core-heroic-plan-name = invalid environment name: { $problem }
core-heroic-plan-exe-empty = Executable path cannot be empty
core-heroic-plan-exe-missing = executable not found: { $path }
core-heroic-plan-desktop-name = Enter a name for the desktop entry
core-heroic-plan-env-format = environment entries must use KEY=VALUE
core-heroic-plan-env-name = invalid environment variable name `{ $name }`
core-heroic-plan-env-managed = { $name } is managed by wineo and cannot be imported
# $runner is a build's name.
core-heroic-plan-wayland = { $runner } does not support Wine Wayland
core-heroic-plan-hdr = Enable Wine Wayland before HDR
core-heroic-plan-changed = Heroic settings changed while they were being reviewed; inspect the game again

## Copying the build Heroic keeps for a game.

core-heroic-runner-no-source = Heroic did not provide a runner source
# $kind is Wine or Proton.
core-heroic-runner-incompatible = { $path } is not a compatible { $kind } build
# $total is the number of links in digits, and $count the same number.
core-heroic-runner-links =
    { $count ->
        [one] { $total } external link remains required by the copied runner
       *[other] { $total } external links remain required by the copied runner
    }
core-heroic-runner-link = { $source } -> { $target }

## Other games that use the prefix being imported. $games is their names, each
## a title or a core-heroic-shared-game, $total how many there are in digits,
## and $count the same number.

core-heroic-shared-adopted =
    { $count ->
        [one] { $total } other Heroic game uses this prefix: { $games }. Adoption shares mutable state.
       *[other] { $total } other Heroic games use this prefix: { $games }. Adoption shares mutable state.
    }
core-heroic-shared-copied =
    { $count ->
        [one] { $total } other Heroic game uses this prefix: { $games }. Copying includes the whole prefix.
       *[other] { $total } other Heroic games use this prefix: { $games }. Copying includes the whole prefix.
    }
core-heroic-shared-game = { $title } ({ $id })
