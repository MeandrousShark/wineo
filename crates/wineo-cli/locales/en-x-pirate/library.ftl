# Tags, progress, and notes: what wineo keeps about each environment
# beside its config. $name is an environment and $tag a tag.

tag-added = Nailed { $tag } to { $name }
tag-removed = Pried { $tag } off { $name }
tag-already-has = { $name } already flies { $tag }
tag-does-not-have = { $name } don't fly { $tag }

## $progress and $keys are progress values as typed, like beaten.

progress-set = Marked { $name }'s progress as { $progress }
progress-cleared = Wiped { $name }'s progress clean
progress-already = { $name } be already { $progress }
progress-none = { $name } has no progress marked
progress-none-is-not-a-value = `none` ain't a progress value; use `wineo progress clear` instead
progress-unknown = never heard o' progress `{ $value }`: use { $keys }
progress-unknown-filter = never heard o' progress `{ $value }`: use { $keys }, or { $none }

## notes. $path is a file and $error the system's reason, in English.

notes-stdin-unreadable = couldn't read the notes from standard input
notes-cleared = Wiped the notes for { $name } clean
notes-none = { $name } has no notes in the log
notes-saved = Tucked away the notes for { $name }
notes-unchanged = The notes for { $name } be as they were
notes-edit-needs-terminal = `wineo notes edit` needs a terminal at the helm. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-no-editor = Neither VISUAL nor EDITOR be set, so there's no editor to open. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to read standard input.
notes-file-unreadable = couldn't read { $path }
notes-editor-did-not-start = couldn't get the editor goin': { $error }
notes-not-utf8 = the notes ain't UTF-8 text
notes-changed-meanwhile = the notes for { $name } were changed while the editor was open, so naught was saved
notes-editor-exited = the editor quit with code { $code }, so nothin' was saved
notes-editor-signaled = the editor was felled by signal { $signal }, so nothin' was saved
notes-editor-failed = the editor ran aground, so nothin' was saved
notes-text-kept = The text be kept safe in { $path }
notes-file-not-removed = couldn't throw { $path } overboard: { $error }

## rm, restore, and trash. $id is a trash entry's id and $path a folder.

rm-waiting = Waitin' for wine to go ashore in { $name }
rm-prefix-already-gone = The prefix be already gone; its config was kept in the trash
rm-desktop-entries =
    { $count ->
        [one] Cast off { $count } desktop entry
       *[other] Cast off { $count } desktop entries
    }
rm-removed-with-prefix = Cast off environment { $name } and its prefix to trash { $id }
rm-removed = Cast off environment { $name } to trash { $id }
rm-prefix-absent = The prefix were already gone from { $path }
rm-prefix-left = The prefix be left at { $path }
rm-snapshots-left = Snapshots be left at { $path }
rm-restore-with = Bring it back with: wineo restore { $id }
rm-prune = To scuttle it forever, run: wineo prune { $id }
rm-prune-prefix-stays = To scuttle it forever, run: wineo prune { $id } (the prefix stays put)
restore-interrupted = entry { $id } has work cut short; run `wineo validate --fix`
restore-restored = Brought environment { $name } back from trash { $id }
restore-config-invalid = Avast: { $name }'s raw config still be broken; fix it afore desktop entries can be made again
trash-prefix-included = prefix aboard
trash-prefix-left = prefix left where it lay
trash-removal-interrupted = castin' off cut short
trash-restoration-interrupted = bringin' back cut short
trash-prune-interrupted = scuttlin' cut short - can't be brought back
# $ago is how long ago, like 3 h ago.
trash-removed = cast off { $ago }
# $scope is what an unreadable entry holds up, in core's words.
trash-blocks = holds up { $scope }
trash-unreadable = can't be read
# $reason is core's English.
trash-unreadable-reason = { $reason }; have a look with `wineo validate`
trash-empty = The trash be empty

## rm --leftover. $path is the prefix or a folder of snapshots, $name the name
## it gets in the trash, and $id its trash entry's id.

rm-leftover-review = Toss a prefix no environment sails with in the trash
rm-leftover-size = { "  " }heft: { $size }
# $when is how long ago, like "3 days ago".
rm-leftover-changed = { "  " }last meddled with by Windows: { $when }
rm-leftover-items = { "  " }aboard an' not Windows' own:
rm-leftover-items-none = { "  " }aboard an' not Windows' own: didn't spy anythin'
rm-leftover-items-more = { "    " }{ $count } more (-v to list 'em)
rm-leftover-name = { "  " }its name in the trash: { $name }
# $labels are names of snapshots.
rm-leftover-snapshots = { "  " }snapshots that sail along: { $labels } in { $path }
rm-leftover-snapshots-stay = { "  " }snapshots that stay ashore: { $path }
rm-leftover-unchecked = wineo can't check whether other programs, other wineo folders, or yer hooks an' scripts use it.
rm-leftover-needs-terminal = rm --leftover needs a terminal at the helm or --yes; nothin' was moved
rm-leftover-canceled = Belayed. Nothin' was moved.
rm-leftover-question = Toss it in the trash?
rm-leftover-moving = Haulin' it to the trash. A hefty prefix takes a while.
rm-leftover-moved = Tossed { $path } in trash { $id } as { $name }

## prune. $removed is when an entry was removed, as its manifest says.

prune-age-form = age must be whole days past zero, such as 30d
prune-age-positive = age must be whole days past zero
prune-select = pick a trash entry, --older-than, or --all
prune-review-failed = Couldn't look over trash entry { $id }: { $error }
prune-none-selected = No trash entries picked.
prune-heading = Scuttle these trash entries forever:
prune-entry = { "  " }{ $id }  { $name }  { $removed }  prefix: left behind
prune-entry-with-prefix = { "  " }{ $id }  { $name }  { $removed }  prefix: aboard
prune-entry-unreadable = { "  " }{ $id }  { $scope }  can't be read: { $reason }
prune-needs-terminal = prune needs a terminal at the helm or --yes; nothin' was scuttled
prune-canceled = Belayed. Nothin' was scuttled.
prune-question = Scuttle forever?
prune-pruned = Scuttled { $id }
prune-failed = Couldn't scuttle { $id }: { $error }
prune-need-attention =
    { $count ->
        [one] { $count } trash entry still be needin' a look; run `wineo validate --fix`
       *[other] { $count } trash entries still be needin' a look; run `wineo validate --fix`
    }

## An environment replaced while it was being saved.

library-gone-progress = environment `{ $name }` changed hands before its progress could be logged
library-gone-notes = environment `{ $name }` changed hands before its notes could be logged
