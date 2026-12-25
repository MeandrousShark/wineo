# setup's questions and what it says between them. $name is the
# environment, and $error core's English.

# $runner is a runner's name and $prefix its folder.
setup-runs-on = { $name }: wuns on { $runner }, pwefix { $prefix }
setup-build-question = Its pwefix doesn't exist yet.
# What Enter does, after "Press Enter to".
setup-build-enter = cweate it
setup-build-skip = Skip for now
setup-build-skipped = Its pwefix is missing, so there is nothing instawwed to pick fwom.

## The menu.

setup-menu-question = What next?
setup-menu-add = Add tawgets
setup-menu-edit = Edit a tawget
setup-menu-remove = Wemove a tawget
setup-menu-install = Wun an instawwer or updater
setup-menu-finish = Finish
setup-unsaved = You have changes not kept safe:
setup-unsaved-saved-first = They are kept safe befowe the instawwer wuns.
setup-save-and-run = Keep safe and wun the instawwer?
setup-no-targets = No tawgets yet.
setup-targets = Tawgets:
# Notes after a target, joined with commas.
setup-target-default = defauwt
# $name is the desktop entry's.
setup-target-desktop = desktop entwy "{ $name }"

## An installer that didn't finish cleanly.

# $operation is core's English for what holds it, like "winetricks is
# running".
setup-busy = { $name } is busy: { $operation }. Its tawgets can still be changed.
setup-cleanup-question = { $name }'s wast instawwer didn't finish cweanwy.
setup-cleanup-stop = Stop what it left wunning
setup-cleanup-leave = Leave it for now
setup-cleanup-remains = Cweanup wemains unwesowved. Wun `wineo stop { $name }` befowe scanning or wunning anything in the pwefix.
setup-cleanup-stopped = Stopped what it left wunning, yay.
setup-cleanup-gone = What it stawted had awweady exited :3
# $path is the installer's operation record.
setup-cleanup-untracked = Cweanup is unwesowved: the instawwer wecowded no pwocess gwoup. Peek at the pwefix, then wemove { $path } onwy after confiwming nothing it stawted is still wunning.
setup-cleanup-unconfirmed = Cweanup is unwesowved because ownewship could not be confiwmed. Peek at the pwefix, then wemove { $path } onwy after confiwming nothing it stawted is still wunning.
setup-cleanup-failed = Oh noes, could not cwean up after it: { $error }. Twy `wineo stop { $name }`
setup-run-unresolved = { $name }'s wast wun is unwesowved. Wun `wineo stop { $name }` befowe scanning or wunning anything in the pwefix.
setup-run-unreadable = Could not wead { $name }'s wun state: { $error }. Wun `wineo stop { $name }` befowe scanning or wunning anything in the pwefix.

## Saving.

setup-which-default = Which tawget should `wineo start { $name }` waunch?
setup-changes = Changes to { $name }:
setup-keep-editing = Keep editing
setup-save-question = Keep these changes safe?
# What Enter does, after "Press Enter to".
setup-save-enter = keep them safe
setup-saved = Kept { $name } safe :3
setup-changed-meanwhile = The config changed meanwhiwe. Weview again:
setup-nothing-left = Nothing is left to keep safe.
setup-desktop-failed = Kept safe, but desktop entwies faiwed: { $error }. Wewun `wineo setup { $name }` to twy again.

## Running an installer. $log is where its output goes.

setup-installer-label = Instawwer or updater, as a Unix path or a Windows one
setup-enter-installer = Pwease enter the path to the instawwer
# $program is the installer's file name.
setup-run-question = Wun { $program } in { $name }? Its output goes to { $log }
setup-run-it = Wun it
setup-running = Wunning it now. Ctrl+C asks it to cwose.
setup-installer-finished = The instawwer finished and the pwefix is idwe ^w^
setup-installer-canceled = The instawwer was cancewed.
setup-installer-itself-finished = The instawwer itsewf finished.
setup-installer-code-unknown = The instawwer's exit code could not be cowwected.
setup-installer-output = Its output is in { $log }.

## What comes next, each label before the command that does it. The labels
## are lined up in a column.

setup-add-later = Add a tawget later with: wineo setup { $name }
setup-next-start = Stawt it:
setup-next-start-one = Stawt one:
setup-next-start-another = Stawt another:
setup-next-change = Change setup:
setup-next-output = See its output:
