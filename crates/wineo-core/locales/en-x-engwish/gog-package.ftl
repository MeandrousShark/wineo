# GOG's offline installers for Linux, opened as packages.

core-gog-package-script = This GOG package has a setup scwipt wineo doesn't suppowt.
# $reason is one of the messages below it, or another program's own words.
core-gog-package-invalid = Oh noes, this isn't a vawid GOG package: { $reason }.
# $needed and $free are sizes, like 1.5 GiB, and $place a folder.
core-gog-package-no-space = Not enough space: needs { $needed }, { $free } fwee on { $place }.
core-gog-package-space-check = faiwed to check fwee space on { $path }

## What's wrong with a package. $path is a file's place in it, and $list a file
## in it that lists others.

core-gog-package-sizes = its sizes are too wawge
core-gog-package-path-utf8 = a path isn't UTF-8
core-gog-package-encrypted = { $path } is encwypted
core-gog-package-kind = { $path } isn't a fiwe, fowder, or symlink
core-gog-package-twice = { $path } appears twice
core-gog-package-target-utf8 = { $path }'s tawget isn't UTF-8
core-gog-package-outside = { $path } points outside the game
core-gog-package-loop = { $path } is a symlink woop
core-gog-package-damaged = its zip diwectowy is damaged
# $path is in quotes already.
core-gog-package-unsafe = { $path } isn't a safe path
core-gog-package-under-symlink = { $path } is beneath the symlink { $parent }
core-gog-package-under-file = { $path } is beneath the fiwe { $parent }
core-gog-package-too-large = { $path } is too wawge
core-gog-package-size = { $path }'s size doesn't match
core-gog-package-checksum = { $path } doesn't match its size or checksum
core-gog-package-changed = { $path } changed whiwe staging
core-gog-package-not-file = { $path } isn't a fiwe
core-gog-package-list-utf8 = { $list } isn't UTF-8
core-gog-package-list-return = { $list } has a cawwiage wetuwn
# $line is in quotes already.
core-gog-package-list-space = { $list } has an odd space in { $line }
core-gog-package-no-pieces = { $path } has no pieces
core-gog-package-listed-twice = { $path } is wisted twice
core-gog-package-used-twice = { $path } is used twice

## Unpacking a package into its staging folder, where it's put together before
## anything in the game changes.

core-gog-package-read = faiwed to wead { $path } fwom the package
core-gog-package-unpack = faiwed to unpack { $path }
core-gog-package-assemble = faiwed to assembwe { $path }
core-gog-package-mode = faiwed to set { $path }'s mode
core-gog-package-staging-open = faiwed to open the staging fowder
core-gog-package-staging-sync = faiwed to sync the staging fowder
core-gog-package-staged-create = faiwed to cweate { $path } in staging
core-gog-package-staged-open = faiwed to open { $path } in staging
core-gog-package-staged-sync = faiwed to sync { $path } in staging
core-gog-package-staged-check = faiwed to check { $path } in staging
core-gog-package-staged-assemble = faiwed to assembwe { $path } in staging
core-gog-package-staged-remove = faiwed to wemove { $path } in staging
# $operation is in quotes already.
core-gog-package-operation = { $operation } isn't a vawid opewation id
