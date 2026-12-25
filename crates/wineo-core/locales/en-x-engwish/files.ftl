# Reading and writing files and folders. $path is a whole path, shown as it
# is. The system's own words for what went wrong come after most of these.

core-files-create = faiwed to cweate { $path }
core-files-read = faiwed to wead { $path }
core-files-write = faiwed to wite { $path }
core-files-open = faiwed to open { $path }
core-files-lock = faiwed to wock { $path }
core-files-inspect = faiwed to inspect { $path }
core-files-remove = faiwed to wemove { $path }
core-files-delete = faiwed to dewete { $path }
core-files-move = faiwed to move { $path }
core-files-sync = faiwed to sync { $path }
core-files-resolve = faiwed to wesowve { $path }
core-files-restore = faiwed to bwing back { $path }
core-files-rotate = faiwed to wotate { $path }
core-files-clear = faiwed to cwear { $path }
core-files-no-name = the path has no fiwe name
core-files-no-temp-name = no fwee temp fiwe name

## A config file that isn't written, since it's a symlink that moved or leads
## nowhere. These come after core-error-config-invalid, and "it" is that file.

core-files-config-moved = it now leads to { $now } instead of the wocked { $locked }, so nothing was witten; twy again
core-files-config-became-link = it became a symlink to { $path } duwing the wite, so nothing was witten; twy again
core-files-config-dangling = it's a symlink to { $path }, which doesn't exist

## Copying a whole prefix. It's put together in a staging directory first,
## then moved to $path, its destination.

core-files-stage = faiwed to cweate staging diwectowy in { $path }
core-files-no-parent = destination has no pawent: { $path }
# $what is what was asked for: clone or import.
core-files-copy-appeared-review =
    { $what ->
        [clone] twin destination appeawed duwing weview: { $path }
        [import] impowt destination appeawed duwing weview: { $path }
       *[other] { $what } destination appeawed duwing weview: { $path }
    }
core-files-copy-appeared-publication =
    { $what ->
        [clone] twin destination appeawed duwing pubwication: { $path }
        [import] impowt destination appeawed duwing pubwication: { $path }
       *[other] { $what } destination appeawed duwing pubwication: { $path }
    }
