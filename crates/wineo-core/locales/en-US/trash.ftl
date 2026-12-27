# What the trash says when an environment can't be removed, restored, or
# pruned, and what it warns about. $path is a whole path, $id a trash entry's
# ID, and $name an environment's name, all shown as they are.

## Reading the trash.

core-trash-id-invalid = invalid trash ID `{ $id }`
core-trash-reading = reading { $path }
core-trash-storage-unavailable = trash storage unavailable
core-trash-metadata-unavailable = trash metadata unavailable
core-trash-storage-pending = trash metadata storage at { $path } is unavailable; pending recovery remains
core-trash-entry-unexpected = unexpected trash entry at { $path }
core-trash-path-outside-portable = trash payload outside portable folder: { $path }
core-trash-path-not-utf8 = non-UTF8 trash path
core-trash-path-wrong-root = trash path has wrong root: { $path }
core-trash-path-unsafe = unsafe trash path: { $path }

## A trash entry whose manifest fails its checks. $reason is one of the
## reasons below it, and goes inside brackets.

core-trash-unreadable = trash entry { $path } is unreadable ({ $reason }) and blocks { $name }; see `wineo validate`
core-trash-unreadable-all = trash entry { $path } is unreadable ({ $reason }) and blocks every environment; see `wineo validate`
# What an entry blocks when nothing says whose it is, in place of a name.
core-trash-blocks-all = every environment

core-trash-not-folder = it isn't a folder
core-trash-manifest-not-file = { $file } isn't a regular file
core-trash-manifest-missing = { $file } is missing
core-trash-manifest-unreadable = { $file } can't be read: { $error }
core-trash-manifest-invalid = { $file } can't be parsed: { $error }
core-trash-name-invalid = invalid environment name `{ $name }`
core-trash-name-mismatch = its paths don't match its name `{ $name }`
core-trash-version-unsupported = unsupported manifest version { $version }
core-trash-id-mismatch = its manifest is for entry { $id }
core-trash-folder-changed = its folder's identity changed
core-trash-time-unreadable = unreadable removal time `{ $time }`
# $kind says what the entry kept: config, art, stats, prefix, or snapshots.
core-trash-payload-invalid =
    { $kind ->
        [config] its config payload is invalid
        [art] its art payload is invalid
        [stats] its stats payload is invalid
        [prefix] its prefix payload is invalid
       *[snapshots] its snapshots payload is invalid
    }
core-trash-payload-copied =
    { $kind ->
        [config] it claims an invalid copied config payload
        [art] it claims an invalid copied art payload
        [stats] it claims an invalid copied stats payload
        [prefix] it claims an invalid copied prefix payload
       *[snapshots] it claims an invalid copied snapshots payload
    }
core-trash-payload-unrelated = it claims an unrelated payload at { $path }
core-trash-stage-unsafe = unsafe staging location { $path }
core-trash-retained-unrelated = it claims an unrelated retained path { $path }
core-trash-config-missing = it has no config payload
core-trash-config-unavailable = its config payload is unavailable
core-trash-prefix-reference-missing = missing prefix reference
core-trash-prefix-identity-missing = missing prefix identity
core-trash-prefix-inconsistent = its prefix ownership is inconsistent
core-trash-prefix-native = prefix payload belongs to a native config
core-trash-prefix-proxied = prefix payload belongs to a proxied config
core-trash-prefix-differs = its prefix differs from its saved config

## Why wineo can't delete an unreadable entry itself. $why is one of these.

core-trash-delete-unsafe = trash entry { $id } can't be deleted safely: { $why }
core-trash-prune-unsafe = trash entry { $id } is unreadable ({ $reason }) and can't be deleted safely ({ $why }); inspect { $path } and remove it by hand

core-trash-keep-unparsed = its manifest can't be parsed
core-trash-keep-unowned = wineo can't tell which environment it belongs to
core-trash-keep-outside = it keeps { $path } outside its folder
core-trash-keep-pending = it has pending recovery
core-trash-keep-unchecked = its pending recovery can't be checked: { $error }

## Something in the trash stands in the way of other work.

core-trash-blocks-prefix = prefix location belongs to trash entry { $id }; restore or prune it first
# $work is what was begun: remove, restore, or prune.
core-trash-pending =
    { $work ->
        [remove] removing trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
        [restore] restoring trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
       *[prune] pruning trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
    }
# $phase is where it stopped: removing, restoring, or pruning.
core-trash-interrupted =
    { $phase ->
        [removing] removing trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
        [restoring] restoring trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
       *[pruning] pruning trash entry { $id } for { $name } was interrupted; recover with `wineo validate --fix`
    }

## Files and folders that aren't what the trash recorded.

core-trash-inspecting = inspecting { $path }
core-trash-syncing = syncing { $path }
core-trash-payload-irregular = refusing non-regular trash payload at { $path }
core-trash-identity-changed = identity changed or storage unavailable at { $path }
core-trash-payload-unavailable = payload unavailable
core-trash-payload-storage-unavailable = payload storage unavailable
core-trash-payload-mounted = payload root is a separate mount at { $path }
core-trash-payload-mounted-source = payload root is a separate mount at { $path }; use storage within its filesystem
core-trash-no-parent = path has no parent: { $path }
core-trash-storage-unsafe = unsafe trash storage at { $path }
core-trash-path-storage-unavailable = storage unavailable at { $path }
core-trash-tree-missing = missing tree at { $path }
core-trash-mount-in-entry = nested mount at { $path } is not owned by this trash entry
core-trash-mount-in-environment = nested mount at { $path } is not owned by this environment
core-trash-payload-unsupported = unsupported payload at { $path }
core-trash-payload-unsafe = unsafe payload at { $path }
core-trash-stage-collision = staging collision at { $path }
core-trash-copy-unverified = metadata copy verification failed at { $path }
core-trash-stage-gone = staging disappeared
core-trash-destination-occupied = trash destination occupied: { $path }
core-trash-source-unavailable = source storage unavailable
core-trash-payload-unmovable = large payload cannot be moved on its filesystem: { $path }
core-trash-storage-changed = payload storage changed while moving { $path }
core-trash-collision = trash collision at { $path }
core-trash-source-changed = source changed while copying metadata at { $path }
core-trash-retained-changed = retained payload changed at { $path }
core-trash-retained-unavailable = retained storage unavailable at { $path }

## Btrfs subvolumes. $error is what the btrfs command said.

core-trash-btrfs-needed = Btrfs subvolume at { $path } needs btrfs-progs
core-trash-btrfs-unavailable = btrfs-progs unavailable
core-trash-btrfs-unverified = cannot verify Btrfs subvolume at { $path }: { $error }
core-trash-btrfs-property = unexpected Btrfs property at { $path }: { $property }
core-trash-btrfs-read-only = cannot make Btrfs subvolume writable for deletion at { $path }: { $error }
core-trash-btrfs-deleting = deleting Btrfs subvolume at { $path }

## The markers that let interrupted work be recovered.

core-trash-marker-invalid = invalid pending marker at { $path }
core-trash-marker-unsafe = unsafe pending marker path at { $path }
core-trash-markers-several = several pending markers for trash entry { $id }
core-trash-marker-interrupted = trash entry { $id } has interrupted work; run `wineo validate --fix`
core-trash-marker-no-portable = portable folder is unavailable; pending trash marker cannot be created
core-trash-marker-missing = pending marker missing for { $id }
core-trash-marker-owner-changed = pending marker owner changed
core-trash-marker-unfinished = pending marker for { $id } is not complete

## Removing an environment. $command is a command to run.

core-trash-remove-prefix-changed = environment prefix changed while acquiring locks; retry
core-trash-remove-running = { $name } is running, stop it first
core-trash-remove-lost = { $name }'s last run was lost; clean it up with `wineo stop { $name }` first
core-trash-remove-state-unreadable = { $name }'s run state cannot be read; clean it up with `wineo stop { $name }` first: { $error }
core-trash-remove-no-prefix = { $name } has no prefix. Run wineo rm { $name }
core-trash-remove-prefix-unknown = { $name }'s config cannot identify its prefix; remove without --include-prefix instead
core-trash-remove-symlink = { $path } is a symlink, so its prefix was not moved. Run `wineo rm { $name }` without --include-prefix instead
core-trash-remove-overlaps = prefix overlaps Wineo trash or metadata storage: { $path }
core-trash-remove-not-prefix = { $path } is not a wine prefix. Run `wineo rm { $name }` without --include-prefix after checking its contents
# $names is a list of environments.
core-trash-remove-shared = prefix { $path } is also used by { $names }
core-trash-remove-sharing-unknown = { $names } can't be read, so it's unknown whether { $path } is in use
core-trash-remove-mount-unavailable = prefix mount unavailable
core-trash-remove-config-gone = config disappeared; nothing was removed
core-trash-remove-entry-gone = trash entry disappeared
# The environment is gone, but its line in library.toml isn't.
core-trash-remove-library = Can't remove { $name } from library.toml: { $error }.

## Restoring an environment, or undoing a removal that stopped partway.

core-trash-restore-exists = environment `{ $name }` already exists
core-trash-restore-collision = restore collision at { $path }
core-trash-restore-collision-kept = restore collision at { $path }; retained copy stays at { $kept }
core-trash-restore-missing = payload missing at both { $path } and { $kept }
core-trash-restore-copy-changed = retained copy changed at { $path }
core-trash-restore-copy-missing = retained copy missing at { $path }
core-trash-restore-copy-unidentified = returned copy has no recorded identity
core-trash-restore-differs = { $path } differs from its retained copy at { $kept }; both were kept
core-trash-restore-not-restorable = trash entry is not restorable
core-trash-restore-not-removal = trash entry is not an interrupted removal
core-trash-restore-needs-fix = entry { $id } needs `wineo validate --fix` first
core-trash-restore-shortcut-unrelated = unrelated desktop shortcut at { $path } was not overwritten
core-trash-restore-shortcut-skipped = environment restored, but desktop entry { $target } was not created: { $reason }
core-trash-restore-shortcuts-failed = environment { $name } was restored, but its desktop entries need attention: { $error }
core-trash-restore-kept = { $path } changed after it was copied to the trash, so it stays as it is; the copy from before is in trash entry { $id }
core-trash-restore-config-storage = config storage unavailable
core-trash-restore-config-copy-gone = config copy disappeared
core-trash-restore-config-gone = config disappeared
core-trash-restore-config-missing = trash entry has no config payload
core-trash-restore-config-unavailable = config payload unavailable in trash entry { $id }

## Deleting entries for good, and recovering interrupted ones.

core-trash-container-unexpected = trash container contains unexpected data: { $path }
core-trash-entry-unexpected-data = trash entry contains unexpected data at { $path }
core-trash-changed-locking = trash entry changed while acquiring locks; retry
core-trash-prune-age = age must be positive whole days
core-trash-prune-not-eligible = entry is not eligible for pruning
core-trash-prune-changed = entry changed since confirmation; review again
core-trash-prune-readable = trash entry { $id } can be read now; check again
core-trash-prune-readable-review = trash entry { $id } can be read now; review it again
core-trash-recover-portable = portable folder unavailable
core-trash-recover-manifest-appeared = trash manifest appeared during recovery; retry
core-trash-recover-payload-stray = trash entry { $id } has a payload without its manifest at { $path }; marker retained
core-trash-recover-data-stray = trash entry { $id } contains data without its manifest; marker retained
# $work is what was begun: remove, restore, or prune.
core-trash-recover-manifest-lost =
    { $work ->
        [remove] trash entry { $id } lost its manifest during Remove; marker retained
        [restore] trash entry { $id } lost its manifest during Restore; marker retained
       *[prune] trash entry { $id } lost its manifest during Prune; marker retained
    }
core-trash-recover-not-interrupted = entry { $id } is not interrupted
