# Tags, progress, and notes: what wineo keeps about each environment
# beside its config. $name is an environment and $tag a tag.

tag-added = Added { $tag } to { $name } uwu
tag-removed = Wemoved { $tag } fwom { $name }
tag-already-has = { $name } awweady has { $tag }
tag-does-not-have = { $name } doesn't have { $tag }

## $progress and $keys are progress values as typed, like beaten.

progress-set = Set pwogwess for { $name } to { $progress }
progress-cleared = Cweawed pwogwess for { $name }
progress-already = { $name } is awweady { $progress }
progress-none = { $name } has no pwogwess
progress-none-is-not-a-value = `none` isn't a pwogwess vawue; use `wineo progress clear` instead owo
progress-unknown = unknown pwogwess `{ $value }`: use { $keys }
progress-unknown-filter = unknown pwogwess `{ $value }`: use { $keys }, or { $none }

## notes. $path is a file and $error the system's reason, in English.

notes-stdin-unreadable = faiwed to wead the notes fwom standawd input
notes-cleared = Cweawed notes for { $name }
notes-none = { $name } has no notes owo
notes-saved = Kept the notes for { $name } safe ^w^
notes-unchanged = The notes for { $name } are unchanged
notes-edit-needs-terminal = `wineo notes edit` needs a tewminal. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to wead standawd input.
notes-no-editor = Neither VISUAL nor EDITOR is set, so there's no editor to open. Use `wineo notes set NAME TEXT` instead, with `-` as TEXT to wead standawd input.
notes-file-unreadable = faiwed to wead { $path }
notes-editor-did-not-start = faiwed to stawt the editor: { $error }
notes-not-utf8 = the notes aren't UTF-8 text
notes-changed-meanwhile = the notes for { $name } were changed whiwe the editor was open, so nothing was saved
notes-editor-exited = the editor exited with code { $code }, so nothing was saved
notes-editor-signaled = the editor was stopped by signal { $signal }, so nothing was saved
notes-editor-failed = the editor faiwed, so nothing was saved
notes-text-kept = The text is kept in { $path }
notes-file-not-removed = faiwed to wemove { $path }: { $error }

## rm, restore, and trash. $id is a trash entry's id and $path a folder.

rm-waiting = Waiting for wine to exit in { $name }
rm-prefix-already-gone = The pwefix is awweady gone; its config was wetained in twash
rm-desktop-entries =
    { $count ->
        [one] Wemoved { $count } desktop entwy
       *[other] Wemoved { $count } desktop entwies
    }
rm-removed-with-prefix = Wemoved enviwonment { $name } and its pwefix to twash { $id }
rm-removed = Wemoved enviwonment { $name } to twash { $id }
rm-prefix-absent = Pwefix was awweady absent at { $path }
rm-prefix-left = Pwefix left at { $path }
rm-snapshots-left = Snapshots left at { $path }
rm-restore-with = Bwing back with: wineo restore { $id }
rm-prune = To pewmanentwy dewete, wun: wineo prune { $id }
rm-prune-prefix-stays = To pewmanentwy dewete, wun: wineo prune { $id } (the pwefix stays)
restore-interrupted = entwy { $id } has intewwupted wowk; wun `wineo validate --fix`
restore-restored = Bwought back enviwonment { $name } fwom twash { $id }
restore-config-invalid = Wawning: { $name }'s raw config is still invawid; fix it befowe desktop entwies can be wecweated
trash-prefix-included = pwefix incwuded
trash-prefix-left = pwefix left in pwace
trash-removal-interrupted = wemoval intewwupted
trash-restoration-interrupted = westowation intewwupted
trash-prune-interrupted = pwune intewwupted - not westowabwe
# $ago is how long ago, like 3 h ago.
trash-removed = wemoved { $ago }
# $scope is what an unreadable entry holds up, in core's words.
trash-blocks = bwocks { $scope }
trash-unreadable = unweadabwe
# $reason is core's English.
trash-unreadable-reason = { $reason }; see `wineo validate`
trash-empty = Twash is empty :3

## rm --leftover. $path is the prefix or a folder of snapshots, $name the name
## it gets in the trash, and $id its trash entry's id.

rm-leftover-review = Move a pwefix no enviwonment uses to twash
rm-leftover-size = { "  " }size: { $size }
# $when is how long ago, like "3 days ago".
rm-leftover-changed = { "  " }wast changed by Windows: { $when }
rm-leftover-items = { "  " }in it that isn't Windows' own:
rm-leftover-items-none = { "  " }in it that isn't Windows' own: didn't find anything
rm-leftover-items-more = { "    " }{ $count } mowe (-v to wist them)
rm-leftover-name = { "  " }name in the twash: { $name }
# $labels are names of snapshots.
rm-leftover-snapshots = { "  " }snapshots that go awong: { $labels } in { $path }
rm-leftover-snapshots-stay = { "  " }snapshots that stay: { $path }
rm-leftover-unchecked = wineo can't check whether other pwogwams, other wineo fowders, or your hooks and scwipts use it.
rm-leftover-needs-terminal = rm --leftover wequiwes a tewminal or --yes; nothing was moved
rm-leftover-canceled = Cancewed. Nothing was moved.
rm-leftover-question = Move it to twash?
rm-leftover-moving = Moving it to twash. A wawge pwefix takes a whiwe.
rm-leftover-moved = Moved { $path } to twash { $id } as { $name }

## prune. $removed is when an entry was removed, as its manifest says.

prune-age-form = age must be positive whole days, such as 30d
prune-age-positive = age must be positive whole days
prune-select = sewect a twash entwy, --older-than, or --all
prune-review-failed = Could not weview twash entwy { $id }: { $error }
prune-none-selected = No twash entwies sewected.
prune-heading = Pewmanentwy dewete these twash entwies:
prune-entry = { "  " }{ $id }  { $name }  { $removed }  pwefix: not incwuded
prune-entry-with-prefix = { "  " }{ $id }  { $name }  { $removed }  pwefix: incwuded
prune-entry-unreadable = { "  " }{ $id }  { $scope }  unweadabwe: { $reason }
prune-needs-terminal = pwuning wequiwes a tewminal or --yes; nothing was deweted
prune-canceled = Cancewed. Nothing was deweted.
prune-question = Dewete pewmanentwy?
prune-pruned = Pwuned { $id }
prune-failed = Faiwed to pwune { $id }: { $error }
prune-need-attention =
    { $count ->
        [one] { $count } twash entwy still needs attention; wun `wineo validate --fix`
       *[other] { $count } twash entwies still need attention; wun `wineo validate --fix`
    }

## An environment replaced while it was being saved.

library-gone-progress = enviwonment `{ $name }` changed befowe its pwogwess could be saved
library-gone-notes = enviwonment `{ $name }` changed befowe its notes could be saved
