# Saving an environment's prefix and config as a snapshot, restoring one, and
# putting back what an interrupted restore left. $path, $prefix, and the like
# are whole paths, $name an environment's name, and $label a snapshot's, all
# shown as they are.

## Before anything is written.

core-snapshot-label-invalid = invalid snapshot label `{ $label }`
core-snapshot-exists = snapshot `{ $label }` already exists
core-snapshot-prefix-moved = configured prefix root changed during inspection
# $names is a list of environments.
core-snapshot-shared =
    { $count ->
        [one] prefix is shared with environment(s): { $names }
       *[other] prefix is shared with environment(s): { $names }
    }
core-snapshot-review-changed = reviewed environment changed; inspect it again
core-snapshot-restore-review-changed = reviewed restore changed; inspect it again
core-snapshot-prefix-changed = prefix changed while creating snapshot; retry
core-snapshot-config-changed = config changed while creating snapshot; retry
core-snapshot-delete-prefix-changed = environment prefix changed; retry
core-snapshot-prefix-outside = prefix is outside the portable folder

## Reading a snapshot.

# $name/$label is the snapshot as it's typed.
core-snapshot-manifest-mismatch = snapshot manifest does not match `{ $name }/{ $label }` and prefix { $prefix }
core-snapshot-config-elsewhere = snapshot config points to a different prefix
core-snapshot-not-directory = expected directory without symlink: { $path }
core-snapshot-not-file = expected regular file: { $path }
core-snapshot-no-parent = snapshot has no parent
core-snapshot-storage-no-parent = snapshot storage has no parent
core-snapshot-prefix-no-parent = prefix has no parent
core-snapshot-marker-no-parent = marker has no parent

## What stops a restore before it starts. gog_id and epic_id are names of
## settings, and $id and $current are the stores' ids for a game.

core-snapshot-mount = { $name }'s prefix has a mount at { $path }. Unmount it first.
core-snapshot-gog-other = The snapshot's gog_id { $id } doesn't match { $name }'s GOG game { $current }.
core-snapshot-gog-several = { $name } owns more than one GOG game folder.
core-snapshot-epic-other = The snapshot's epic_id { $id } doesn't match { $name }'s Epic game { $current }.

## A restore that stopped partway. $staged is where the restored or the
## original prefix was left, $marker a file that lets it be recovered, $error
## what went wrong, and $rollback why it couldn't be put back.

core-snapshot-restore-marker-unfinished = restore stopped while publishing recovery marker: { $error }; staged prefix remains at { $staged }; marker at { $marker }; run `wineo snapshot recover { $name }`
core-snapshot-restore-failed = restore failed: { $error }; rollback failed: { $rollback }; original copy at { $staged }; recovery marker at { $marker }; run `wineo snapshot recover { $name }`
core-snapshot-restore-marker-kept = restore could not clear marker: { $error }; rollback failed: { $rollback }; original copy at { $staged }; recovery marker at { $marker }; run `wineo snapshot recover { $name }`
core-snapshot-restore-marker-unsure = restore completed, but marker durability is uncertain; old prefix remains at { $path }
core-snapshot-restore-old-kept = restored environment, but old prefix remains at { $path }
core-snapshot-exchange = atomic directory exchange unavailable for { $prefix } and { $staged }
core-snapshot-tree-mount = { $path } has a mount at { $mount }, so it was kept

## Recovering an interrupted restore.

# This comes after core-error-config-invalid.
core-snapshot-interrupted = interrupted snapshot restore; run `wineo snapshot recover { $name }`
core-snapshot-environment-unknown = unknown environment `{ $name }`
core-snapshot-marker-invalid = invalid restore marker at { $path }
core-snapshot-marker-elsewhere = restore marker config points to a different prefix
# $configs is a list of the config files that can't be read.
core-snapshot-recover-unread =
    { $count ->
        [one] { $configs } can't be read, so it's unknown whether its prefix is inside { $name }'s. Fix it and run `wineo snapshot recover { $name }` again.
       *[other] { $configs } can't be read, so it's unknown whether its prefix is inside { $name }'s. Fix it and run `wineo snapshot recover { $name }` again.
    }
# $config is a symlink. $now is the file it leads to, and $restored the one it
# led to before.
core-snapshot-recover-config-moved = { $config } now leads to { $now }, but the restore was writing { $restored }, so nothing was changed. Point it back and run `wineo snapshot recover { $name }` again.
core-snapshot-original-unknown = cannot identify original prefix at { $prefix } or { $staged }
core-snapshot-original-changed = original prefix changed at { $path }
core-snapshot-recover-copy-kept = original prefix is back, but the restored copy remains at { $path }
