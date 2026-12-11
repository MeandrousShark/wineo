# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = skipped, { $reason }
builds-none = No { $component } builds installed. Extract one into { $dir }
runners-alias = alias
runners-none = No runners installed. Extract one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } has a different build)
runners-different-two = ({ $first } and { $second } have different builds)
runners-different-many = ({ $rest }, and { $last } have different builds)
runners-unknown-version = unknown version

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = remove requires a terminal or --yes; nothing was removed
remove-build-canceled = Canceled. Nothing was removed.
remove-build-runner-removed = Removed runner { $name } ({ $freed } freed)
remove-build-removed = Removed { $component } build { $name } ({ $freed } freed)
