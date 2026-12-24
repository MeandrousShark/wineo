# Warnings about library.toml, which keeps each environment's star, hidden
# flag, progress, and notes. $name is an environment's name, and $path a whole
# path, both shown as they are.

## Why library.toml couldn't be saved. These end up inside the warnings below,
## as $error, so none has a full stop.

core-library-cause-unreadable = it can't be read: { $error }

core-library-create = failed to create { $path }
core-library-write = failed to write { $path }

## A new environment's own entry.

core-library-stamp = Can't update library.toml: { $error }. { $name } may show an old star, hidden flag, progress, or notes once it can be read.

## Notes left behind by an environment that's gone, when a new one takes its
## name. In the last two, the notes themselves come right after, on lines of
## their own.

core-library-notes-saved = The name { $name } had notes from an environment that's gone. They're saved in { $path }.
core-library-notes-here = The name { $name } had notes from an environment that's gone. They couldn't be saved to a file: { $error }. Here they are:
# $limit is how many characters are shown.
core-library-notes-cut = The name { $name } had notes from an environment that's gone. They couldn't be saved to a file: { $error }. They begin, cut to { $limit } characters:

## A restored environment whose entry couldn't be written back.

core-library-restore = Can't restore { $name } in library.toml: { $error }.
# $values is a list of the ones at the end.
core-library-restore-lost = Can't restore { $name } in library.toml: { $error }. Values not restored: { $values }.
core-library-restore-notes-saved = Can't restore { $name } in library.toml: { $error }. Values not restored: { $values }. The notes are saved in { $path }.
# In these two, the notes themselves come right after, on lines of their own.
# $save is why no file could hold them.
core-library-restore-notes-here = Can't restore { $name } in library.toml: { $error }. Values not restored: { $values }. The notes couldn't be saved to a file either: { $save }. Here they are:
core-library-restore-notes-cut = Can't restore { $name } in library.toml: { $error }. Values not restored: { $values }. The notes couldn't be saved to a file either: { $save }. They begin, cut to { $limit } characters:

core-library-value-favorite = favorite
core-library-value-hidden = hidden
# $date is like 2026-10-17.
core-library-value-added = added { $date }
# $progress is where they were with the game.
core-library-value-progress =
    { $progress ->
        [playing] progress playing
        [on-hold] progress on-hold
        [plan-to-play] progress plan-to-play
        [beaten] progress beaten
        [completed] progress completed
       *[abandoned] progress abandoned
    }
core-library-value-notes = notes
