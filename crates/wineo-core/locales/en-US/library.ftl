# library.toml, which keeps each environment's star, hidden flag, progress,
# notes, and Steam number, and how the desktop app looks. $name is an
# environment's name, and $path a whole path, both shown as they are.

## Why library.toml couldn't be saved. These end up inside the warnings below,
## as $error, so none has a full stop.

core-library-cause-unreadable = it can't be read: { $error }

## A new environment's own entry.

core-library-stamp = Can't update library.toml: { $error }. { $name } may show an old star, hidden flag, progress, notes, or Steam number once it can be read.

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
# $number is a game's number on Steam, like 1145360.
core-library-value-app-id = Steam number { $number }

## The file can't be read at all. $reason is the parser's or the system's own
## words, or core-library-schema-version.

core-library-unreadable = library.toml can't be read ({ $reason })
core-library-unreadable-line = library.toml can't be read (line { $line }: { $reason })
# schema_version is a key in the file, and $version what it's set to.
core-library-schema-version = unsupported schema_version { $version }

## Writing the file, and the one notes are edited in.

core-library-id = failed to make an id for { $name }
core-library-random = failed to get random bytes: { $error }
core-library-notes-name = failed to name a file in { $dir }
core-library-back-up = failed to back up { $path } to { $copy }

## What a check of the file finds. $path here is where in the file it is, like
## view.sort. $expected is one of the core-library-expected messages, and $found
## what's in the file, or one of the core-library-found messages. All of it but
## the words around it is typed as it is in the file.

core-library-field-invalid = library.toml: { $path }: { $expected }, found { $found }
core-library-key-unknown = library.toml: { $path }: unknown key, ignored
# $reason is core-error-app-id-refused.
core-library-app-id-unused = library.toml: { $path }: ignored. { $reason }
# Two actions on one controller button. $action and $taken_by are actions, and
# $wanted and $button are buttons.
core-library-button-taken = library.toml: input.buttons: { $action } can't use { $wanted }, which { $taken_by } uses; { $action } uses { $button } instead
core-library-button-taken-none = library.toml: input.buttons: { $action } can't use { $wanted }, which { $taken_by } uses; { $action } has no button

core-library-found-table = a table
core-library-found-tables = an array of tables
core-library-found-nothing = nothing

core-library-expected-bool = expected true or false
core-library-expected-table = expected a table
core-library-expected-text = expected text
core-library-expected-texts = expected a list of text
core-library-expected-date = expected a date and time with an offset, like 2026-10-17T18:00:00Z
core-library-expected-id = expected 32 lowercase hex characters, which wineo writes itself
core-library-expected-number = expected a whole number from { $least } to { $most }
core-library-expected-one-of = expected one of { $keys }
core-library-expected-stores = expected a list of store ids: { $ids }
core-library-expected-platforms = expected a list of platform ids: { $ids }
core-library-expected-tags = expected a list of tag names
core-library-expected-progress = expected a list of progress keys: { $keys }
core-library-expected-genres = expected a list of genre keys: { $keys }
core-library-expected-folders = expected a list of folder paths
core-library-expected-app-id = expected a Steam app id as the key
# A game's number on Steam, like "1145360".
core-library-expected-app-number = expected a Steam number in quotes, with no 0 in front
core-library-expected-font = expected a font family name
core-library-expected-language = expected a locale tag like en-US
core-library-expected-preset = expected a preset name that isn't empty
core-library-expected-preset-name =
    { $rule ->
        [control] expected a preset name that can't contain control characters
        [space] expected a preset name that can't start or end with whitespace
       *[long] expected a preset name that can't be longer than { $most } characters
    }
core-library-expected-theme-id = expected a theme id
# $prefix is typed before a theme's id. themes/ is a folder.
core-library-expected-theme = expected a built-in theme or { $prefix }<id> of a theme in themes/
core-library-expected-theme-file = expected a theme file in themes/ ({ $id }.toml is missing)
core-library-expected-theme-readable = expected a theme file that can be read ({ $id }.toml in themes/ can't)
core-library-expected-theme-kind =
    { $kind ->
        [dark] expected a dark theme
       *[light] expected a light theme
    }

## A preset is a saved view of the library. Shown under the field its name is
## typed in.

core-library-preset-name =
    { $rule ->
        [empty] Invalid preset name: can't be empty.
        [control] Invalid preset name: can't contain control characters.
        [space] Invalid preset name: can't start or end with whitespace.
       *[long] Invalid preset name: can't be longer than { $most } characters.
    }

## What a repair of the file did. $sentences is the ones below it, one after
## another, and $backup a file's name.

core-library-repair =
    { $sentences }
    Original saved as { $backup }.
# An entry is what the file holds about one environment. $entries is how many
# there were, $full how many came back whole, and $partly how many in part.
core-library-repair-none = No library entries were recognized.
core-library-repair-one = Recovered the one recognized entry.
core-library-repair-all =
    { $count ->
        [one] Recovered all { $entries } recognized entry.
       *[other] Recovered all { $entries } recognized entries.
    }
# $count goes with $entries, $full_count with $full, and $partly_count with
# $partly, for whichever of them the words around them have to agree with. Of
# one entry, $full is always 0.
core-library-repair-some =
    { $count ->
        [one] Recovered { $full } of { $entries } recognized entry fully.
       *[other]
            { $full_count ->
                [one] Recovered { $full } of { $entries } recognized entries fully.
               *[other] Recovered { $full } of { $entries } recognized entries fully.
            }
    }
core-library-repair-some-partly =
    { $count ->
        [one] Recovered { $full } of { $entries } recognized entry fully and { $partly } partly.
       *[other]
            { $full_count ->
                [one]
                    { $partly_count ->
                        [one] Recovered { $full } of { $entries } recognized entries fully and { $partly } partly.
                       *[other] Recovered { $full } of { $entries } recognized entries fully and { $partly } partly.
                    }
               *[other]
                    { $partly_count ->
                        [one] Recovered { $full } of { $entries } recognized entries fully and { $partly } partly.
                       *[other] Recovered { $full } of { $entries } recognized entries fully and { $partly } partly.
                    }
            }
    }
core-library-repair-incomplete = Some data could not be recovered.
core-library-repair-sort =
    { $recovery ->
        [recovered] Sort settings recovered.
        [partly] Sort settings partly recovered.
       *[lost] Sort settings could not be recovered.
    }
core-library-repair-appearance =
    { $recovery ->
        [recovered] Appearance settings recovered.
        [partly] Appearance settings partly recovered.
       *[lost] Appearance settings could not be recovered.
    }
core-library-repair-desktop =
    { $recovery ->
        [recovered] Desktop settings recovered.
        [partly] Desktop settings partly recovered.
       *[lost] Desktop settings could not be recovered.
    }
# Whether wineo may look game details up online.
core-library-repair-details =
    { $recovery ->
        [recovered] Game details settings recovered.
        [partly] Game details settings partly recovered.
       *[lost] Game details settings could not be recovered.
    }
# How the command wineo list orders games. wineo list is typed as it is.
core-library-repair-list =
    { $recovery ->
        [recovered] wineo list settings recovered.
        [partly] wineo list settings partly recovered.
       *[lost] wineo list settings could not be recovered.
    }
core-library-repair-controller =
    { $recovery ->
        [recovered] Controller settings recovered.
        [partly] Controller settings partly recovered.
       *[lost] Controller settings could not be recovered.
    }
core-library-repair-presets =
    { $recovery ->
        [recovered] Presets recovered.
        [partly] Presets partly recovered.
       *[lost] Presets could not be recovered.
    }
# The record of Steam games that were imported or turned down. $dropped is how
# many of its lines didn't come back.
core-library-repair-steam =
    { $recovery ->
        [recovered] Steam game record recovered.
       *[lost] Steam game record could not be recovered.
    }
core-library-repair-steam-partly =
    { $count ->
        [one] Steam game record partly recovered ({ $dropped } dropped).
       *[other] Steam game record partly recovered ({ $dropped } dropped).
    }
