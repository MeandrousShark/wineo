# Tags, progress, and notes: what wineo keeps about each environment
# beside its config. $name is an environment and $tag a tag.

tag-added = Added { $tag } to { $name }
tag-removed = Removed { $tag } from { $name }
tag-already-has = { $name } already has { $tag }
tag-does-not-have = { $name } doesn't have { $tag }

## $progress and $keys are progress values as typed, like beaten.

progress-set = Set progress for { $name } to { $progress }
progress-cleared = Cleared progress for { $name }
progress-already = { $name } is already { $progress }
progress-none = { $name } has no progress
progress-none-is-not-a-value = `none` isn't a progress value; use `wineo progress clear` instead
progress-unknown = unknown progress `{ $value }`: use { $keys }
progress-unknown-filter = unknown progress `{ $value }`: use { $keys }, or { $none }

## notes. $path is a file and $error the system's reason, in English.

notes-stdin-unreadable = failed to read the notes from standard input
notes-cleared = Cleared notes for { $name }
notes-none = { $name } has no notes
notes-saved = Saved notes for { $name }
notes-unchanged = The notes for { $name } are unchanged
notes-edit-needs-terminal = `wineo notes edit` needs a terminal. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-no-editor = Neither VISUAL nor EDITOR is set, so there's no editor to open. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-file-unreadable = failed to read { $path }
notes-editor-did-not-start = failed to start the editor: { $error }
notes-not-utf8 = the notes aren't UTF-8 text
notes-changed-meanwhile = the notes for { $name } were changed while the editor was open, so nothing was saved
notes-editor-exited = the editor exited with code { $code }, so nothing was saved
notes-editor-signaled = the editor was stopped by signal { $signal }, so nothing was saved
notes-editor-failed = the editor failed, so nothing was saved
notes-text-kept = The text is kept in { $path }
notes-file-not-removed = failed to remove { $path }: { $error }

## rm, restore, and trash. $id is a trash entry's id and $path a folder.

rm-waiting = Waiting for wine to exit in { $name }
rm-prefix-already-gone = The prefix is already gone; its config was retained in trash
rm-desktop-entries =
    { $count ->
        [one] Removed { $count } desktop entry
       *[other] Removed { $count } desktop entries
    }
rm-removed-with-prefix = Removed environment { $name } and its prefix to trash { $id }
rm-removed = Removed environment { $name } to trash { $id }
rm-prefix-absent = Prefix was already absent at { $path }
rm-prefix-left = Prefix left at { $path }
rm-snapshots-left = Snapshots left at { $path }
rm-restore-with = Restore with: wineo restore { $id }
rm-prune = To permanently delete, run: wineo prune { $id }
rm-prune-prefix-stays = To permanently delete, run: wineo prune { $id } (the prefix stays)
restore-interrupted = entry { $id } has interrupted work; run `wineo validate --fix`
restore-restored = Restored environment { $name } from trash { $id }
restore-config-invalid = Warning: { $name }'s raw config is still invalid; fix it before desktop entries can be recreated
trash-prefix-included = prefix included
trash-prefix-left = prefix left in place
trash-removal-interrupted = removal interrupted
trash-restoration-interrupted = restoration interrupted
trash-prune-interrupted = prune interrupted - not restorable
# $ago is how long ago, like 3 h ago.
trash-removed = removed { $ago }
# $scope is what an unreadable entry holds up, in core's words.
trash-blocks = blocks { $scope }
trash-unreadable = unreadable
# $reason is core's English.
trash-unreadable-reason = { $reason }; see `wineo validate`
trash-empty = Trash is empty

## rm --leftover. $path is the prefix or a folder of snapshots, $name the name
## it gets in the trash, and $id its trash entry's id.

rm-leftover-review = Move a prefix no environment uses to trash
rm-leftover-size = { "  " }size: { $size }
# $when is how long ago, like "3 days ago".
rm-leftover-changed = { "  " }last changed by Windows: { $when }
rm-leftover-items = { "  " }in it that isn't Windows' own:
rm-leftover-items-none = { "  " }in it that isn't Windows' own: didn't find anything
rm-leftover-items-more = { "    " }{ $count } more (-v to list them)
rm-leftover-name = { "  " }name in the trash: { $name }
# $labels are names of snapshots.
rm-leftover-snapshots = { "  " }snapshots that go along: { $labels } in { $path }
rm-leftover-snapshots-stay = { "  " }snapshots that stay: { $path }
rm-leftover-unchecked = wineo can't check whether other programs, other wineo folders, or your hooks and scripts use it.
rm-leftover-needs-terminal = rm --leftover requires a terminal or --yes; nothing was moved
rm-leftover-canceled = Canceled. Nothing was moved.
rm-leftover-question = Move it to trash?
rm-leftover-moving = Moving it to trash. A large prefix takes a while.
rm-leftover-moved = Moved { $path } to trash { $id } as { $name }

## prune. $removed is when an entry was removed, as its manifest says.

prune-age-form = age must be positive whole days, such as 30d
prune-age-positive = age must be positive whole days
prune-select = select a trash entry, --older-than, or --all
prune-review-failed = Could not review trash entry { $id }: { $error }
prune-none-selected = No trash entries selected.
prune-heading = Permanently delete these trash entries:
prune-entry = { "  " }{ $id }  { $name }  { $removed }  prefix: not included
prune-entry-with-prefix = { "  " }{ $id }  { $name }  { $removed }  prefix: included
prune-entry-unreadable = { "  " }{ $id }  { $scope }  unreadable: { $reason }
prune-needs-terminal = prune requires a terminal or --yes; nothing was deleted
prune-canceled = Canceled. Nothing was deleted.
prune-question = Delete permanently?
prune-pruned = Pruned { $id }
prune-failed = Failed to prune { $id }: { $error }
prune-need-attention =
    { $count ->
        [one] { $count } trash entry still needs attention; run `wineo validate --fix`
       *[other] { $count } trash entries still need attention; run `wineo validate --fix`
    }

## An environment replaced while it was being saved.

library-gone-progress = environment `{ $name }` changed before its progress could be saved
library-gone-notes = environment `{ $name }` changed before its notes could be saved
