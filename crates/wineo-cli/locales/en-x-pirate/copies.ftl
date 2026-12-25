# Copying a prefix: snapshot, clone, and portable. $name is an environment,
# $label a snapshot's label, and $path a file or folder.

## Review lines shared by each, indented under the review's first line.
## $layout is a prefix layout, like Wine or Proton.

review-prefix = { "  " }prefix: { $path }
review-save-to = { "  " }tuck it away in: { $path }
review-source = { "  " }source: { $path }
review-copy-to = { "  " }copy it across to: { $path }
review-runner = { "  " }runner: { $runner }
review-layout = { "  " }layout: { $layout }
prefix-layout-wine = Wine
prefix-layout-proton = Proton
review-targets = { "  " }targets: { $targets }
review-targets-none = { "  " }targets: (nary a one)

## snapshot.

snapshot-none = No snapshots for { $name } in the hold
snapshot-removed = Cast off snapshot { $label } of { $name }
snapshot-recovered = Hauled { $name } back from the restore that was cut short
snapshot-created = Built snapshot { $label } of { $name }
snapshot-canceled = Snapshot belayed
snapshot-restore-needs-terminal = restore needs a terminal at the helm or --yes
snapshot-restore-canceled = Restore belayed
snapshot-restore-question = Bring { $name } back from { $label }?
snapshot-restored = Brought { $name } back from snapshot { $label }
snapshot-gog-id-back = Put gog_id { $id } back in { $name }'s config, where it belongs.
snapshot-epic-id-back = Put epic_id { $id } back in { $name }'s config, where it belongs.
snapshot-old-subvolume = The old Btrfs subvolume still lies at { $path }. Cast it off by hand when ye no longer need it.
snapshot-review = Snapshot { $name } as { $label }, ready to tuck away
snapshot-must-be-idle = The prefix and any outside launcher must be at anchor.
snapshot-restore-review = Bring { $name } back from { $label }
snapshot-review-snapshot = { "  " }snapshot: { $path }
snapshot-review-replace-prefix = { "  " }prefix to swap out: { $path }
snapshot-review-restore-config = { "  " }config to bring back: { $path }
snapshot-review-current-runner = { "  " }runner now: { $runner }
snapshot-review-saved-runner = { "  " }runner tucked away: { $runner }
# $config is snapshot-review-config-unchanged or -restored.
snapshot-review-config = { "  " }config: { $config }
snapshot-review-config-unchanged = as it was
snapshot-review-config-restored = bring back the tucked-away settin's and targets
snapshot-restore-replaces = What's in the prefix and config now gets swapped out. Outside files stay put.

## clone. $source is the environment cloned and $setting a setting changed
## in the copy.

clone-cloned = Cloned { $source } as { $name }, shipshape
clone-canceled = Clone belayed
clone-review = Clone { $source } as { $name }, ready to copy
clone-review-kind-native = { "  " }kind: native
clone-review-art = { "  " }art: copied over
clone-review-change = { "  " }changin': { $setting }
clone-review-source-path = { "  " }source path in settin's: { $path } (have a look after clonin')
clone-review-external-path = { "  " }outside path: { $path } (left where it lies)
clone-must-be-idle = The source and any outside launcher must be at anchor. Outside game files stay put.

## portable. $folder is the portable folder.

review-snapshots = { "  " }snapshots: { $snapshots }
review-snapshots-none = { "  " }snapshots: (nary a one)
portable-copied = Copied { $name } over to { $folder }
portable-canceled = Copy belayed
portable-review = Copy { $name } over to { $folder }
portable-review-global-config = { "  " }global config: copied, prefix_root follows the folder wherever she goes
portable-review-templates = { "  " }templates: { $templates }
portable-review-folder-keeps-own = { "  " }global config and templates: the folder keeps its own
portable-review-source-path = { "  " }source path in settin's: { $path } (have a look after copyin')
portable-native-source-stays = The source stays as she be. Outside game files stay put.
portable-storage-reflink = { "  " }storage: reflinked, shares her space with the source
portable-storage-full-copy = { "  " }storage: no reflink in these waters, so the copy takes full space
portable-snapshots-need-reflink = { "  " }snapshots: buildin' or restorin' 'em here needs a reflink filesystem
portable-storage-unknown = { "  " }storage: couldn't check for reflink support
portable-source-stays = The source stays as she be and must be at anchor. Runners and outside game files stay put.
