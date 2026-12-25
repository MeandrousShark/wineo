# GOG's offline installers for Linux, opened as packages.

core-gog-package-script = This GOG package has a setup script wineo doesn't support.
# $reason is one of the messages below it, or another program's own words.
core-gog-package-invalid = This isn't a valid GOG package: { $reason }.
# $needed and $free are sizes, like 1.5 GiB, and $place a folder.
core-gog-package-no-space = Not enough space: needs { $needed }, { $free } free on { $place }.
core-gog-package-space-check = failed to check free space on { $path }

## What's wrong with a package. $path is a file's place in it, and $list a file
## in it that lists others.

core-gog-package-sizes = its sizes are too large
core-gog-package-path-utf8 = a path isn't UTF-8
core-gog-package-encrypted = { $path } is encrypted
core-gog-package-kind = { $path } isn't a file, folder, or symlink
core-gog-package-twice = { $path } appears twice
core-gog-package-target-utf8 = { $path }'s target isn't UTF-8
core-gog-package-outside = { $path } points outside the game
core-gog-package-loop = { $path } is a symlink loop
core-gog-package-damaged = its zip directory is damaged
# $path is in quotes already.
core-gog-package-unsafe = { $path } isn't a safe path
core-gog-package-under-symlink = { $path } is beneath the symlink { $parent }
core-gog-package-under-file = { $path } is beneath the file { $parent }
core-gog-package-too-large = { $path } is too large
core-gog-package-size = { $path }'s size doesn't match
core-gog-package-checksum = { $path } doesn't match its size or checksum
core-gog-package-changed = { $path } changed while staging
core-gog-package-not-file = { $path } isn't a file
core-gog-package-list-utf8 = { $list } isn't UTF-8
core-gog-package-list-return = { $list } has a carriage return
# $line is in quotes already.
core-gog-package-list-space = { $list } has an odd space in { $line }
core-gog-package-no-pieces = { $path } has no pieces
core-gog-package-listed-twice = { $path } is listed twice
core-gog-package-used-twice = { $path } is used twice

## Unpacking a package into its staging folder, where it's put together before
## anything in the game changes.

core-gog-package-read = failed to read { $path } from the package
core-gog-package-unpack = failed to unpack { $path }
core-gog-package-assemble = failed to assemble { $path }
core-gog-package-mode = failed to set { $path }'s mode
core-gog-package-staging-open = failed to open the staging folder
core-gog-package-staging-sync = failed to sync the staging folder
core-gog-package-staged-create = failed to create { $path } in staging
core-gog-package-staged-open = failed to open { $path } in staging
core-gog-package-staged-sync = failed to sync { $path } in staging
core-gog-package-staged-check = failed to check { $path } in staging
core-gog-package-staged-assemble = failed to assemble { $path } in staging
core-gog-package-staged-remove = failed to remove { $path } in staging
# $operation is in quotes already.
core-gog-package-operation = { $operation } isn't a valid operation id
