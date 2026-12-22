# setup's questions and what it says between them. $name is the
# environment, and $error core's English.

# $runner is a runner's name and $prefix its folder.
setup-runs-on = { $name }: runneth upon { $runner }, prefix { $prefix }
setup-build-question = Its prefix doth not exist yet.
# What Enter does, after "Press Enter to".
setup-build-enter = forge it
setup-build-skip = Pass by for now
setup-build-skipped = Its prefix is gone astray, so nought standeth installed to choose from.

## The menu.

setup-menu-question = Whither next?
setup-menu-add = Add unto the targets
setup-menu-edit = Amend a target
setup-menu-remove = Banish a target
setup-menu-install = Set it on an installer or mender
setup-menu-finish = End
setup-unsaved = Thou hast unsaved changes:
setup-unsaved-saved-first = They are inscribed ere the installer runneth.
setup-save-and-run = Inscribe, and set the installer running?
setup-no-targets = Nought of targets yet.
setup-targets = Targets as they stand:
# Notes after a target, joined with commas.
setup-target-default = customary
# $name is the desktop entry's.
setup-target-desktop = bearing the desktop entry "{ $name }"

## An installer that didn't finish cleanly.

# $operation is core's English for what holds it, like "winetricks is
# running".
setup-busy = { $name } is occupied: { $operation }. Its targets may still be exchanged.
setup-cleanup-question = { $name }'s last installer hath not made a clean end.
setup-cleanup-stop = Cease what it left running
setup-cleanup-leave = Let it be for now
setup-cleanup-remains = The tidying up remaineth unresolved. Run `wineo stop { $name }` ere anything in the prefix be scanned or set running.
setup-cleanup-stopped = Ceased what it left running.
setup-cleanup-gone = What it started hath already made its exeunt.
# $path is the installer's operation record.
setup-cleanup-untracked = The tidying up is unresolved: the installer writ no process group. Look upon the prefix, then banish { $path } only once thou hast confirmed that nothing it started still runneth.
setup-cleanup-unconfirmed = The tidying up is unresolved because ownership could not be confirmed. Look upon the prefix, then banish { $path } only once thou hast confirmed that nothing it started still runneth.
setup-cleanup-failed = Could not tidy up after it: { $error }. Attempt `wineo stop { $name }`
setup-run-unresolved = { $name }'s last run is unresolved. Run `wineo stop { $name }` ere anything in the prefix be scanned or set running.
setup-run-unreadable = Could not peruse { $name }'s run state: { $error }. Run `wineo stop { $name }` ere anything in the prefix be scanned or set running.

## Saving.

setup-which-default = Which target should `wineo start { $name }` send forth?
setup-changes = Alterations unto { $name }:
setup-keep-editing = Keep amending
setup-save-question = Inscribe these changes?
# What Enter does, after "Press Enter to".
setup-save-enter = inscribe them
setup-saved = Inscribed { $name }.
setup-changed-meanwhile = The config was altered meanwhile. Peruse again:
setup-nothing-left = Nought remaineth to inscribe.
setup-desktop-failed = Inscribed, but the desktop entries did fail: { $error }. Run `wineo setup { $name }` once more.

## Running an installer. $log is where its output goes.

setup-installer-label = Installer or mender, be it a Unix path or a Windows one
setup-enter-installer = Give the path unto the installer
# $program is the installer's file name.
setup-run-question = Set { $program } running in { $name }? Its output goeth unto { $log }
setup-run-it = Run it
setup-running = It runneth now. Ctrl+C asketh it to shut.
setup-installer-finished = The installer hath finished and the prefix lieth idle.
setup-installer-canceled = The installer was forborne.
setup-installer-itself-finished = The installer itself hath finished.
setup-installer-code-unknown = The installer's exit code could not be gathered up.
setup-installer-output = Its output lieth in { $log }.

## What comes next, each label before the command that does it. The labels
## are lined up in a column.

setup-add-later = Add a target hereafter by this spell: wineo setup { $name }
setup-next-start = Send it forth:
setup-next-start-one = Send one forth:
setup-next-start-another = Send another forth:
setup-next-change = Exchange setup:
setup-next-output = Behold its output:
