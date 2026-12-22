# Tags, progress, and notes: what wineo keeps about each environment
# beside its config. $name is an environment and $tag a tag.

tag-added = Added { $tag } unto { $name }
tag-removed = Banished { $tag } from { $name }
tag-already-has = { $name } already hath { $tag }
tag-does-not-have = { $name } hath not { $tag }

## $progress and $keys are progress values as typed, like beaten.

progress-set = Lay { $name }'s progress at { $progress }
progress-cleared = Wiped away the progress of { $name }
progress-already = { $name } standeth already at { $progress }
progress-none = { $name } is Unbegun
progress-none-is-not-a-value = `none` is not a progress value; employ `wineo progress clear` instead
progress-unknown = progress none can tell `{ $value }`: employ { $keys }
progress-unknown-filter = progress none can tell `{ $value }`: employ { $keys }, or { $none }

## notes. $path is a file and $error the system's reason, in English.

notes-stdin-unreadable = Could not peruse the notes from standard input
notes-cleared = Wiped away the notes of { $name }
notes-none = { $name } hath nought of notes
notes-saved = Inscribed notes for { $name }
notes-unchanged = The notes of { $name } are unaltered
notes-edit-needs-terminal = `wineo notes edit` doth need a terminal. Employ `wineo notes set NAME TEXT` instead, with `-` as TEXT to peruse standard input.
notes-no-editor = Neither VISUAL nor EDITOR is set, so no editor there is to unfold. Employ `wineo notes set NAME TEXT` instead, with `-` as TEXT to peruse standard input.
notes-file-unreadable = Could not peruse { $path }
notes-editor-did-not-start = Could not summon the editor: { $error }
notes-not-utf8 = the notes be not UTF-8 text
notes-changed-meanwhile = the notes of { $name } were altered whilst the editor stood unfolded, so nought was inscribed
notes-editor-exited = the editor made its exeunt with code { $code }, so nought was inscribed
notes-editor-signaled = the editor was made to cease by signal { $signal }, so nought was inscribed
notes-editor-failed = the editor hath failed, so nought was inscribed
notes-text-kept = The text abideth in { $path }
notes-file-not-removed = Could not banish { $path }: { $error }

## rm, restore, and trash. $id is a trash entry's id and $path a folder.

rm-waiting = Awaiting wine to make its exeunt in { $name }
rm-prefix-already-gone = The prefix hath already vanished; its config was kept in the trash
rm-desktop-entries =
    { $count ->
        [one] Banished { $count } desktop entry
       *[other] Banished { $count } desktop entries
    }
rm-removed-with-prefix = Banished environment { $name } and its prefix unto trash { $id }
rm-removed = Banished environment { $name } unto trash { $id }
rm-prefix-absent = Prefix was already wanting at { $path }
rm-prefix-left = Prefix remaineth at { $path }
rm-snapshots-left = Snapshots remain at { $path }
rm-restore-with = Call back by this spell: wineo restore { $id }
rm-prune = To destroy forever, run: wineo prune { $id }
rm-prune-prefix-stays = To destroy forever, run: wineo prune { $id } (the prefix abideth)
restore-interrupted = entry { $id } hath work cut short; run `wineo validate --fix`
restore-restored = Called back environment { $name } from trash { $id }
restore-config-invalid = Beware: { $name }'s raw config is still invalid; mend it ere desktop entries can be forged anew
trash-prefix-included = prefix brought within
trash-prefix-left = prefix abiding in place
trash-removal-interrupted = banishment cut short
trash-restoration-interrupted = calling back cut short
trash-prune-interrupted = pruning cut short - not restorable
# $ago is how long ago, like 3 h ago.
trash-removed = banished { $ago }
# $scope is what an unreadable entry holds up, in core's words.
trash-blocks = stoppeth { $scope }
trash-unreadable = unperusable
# $reason is core's English.
trash-unreadable-reason = { $reason }; behold `wineo validate`
trash-empty = Trash standeth empty

## prune. $removed is when an entry was removed, as its manifest says.

prune-age-form = age must be positive whole days, as 30d doth show
prune-age-positive = age must needs be positive whole days
prune-select = choose a trash entry, --older-than, or --all
prune-review-failed = Could not peruse trash entry { $id }: { $error }
prune-none-selected = Trash entries chosen there be none.
prune-heading = Destroy these trash entries forever:
prune-entry = { "  " }{ $id }  { $name }  { $removed }  prefix: not brought within
prune-entry-with-prefix = { "  " }{ $id }  { $name }  { $removed }  prefix: brought within
prune-entry-unreadable = { "  " }{ $id }  { $scope }  unperusable: { $reason }
prune-needs-terminal = prune doth require a terminal or --yes; nought was destroyed
prune-canceled = Forborne. Nought was destroyed.
prune-question = Destroy forever?
prune-pruned = Lopped away { $id }
prune-failed = Could not lop away { $id }: { $error }
prune-need-attention =
    { $count ->
        [one] { $count } trash entry still craveth attention; run `wineo validate --fix`
       *[other] { $count } trash entries still crave attention; run `wineo validate --fix`
    }

## An environment replaced while it was being saved.

library-gone-progress = environment `{ $name }` was altered ere its progress could be inscribed
library-gone-notes = environment `{ $name }` was altered ere its notes could be inscribed
