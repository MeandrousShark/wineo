# Copying a prefix: snapshot, clone, and portable. $name is an environment,
# $label a snapshot's label, and $path a file or folder.

## Review lines shared by each, indented under the review's first line.
## $layout is a prefix layout, like Wine or Proton.

review-prefix = { "  " }pwefix: { $path }
review-save-to = { "  " }save to: { $path }
review-source = { "  " }souwce: { $path }
review-copy-to = { "  " }copy to: { $path }
review-runner = { "  " }wunner: { $runner }
review-layout = { "  " }wayout: { $layout }
prefix-layout-wine = Wine
prefix-layout-proton = Proton
review-targets = { "  " }tawgets: { $targets }
review-targets-none = { "  " }tawgets: (none)

## snapshot.

snapshot-none = No snapshots for { $name }
snapshot-removed = Wemoved snapshot { $label } of { $name }
snapshot-recovered = Wecovewed { $name } fwom the intewwupted westowe :3
snapshot-created = Cweated snapshot { $label } of { $name } ^w^
snapshot-canceled = Snapshot cancewed
snapshot-restore-needs-terminal = westowing needs an intewactive tewminal or --yes
snapshot-restore-canceled = Westowe cancewed
snapshot-restore-question = Bwing back { $name } fwom { $label }?
snapshot-restored = Bwought back { $name } fwom snapshot { $label }
snapshot-gog-id-back = Put gog_id { $id } back in { $name }'s config owo
snapshot-epic-id-back = Put epic_id { $id } back in { $name }'s config owo
snapshot-old-subvolume = The owd Btrfs subvowume wemains at { $path }. Wemove it manuawwy when you no longer need it.
snapshot-review = Snapshot { $name } as { $label }
snapshot-must-be-idle = The pwefix and any extewnal wauncher must be idwe, pwease.
snapshot-restore-review = Bwing back { $name } fwom { $label }
snapshot-review-snapshot = { "  " }snapshot: { $path }
snapshot-review-replace-prefix = { "  " }wepwace pwefix: { $path }
snapshot-review-restore-config = { "  " }bwing back config: { $path }
snapshot-review-current-runner = { "  " }cuwwent wunner: { $runner }
snapshot-review-saved-runner = { "  " }saved wunner: { $runner }
# $config is snapshot-review-config-unchanged or -restored.
snapshot-review-config = { "  " }config: { $config }
snapshot-review-config-unchanged = unchanged
snapshot-review-config-restored = bwing back saved settings and tawgets
snapshot-restore-replaces = Cuwwent pwefix contents and config will be wepwaced. Extewnal fiwes stay in pwace.

## clone. $source is the environment cloned and $setting a setting changed
## in the copy.

clone-cloned = Made a twin of { $source } as { $name } uwu
clone-canceled = Twin cancewed
clone-review = Make a twin of { $source } as { $name }
clone-review-kind-native = { "  " }kind: native
clone-review-art = { "  " }awt: copied
clone-review-change = { "  " }change: { $setting }
clone-review-source-path = { "  " }souwce path in settings: { $path } (check after making the twin)
clone-review-external-path = { "  " }extewnal path: { $path } (kept in pwace)
clone-must-be-idle = The souwce and any extewnal wauncher must be idwe. Extewnal game fiwes stay where they are :3

## portable. $folder is the portable folder.

review-snapshots = { "  " }snapshots: { $snapshots }
review-snapshots-none = { "  " }snapshots: (none)
portable-copied = Copied { $name } to { $folder }
portable-canceled = Copy cancewed
portable-review = Copy { $name } to { $folder }
portable-review-global-config = { "  " }gwobal config: copied, prefix_root fowwows the fowder
portable-review-templates = { "  " }tempwates: { $templates }
portable-review-folder-keeps-own = { "  " }gwobal config and tempwates: the fowder's own are kept
portable-review-source-path = { "  " }souwce path in settings: { $path } (check after copying)
portable-native-source-stays = The souwce stays as it is. Extewnal game fiwes stay where they are ^w^
portable-storage-reflink = { "  " }stowage: wefwinked, shawes space with the souwce
portable-storage-full-copy = { "  " }stowage: no reflink here, so the copy takes full space
portable-snapshots-need-reflink = { "  " }snapshots: cweating them or bwinging them back here needs a reflink fiwesystem
portable-storage-unknown = { "  " }stowage: reflink suppowt could not be checked
portable-source-stays = The souwce stays as it is and must be idwe. Wunners and extewnal game fiwes stay where they are.
