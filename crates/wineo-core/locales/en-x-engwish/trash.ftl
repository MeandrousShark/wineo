# What the trash says when an environment can't be removed, restored, or
# pruned, and what it warns about. $path is a whole path, $id a trash entry's
# ID, and $name an environment's name, all shown as they are.

## Reading the trash.

core-trash-id-invalid = invawid twash ID `{ $id }`
core-trash-reading = peeking at { $path }
core-trash-storage-unavailable = twash stowage unavaiwabwe
core-trash-metadata-unavailable = twash metadata unavaiwabwe
core-trash-storage-pending = twash metadata stowage at { $path } is unavaiwabwe; pending wecovewy wemains
core-trash-entry-unexpected = unexpected twash entwy at { $path }
core-trash-path-outside-portable = twash paywoad outside powtabwe fowder: { $path }
core-trash-path-not-utf8 = non-UTF8 twash path
core-trash-path-wrong-root = twash path has wong woot: { $path }
core-trash-path-unsafe = unsafe twash path: { $path }

## A trash entry whose manifest fails its checks. $reason is one of the
## reasons below it, and goes inside brackets.

core-trash-unreadable = twash entwy { $path } is unweadabwe ({ $reason }) and bwocks { $name }; see `wineo validate`
core-trash-unreadable-all = twash entwy { $path } is unweadabwe ({ $reason }) and bwocks evewy enviwonment; see `wineo validate`
# What an entry blocks when nothing says whose it is, in place of a name.
core-trash-blocks-all = evewy enviwonment

core-trash-not-folder = it isn't a fowder
core-trash-manifest-not-file = { $file } isn't a weguwar fiwe
core-trash-manifest-missing = { $file } is missing
core-trash-manifest-unreadable = { $file } can't be wead: { $error }
core-trash-manifest-invalid = { $file } can't be pawsed: { $error }
core-trash-name-invalid = invawid enviwonment name `{ $name }`
core-trash-name-mismatch = its paths don't match its name `{ $name }`
core-trash-version-unsupported = unsuppowted manifest vewsion { $version }
core-trash-id-mismatch = its manifest is for entwy { $id }
core-trash-folder-changed = its fowder's identity changed
core-trash-time-unreadable = unweadabwe wemoval time `{ $time }`
# $kind says what the entry kept: config, art, stats, prefix, or snapshots.
core-trash-payload-invalid =
    { $kind ->
        [config] its config paywoad is invawid
        [art] its awt paywoad is invawid
        [stats] its stats paywoad is invawid
        [prefix] its pwefix paywoad is invawid
       *[snapshots] its snapshots paywoad is invawid
    }
core-trash-payload-copied =
    { $kind ->
        [config] it cwaims an invawid copied config paywoad
        [art] it cwaims an invawid copied awt paywoad
        [stats] it cwaims an invawid copied stats paywoad
        [prefix] it cwaims an invawid copied pwefix paywoad
       *[snapshots] it cwaims an invawid copied snapshots paywoad
    }
core-trash-payload-unrelated = it cwaims an unwewated paywoad at { $path }
core-trash-stage-unsafe = unsafe staging wocation { $path }
core-trash-retained-unrelated = it cwaims an unwewated wetained path { $path }
core-trash-config-missing = it has no config paywoad
core-trash-config-unavailable = its config paywoad is unavaiwabwe
core-trash-prefix-reference-missing = missing pwefix wefewence
core-trash-prefix-identity-missing = missing pwefix identity
core-trash-prefix-inconsistent = its pwefix ownewship is inconsistent
core-trash-prefix-native = pwefix paywoad bewongs to a native config
core-trash-prefix-proxied = pwefix paywoad bewongs to a pwoxied config
core-trash-prefix-differs = its pwefix differs fwom its kept safe config

## Why wineo can't delete an unreadable entry itself. $why is one of these.

core-trash-delete-unsafe = twash entwy { $id } can't be deweted safewy: { $why }
core-trash-prune-unsafe = twash entwy { $id } is unweadabwe ({ $reason }) and can't be deweted safewy ({ $why }); inspect { $path } and wemove it by hand

core-trash-keep-unparsed = its manifest can't be pawsed
core-trash-keep-unowned = wineo can't tell which enviwonment it bewongs to
core-trash-keep-outside = it keeps { $path } outside its fowder
core-trash-keep-pending = it has pending wecovewy
core-trash-keep-unchecked = its pending wecovewy can't be peeked at: { $error }

## Something in the trash stands in the way of other work.

core-trash-blocks-prefix = pwefix wocation bewongs to twash entwy { $id }; bwing back or pwune it fiwst
# $work is what was begun: remove, restore, or prune.
core-trash-pending =
    { $work ->
        [remove] twash entwy { $id } has pending Wemove for { $name }; wecover with `wineo validate --fix`
        [restore] twash entwy { $id } has pending Bwing back for { $name }; wecover with `wineo validate --fix`
       *[prune] twash entwy { $id } has pending Pwune for { $name }; wecover with `wineo validate --fix`
    }
# $phase is where it stopped: removing, restoring, or pruning.
core-trash-interrupted =
    { $phase ->
        [removing] twash entwy { $id } has intewwupted Wemoving for { $name }; wecover with `wineo validate --fix`
        [restoring] twash entwy { $id } has intewwupted Bwinging back for { $name }; wecover with `wineo validate --fix`
       *[pruning] twash entwy { $id } has intewwupted Pwuning for { $name }; wecover with `wineo validate --fix`
    }

## Files and folders that aren't what the trash recorded.

core-trash-inspecting = inspecting { $path }
core-trash-syncing = syncing { $path }
core-trash-payload-irregular = wefusing non-weguwar twash paywoad at { $path }
core-trash-identity-changed = identity changed or stowage unavaiwabwe at { $path }
core-trash-payload-unavailable = paywoad unavaiwabwe
core-trash-payload-storage-unavailable = paywoad stowage unavaiwabwe
core-trash-payload-mounted = paywoad woot is a sepawate mount at { $path }
core-trash-payload-mounted-source = paywoad woot is a sepawate mount at { $path }; use stowage within its fiwesystem
core-trash-no-parent = path has no pawent: { $path }
core-trash-storage-unsafe = unsafe twash stowage at { $path }
core-trash-path-storage-unavailable = stowage unavaiwabwe at { $path }
core-trash-tree-missing = missing twee at { $path }
core-trash-mount-in-entry = nested mount at { $path } is not owned by this twash entwy
core-trash-mount-in-environment = nested mount at { $path } is not owned by this enviwonment
core-trash-payload-unsupported = unsuppowted paywoad at { $path }
core-trash-payload-unsafe = unsafe paywoad at { $path }
core-trash-stage-collision = staging cowwision at { $path }
core-trash-copy-unverified = metadata copy vewification faiwed at { $path }
core-trash-stage-gone = staging disappeawed
core-trash-destination-occupied = twash destination occupied: { $path }
core-trash-source-unavailable = souwce stowage unavaiwabwe
core-trash-payload-unmovable = wawge paywoad cannot be moved on its fiwesystem: { $path }
core-trash-storage-changed = paywoad stowage changed whiwe moving { $path }
core-trash-collision = twash cowwision at { $path }
core-trash-source-changed = souwce changed whiwe copying metadata at { $path }
core-trash-retained-changed = wetained paywoad changed at { $path }
core-trash-retained-unavailable = wetained stowage unavaiwabwe at { $path }

## Btrfs subvolumes. $error is what the btrfs command said.

core-trash-btrfs-needed = Btrfs subvowume at { $path } needs btrfs-progs
core-trash-btrfs-unavailable = btrfs-progs unavaiwabwe
core-trash-btrfs-unverified = cannot vewify Btrfs subvowume at { $path }: { $error }
core-trash-btrfs-property = unexpected Btrfs pwopewty at { $path }: { $property }
core-trash-btrfs-read-only = cannot make Btrfs subvowume witabwe for dewetion at { $path }: { $error }
core-trash-btrfs-deleting = deweting Btrfs subvowume at { $path }

## The markers that let interrupted work be recovered.

core-trash-marker-invalid = invawid pending mawker at { $path }
core-trash-marker-unsafe = unsafe pending mawker path at { $path }
core-trash-markers-several = sevewal pending mawkers for twash entwy { $id }
core-trash-marker-interrupted = twash entwy { $id } has intewwupted wowk; wun `wineo validate --fix`
core-trash-marker-no-portable = powtabwe fowder is unavaiwabwe; pending twash mawker cannot be cweated
core-trash-marker-missing = pending mawker missing for { $id }
core-trash-marker-owner-changed = pending mawker owner changed
core-trash-marker-unfinished = pending mawker for { $id } is not compwete

## Removing an environment. $command is a command to run.

core-trash-remove-prefix-changed = enviwonment pwefix changed whiwe acquiwing wocks; twy again
core-trash-remove-running = { $name } is wunning, stop it fiwst
core-trash-remove-lost = { $name }'s wast wun was lost; cwean it up with `wineo stop { $name }` fiwst
core-trash-remove-state-unreadable = { $name }'s wun state cannot be wead; cwean it up with `wineo stop { $name }` fiwst: { $error }
core-trash-remove-no-prefix = { $name } has no pwefix. Wun wineo rm { $name }
core-trash-remove-prefix-unknown = { $name }'s config cannot identify its pwefix; wemove without --include-prefix instead
core-trash-remove-symlink = { $path } is a symlink, so its pwefix was not moved. Wun `wineo rm { $name }` without --include-prefix instead
core-trash-remove-overlaps = pwefix ovewwaps Wineo twash or metadata stowage: { $path }
core-trash-remove-not-prefix = { $path } is not a wine pwefix. Wun `wineo rm { $name }` without --include-prefix after peeking at its contents
# $names is a list of environments.
core-trash-remove-shared = pwefix { $path } is awso used by { $names }
core-trash-remove-sharing-unknown = { $names } can't be wead, so it's unknown whether { $path } is in use
core-trash-remove-mount-unavailable = pwefix mount unavaiwabwe
core-trash-remove-config-gone = config disappeawed; nothing was wemoved
core-trash-remove-entry-gone = twash entwy disappeawed
# The environment is gone, but its line in library.toml isn't.
core-trash-remove-library = Can't wemove { $name } fwom library.toml: { $error }.

## Restoring an environment, or undoing a removal that stopped partway.

core-trash-restore-exists = enviwonment `{ $name }` awweady exists
core-trash-restore-collision = bwing back cowwision at { $path }
core-trash-restore-collision-kept = bwing back cowwision at { $path }; wetained copy stays at { $kept }
core-trash-restore-missing = paywoad missing at both { $path } and { $kept }
core-trash-restore-copy-changed = wetained copy changed at { $path }
core-trash-restore-copy-missing = wetained copy missing at { $path }
core-trash-restore-copy-unidentified = wetuwned copy has no wecowded identity
core-trash-restore-differs = { $path } differs fwom its wetained copy at { $kept }; both were kept
core-trash-restore-not-restorable = twash entwy can't be bwought back
core-trash-restore-not-removal = twash entwy is not an intewwupted wemoval
core-trash-restore-needs-fix = entwy { $id } needs `wineo validate --fix` fiwst
core-trash-restore-shortcut-unrelated = unwewated desktop showtcut at { $path } was not overwritten
core-trash-restore-shortcut-skipped = enviwonment bwought back, but desktop entwy { $target } was not cweated: { $reason }
core-trash-restore-shortcuts-failed = enviwonment { $name } was bwought back, but its desktop entwies need attention: { $error }
core-trash-restore-kept = { $path } changed after it was copied to the twash, so it stays as it is; the copy fwom befowe is in twash entwy { $id }
core-trash-restore-config-storage = config stowage unavaiwabwe
core-trash-restore-config-copy-gone = config copy disappeawed
core-trash-restore-config-gone = config disappeawed
core-trash-restore-config-missing = twash entwy has no config paywoad
core-trash-restore-config-unavailable = config paywoad unavaiwabwe in twash entwy { $id }

## Deleting entries for good, and recovering interrupted ones.

core-trash-container-unexpected = twash container contains unexpected data: { $path }
core-trash-entry-unexpected-data = twash entwy contains unexpected data at { $path }
core-trash-changed-locking = twash entwy changed whiwe acquiwing wocks; twy again
core-trash-prune-age = age must be positive whole days
core-trash-prune-not-eligible = entwy is not ewigibwe for pwuning
core-trash-prune-changed = entwy changed since confiwmation; weview again
core-trash-prune-readable = twash entwy { $id } can be wead now; peek again
core-trash-prune-readable-review = twash entwy { $id } can be wead now; weview it again
core-trash-recover-portable = powtabwe fowder unavaiwabwe
core-trash-recover-manifest-appeared = twash manifest appeawed duwing wecovewy; twy again
core-trash-recover-payload-stray = twash entwy { $id } has a paywoad without its manifest at { $path }; mawker wetained
core-trash-recover-data-stray = twash entwy { $id } contains data without its manifest; mawker wetained
# $work is what was begun: remove, restore, or prune.
core-trash-recover-manifest-lost =
    { $work ->
        [remove] twash entwy { $id } lost its manifest duwing Wemove; mawker wetained
        [restore] twash entwy { $id } lost its manifest duwing Bwing back; mawker wetained
       *[prune] twash entwy { $id } lost its manifest duwing Pwune; mawker wetained
    }
core-trash-recover-not-interrupted = entwy { $id } is not intewwupted
