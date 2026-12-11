# setup's questions and what it says between them. $name is the
# environment, and $error core's English.

# $runner is a runner's name and $prefix its folder.
setup-runs-on = { $name }: runs on { $runner }, prefix { $prefix }
setup-build-question = Its prefix doesn't exist yet.
# What Enter does, after "Press Enter to".
setup-build-enter = create it
setup-build-skip = Skip for now
setup-build-skipped = Its prefix is missing, so there is nothing installed to pick from.

## The menu.

setup-menu-question = What next?
setup-menu-add = Add targets
setup-menu-edit = Edit a target
setup-menu-remove = Remove a target
setup-menu-install = Run an installer or updater
setup-menu-finish = Finish
setup-unsaved = You have unsaved changes:
setup-unsaved-saved-first = They are saved before the installer runs.
setup-save-and-run = Save and run the installer?
setup-no-targets = No targets yet.
setup-targets = Targets:
# Notes after a target, joined with commas.
setup-target-default = default
# $name is the desktop entry's.
setup-target-desktop = desktop entry "{ $name }"

## An installer that didn't finish cleanly.

# $operation is core's English for what holds it, like "winetricks is
# running".
setup-busy = { $name } is busy: { $operation }. Its targets can still be changed.
setup-cleanup-question = { $name }'s last installer didn't finish cleanly.
setup-cleanup-stop = Stop what it left running
setup-cleanup-leave = Leave it for now
setup-cleanup-remains = Cleanup remains unresolved. Run `wineo stop { $name }` before scanning or running anything in the prefix.
setup-cleanup-stopped = Stopped what it left running.
setup-cleanup-gone = What it started had already exited.
# $path is the installer's operation record.
setup-cleanup-untracked = Cleanup is unresolved: the installer recorded no process group. Check the prefix, then remove { $path } only after confirming nothing it started is still running.
setup-cleanup-unconfirmed = Cleanup is unresolved because ownership could not be confirmed. Check the prefix, then remove { $path } only after confirming nothing it started is still running.
setup-cleanup-failed = Could not clean up after it: { $error }. Try `wineo stop { $name }`
setup-run-unresolved = { $name }'s last run is unresolved. Run `wineo stop { $name }` before scanning or running anything in the prefix.
setup-run-unreadable = Could not read { $name }'s run state: { $error }. Run `wineo stop { $name }` before scanning or running anything in the prefix.

## Saving.

setup-which-default = Which target should `wineo start { $name }` launch?
setup-changes = Changes to { $name }:
setup-keep-editing = Keep editing
setup-save-question = Save these changes?
# What Enter does, after "Press Enter to".
setup-save-enter = save them
setup-saved = Saved { $name }.
setup-changed-meanwhile = The config changed meanwhile. Review again:
setup-nothing-left = Nothing is left to save.
setup-desktop-failed = Saved, but desktop entries failed: { $error }. Rerun `wineo setup { $name }` to retry.

## Running an installer. $log is where its output goes.

setup-installer-label = Installer or updater, as a Unix path or a Windows one
setup-enter-installer = Enter the path to the installer
# $program is the installer's file name.
setup-run-question = Run { $program } in { $name }? Its output goes to { $log }
setup-run-it = Run it
setup-running = Running it now. Ctrl+C asks it to close.
setup-installer-finished = The installer finished and the prefix is idle.
setup-installer-canceled = The installer was canceled.
setup-installer-itself-finished = The installer itself finished.
setup-installer-code-unknown = The installer's exit code could not be collected.
setup-installer-output = Its output is in { $log }.

## What comes next, each label before the command that does it. The labels
## are lined up in a column.

setup-add-later = Add a target later with: wineo setup { $name }
setup-next-start = Start it:
setup-next-start-one = Start one:
setup-next-start-another = Start another:
setup-next-change = Change setup:
setup-next-output = See its output:
