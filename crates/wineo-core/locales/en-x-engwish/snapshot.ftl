# Saving an environment's prefix and config as a snapshot, restoring one, and
# putting back what an interrupted restore left. $path, $prefix, and the like
# are whole paths, $name an environment's name, and $label a snapshot's, all
# shown as they are.

## Before anything is written.

core-snapshot-label-invalid = invawid snapshot wabel `{ $label }`
core-snapshot-exists = snapshot `{ $label }` awweady exists
core-snapshot-prefix-moved = configuwed pwefix woot changed duwing inspection
# $names is a list of environments.
core-snapshot-shared =
    { $count ->
        [one] pwefix is shawed with enviwonment(s): { $names }
       *[other] pwefix is shawed with enviwonment(s): { $names }
    }
core-snapshot-review-changed = weviewed enviwonment changed; inspect it again
core-snapshot-restore-review-changed = weviewed bwing-back changed; inspect it again
core-snapshot-prefix-changed = pwefix changed whiwe cweating snapshot; twy again
core-snapshot-config-changed = config changed whiwe cweating snapshot; twy again
core-snapshot-delete-prefix-changed = enviwonment pwefix changed; twy again
core-snapshot-prefix-outside = pwefix is outside the powtabwe fowder >w<

## Reading a snapshot.

# $name/$label is the snapshot as it's typed.
core-snapshot-manifest-mismatch = snapshot manifest does not match `{ $name }/{ $label }` and pwefix { $prefix }
core-snapshot-config-elsewhere = snapshot config points to a diffewent pwefix ;w;
core-snapshot-not-directory = expected diwectowy without symlink: { $path }
core-snapshot-not-file = expected weguwar fiwe: { $path }
core-snapshot-no-parent = snapshot has no pawent
core-snapshot-storage-no-parent = snapshot stowage has no pawent
core-snapshot-prefix-no-parent = pwefix has no pawent
core-snapshot-marker-no-parent = mawker has no pawent

## What stops a restore before it starts. gog_id and epic_id are names of
## settings, and $id and $current are the stores' ids for a game.

core-snapshot-mount = { $name }'s pwefix has a mount at { $path }. Unmount it fiwst, pwease.
core-snapshot-gog-other = Oh noes, the snapshot's gog_id { $id } doesn't match { $name }'s GOG game { $current }.
core-snapshot-gog-several = { $name } owns mowe than one GOG game fowder.
core-snapshot-epic-other = Oh noes, the snapshot's epic_id { $id } doesn't match { $name }'s Epic game { $current }.

## A restore that stopped partway. $staged is where the restored or the
## original prefix was left, $marker a file that lets it be recovered, $error
## what went wrong, and $rollback why it couldn't be put back.

core-snapshot-restore-marker-unfinished = bwing-back stopped whiwe pubwishing wecovewy mawker: { $error }; staged pwefix wemains at { $staged }; mawker at { $marker }; wun `wineo snapshot recover { $name }`
core-snapshot-restore-failed = bwing-back faiwed: { $error }; wowwback faiwed: { $rollback }; owiginal copy at { $staged }; wecovewy mawker at { $marker }; wun `wineo snapshot recover { $name }`
core-snapshot-restore-marker-kept = bwing-back could not cwear mawker: { $error }; wowwback faiwed: { $rollback }; owiginal copy at { $staged }; wecovewy mawker at { $marker }; wun `wineo snapshot recover { $name }`
core-snapshot-restore-marker-unsure = bwing-back compweted, but mawker duwabiwity is uncewtain; owd pwefix wemains at { $path }
core-snapshot-restore-old-kept = bwought back enviwonment, but owd pwefix wemains at { $path } ^w^
core-snapshot-exchange = atomic diwectowy exchange unavaiwabwe for { $prefix } and { $staged }
core-snapshot-tree-mount = { $path } has a mount at { $mount }, so it was kept :3

## Recovering an interrupted restore.

# This comes after core-error-config-invalid.
core-snapshot-interrupted = intewwupted snapshot bwing-back; wun `wineo snapshot recover { $name }`
core-snapshot-environment-unknown = unknown enviwonment `{ $name }`
core-snapshot-marker-invalid = invawid bwing-back mawker at { $path }
core-snapshot-marker-elsewhere = bwing-back mawker config points to a diffewent pwefix
# $configs is a list of the config files that can't be read.
core-snapshot-recover-unread =
    { $count ->
        [one] { $configs } can't be wead, so it's unknown whether its pwefix is inside { $name }'s. Fix it and wun `wineo snapshot recover { $name }` again.
       *[other] { $configs } can't be wead, so it's unknown whether its pwefix is inside { $name }'s. Fix it and wun `wineo snapshot recover { $name }` again.
    }
# $config is a symlink. $now is the file it leads to, and $restored the one it
# led to before.
core-snapshot-recover-config-moved = { $config } now leads to { $now }, but the bwing-back was witing { $restored }, so nothing was changed. Point it back and wun `wineo snapshot recover { $name }` again.
core-snapshot-original-unknown = cannot identify owiginal pwefix at { $prefix } or { $staged }
core-snapshot-original-changed = owiginal pwefix changed at { $path }
core-snapshot-recover-copy-kept = owiginal pwefix is back, but the bwought back copy wemains at { $path }
