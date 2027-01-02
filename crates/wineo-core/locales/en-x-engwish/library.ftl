# library.toml, which keeps each environment's star, hidden flag, progress,
# notes, and Steam number, and how the desktop app looks. $name is an
# environment's name, and $path a whole path, both shown as they are.

## Why library.toml couldn't be saved. These end up inside the warnings below,
## as $error, so none has a full stop.

core-library-cause-unreadable = it can't be wead: { $error }

## A new environment's own entry.

core-library-stamp = Can't update library.toml: { $error }. { $name } may show an owd star, hidden flag, pwogwess, notes, or Steam numbew once it can be wead.

## Notes left behind by an environment that's gone, when a new one takes its
## name. In the last two, the notes themselves come right after, on lines of
## their own.

core-library-notes-saved = The name { $name } had notes fwom an enviwonment that's gone. They're kept safe in { $path }.
core-library-notes-here = The name { $name } had notes fwom an enviwonment that's gone. They couldn't be saved to a fiwe: { $error }. Here they are:
# $limit is how many characters are shown.
core-library-notes-cut = The name { $name } had notes fwom an enviwonment that's gone. They couldn't be saved to a fiwe: { $error }. They begin, cut to { $limit } chawacters:

## A restored environment whose entry couldn't be written back.

core-library-restore = Can't bwing back { $name } in library.toml: { $error }.
# $values is a list of the ones at the end.
core-library-restore-lost = Can't bwing back { $name } in library.toml: { $error }. Vawues not bwought back: { $values }.
core-library-restore-notes-saved = Can't bwing back { $name } in library.toml: { $error }. Vawues not bwought back: { $values }. The notes are kept safe in { $path }.
# In these two, the notes themselves come right after, on lines of their own.
# $save is why no file could hold them.
core-library-restore-notes-here = Can't bwing back { $name } in library.toml: { $error }. Vawues not bwought back: { $values }. The notes couldn't be saved to a fiwe either: { $save }. Here they are:
core-library-restore-notes-cut = Can't bwing back { $name } in library.toml: { $error }. Vawues not bwought back: { $values }. The notes couldn't be saved to a fiwe either: { $save }. They begin, cut to { $limit } chawacters:

core-library-value-favorite = fav
core-library-value-hidden = hidden
# $date is like 2026-10-17.
core-library-value-added = added { $date }
# $progress is where they were with the game.
core-library-value-progress =
    { $progress ->
        [playing] pwogwess playing
        [on-hold] pwogwess on-hold
        [plan-to-play] pwogwess plan-to-play
        [beaten] pwogwess beaten
        [completed] pwogwess completed
       *[abandoned] pwogwess abandoned
    }
core-library-value-notes = notes
# $number is a game's number on Steam, like 1145360.
core-library-value-app-id = Steam numbew { $number }

## The file can't be read at all. $reason is the parser's or the system's own
## words, or core-library-schema-version.

core-library-unreadable = library.toml can't be wead ({ $reason })
core-library-unreadable-line = library.toml can't be wead (line { $line }: { $reason })
# schema_version is a key in the file, and $version what it's set to.
core-library-schema-version = unsuppowted schema_version { $version }

## Writing the file, and the one notes are edited in.

core-library-id = faiwed to make an id for { $name }
core-library-random = faiwed to get wandom bytes: { $error }
core-library-notes-name = faiwed to name a fiwe in { $dir }
core-library-back-up = faiwed to back up { $path } to { $copy }

## What a check of the file finds. $path here is where in the file it is, like
## view.sort. $expected is one of the core-library-expected messages, and $found
## what's in the file, or one of the core-library-found messages. All of it but
## the words around it is typed as it is in the file.

core-library-field-invalid = library.toml: { $path }: { $expected }, found { $found }
core-library-key-unknown = library.toml: { $path }: unknown key, ignowed
# $reason is core-error-app-id-refused.
core-library-app-id-unused = library.toml: { $path }: ignowed. { $reason }
# Two actions on one controller button. $action and $taken_by are actions, and
# $wanted and $button are buttons.
core-library-button-taken = library.toml: input.buttons: { $action } can't use { $wanted }, which { $taken_by } uses; { $action } uses { $button } instead
core-library-button-taken-none = library.toml: input.buttons: { $action } can't use { $wanted }, which { $taken_by } uses; { $action } has no button

core-library-found-table = a tabwe
core-library-found-tables = an awway of tabwes
core-library-found-nothing = nothing

core-library-expected-bool = expected true or false
core-library-expected-table = expected a tabwe
core-library-expected-text = expected text
core-library-expected-texts = expected a wist of text
core-library-expected-date = expected a date and time with an offset, wike 2026-10-17T18:00:00Z
core-library-expected-id = expected 32 wowewcase hex chawacters, which wineo wites itsewf
core-library-expected-number = expected a whole number fwom { $least } to { $most }
core-library-expected-one-of = expected one of { $keys }
core-library-expected-stores = expected a wist of stowe ids: { $ids }
core-library-expected-platforms = expected a wist of pwatfowm ids: { $ids }
core-library-expected-tags = expected a wist of tag names
core-library-expected-progress = expected a wist of pwogwess keys: { $keys }
core-library-expected-genres = expected a wist of genwe keys: { $keys }
core-library-expected-folders = expected a wist of fowder paths
core-library-expected-app-id = expected a Steam app id as the key
# A game's number on Steam, like "1145360".
core-library-expected-app-number = expected a Steam numbew in quotes, with no 0 in fwont
core-library-expected-font = expected a font famiwy name
core-library-expected-language = expected a wocawe tag wike en-US
core-library-expected-preset = expected a pweset name that isn't empty
core-library-expected-preset-name =
    { $rule ->
        [control] expected a pweset name that can't contain contwol chawacters
        [space] expected a pweset name that can't stawt or end with whitespace
       *[long] expected a pweset name that can't be longer than { $most } chawacters
    }
core-library-expected-theme-id = expected a theme id
# $prefix is typed before a theme's id. themes/ is a folder.
core-library-expected-theme = expected a buiwt-in theme or { $prefix }<id> of a theme in themes/
core-library-expected-theme-file = expected a theme fiwe in themes/ ({ $id }.toml is missing)
core-library-expected-theme-readable = expected a theme fiwe that can be wead ({ $id }.toml in themes/ can't)
core-library-expected-theme-kind =
    { $kind ->
        [dark] expected a dawk theme
       *[light] expected a light theme
    }

## A preset is a saved view of the library. Shown under the field its name is
## typed in.

core-library-preset-name =
    { $rule ->
        [empty] Invawid pweset name: can't be empty.
        [control] Invawid pweset name: can't contain contwol chawacters.
        [space] Invawid pweset name: can't stawt or end with whitespace.
       *[long] Invawid pweset name: can't be longer than { $most } chawacters.
    }

## What a repair of the file did. $sentences is the ones below it, one after
## another, and $backup a file's name.

core-library-repair =
    { $sentences }
    Owiginal kept safe as { $backup }.
# An entry is what the file holds about one environment. $entries is how many
# there were, $full how many came back whole, and $partly how many in part.
core-library-repair-none = No wibwawy entwies were wecognized.
core-library-repair-one = Wecovewed the one wecognized entwy.
core-library-repair-all =
    { $count ->
        [one] Wecovewed all { $entries } wecognized entwy.
       *[other] Wecovewed all { $entries } wecognized entwies.
    }
# $count goes with $entries, $full_count with $full, and $partly_count with
# $partly, for whichever of them the words around them have to agree with. Of
# one entry, $full is always 0.
core-library-repair-some =
    { $count ->
        [one] Wecovewed { $full } of { $entries } wecognized entwy fuwwy.
       *[other]
            { $full_count ->
                [one] Wecovewed { $full } of { $entries } wecognized entwies fuwwy.
               *[other] Wecovewed { $full } of { $entries } wecognized entwies fuwwy.
            }
    }
core-library-repair-some-partly =
    { $count ->
        [one] Wecovewed { $full } of { $entries } wecognized entwy fuwwy and { $partly } pawtwy.
       *[other]
            { $full_count ->
                [one]
                    { $partly_count ->
                        [one] Wecovewed { $full } of { $entries } wecognized entwies fuwwy and { $partly } pawtwy.
                       *[other] Wecovewed { $full } of { $entries } wecognized entwies fuwwy and { $partly } pawtwy.
                    }
               *[other]
                    { $partly_count ->
                        [one] Wecovewed { $full } of { $entries } wecognized entwies fuwwy and { $partly } pawtwy.
                       *[other] Wecovewed { $full } of { $entries } wecognized entwies fuwwy and { $partly } pawtwy.
                    }
            }
    }
core-library-repair-incomplete = Some data could not be wecovewed.
core-library-repair-sort =
    { $recovery ->
        [recovered] Sowt settings wecovewed.
        [partly] Sowt settings pawtwy wecovewed.
       *[lost] Sowt settings could not be wecovewed.
    }
core-library-repair-appearance =
    { $recovery ->
        [recovered] Appeawance settings wecovewed.
        [partly] Appeawance settings pawtwy wecovewed.
       *[lost] Appeawance settings could not be wecovewed.
    }
core-library-repair-desktop =
    { $recovery ->
        [recovered] Desktop settings wecovewed.
        [partly] Desktop settings pawtwy wecovewed.
       *[lost] Desktop settings could not be wecovewed.
    }
# Whether wineo may look game details up online.
core-library-repair-details =
    { $recovery ->
        [recovered] Game detaiws settings wecovewed.
        [partly] Game detaiws settings pawtwy wecovewed.
       *[lost] Game detaiws settings could not be wecovewed.
    }
# How the command wineo list orders games. wineo list is typed as it is.
core-library-repair-list =
    { $recovery ->
        [recovered] wineo list settings wecovewed.
        [partly] wineo list settings pawtwy wecovewed.
       *[lost] wineo list settings could not be wecovewed.
    }
core-library-repair-controller =
    { $recovery ->
        [recovered] Contwowwer settings wecovewed.
        [partly] Contwowwer settings pawtwy wecovewed.
       *[lost] Contwowwer settings could not be wecovewed.
    }
core-library-repair-presets =
    { $recovery ->
        [recovered] Pwesets wecovewed.
        [partly] Pwesets pawtwy wecovewed.
       *[lost] Pwesets could not be wecovewed.
    }
# The record of Steam games that were imported or turned down. $dropped is how
# many of its lines didn't come back.
core-library-repair-steam =
    { $recovery ->
        [recovered] Steam game wecowd wecovewed.
       *[lost] Steam game wecowd could not be wecovewed.
    }
core-library-repair-steam-partly =
    { $count ->
        [one] Steam game wecowd pawtwy wecovewed ({ $dropped } dwopped).
       *[other] Steam game wecowd pawtwy wecovewed ({ $dropped } dwopped).
    }
