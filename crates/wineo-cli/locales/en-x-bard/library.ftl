# Tags, progress, and notes: what wineo keeps about each environment
# beside its config. $name is an environment and $tag a tag.

tag-added = Added { $tag } unto { $name }
tag-removed = Banished { $tag } from { $name }
tag-already-has = { $name } already hath { $tag }
tag-does-not-have = { $name } hath not { $tag }

## $progress and $keys are progress values as typed, like beaten.

progress-set = Set { $name }'s progress at { $progress }
progress-cleared = Cleared the progress of { $name }
progress-already = { $name } standeth already at { $progress }
progress-none = { $name } is Unbegun
progress-none-is-not-a-value = `none` is not a progress value; use `wineo progress clear` instead
progress-unknown = progress `{ $value }` is unknown: use { $keys }
progress-unknown-filter = progress `{ $value }` is unknown: use { $keys }, or { $none }

## notes. $path is a file and $error the system's reason, in English.

notes-stdin-unreadable = could not read the notes from standard input
notes-cleared = Cleared the notes of { $name }
notes-none = { $name } hath no notes
notes-saved = Inscribed notes for { $name }
notes-unchanged = The notes of { $name } stand unchanged
notes-edit-needs-terminal = `wineo notes edit` needeth a terminal. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-no-editor = Neither VISUAL nor EDITOR is set, so there is no editor to unfold. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-file-unreadable = could not read { $path }
notes-editor-did-not-start = could not start the editor: { $error }
notes-not-utf8 = the notes are no UTF-8 text
notes-changed-meanwhile = the notes of { $name } were changed whilst the editor stood open, so nought was inscribed
notes-editor-exited = the editor exited with code { $code }, so nought was inscribed
notes-editor-signaled = the editor was stopped by signal { $signal }, so nought was inscribed
notes-editor-failed = the editor hath failed, so nought was inscribed
notes-text-kept = The text is kept safe in { $path }
notes-file-not-removed = could not banish { $path }: { $error }

## rm, restore, and trash. $id is a trash entry's id and $path a folder.

rm-waiting = Awaiting wine's exit in { $name }
rm-prefix-already-gone = The prefix is already gone; its config was kept in the trash
rm-desktop-entries =
    { $count ->
        [one] Banished { $count } desktop entry
       *[other] Banished { $count } desktop entries
    }
rm-removed-with-prefix = Banished environment { $name } and its prefix to trash { $id }
rm-removed = Banished environment { $name } to trash { $id }
rm-prefix-absent = The prefix was absent already at { $path }
rm-prefix-left = Prefix remaineth at { $path }
rm-snapshots-left = Snapshots remain at { $path }
rm-restore-with = Call back with: wineo restore { $id }
rm-prune = To destroy forever, run: wineo prune { $id }
rm-prune-prefix-stays = To destroy forever, run: wineo prune { $id } (the prefix abideth)
restore-interrupted = entry { $id } hath interrupted work; run `wineo validate --fix`
restore-restored = Called back environment { $name } from trash { $id }
restore-config-invalid = Beware: { $name }'s raw config is still unfit; set it right ere desktop entries can be forged anew
trash-prefix-included = prefix included
trash-prefix-left = prefix left where it lay
trash-removal-interrupted = banishment cut short
trash-restoration-interrupted = restore cut short
trash-prune-interrupted = prune cut short - not restorable
# $ago is how long ago, like 3 h ago.
trash-removed = banished { $ago }
# $scope is what an unreadable entry holds up, in core's words.
trash-blocks = blocketh { $scope }
trash-unreadable = unreadable
# $reason is core's English.
trash-unreadable-reason = { $reason }; consult `wineo validate`
trash-empty = The trash standeth empty

## rm --leftover. $path is the prefix or a folder of snapshots, $name the name
## it gets in the trash, and $id its trash entry's id.

rm-leftover-review = Send a prefix that no environment useth unto the trash
rm-leftover-size = { "  " }girth: { $size }
# $when is how long ago, like "3 days ago".
rm-leftover-changed = { "  " }last altered by Windows: { $when }
rm-leftover-items = { "  " }therein, and not Windows' own:
rm-leftover-items-none = { "  " }therein, and not Windows' own: I found not anything
rm-leftover-items-more = { "    " }{ $count } more besides (-v to list them)
rm-leftover-name = { "  " }its name within the trash: { $name }
# $labels are names of snapshots.
rm-leftover-snapshots = { "  " }snapshots that go with it: { $labels } in { $path }
rm-leftover-snapshots-stay = { "  " }snapshots that remain: { $path }
rm-leftover-unchecked = wineo cannot tell whether other programs, other wineo folders, or thy hooks and scripts use it.
rm-leftover-needs-terminal = rm --leftover requireth a terminal or --yes; nought was moved
rm-leftover-canceled = Forborne. Nought was moved.
rm-leftover-question = Send it unto the trash?
rm-leftover-moving = Sending it unto the trash. A great prefix taketh a while.
rm-leftover-moved = Sent { $path } unto trash { $id } as { $name }

## prune. $removed is when an entry was removed, as its manifest says.

prune-age-form = age must needs be positive whole days, such as 30d
prune-age-positive = age must needs be positive whole days
prune-select = choose a trash entry, --older-than, or --all
prune-review-failed = Could not peruse trash entry { $id }: { $error }
prune-none-selected = Thou hast chosen no trash entries.
prune-heading = Destroy these trash entries forever:
prune-entry = { "  " }{ $id }  { $name }  { $removed }  prefix: not included
prune-entry-with-prefix = { "  " }{ $id }  { $name }  { $removed }  prefix: included
prune-entry-unreadable = { "  " }{ $id }  { $scope }  unreadable: { $reason }
prune-needs-terminal = prune requireth a terminal or --yes; nought was destroyed
prune-canceled = Forborne. Nought was destroyed.
prune-question = Destroy forever?
prune-pruned = Pruned { $id }
prune-failed = Could not prune { $id }: { $error }
prune-need-attention =
    { $count ->
        [one] { $count } trash entry still needeth attention; run `wineo validate --fix`
       *[other] { $count } trash entries still need attention; run `wineo validate --fix`
    }

## An environment replaced while it was being saved.

library-gone-progress = environment `{ $name }` changed ere its progress could be inscribed
library-gone-notes = environment `{ $name }` changed ere its notes could be inscribed
