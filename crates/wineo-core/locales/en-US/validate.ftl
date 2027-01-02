# What `wineo validate` and Checkup, a page of the desktop app, find wrong, and
# the fixes they offer. $name and $environment are environments' names, $target
# a program an environment runs, and $path, $dir, and $folder whole paths, all
# shown as they are. So are commands, config keys, and file names. $error is an
# error, wineo's or the system's.

## What a fix does, in a list to pick from and before why it failed.

# $component is a program's own name.
core-validate-fix-download = Download { $component } { $version }
core-validate-fix-download-latest = Download the latest { $component }
core-validate-fix-winetricks = Install { $environment }'s missing winetricks verbs
core-validate-fix-lost-run = Clean up { $environment }'s lost run
core-validate-fix-installer = Clean up after { $environment }'s unfinished installer
core-validate-fix-state = Remove { $environment }'s leftover state
core-validate-fix-desktop = Remove { $environment }'s desktop entry
core-validate-fix-desktop-target = Remove { $environment }'s desktop entry for { $target }
core-validate-fix-rewrite = Rewrite { $environment }'s desktop entries
core-validate-fix-art-record =
    { $kind ->
        [icon] Drop { $environment }'s missing icon record
        [grid] Drop { $environment }'s missing grid record
        [hero] Drop { $environment }'s missing hero record
       *[logo] Drop { $environment }'s missing logo record
    }
core-validate-fix-art-record-target =
    { $kind ->
        [icon] Drop { $environment }'s missing icon record for { $target }
        [grid] Drop { $environment }'s missing grid record for { $target }
        [hero] Drop { $environment }'s missing hero record for { $target }
       *[logo] Drop { $environment }'s missing logo record for { $target }
    }
core-validate-fix-art-target = Drop { $environment }'s art records for { $target }
core-validate-fix-stats = Remove { $environment }'s leftover play stats
core-validate-fix-recover-trash = Recover interrupted trash entry { $id }
core-validate-fix-delete-trash = Delete unreadable trash entry { $id }
core-validate-fix-snapshot = Roll back { $environment }'s interrupted snapshot restore
core-validate-fix-forget-gog = Forget the deleted GOG folder { $folder }
core-validate-fix-release-gog = Clear { $owner } as the owner of { $folder }
core-validate-fix-gog-files = Remove the leftover GOG files { $path }
core-validate-fix-rename-global = Rename the global config's deprecated keys
core-validate-fix-rename-environment = Rename { $name }'s deprecated keys
core-validate-fix-rename-template = Rename template { $name }'s deprecated keys
core-validate-fix-rename-art = Rename { $name }'s deprecated art keys
core-validate-fix-repair-library = Repair library.toml, keeping a copy of the original
core-validate-fix-stray-library = Remove library.toml entries for environments that don't exist

## A fix that couldn't be made.

core-validate-folder-changed = { $folder } changed. Run wineo validate again.
core-validate-gog-files-changed = { $path } has a record again, or the trash needs it. Run wineo validate again.
# Mistakes in wineo itself.
core-validate-alone-snapshot = snapshot recovery must be applied by itself with apply_single
core-validate-alone-trash = deleting a trash entry must be applied by itself with apply_single

## Config files, templates, and themes.

# $since is a version of wineo.
core-validate-deprecated = { $path }: `{ $old }` is deprecated since wineo { $since }; use `{ $new }`
core-validate-default-ignored = { $key } is ignored on macOS.
core-validate-template = template { $name }: { $error }
core-validate-theme = { $path } can't be read as a theme ({ $error })
# $problem is core-launch-env-managed.
core-validate-env-managed = { $path }: { $problem }
# $refusal is core-error-not-on-macos. external_runners, gamemode, gamescope,
# mangohud, and wayland are config keys, so they stay as they are.
core-validate-not-on-macos =
    { $feature ->
        [linux-runners] Wine and Proton runners: { $refusal }
        [runner-downloads] runner downloads: { $refusal }
        [components] DXVK and vkd3d-proton: { $refusal }
        [winetricks] winetricks: { $refusal }
        [gamemode] gamemode: { $refusal }
        [gamescope] gamescope: { $refusal }
        [mangohud] mangohud: { $refusal }
        [wayland] wayland: { $refusal }
        [desktop-entries] desktop entries: { $refusal }
        [external-runners] external_runners: { $refusal }
        [snapshots] snapshots: { $refusal }
        [steam] Steam: { $refusal }
        [gog] GOG: { $refusal }
        [epic] Epic: { $refusal }
        [heroic-import] Heroic import: { $refusal }
       *[emulators] emulators: { $refusal }
    }

## library.toml's entries. `wineo notes` is a command.

core-validate-library-stray = library.toml has an entry for { $name }, which doesn't exist
core-validate-library-stray-notes = library.toml has an entry for { $name }, which doesn't exist, and it holds notes, so it's kept. Read them with `wineo notes show { $name }` and remove them with `wineo notes clear { $name }`.
core-validate-library-stray-app-id = library.toml has an entry for { $name }, which doesn't exist, and it holds a Steam number someone gave it, so it's kept. Delete the entry from the file if you don't need it.

## Runners and prefixes.

core-validate-runner-download =
    { $error }
    Get one with: wineo runners download
core-validate-prefix-missing = prefix { $path } is missing, `wineo start` will build it
# $verbs is a list of names winetricks knows, and $count how many are in it.
core-validate-winetricks-missing =
    { $count ->
        [one] winetricks verbs missing: { $verbs }
       *[other] winetricks verbs missing: { $verbs }
    }
core-validate-winetricks-log = cannot read winetricks log: { $error }

## Prefixes no environment uses. $ways are the core-validate-unowned messages
## that say what to do with one, each on a new line.

core-validate-unowned = no environment here uses the prefix { $path }{ $ways }
core-validate-unowned-lost = no environment here uses the prefix { $path }, and its config is missing{ $ways }
# $prefixes are core-validate-unowned-item and core-validate-unowned-item-lost,
# each on a new line, and $number how many. It's never 1.
core-validate-unowned-several = no environment here uses these { $number } prefixes:{ $prefixes }
core-validate-unowned-item = { $path }{ $ways }
core-validate-unowned-item-lost = { $path }, whose config is missing{ $ways }
# $path and $name are escaped for a shell. In core-validate-unowned-again $name
# is `-n` with the name.
core-validate-unowned-again = Use it again: wineo import prefix { $path } { $name } --adopt
core-validate-unowned-again-unnamed = Use it again: wineo import prefix { $path } --adopt
core-validate-unowned-trash = Move it to the trash: wineo rm --leftover { $name }
core-validate-unowned-unusable = It can't be used again: { $error }
core-validate-prefix-scan-skipped =
    { $why ->
        [unfinished] didn't look for prefixes no environment uses: work on { $path } isn't finished, and it could name one
        [linked] didn't look for prefixes no environment uses: { $path } is a link to somewhere else
        [missing] didn't look for prefixes no environment uses: { $path } doesn't exist
       *[unreadable] didn't look for prefixes no environment uses: { $path } can't be read, and it could name one
    }
# $name is an environment, and $argument is that for a shell. $path is where its
# prefix should be.
core-validate-prefix-unplugged =
    didn't look for prefixes no environment uses: { $name } uses one at { $path }, and it isn't there
    Plug in the disk it's on, or remove the environment: wineo rm { $argument }
# $name is what the environment was called, and $id is its trash entry.
core-validate-prefix-unplugged-trash =
    didn't look for prefixes no environment uses: { $name } in the trash uses one at { $path }, and it isn't there
    Plug in the disk it's on, or empty that trash entry: wineo prune { $id }

## A target, and what it needs. $exe is a path as the config has it.

core-validate-target-ambiguous = several targets and none is the default, so `wineo start` needs --target
core-validate-target-failed = target { $target }: { $error }
core-validate-exe-missing = target { $target }: { $exe } not found
core-validate-cwd-missing = target { $target }: working directory { $path } not found
# gamemode, gamescope, mangohud, and wayland are config keys. $program is the
# program that has to be there.
core-validate-gamemode-missing = target { $target }: gamemode is on, but { $program } was not found
core-validate-gamescope-missing = target { $target }: gamescope is on, but gamescope was not found
core-validate-mangohud-missing = target { $target }: mangohud is on, but { $program } was not found
core-validate-wayland-unsupported = target { $target }: wayland is on, but { $runner } doesn't support it

## Emulated games. A core is what RetroArch calls an emulator it loads.

core-validate-rom-missing = ROM { $rom } not found
core-validate-flatpak-missing = target { $target }: Flatpak app { $app } not found
core-validate-core-missing = target { $target }: RetroArch core { $core } not found
core-validate-core-missing-flatpak = target { $target }: RetroArch core { $core } not found in the Flatpak's cores folder
# $reason is why one of the game's own settings can't be used, or why the
# target can't take any.
core-validate-setting-ignored = { $key } is ignored: { $reason }
core-validate-setting-no-place = target { $target }: the game's emulator settings are ignored: { $reason }

## Work that was cut short.

core-validate-lost-run = the last run was lost, so what it started may still be running
core-validate-installer = the last installer did not finish cleanly, so what it started may still be running
core-validate-snapshot-restore = a snapshot restore was interrupted. Recover it with `wineo snapshot recover { $name }`
core-validate-snapshot-restore-invalid = a snapshot restore was interrupted. Recover it with `wineo snapshot recover { $name }`. Invalid recovery marker: { $error }

## Desktop entries, which put an environment in the system's app menu.

core-validate-desktop-portable = desktop = true is set, but portable environments never get desktop entries
# $targets is a list of targets, and $count how many are in it.
core-validate-desktop-outdated =
    { $count ->
        [one] desktop entries for { $targets } are out of date with the config
       *[other] desktop entries for { $targets } are out of date with the config
    }

## Steam.

core-validate-steam-install = The configured Steam install isn't available.
core-validate-steam-not-found = Steam isn't found.
core-validate-steam-library = Steam library at { $path } is unavailable.
core-validate-steam-data = Steam data for { $name } is unreadable or invalid.

## Artwork. $file, $used, and $ignored are files' names.

core-validate-art-missing = art: { $file } is recorded but missing
core-validate-art-missing-target = art for { $target }: { $file } is recorded but missing
core-validate-art-target = art: records target { $target }, which no longer exists
# $ignored is a list, and $count how many are in it.
core-validate-art-duplicates =
    { $count ->
        [one] art: { $used } is used, so { $ignored } is ignored
       *[other] art: { $used } is used, so { $ignored } are ignored
    }
core-validate-art-duplicates-target =
    { $count ->
        [one] art for { $target }: { $used } is used, so { $ignored } is ignored
       *[other] art for { $target }: { $used } is used, so { $ignored } are ignored
    }

## What an environment that's gone left behind.

core-validate-stray-state = state dir { $dir } has no environment
core-validate-stray-desktop = desktop entry { $file } has no environment
core-validate-stray-art = art dir { $dir } has no environment
core-validate-stray-stats = play stats { $file } has no environment

## The trash. $id is an entry's own id.

core-validate-trash-pending = trash entry { $id } has pending recovery; run `wineo validate --fix`
core-validate-trash-finalizing = trash entry { $id } has pending recovery (finalizing); run `wineo validate --fix`
# $phase is where it stopped.
core-validate-trash-interrupted =
    { $phase ->
        [removing] removing trash entry { $id } was interrupted; recover with `wineo validate --fix`
        [trashed] work on trash entry { $id } was interrupted; recover with `wineo validate --fix`
        [restoring] restoring trash entry { $id } was interrupted; recover with `wineo validate --fix`
       *[pruning] pruning trash entry { $id } was interrupted; recover with `wineo validate --fix`
    }
core-validate-trash-markers = pending trash markers cannot be inspected: { $error }
core-validate-trash-storage = trash storage cannot be inspected: { $error }
# An entry that can't be read. $reason is why, and $why is why wineo can't
# delete it itself. Both are messages of the trash's.
core-validate-trash-unreadable = trash entry { $id } is unreadable ({ $reason }) and blocks { $name }; delete it with `wineo prune { $id }`
core-validate-trash-unreadable-all = trash entry { $id } is unreadable ({ $reason }) and blocks every environment; delete it with `wineo prune { $id }`
core-validate-trash-kept = trash entry { $id } is unreadable ({ $reason }) and blocks { $name }; { $why }, so inspect { $path } and remove it by hand
core-validate-trash-kept-all = trash entry { $id } is unreadable ({ $reason }) and blocks every environment; { $why }, so inspect { $path } and remove it by hand

## GOG games' folders.

core-validate-gog-states = GOG folder states can't be read: { $error }
core-validate-gog-owner = GOG game folder { $folder } names { $owner }, which doesn't exist.
core-validate-gog-taken = { $name }'s GOG game folder { $folder } belongs to { $owner }.
core-validate-gog-mid-update = GOG game folder { $folder } is mid-update. Migrate it again with wineo import gog and finish it.
core-validate-gog-folder-missing = GOG game folder { $folder } is missing.
core-validate-gog-folder-unchecked = GOG game folder { $folder } can't be checked: { $error }.
# Galaxy files wineo kept beside its record of a game folder, which is gone.
core-validate-gog-files = GOG files { $path } belong to a game folder with no record

## Epic games, which wineo installs through Legendary, a program of its own.
## $app is Epic's id for a game.

core-validate-epic-records = Epic game records can't be read: { $error }
core-validate-epic-installed = Legendary's record of installed games can't be read: { $error }
core-validate-epic-folder-missing = Epic game folder { $folder } is missing.
core-validate-epic-folder-unchecked = Epic game folder { $folder } can't be checked: { $error }.
core-validate-epic-shared = { $name } and { $first } both have epic_id { $app }, and one environment owns a game. Remove the copy with wineo rm.
# $floor is the oldest version wineo runs. [epic] legendary is a setting.
core-validate-epic-legendary-older = Epic games need Legendary { $floor } or newer, and { $path } is { $version }. wineo offers to download it the next time Epic needs it, or set [epic] legendary.
core-validate-epic-legendary-none = Epic games need Legendary, and none was found. wineo offers to download it the next time Epic needs it, or set [epic] legendary.

# wineo's record of a game and Legendary's don't agree. $recorded is the version
# in wineo's, and $version the one in Legendary's. $folder is where the game is
# in wineo's, and $path where it is in Legendary's. An ownerless game has no
# environment.
core-validate-epic-not-installed = { $name }'s Epic game isn't in Legendary's record of installed games. Repair it with wineo update { $name } --repair.
core-validate-epic-not-installed-ownerless = Epic game { $app } isn't in Legendary's record of installed games. Forget it with wineo import epic --forget { $app }.
core-validate-epic-elsewhere = { $name }'s Epic game is in { $folder }, but Legendary has it in { $path }. Repair it with wineo update { $name } --repair.
core-validate-epic-elsewhere-ownerless = Epic game { $app } is in { $folder }, but Legendary has it in { $path }. Forget it with wineo import epic --forget { $app }.
core-validate-epic-version = { $name }'s Epic game is version { $recorded }, but Legendary has { $version }. Repair it with wineo update { $name } --repair.
core-validate-epic-version-ownerless = Epic game { $app } is version { $recorded }, but Legendary has { $version }. Forget it with wineo import epic --forget { $app }.
core-validate-epic-unrecorded = { $name }'s Epic game has no version recorded, but Legendary has { $version }. Repair it with wineo update { $name } --repair.
core-validate-epic-unrecorded-ownerless = Epic game { $app } has no version recorded, but Legendary has { $version }. Forget it with wineo import epic --forget { $app }.
core-validate-epic-unversioned = { $name }'s Epic game is version { $recorded }, but Legendary has no version for it. Repair it with wineo update { $name } --repair.
core-validate-epic-unversioned-ownerless = Epic game { $app } is version { $recorded }, but Legendary has no version for it. Forget it with wineo import epic --forget { $app }.
