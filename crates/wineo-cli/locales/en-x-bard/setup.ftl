# setup's questions and what it says between them. $name is the
# environment, and $error core's English.

# $runner is a runner's name and $prefix its folder.
setup-runs-on = { $name }: runneth upon { $runner }, prefix { $prefix }
setup-build-question = Its prefix doth not exist yet.
# What Enter does, after "Press Enter to".
setup-build-enter = forge it
setup-build-skip = Pass by for now
setup-build-skipped = Its prefix is absent, so there is nought installed to choose from.

## The menu.

setup-menu-question = Whither next?
setup-menu-add = Add some targets
setup-menu-edit = Amend a target
setup-menu-remove = Banish a target
setup-menu-install = Set an installer or mender on
setup-menu-finish = End
setup-unsaved = Thou hast uninscribed changes:
setup-unsaved-saved-first = They are inscribed ere the installer runneth.
setup-save-and-run = Inscribe, and run the installer?
setup-no-targets = No targets as yet.
setup-targets = Targets:
# Notes after a target, joined with commas.
setup-target-default = customary
# $name is the desktop entry's.
setup-target-desktop = desktop entry "{ $name }"

## An installer that didn't finish cleanly.

# $operation is core's English for what holds it, like "winetricks is
# running".
setup-busy = { $name } is busy: { $operation }. Its targets may still be changed.
setup-cleanup-question = { $name }'s last installer hath met a most untidy end.
setup-cleanup-stop = Cease what it left running
setup-cleanup-leave = Leave it be for now
setup-cleanup-remains = The tidying remaineth unresolved. Run `wineo stop { $name }` ere thou scannest or runnest anything in the prefix.
setup-cleanup-stopped = Ceased what it left running.
setup-cleanup-gone = What it started had already exited ere now.
# $path is the installer's operation record.
setup-cleanup-untracked = The tidying is unresolved: the installer recorded no process group. Look over the prefix, then banish { $path } only once thou hast confirmed that nothing it started still runneth.
setup-cleanup-unconfirmed = The tidying is unresolved because ownership could not be confirmed. Look over the prefix, then banish { $path } only once thou hast confirmed that nothing it started still runneth.
setup-cleanup-failed = Could not tidy up after it: { $error }. Try `wineo stop { $name }`
setup-run-unresolved = { $name }'s last run is unresolved. Run `wineo stop { $name }` ere thou scannest or runnest anything in the prefix.
setup-run-unreadable = Could not read { $name }'s run state: { $error }. Run `wineo stop { $name }` ere thou scannest or runnest anything in the prefix.

## Saving.

setup-which-default = Which target should `wineo start { $name }` send forth?
setup-changes = Changes unto { $name }:
setup-keep-editing = Keep amending
setup-save-question = Inscribe these changes?
# What Enter does, after "Press Enter to".
setup-save-enter = inscribe them
setup-saved = Inscribed { $name }.
setup-changed-meanwhile = The config changed meanwhile. Peruse once more:
setup-nothing-left = Nought remaineth to inscribe.
setup-desktop-failed = Inscribed, but the desktop entries have failed: { $error }. Run `wineo setup { $name }` once more.

## Running an installer. $log is where its output goes.

setup-installer-label = Installer or mender, be it a Unix path or a Windows one
setup-enter-installer = Give the path to the installer
# $program is the installer's file name.
setup-run-question = Run { $program } in { $name }? Its output goeth to { $log }
setup-run-it = Run it
setup-running = It runneth now. Ctrl+C asketh it to shut.
setup-installer-finished = The installer hath ended and the prefix is idle.
setup-installer-canceled = Installer forborne.
setup-installer-itself-finished = The installer itself hath ended.
setup-installer-code-unknown = The installer's exit code could not be gathered up.
setup-installer-output = Its output lieth in { $log }.

## What comes next, each label before the command that does it. The labels
## are lined up in a column.

setup-add-later = Add a target hereafter with: wineo setup { $name }
setup-next-start = Send it forth:
setup-next-start-one = Send one forth:
setup-next-start-another = Send another forth:
setup-next-change = Change this setup:
setup-next-output = Behold its output:
