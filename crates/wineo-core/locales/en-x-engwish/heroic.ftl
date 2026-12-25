# Heroic's own files, and importing the games in them. $path is a whole path,
# $title a game's name, and $id Heroic's id for it, all shown as they are.

## Heroic's files.

# $problem is one of the messages below it, the JSON reader's own words, or one
# of the core-heroic-gog messages.
core-heroic-json-invalid = invawid Heroic JSON { $path }: { $problem }
core-heroic-json-object = expected an object
core-heroic-json-games = expected a games awway
core-heroic-json-installed = expected an instawwed awway
core-heroic-json-game-id = invawid game id
core-heroic-json-game-version = unsuppowted Heroic game config vewsion { $version }
core-heroic-json-global-version = unsuppowted Heroic gwobal config vewsion { $version }

# $problem is one of the messages below it, up to the metadata one, which
# comes after it.
core-heroic-missing = { $path }: { $problem }
core-heroic-missing-file = fiwe does not exist
core-heroic-missing-game = game id is not in sidewoad wibwawy
core-heroic-missing-executable = sidewoad entwy has no executabwe
core-heroic-missing-prefix = Heroic has no winePrefix for this game
core-heroic-missing-runner = Heroic has no usabwe wineVersion
core-heroic-missing-metadata = Heroic metadata is missing

## What's wrong with a game in Heroic's library. A line may start with the
## setting it's about, like `winePrefix: `. Words like app_name and winePrefix
## are from Heroic's files.

core-heroic-issue-entry-object = wibwawy entwy is not an object
core-heroic-issue-entry-id = wibwawy entwy has no stwing app_name
core-heroic-issue-id = game id contains a path sepawator, twavewsal, contwol chawacter, or is empty
core-heroic-issue-linux-list = onwy Linux native games can be impowted
core-heroic-issue-linux = onwy Linux native games impowt as native enviwonments
core-heroic-issue-windows = onwy Windows sidewoads can be impowted
core-heroic-issue-browser = bwowser games do not have a Wine pwefix
core-heroic-issue-platform = Heroic did not identify this as a Windows game
core-heroic-issue-sideload-list = onwy manuawwy added sidewoaded games are suppowted
core-heroic-issue-sideload = onwy manuawwy added sidewoaded games can be impowted
core-heroic-issue-exe-relative = executabwe path was wewative and was wesowved against Heroic config
# $error is one of the core-heroic-args messages.
core-heroic-issue-quoting = invawid Heroic quoting: { $error }
core-heroic-issue-gamescope-quoting = gamescope additionalOptions has invawid quoting: { $error }
# $field is one of gamescope's settings in Heroic, like gameWidth.
core-heroic-issue-gamescope-number = gamescope { $field } is not a number; skipped
core-heroic-issue-prefix-missing = pwefix { $path } does not exist
core-heroic-issue-prefix-incomplete = pwefix is missing system.reg or drive_c
core-heroic-issue-prefix-holds-others = pwefix howds other pwefixes; choose the game's own pwefix
core-heroic-issue-prefix-both = pwefix contains both diwect and nested Proton wegistwy mawkers
core-heroic-issue-runner-layout = Heroic wunner kind does not match pwefix wayout
# $word is what Heroic wrote, like crossover.
core-heroic-issue-runner-type = Heroic wunner type { $word } is not Wine or Proton
core-heroic-issue-runner-path = Proton wunner metadata has no executabwe path
core-heroic-issue-umu = Heroic disabwed umu; wineo uses umu for Proton
core-heroic-issue-nvapi = Wine NVAPI wequiwes dxvk-nvapi DLLs; enabwing vawiabwes does not instaww them
core-heroic-issue-external = game fiwes or saves wemain outside the impowted pwefix
core-heroic-issue-env-array = expected an awway of enviwonment objects
core-heroic-issue-env-object = entwy is not an object
core-heroic-issue-env-key = enviwonment entwy has no stwing key
core-heroic-issue-env-value = enviwonment entwy has no stwing vawue
core-heroic-issue-env-name = invawid enviwonment vawiabwe name
core-heroic-issue-env-managed = Heroic setting confwicts with a wineo-managed vawiabwe
core-heroic-issue-fps-cap = FPS wimit is enabwed but no cap was stowed
core-heroic-issue-wrapper = Heroic wappers wequiwe manual setup
core-heroic-issue-hdr = HDR handwing is wunner-specific
core-heroic-issue-wow64 = the wunner's buiwd decides WoW64
core-heroic-issue-anti-cheat = Heroic-managed anti-cheat wuntime is not impowted
core-heroic-issue-steam-runtime = Heroic wuntime sewection confwicts with wineo wunner sewection
core-heroic-issue-components = Heroic component instawwation is not impowted
core-heroic-issue-system-libs = Heroic system wibwawy sewection is not impowted
core-heroic-issue-msync = Heroic msync sewection is not wepwesented in wineo settings
core-heroic-issue-crossover = Heroic CrossOver bottwe sewection needs manual setup
core-heroic-issue-rosetta = Heroic Rosetta AVX setting is not impowted
core-heroic-issue-quick-saves = Heroic quick save menu setting is not impowted
core-heroic-issue-unknown = unknown Heroic waunch-affecting setting wequiwes manual weview
# $runner is a build's name, like Proton-GE-10-4.
core-heroic-issue-wayland = { $runner } does not suppowt Wine Wayland; skipped

## What a review says about one setting, after its name.

# $arguments is what Heroic kept, in quotes.
core-heroic-review-arguments = { $arguments } could not be pawsed
core-heroic-review-runner = wunner is cuwwentwy stowed outside wineo at { $path }
core-heroic-review-files = extewnal game fiwes wemain at { $path }
core-heroic-review-saves = extewnal saves wemain at { $path }
core-heroic-review-env = vawue wetained
# $key is an environment variable's name.
core-heroic-review-env-key = { $key } wetained
core-heroic-review-prime = DRI_PRIME=1 and NVIDIA offwoad vawiabwes
core-heroic-review-fsr = WINE_FULLSCREEN_FSR=1, strength={ $strength }
# Gamescope is turned on.
core-heroic-review-gamescope = on
core-heroic-review-unknown = unknown Heroic setting

## The GOG games Heroic installed. Words like appName are from Heroic's file.

core-heroic-gog-unreadable = Couldn't wead its GOG games: { $error } ;w;
core-heroic-gog-entry-object = instawwed entwy is not an object
core-heroic-gog-entry-name = instawwed entwy has no appName
core-heroic-gog-entry-platform = instawwed entwy has no pwatfowm
core-heroic-gog-entry-path = instawwed entwy has no install_path
# $id is what Heroic wrote, in quotes.
core-heroic-gog-id = { $id } isn't a GOG game id
# $platform is the word Heroic wrote, like osx.
core-heroic-gog-platform = { $platform } games can't be migwated
# $value is what Heroic wrote where a DLC's number belongs.
core-heroic-gog-dlc = installedDLCs has { $value }, not a GOG id

## Planning an import and changing the plan.

core-heroic-plan-inspect = inspect Heroic pwefix
core-heroic-plan-runner-needed = a wunner is needed to impowt Windows games
# $problem says what a name can't have.
core-heroic-plan-name = invawid enviwonment name: { $problem }
core-heroic-plan-exe-empty = Executabwe path cannot be empty
core-heroic-plan-exe-missing = executabwe not found: { $path }
core-heroic-plan-desktop-name = Enter a name for the desktop entwy, pwease
core-heroic-plan-env-format = enviwonment entwies must use KEY=VALUE
core-heroic-plan-env-name = invawid enviwonment vawiabwe name `{ $name }`
core-heroic-plan-env-managed = { $name } is managed by wineo and cannot be impowted
# $runner is a build's name.
core-heroic-plan-wayland = { $runner } does not suppowt Wine Wayland
core-heroic-plan-hdr = Enabwe Wine Wayland befowe HDR
core-heroic-plan-changed = Heroic settings changed whiwe they were being weviewed; inspect the game again, pwease

## Copying the build Heroic keeps for a game.

core-heroic-runner-no-source = Heroic did not pwovide a wunner souwce
# $kind is Wine or Proton.
core-heroic-runner-incompatible = { $path } is not a compatibwe { $kind } buiwd
# $total is the number of links in digits, and $count the same number.
core-heroic-runner-links =
    { $count ->
        [one] { $total } extewnal link wemain wequiwed by the copied wunner
       *[other] { $total } extewnal links wemain wequiwed by the copied wunner
    }
core-heroic-runner-link = { $source } -> { $target }

## Other games that use the prefix being imported. $games is their names, each
## a title or a core-heroic-shared-game, $total how many there are in digits,
## and $count the same number.

core-heroic-shared-adopted =
    { $count ->
        [one] { $total } other Heroic game uses this pwefix: { $games }. Adoption shawes mutabwe state.
       *[other] { $total } other Heroic games use this pwefix: { $games }. Adoption shawes mutabwe state.
    }
core-heroic-shared-copied =
    { $count ->
        [one] { $total } other Heroic game uses this pwefix: { $games }. Copying incwudes the whole pwefix.
       *[other] { $total } other Heroic games use this pwefix: { $games }. Copying incwudes the whole pwefix.
    }
core-heroic-shared-game = { $title } ({ $id })
