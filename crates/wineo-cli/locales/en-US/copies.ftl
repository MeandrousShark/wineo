# Copying a prefix: snapshot, clone, and portable. $name is an environment,
# $label a snapshot's label, and $path a file or folder.

## Review lines shared by each, indented under the review's first line.
## $layout is a prefix layout, like Wine or Proton.

review-prefix = { "  " }prefix: { $path }
review-save-to = { "  " }save to: { $path }
review-source = { "  " }source: { $path }
review-copy-to = { "  " }copy to: { $path }
review-runner = { "  " }runner: { $runner }
review-layout = { "  " }layout: { $layout }
prefix-layout-wine = Wine
prefix-layout-proton = Proton
review-targets = { "  " }targets: { $targets }
review-targets-none = { "  " }targets: (none)

## snapshot.

snapshot-none = No snapshots for { $name }
snapshot-removed = Removed snapshot { $label } of { $name }
snapshot-recovered = Recovered { $name } from the interrupted restore
snapshot-created = Created snapshot { $label } of { $name }
snapshot-canceled = Snapshot canceled
snapshot-restore-needs-terminal = restore needs an interactive terminal or --yes
snapshot-restore-canceled = Restore canceled
snapshot-restore-question = Restore { $name } from { $label }?
snapshot-restored = Restored { $name } from snapshot { $label }
snapshot-gog-id-back = Put gog_id { $id } back in { $name }'s config.
snapshot-epic-id-back = Put epic_id { $id } back in { $name }'s config.
snapshot-old-subvolume = The old Btrfs subvolume remains at { $path }. Remove it manually when you no longer need it.
snapshot-review = Snapshot { $name } as { $label }
snapshot-must-be-idle = The prefix and any external launcher must be idle.
snapshot-restore-review = Restore { $name } from { $label }
snapshot-review-snapshot = { "  " }snapshot: { $path }
snapshot-review-replace-prefix = { "  " }replace prefix: { $path }
snapshot-review-restore-config = { "  " }restore config: { $path }
snapshot-review-current-runner = { "  " }current runner: { $runner }
snapshot-review-saved-runner = { "  " }saved runner: { $runner }
# $config is snapshot-review-config-unchanged or -restored.
snapshot-review-config = { "  " }config: { $config }
snapshot-review-config-unchanged = unchanged
snapshot-review-config-restored = restore saved settings and targets
snapshot-restore-replaces = Current prefix contents and config will be replaced. External files stay in place.

## clone. $source is the environment cloned and $setting a setting changed
## in the copy.

clone-cloned = Cloned { $source } as { $name }
clone-canceled = Clone canceled
clone-review = Clone { $source } as { $name }
clone-review-kind-native = { "  " }kind: native
clone-review-art = { "  " }art: copied
clone-review-change = { "  " }change: { $setting }
clone-review-source-path = { "  " }source path in settings: { $path } (check after cloning)
clone-review-external-path = { "  " }external path: { $path } (kept in place)
clone-must-be-idle = The source and any external launcher must be idle. External game files stay where they are.

## portable. $folder is the portable folder.

review-snapshots = { "  " }snapshots: { $snapshots }
review-snapshots-none = { "  " }snapshots: (none)
portable-copied = Copied { $name } to { $folder }
portable-canceled = Copy canceled
portable-review = Copy { $name } to { $folder }
portable-review-global-config = { "  " }global config: copied, prefix_root follows the folder
portable-review-templates = { "  " }templates: { $templates }
portable-review-folder-keeps-own = { "  " }global config and templates: the folder's own are kept
portable-review-source-path = { "  " }source path in settings: { $path } (check after copying)
portable-native-source-stays = The source stays as it is. External game files stay where they are.
portable-storage-reflink = { "  " }storage: reflinked, shares space with the source
portable-storage-full-copy = { "  " }storage: no reflink here, so the copy takes full space
portable-snapshots-need-reflink = { "  " }snapshots: creating or restoring them here needs a reflink filesystem
portable-storage-unknown = { "  " }storage: reflink support could not be checked
portable-source-stays = The source stays as it is and must be idle. Runners and external game files stay where they are.
