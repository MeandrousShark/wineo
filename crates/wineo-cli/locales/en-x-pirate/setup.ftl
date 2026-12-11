# setup's questions and what it says between them. $name is the
# environment, and $error core's English.

# $runner is a runner's name and $prefix its folder.
setup-runs-on = { $name }: sails on { $runner }, prefix { $prefix }
setup-build-question = Its prefix ain't been built yet.
# What Enter does, after "Press Enter to".
setup-build-enter = build it
setup-build-skip = Leave it for now
setup-build-skipped = Its prefix be missin', so there's nothin' installed to pick from.

## The menu.

setup-menu-question = What be next?
setup-menu-add = Add some targets
setup-menu-edit = Change a target
setup-menu-remove = Cast off a target
setup-menu-install = Run an installer or updater on her
setup-menu-finish = Be done
setup-unsaved = Ye've changes not yet saved:
setup-unsaved-saved-first = They get saved afore the installer runs.
setup-save-and-run = Save 'em and run the installer?
setup-no-targets = No targets as yet.
setup-targets = Yer targets:
# Notes after a target, joined with commas.
setup-target-default = standard
# $name is the desktop entry's.
setup-target-desktop = with desktop entry "{ $name }"

## An installer that didn't finish cleanly.

# $operation is core's English for what holds it, like "winetricks is
# running".
setup-busy = { $name } be busy: { $operation }. Its targets can still be changed.
setup-cleanup-question = { $name }'s last installer didn't finish shipshape.
setup-cleanup-stop = Drop anchor on whatever it left runnin'
setup-cleanup-leave = Leave it be for now
setup-cleanup-remains = The swabbin' up ain't settled. Run `wineo stop { $name }` afore scannin' or runnin' anything in the prefix.
setup-cleanup-stopped = Dropped anchor on whatever it left runnin'.
setup-cleanup-gone = What it started had already gone ashore.
# $path is the installer's operation record.
setup-cleanup-untracked = The swabbin' up ain't settled: the installer wrote down no process group. Check the prefix, then remove { $path } only once ye're sure nothin' it started still runs.
setup-cleanup-unconfirmed = The swabbin' up ain't settled, since none could say who owns what. Check the prefix, then remove { $path } only once ye're sure nothin' it started still runs.
setup-cleanup-failed = Couldn't swab up after it: { $error }. Try `wineo stop { $name }`
setup-run-unresolved = { $name }'s last run ain't settled. Run `wineo stop { $name }` afore scannin' or runnin' anything in the prefix.
setup-run-unreadable = Couldn't read { $name }'s run state: { $error }. Run `wineo stop { $name }` afore scannin' or runnin' anything in the prefix.

## Saving.

setup-which-default = Which target does `wineo start { $name }` set sail with?
setup-changes = What's changed in { $name }:
setup-keep-editing = Keep changin'
setup-save-question = Save these changes, then?
# What Enter does, after "Press Enter to".
setup-save-enter = save 'em
setup-saved = Saved { $name }, safe an' sound.
setup-changed-meanwhile = The config changed the while. Look it over again:
setup-nothing-left = Nothin' be left to save.
setup-desktop-failed = Saved, but the desktop entries came to grief: { $error }. Run `wineo setup { $name }` again to have another go.

## Running an installer. $log is where its output goes.

setup-installer-label = Installer or updater, as a Unix path or a Windows one, either'll do
setup-enter-installer = Give the path to the installer
# $program is the installer's file name.
setup-run-question = Run { $program } in { $name }? What it says goes to { $log }
setup-run-it = Run it
setup-running = Runnin' it now. Ctrl+C asks it to close up.
setup-installer-finished = The installer be done and the prefix lies quiet.
setup-installer-canceled = The installer were belayed.
setup-installer-itself-finished = The installer itself be done.
setup-installer-code-unknown = Couldn't collect the installer's exit code.
setup-installer-output = What it said be in { $log }.

## What comes next, each label before the command that does it. The labels
## are lined up in a column.

setup-add-later = Add a target later thus: wineo setup { $name }
setup-next-start = Set sail:
setup-next-start-one = Set sail on one:
setup-next-start-another = Set sail on another:
setup-next-change = Swap the setup:
setup-next-output = See what it said:
