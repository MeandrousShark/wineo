# Copying a prefix: snapshot, clone, and portable. $name is an environment,
# $label a snapshot's label, and $path a file or folder.

## Review lines shared by each, indented under the review's first line.
## $layout is a prefix layout, like Wine or Proton.

review-prefix = { "  " }prefix: { $path }
review-save-to = { "  " }to be kept in: { $path }
review-source = { "  " }source: { $path }
review-copy-to = { "  " }to be copied unto: { $path }
review-runner = { "  " }runner: { $runner }
review-layout = { "  " }layout: { $layout }
review-targets = { "  " }targets: { $targets }
review-targets-none = { "  " }targets: (nought)

## snapshot.

snapshot-none = Snapshots for { $name } there be none
snapshot-removed = Banished snapshot { $label } of { $name }
snapshot-recovered = Reclaimed { $name } from the calling back that was cut short
snapshot-created = Forged snapshot { $label } of { $name }
snapshot-canceled = Snapshot forborne
snapshot-restore-needs-terminal = calling back doth need an interactive terminal or --yes
snapshot-restore-canceled = Calling back forborne
snapshot-restore-question = Call back { $name } from { $label }?
snapshot-restored = Called back { $name } from snapshot { $label }
snapshot-gog-id-back = Return gog_id { $id } unto { $name }'s config.
snapshot-epic-id-back = Return epic_id { $id } unto { $name }'s config.
snapshot-old-subvolume = The old Btrfs subvolume remaineth at { $path }. Banish it by thine own hand when thou no longer needest it.
snapshot-review = Forge a snapshot of { $name } as { $label }
snapshot-must-be-idle = The prefix and any external launcher must lie idle.
snapshot-restore-review = Call back { $name } from { $label }
snapshot-review-snapshot = { "  " }snapshot: { $path }
snapshot-review-replace-prefix = { "  " }prefix to be supplanted: { $path }
snapshot-review-restore-config = { "  " }config to call back: { $path }
snapshot-review-current-runner = { "  " }runner at present: { $runner }
snapshot-review-saved-runner = { "  " }runner as inscribed: { $runner }
# $config is snapshot-review-config-unchanged or -restored.
snapshot-review-config = { "  " }config: { $config }
snapshot-review-config-unchanged = unaltered
snapshot-review-config-restored = call back thy inscribed settings and targets
snapshot-restore-replaces = The prefix contents and config at present shall be supplanted. External files abide in place.

## clone. $source is the environment cloned and $setting a setting changed
## in the copy.

clone-cloned = Made { $source } its twin as { $name }
clone-canceled = The making of the twin was forborne
clone-review = Make { $source } its twin as { $name }
clone-review-kind-native = { "  " }kind: native
clone-review-art = { "  " }art: copied forth
clone-review-change = { "  " }exchange: { $setting }
clone-review-source-path = { "  " }source path in thy settings: { $path } (look to it after cloning)
clone-review-external-path = { "  " }external path: { $path } (abiding in place)
clone-must-be-idle = The source and any external launcher must lie idle. External game files abide where they stand.

## portable. $folder is the portable folder.

review-snapshots = { "  " }snapshots: { $snapshots }
review-snapshots-none = { "  " }snapshots: (nought)
portable-copied = Copied out { $name } unto { $folder }
portable-canceled = Copying forborne
portable-review = Copy it out: { $name } unto { $folder }
portable-review-global-config = { "  " }global config: copied forth, prefix_root followeth the folder
portable-review-templates = { "  " }templates: { $templates }
portable-review-folder-keeps-own = { "  " }global config and templates: the folder's own abide
portable-review-source-path = { "  " }source path in thy settings: { $path } (look to it after copying)
portable-native-source-stays = The source abideth as it is. External game files abide where they stand.
portable-storage-reflink = { "  " }storage: reflinked, and it doth share space with the source
portable-storage-full-copy = { "  " }storage: no reflink here, so the copy taketh full space
portable-snapshots-need-reflink = { "  " }snapshots: forging or calling them back here doth need a reflink filesystem
portable-storage-unknown = { "  " }storage: reflink support could not be looked into
portable-source-stays = The source abideth as it is and must lie idle. Runners and external game files abide where they stand.
