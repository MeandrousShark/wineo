# Copying an environment into a portable folder, one that holds everything
# wineo needs. $path and $folder are whole paths, $name an environment's name,
# and $label a snapshot's, all shown as they are.

## Before anything is copied.

# --portable is typed as it is.
core-portable-from-portable = powtabwe copy weads the standawd wayout; dwop --portable
core-portable-no-folder = no powtabwe fowder sewected
core-portable-config-no-parent = config dir has no pawent
core-portable-exists = enviwonment `{ $name }` awweady exists in { $folder }
core-portable-path-exists = { $path } awweady exists; move it aside if a copy was intewwupted
core-portable-overlap = { $path } ovewwaps the powtabwe fowder { $folder }
core-portable-review-changed = the weviewed enviwonment changed; inspect it again befowe copying

## Something that changed or turned up during the copy.

core-portable-appeared-review = powtabwe copy destination appeawed duwing weview: { $path }
core-portable-appeared-publication = powtabwe copy destination appeawed duwing pubwication: { $path }
core-portable-snapshot-changed = snapshot `{ $label }` changed whiwe it was being copied; twy again
core-portable-templates-changed = tempwates changed whiwe they were being copied; twy again
# $error is why the copy stopped, and $paths a list of what it left.
core-portable-left = { $error }; copied fiwes wemain at { $paths }; move them aside and twy again

## Warnings from a copy that finished. library.toml keeps each environment's
## star, hidden flag, progress, notes, and Steam number.

core-portable-library-newer = Can't wead the souwce library.toml: it was witten by a newer wineo. The copy of { $name } didn't keep its fav, hidden flag, added date, pwogwess, notes, or Steam numbew.
# $error is the system's or a parser's own words.
core-portable-library-unreadable = Can't wead the souwce library.toml: { $error }. The copy of { $name } didn't keep its fav, hidden flag, added date, pwogwess, notes, or Steam numbew.
core-portable-library-unwritten = Can't update library.toml: { $error }. The copy of { $name } may not keep its fav, hidden flag, pwogwess, notes, or Steam numbew.
