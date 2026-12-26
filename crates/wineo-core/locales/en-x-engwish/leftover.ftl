# Moving a prefix no environment uses to the trash. $path is the prefix's whole
# path unless a message says otherwise.

## Why it isn't moved. Nothing was changed.

# $name is what was typed.
core-leftover-path = `{ $name }` is a path, and onwy a fowder's name wowks here
# $path is the folder prefixes are in.
core-leftover-none = there's no fowder `{ $name }` in { $path }
core-leftover-used = something still uses { $path }, so it stays where it is
core-leftover-not-prefix = { $path } isn't a Wine or Proton pwefix
# $ways is core-validate-unowned-again, on a new line.
core-leftover-config-missing = { $path } was in use until its config went missing, so it can't go to the twash this way{ $ways }
# $path is a folder in the prefix, or the prefix.
core-leftover-mounted = something is mounted at { $path }, so nothing was moved
# $path is the prefix, its snapshots, or the folder either is in.
core-leftover-locked = you can't change the fowder { $path }, so it can't go to the twash. Check who owns it and what its pewmissions are.
# $path is something in the prefix or its snapshots.
core-leftover-unsupported = { $path } isn't a fiwe, a fowder, or a link, so the twash can't take it
core-leftover-no-name = no name is fwee for { $path } in the twash
# $inside is a folder in the prefix.
core-leftover-holds-another = another pwefix is inside { $path }, at { $inside }, and it would go awong
# $program is a program's name and $pid its number.
core-leftover-in-use = { $program } ({ $pid }) is using { $path }. Cwose it fiwst.
core-leftover-maybe-in-use = { $program } ({ $pid }) wooks wike Wine and can't be wooked into, so it could be using { $path }. Cwose it fiwst.
core-leftover-programs-unknown = can't see what pwogwams are wunning, so one could be using the pwefix
core-leftover-changed = { $path } isn't the fowder that was shown any mowe. Nothing was moved.
core-leftover-name-changed = what's kept for { $path } or under its name changed since it was shown. Nothing was moved.
core-leftover-written = something changed in { $path } whiwe it was being wead, so it stays where it is. Cwose what uses it fiwst.
core-leftover-other-unfinished = another wemoval or westowe isn't finished. Twy again after it. If none is wunning, `wineo validate --fix` puts it right.
core-leftover-config-wrong = no config wineo can wite leads to { $path }

## What's left when it was stopped part way. What stopped it follows after a
## colon. $command is $name, an environment, as it's typed in a shell.

core-leftover-stopped = nothing is lost. { $name } is an owdinawy enviwonment now, and `wineo rm --include-prefix { $command }` moves it to the twash. This stopped it
core-leftover-stopped-moving = nothing is lost, but moving { $name } to the twash was intewwupted. Wun `wineo validate --fix`, and if { $name } is an enviwonment after that, `wineo rm --include-prefix { $command }`. This stopped it
