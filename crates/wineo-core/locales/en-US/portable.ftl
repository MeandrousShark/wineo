# Copying an environment into a portable folder, one that holds everything
# wineo needs. $path and $folder are whole paths, $name an environment's name,
# and $label a snapshot's, all shown as they are.

## Before anything is copied.

# --portable is typed as it is.
core-portable-from-portable = portable copy reads the standard layout; drop --portable
core-portable-no-folder = no portable folder selected
core-portable-config-no-parent = config dir has no parent
core-portable-exists = environment `{ $name }` already exists in { $folder }
core-portable-path-exists = { $path } already exists; move it aside if a copy was interrupted
core-portable-overlap = { $path } overlaps the portable folder { $folder }
core-portable-review-changed = the reviewed environment changed; inspect it again before copying

## Something that changed or turned up during the copy.

core-portable-appeared-review = portable copy destination appeared during review: { $path }
core-portable-appeared-publication = portable copy destination appeared during publication: { $path }
core-portable-snapshot-changed = snapshot `{ $label }` changed while it was being copied; try again
core-portable-templates-changed = templates changed while they were being copied; try again
# $error is why the copy stopped, and $paths a list of what it left.
core-portable-left = { $error }; copied files remain at { $paths }; move them aside and retry

## Warnings from a copy that finished. library.toml keeps each environment's
## star, hidden flag, progress, notes, and Steam number.

core-portable-library-newer = Can't read the source library.toml: it was written by a newer wineo. The copy of { $name } didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number.
# $error is the system's or a parser's own words.
core-portable-library-unreadable = Can't read the source library.toml: { $error }. The copy of { $name } didn't keep its favorite, hidden flag, added date, progress, notes, or Steam number.
core-portable-library-unwritten = Can't update library.toml: { $error }. The copy of { $name } may not keep its favorite, hidden flag, progress, notes, or Steam number.
