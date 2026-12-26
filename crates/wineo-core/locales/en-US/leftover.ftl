# Moving a prefix no environment uses to the trash. $path is the prefix's whole
# path unless a message says otherwise.

## Why it isn't moved. Nothing was changed.

# $name is what was typed.
core-leftover-path = `{ $name }` is a path, and only a folder's name works here
# $path is the folder prefixes are in.
core-leftover-none = there's no folder `{ $name }` in { $path }
core-leftover-used = something still uses { $path }, so it stays where it is
core-leftover-not-prefix = { $path } isn't a Wine or Proton prefix
# $ways is core-validate-unowned-again, on a new line.
core-leftover-config-missing = { $path } was in use until its config went missing, so it can't go to the trash this way{ $ways }
# $path is a folder in the prefix, or the prefix.
core-leftover-mounted = something is mounted at { $path }, so nothing was moved
# $path is the prefix, its snapshots, or the folder either is in.
core-leftover-locked = you can't change the folder { $path }, so it can't go to the trash. Check who owns it and what its permissions are.
# $path is something in the prefix or its snapshots.
core-leftover-unsupported = { $path } isn't a file, a folder, or a link, so the trash can't take it
core-leftover-no-name = no name is free for { $path } in the trash
# $inside is a folder in the prefix.
core-leftover-holds-another = another prefix is inside { $path }, at { $inside }, and it would go along
# $program is a program's name and $pid its number.
core-leftover-in-use = { $program } ({ $pid }) is using { $path }. Close it first.
core-leftover-maybe-in-use = { $program } ({ $pid }) looks like Wine and can't be looked into, so it could be using { $path }. Close it first.
core-leftover-programs-unknown = can't see what programs are running, so one could be using the prefix
core-leftover-changed = { $path } isn't the folder that was shown any more. Nothing was moved.
core-leftover-name-changed = what's kept for { $path } or under its name changed since it was shown. Nothing was moved.
core-leftover-written = something changed in { $path } while it was being read, so it stays where it is. Close what uses it first.
core-leftover-other-unfinished = another removal or restore isn't finished. Try again after it. If none is running, `wineo validate --fix` puts it right.
core-leftover-config-wrong = no config wineo can write leads to { $path }

## What's left when it was stopped part way. What stopped it follows after a
## colon. $command is $name, an environment, as it's typed in a shell.

core-leftover-stopped = nothing is lost. { $name } is an ordinary environment now, and `wineo rm --include-prefix { $command }` moves it to the trash. This stopped it
core-leftover-stopped-moving = nothing is lost, but moving { $name } to the trash was interrupted. Run `wineo validate --fix`, and if { $name } is an environment after that, `wineo rm --include-prefix { $command }`. This stopped it
