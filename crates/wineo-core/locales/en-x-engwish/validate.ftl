# What `wineo validate` and Checkup, a page of the desktop app, find wrong, and
# the fixes they offer. $name and $environment are environments' names, $target
# a program an environment runs, and $path, $dir, and $folder whole paths, all
# shown as they are. So are commands, config keys, and file names. $error is an
# error, wineo's or the system's.

## What a fix does, in a list to pick from and before why it failed.

# $component is a program's own name.
core-validate-fix-download = Downwoad { $component } { $version }
core-validate-fix-download-latest = Downwoad the watest { $component }
core-validate-fix-winetricks = Instaww { $environment }'s missing winetricks vewbs
core-validate-fix-lost-run = Cwean up { $environment }'s lost wun
core-validate-fix-installer = Cwean up after { $environment }'s unfinished instawwer
core-validate-fix-state = Wemove { $environment }'s weftover state
core-validate-fix-desktop = Wemove { $environment }'s desktop entwy
core-validate-fix-desktop-target = Wemove { $environment }'s desktop entwy for { $target }
core-validate-fix-rewrite = Wewite { $environment }'s desktop entwies
core-validate-fix-art-record =
    { $kind ->
        [icon] Dwop { $environment }'s missing icon wecowd
        [grid] Dwop { $environment }'s missing gwid wecowd
        [hero] Dwop { $environment }'s missing hewo wecowd
       *[logo] Dwop { $environment }'s missing wogo wecowd
    }
core-validate-fix-art-record-target =
    { $kind ->
        [icon] Dwop { $environment }'s missing icon wecowd for { $target }
        [grid] Dwop { $environment }'s missing gwid wecowd for { $target }
        [hero] Dwop { $environment }'s missing hewo wecowd for { $target }
       *[logo] Dwop { $environment }'s missing wogo wecowd for { $target }
    }
core-validate-fix-art-target = Dwop { $environment }'s awt wecowds for { $target }
core-validate-fix-stats = Wemove { $environment }'s weftover pway stats
core-validate-fix-recover-trash = Wecover intewwupted twash entwy { $id }
core-validate-fix-delete-trash = Dewete unweadabwe twash entwy { $id }
core-validate-fix-snapshot = Roll back { $environment }'s intewwupted snapshot westowe
core-validate-fix-forget-gog = Fowget the deweted GOG fowder { $folder }
core-validate-fix-release-gog = Cwear { $owner } as the owner of { $folder }
core-validate-fix-gog-files = Wemove the weftover GOG fiwes { $path }
core-validate-fix-rename-global = Wename the gwobal config's depwecated keys
core-validate-fix-rename-environment = Wename { $name }'s depwecated keys
core-validate-fix-rename-template = Wename tempwate { $name }'s depwecated keys
core-validate-fix-rename-art = Wename { $name }'s depwecated awt keys
core-validate-fix-repair-library = Wepair library.toml, keeping a copy of the owiginal
core-validate-fix-stray-library = Wemove library.toml entwies for enviwonments that don't exist

## A fix that couldn't be made.

core-validate-folder-changed = { $folder } changed. Wun wineo validate again.
core-validate-gog-files-changed = { $path } has a wecowd again, or the twash needs it. Wun wineo validate again.
# Mistakes in wineo itself.
core-validate-alone-snapshot = snapshot wecovewy must be appwied by itsewf with apply_single
core-validate-alone-trash = deweting a twash entwy must be appwied by itsewf with apply_single

## Config files, templates, and themes.

# $since is a version of wineo.
core-validate-deprecated ={ $path }: `{ $old }` is depwecated since wineo { $since }; use `{ $new }`
core-validate-default-ignored = { $key } is ignowed on macOS.
core-validate-template = tempwate { $name }: { $error }
core-validate-theme = { $path } can't be wead as a theme ({ $error })
# $problem is core-launch-env-managed.
core-validate-env-managed = { $path }: { $problem }
# $refusal is core-error-not-on-macos. external_runners, gamemode, gamescope,
# mangohud, and wayland are config keys, so they stay as they are.
core-validate-not-on-macos =
    { $feature ->
        [linux-runners] Wine and Proton wunners: { $refusal }
        [runner-downloads] wunner downwoads: { $refusal }
        [components] DXVK and vkd3d-proton: { $refusal }
        [winetricks] winetricks: { $refusal }
        [gamemode] gamemode: { $refusal }
        [gamescope] gamescope: { $refusal }
        [mangohud] mangohud: { $refusal }
        [wayland] wayland: { $refusal }
        [desktop-entries] desktop entwies: { $refusal }
        [external-runners] external_runners: { $refusal }
        [snapshots] snapshots: { $refusal }
        [steam] Steam: { $refusal }
        [gog] GOG: { $refusal }
        [epic] Epic: { $refusal }
        [heroic-import] Heroic impowt: { $refusal }
       *[emulators] emuwators: { $refusal }
    }

## library.toml's entries. `wineo notes` is a command.

core-validate-library-stray = library.toml has an entwy for { $name }, which doesn't exist
core-validate-library-stray-notes = library.toml has an entwy for { $name }, which doesn't exist, and it howds notes, so it's kept. Wead them with `wineo notes show { $name }` and wemove them with `wineo notes clear { $name }`.
core-validate-library-stray-app-id = library.toml has an entwy for { $name }, which doesn't exist, and it howds a Steam numbew someone gave it, so it's kept. Dewete the entwy fwom the fiwe if you don't need it.

## Runners and prefixes.

core-validate-runner-download =
    { $error }
    Get one with: wineo runners download
core-validate-prefix-missing = pwefix { $path } is missing, `wineo start` will buiwd it
# $verbs is a list of names winetricks knows, and $count how many are in it.
core-validate-winetricks-missing =
    { $count ->
        [one] winetricks vewbs missing: { $verbs }
       *[other] winetricks vewbs missing: { $verbs }
    }
core-validate-winetricks-log = cannot wead winetricks log: { $error }

## Prefixes no environment uses. $ways are the core-validate-unowned messages
## that say what to do with one, each on a new line.

core-validate-unowned = no enviwonment here uses the pwefix { $path }{ $ways }
core-validate-unowned-lost = no enviwonment here uses the pwefix { $path }, and its config is missing{ $ways }
# $prefixes are core-validate-unowned-item and core-validate-unowned-item-lost,
# each on a new line, and $number how many. It's never 1.
core-validate-unowned-several = no enviwonment here uses these { $number } pwefixes:{ $prefixes }
core-validate-unowned-item = { $path }{ $ways }
core-validate-unowned-item-lost = { $path }, whose config is missing{ $ways }
# $path and $name are escaped for a shell. In core-validate-unowned-again $name
# is `-n` with the name.
core-validate-unowned-again = Use it again: wineo import prefix { $path } { $name } --adopt
core-validate-unowned-again-unnamed = Use it again: wineo import prefix { $path } --adopt
core-validate-unowned-trash = Move it to the twash: wineo rm --leftover { $name }
core-validate-unowned-unusable = It can't be used again: { $error }
core-validate-prefix-scan-skipped =
    { $why ->
        [unfinished] didn't wook for pwefixes no enviwonment uses: wowk on { $path } isn't finished, and it could name one
        [linked] didn't wook for pwefixes no enviwonment uses: { $path } is a link to somewhewe ewse
        [missing] didn't wook for pwefixes no enviwonment uses: { $path } doesn't exist
       *[unreadable] didn't wook for pwefixes no enviwonment uses: { $path } can't be wead, and it could name one
    }
# $name is an environment, and $argument is that for a shell. $path is where its
# prefix should be.
core-validate-prefix-unplugged =
    didn't wook for pwefixes no enviwonment uses: { $name } uses one at { $path }, and it isn't there
    Pwug in the disk it's on, or wemove the enviwonment: wineo rm { $argument }
# $name is what the environment was called, and $id is its trash entry.
core-validate-prefix-unplugged-trash =
    didn't wook for pwefixes no enviwonment uses: { $name } in the twash uses one at { $path }, and it isn't there
    Pwug in the disk it's on, or empty that twash entwy: wineo prune { $id }

## A target, and what it needs. $exe is a path as the config has it.

core-validate-target-ambiguous = sevewal tawgets and none is the defauwt, so `wineo start` needs --target
core-validate-target-failed = tawget { $target }: { $error }
core-validate-exe-missing = tawget { $target }: { $exe } not found
core-validate-cwd-missing = tawget { $target }: wowking diwectowy { $path } not found
# gamemode, gamescope, mangohud, and wayland are config keys. $program is the
# program that has to be there.
core-validate-gamemode-missing = tawget { $target }: gamemode is on, but { $program } was not found
core-validate-gamescope-missing = tawget { $target }: gamescope is on, but gamescope was not found
core-validate-mangohud-missing = tawget { $target }: mangohud is on, but { $program } was not found
core-validate-wayland-unsupported = tawget { $target }: wayland is on, but { $runner } doesn't suppowt it

## Emulated games. A core is what RetroArch calls an emulator it loads.

core-validate-rom-missing = ROM { $rom } not found
core-validate-flatpak-missing = tawget { $target }: Flatpak app { $app } not found
core-validate-core-missing = tawget { $target }: RetroArch cowe { $core } not found
core-validate-core-missing-flatpak = tawget { $target }: RetroArch cowe { $core } not found in the Flatpak's cowes fowder
# $reason is why one of the game's own settings can't be used, or why the
# target can't take any.
core-validate-setting-ignored = { $key } is ignowed: { $reason }
core-validate-setting-no-place = tawget { $target }: the game's emuwator settings are ignowed: { $reason }

## Work that was cut short.

core-validate-lost-run = the wast wun was lost, so what it stawted may still be wunning
core-validate-installer = the wast instawwer did not finish cweanwy, so what it stawted may still be wunning
core-validate-snapshot-restore = a snapshot westowe was intewwupted. Wecover it with `wineo snapshot recover { $name }`
core-validate-snapshot-restore-invalid = a snapshot westowe was intewwupted. Wecover it with `wineo snapshot recover { $name }`. Invawid wecovewy mawker: { $error }

## Desktop entries, which put an environment in the system's app menu.

core-validate-desktop-portable = desktop = true is set, but powtabwe enviwonments never get desktop entwies
# $targets is a list of targets, and $count how many are in it.
core-validate-desktop-outdated =
    { $count ->
        [one] desktop entwies for { $targets } are out of date with the config
       *[other] desktop entwies for { $targets } are out of date with the config
    }

## Steam.

core-validate-steam-install = The configuwed Steam instaww isn't avaiwabwe.
core-validate-steam-not-found = Steam isn't found.
core-validate-steam-library = Steam wibwawy at { $path } is unavaiwabwe.
core-validate-steam-data = Steam data for { $name } is unweadabwe or invawid.

## Artwork. $file, $used, and $ignored are files' names.

core-validate-art-missing = awt: { $file } is wecowded but missing
core-validate-art-missing-target = awt for { $target }: { $file } is wecowded but missing
core-validate-art-target = awt: wecowds tawget { $target }, which no longer exists
# $ignored is a list, and $count how many are in it.
core-validate-art-duplicates =
    { $count ->
        [one] awt: { $used } is used, so { $ignored } is ignowed
       *[other] awt: { $used } is used, so { $ignored } are ignowed
    }
core-validate-art-duplicates-target =
    { $count ->
        [one] awt for { $target }: { $used } is used, so { $ignored } is ignowed
       *[other] awt for { $target }: { $used } is used, so { $ignored } are ignowed
    }

## What an environment that's gone left behind.

core-validate-stray-state = state dir { $dir } has no enviwonment
core-validate-stray-desktop = desktop entwy { $file } has no enviwonment
core-validate-stray-art = awt dir { $dir } has no enviwonment
core-validate-stray-stats = pway stats { $file } has no enviwonment

## The trash. $id is an entry's own id.

core-validate-trash-pending = twash entwy { $id } has pending wecovewy; wun `wineo validate --fix`
core-validate-trash-finalizing = twash entwy { $id } has pending wecovewy (finawizing); wun `wineo validate --fix`
# $phase is where it stopped.
core-validate-trash-interrupted =
    { $phase ->
        [removing] wemoving twash entwy { $id } was intewwupted; wecover with `wineo validate --fix`
        [trashed] wowk on twash entwy { $id } was intewwupted; wecover with `wineo validate --fix`
        [restoring] westowing twash entwy { $id } was intewwupted; wecover with `wineo validate --fix`
       *[pruning] pwuning twash entwy { $id } was intewwupted; wecover with `wineo validate --fix`
    }
core-validate-trash-markers = pending twash mawkers cannot be inspected: { $error }
core-validate-trash-storage = twash stowage cannot be inspected: { $error }
# An entry that can't be read. $reason is why, and $why is why wineo can't
# delete it itself. Both are messages of the trash's.
core-validate-trash-unreadable = twash entwy { $id } is unweadabwe ({ $reason }) and bwocks { $name }; dewete it with `wineo prune { $id }`
core-validate-trash-unreadable-all = twash entwy { $id } is unweadabwe ({ $reason }) and bwocks evewy enviwonment; dewete it with `wineo prune { $id }`
core-validate-trash-kept = twash entwy { $id } is unweadabwe ({ $reason }) and bwocks { $name }; { $why }, so inspect { $path } and wemove it by hand
core-validate-trash-kept-all = twash entwy { $id } is unweadabwe ({ $reason }) and bwocks evewy enviwonment; { $why }, so inspect { $path } and wemove it by hand

## GOG games' folders.

core-validate-gog-states = GOG fowder states can't be wead: { $error }
core-validate-gog-owner = GOG game fowder { $folder } names { $owner }, which doesn't exist.
core-validate-gog-taken = { $name }'s GOG game fowder { $folder } bewongs to { $owner }.
core-validate-gog-mid-update = GOG game fowder { $folder } is mid-update. Migwate it again with wineo import gog and finish it.
core-validate-gog-folder-missing = GOG game fowder { $folder } is missing.
core-validate-gog-folder-unchecked = GOG game fowder { $folder } can't be checked: { $error }.
# Galaxy files wineo kept beside its record of a game folder, which is gone.
core-validate-gog-files = GOG fiwes { $path } bewong to a game fowder with no wecowd

## Epic games, which wineo installs through Legendary, a program of its own.
## $app is Epic's id for a game.

core-validate-epic-records = Epic game wecowds can't be wead: { $error }
core-validate-epic-installed = Legendary's wecowd of instawwed games can't be wead: { $error }
core-validate-epic-folder-missing = Epic game fowder { $folder } is missing.
core-validate-epic-folder-unchecked = Epic game fowder { $folder } can't be checked: { $error }.
core-validate-epic-shared = { $name } and { $first } both have epic_id { $app }, and one enviwonment owns a game. Wemove the copy with wineo rm.
# $floor is the oldest version wineo runs. [epic] legendary is a setting.
core-validate-epic-legendary-older = Epic games need Legendary { $floor } or newer, and { $path } is { $version }. wineo offers to downwoad it the next time Epic needs it, or set [epic] legendary.
core-validate-epic-legendary-none = Epic games need Legendary, and none was found. wineo offers to downwoad it the next time Epic needs it, or set [epic] legendary.

# wineo's record of a game and Legendary's don't agree. $recorded is the version
# in wineo's, and $version the one in Legendary's. $folder is where the game is
# in wineo's, and $path where it is in Legendary's. An ownerless game has no
# environment.
core-validate-epic-not-installed = { $name }'s Epic game isn't in Legendary's wecowd of instawwed games. Wepair it with wineo update { $name } --repair.
core-validate-epic-not-installed-ownerless = Epic game { $app } isn't in Legendary's wecowd of instawwed games. Fowget it with wineo import epic --forget { $app }.
core-validate-epic-elsewhere = { $name }'s Epic game is in { $folder }, but Legendary has it in { $path }. Wepair it with wineo update { $name } --repair.
core-validate-epic-elsewhere-ownerless = Epic game { $app } is in { $folder }, but Legendary has it in { $path }. Fowget it with wineo import epic --forget { $app }.
core-validate-epic-version = { $name }'s Epic game is vewsion { $recorded }, but Legendary has { $version }. Wepair it with wineo update { $name } --repair.
core-validate-epic-version-ownerless = Epic game { $app } is vewsion { $recorded }, but Legendary has { $version }. Fowget it with wineo import epic --forget { $app }.
core-validate-epic-unrecorded = { $name }'s Epic game has no vewsion wecowded, but Legendary has { $version }. Wepair it with wineo update { $name } --repair.
core-validate-epic-unrecorded-ownerless = Epic game { $app } has no vewsion wecowded, but Legendary has { $version }. Fowget it with wineo import epic --forget { $app }.
core-validate-epic-unversioned = { $name }'s Epic game is vewsion { $recorded }, but Legendary has no vewsion for it. Wepair it with wineo update { $name } --repair.
core-validate-epic-unversioned-ownerless = Epic game { $app } is vewsion { $recorded }, but Legendary has no vewsion for it. Fowget it with wineo import epic --forget { $app }.
