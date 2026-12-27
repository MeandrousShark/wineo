# Copying a prefix: snapshot, clone, and portable. $name is an environment,
# $label a snapshot's label, and $path a file or folder.

## Review lines shared by each, indented under the review's first line.
## $layout is a prefix layout, like Wine or Proton.

review-prefix = { "  " }prefix: { $path }
review-save-to = { "  " }inscribe to: { $path }
review-source = { "  " }source: { $path }
review-copy-to = { "  " }copy to: { $path }
review-runner = { "  " }runner: { $runner }
review-layout = { "  " }layout: { $layout }
prefix-layout-wine = Wine
prefix-layout-proton = Proton
review-targets = { "  " }targets: { $targets }
review-targets-none = { "  " }targets: (nought)

## snapshot.

snapshot-none = There are no snapshots for { $name }
snapshot-removed = Banished snapshot { $label } of { $name }
snapshot-recovered = Redeemed { $name } from the interrupted restore
snapshot-created = Forged snapshot { $label } of { $name }
snapshot-canceled = Snapshot forborne
snapshot-restore-needs-terminal = restore needeth an interactive terminal or --yes
snapshot-restore-canceled = Restore forborne
snapshot-restore-question = Call back { $name } from { $label }?
snapshot-restored = Called back { $name } from snapshot { $label }
snapshot-gog-id-back = Put gog_id { $id } back into { $name }'s config.
snapshot-epic-id-back = Put epic_id { $id } back into { $name }'s config.
snapshot-old-subvolume = The old Btrfs subvolume remaineth at { $path }. Banish it by hand when thou needest it no longer.
snapshot-review = Forge a snapshot of { $name } as { $label }
snapshot-must-be-idle = The prefix and any external launcher must needs be idle.
snapshot-restore-review = Call back { $name } from { $label }
snapshot-review-snapshot = { "  " }snapshot: { $path }
snapshot-review-replace-prefix = { "  " }prefix to replace: { $path }
snapshot-review-restore-config = { "  " }config to call back: { $path }
snapshot-review-current-runner = { "  " }current runner: { $runner }
snapshot-review-saved-runner = { "  " }saved runner: { $runner }
# $config is snapshot-review-config-unchanged or -restored.
snapshot-review-config = { "  " }config: { $config }
snapshot-review-config-unchanged = unchanged
snapshot-review-config-restored = call back the inscribed settings and targets
snapshot-restore-replaces = The current prefix contents and config shall be replaced. External files stay in place.

## clone. $source is the environment cloned and $setting a setting changed
## in the copy.

clone-cloned = Made a twin of { $source } as { $name }
clone-canceled = Twin forborne
clone-review = Make a twin of { $source } as { $name }
clone-review-kind-native = { "  " }kind: native
clone-review-art = { "  " }art: copied out
clone-review-change = { "  " }change: { $setting }
clone-review-source-path = { "  " }source path in settings: { $path } (look it over once the twin is made)
clone-review-external-path = { "  " }external path: { $path } (kept where it lieth)
clone-must-be-idle = The source and any external launcher must needs be idle. External game files stay where they lie.

## portable. $folder is the portable folder.

review-snapshots = { "  " }snapshots: { $snapshots }
review-snapshots-none = { "  " }snapshots: (nought)
portable-copied = Copied out { $name } to { $folder }
portable-canceled = Copy forborne
portable-review = Copy out { $name } to { $folder }
portable-review-global-config = { "  " }global config: copied out, prefix_root followeth the folder
portable-review-templates = { "  " }templates: { $templates }
portable-review-folder-keeps-own = { "  " }global config and templates: the folder keepeth its own
portable-review-source-path = { "  " }source path in settings: { $path } (look it over once copied)
portable-native-source-stays = The source stayeth as it is. External game files stay where they lie.
portable-storage-reflink = { "  " }storage: reflinked, and shareth space with the source
portable-storage-full-copy = { "  " }storage: no reflink here, so the copy taketh full space
portable-snapshots-need-reflink = { "  " }snapshots: forging or calling them back here needeth a reflink filesystem
portable-storage-unknown = { "  " }storage: could not look into reflink support
portable-source-stays = The source stayeth as it is and must needs be idle. Runners and external game files stay where they lie.
