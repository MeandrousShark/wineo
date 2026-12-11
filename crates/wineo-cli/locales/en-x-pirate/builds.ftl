# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = passed over, { $reason }
builds-none = No { $component } builds aboard. Unpack one into { $dir }
runners-alias = another name for
runners-none = No runners aboard. Unpack one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } carries a different build)
runners-different-two = ({ $first } an' { $second } carry different builds)
runners-different-many = ({ $rest }, an' { $last } carry different builds)
runners-unknown-version = version nobody knows

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = castin' off needs a terminal at the helm or --yes; nothin' was cast off
remove-build-canceled = Belayed. Nothin' was cast off.
remove-build-runner-removed = Cast off runner { $name } ({ $freed } freed up)
remove-build-removed = Cast off { $component } build { $name } ({ $freed } freed up)
