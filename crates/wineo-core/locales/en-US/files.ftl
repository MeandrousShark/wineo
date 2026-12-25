# Reading and writing files and folders. $path is a whole path, shown as it
# is. The system's own words for what went wrong come after most of these.

core-files-create = failed to create { $path }
core-files-read = failed to read { $path }
core-files-write = failed to write { $path }
core-files-open = failed to open { $path }
core-files-lock = failed to lock { $path }
core-files-inspect = failed to inspect { $path }
core-files-remove = failed to remove { $path }
core-files-delete = failed to delete { $path }
core-files-move = failed to move { $path }
core-files-sync = failed to sync { $path }
core-files-resolve = failed to resolve { $path }
core-files-restore = failed to restore { $path }
core-files-rotate = failed to rotate { $path }
core-files-clear = failed to clear { $path }
core-files-no-name = the path has no file name
core-files-no-temp-name = no free temp file name

## A config file that isn't written, since it's a symlink that moved or leads
## nowhere. These come after core-error-config-invalid, and "it" is that file.

core-files-config-moved = it now leads to { $now } instead of the locked { $locked }, so nothing was written; try again
core-files-config-became-link = it became a symlink to { $path } during the write, so nothing was written; try again
core-files-config-dangling = it's a symlink to { $path }, which doesn't exist

## Copying a whole prefix. It's put together in a staging directory first,
## then moved to $path, its destination.

core-files-stage = failed to create staging directory in { $path }
core-files-no-parent = destination has no parent: { $path }
# $what is what was asked for: clone or import.
core-files-copy-appeared-review =
    { $what ->
        [clone] clone destination appeared during review: { $path }
        [import] import destination appeared during review: { $path }
       *[other] { $what } destination appeared during review: { $path }
    }
core-files-copy-appeared-publication =
    { $what ->
        [clone] clone destination appeared during publication: { $path }
        [import] import destination appeared during publication: { $path }
       *[other] { $what } destination appeared during publication: { $path }
    }
