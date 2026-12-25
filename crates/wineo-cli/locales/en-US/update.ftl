# update: GOG and Epic games, checked, updated, and repaired. $name is an
# environment; $reason and $error are core's English unless said otherwise.

update-password-needs-branch = --password-stdin needs --branch.
# $flag is a flag, like --branch.
update-flag-galaxy-only = { $flag } is for Galaxy games, so leave out --track installer.
update-host-only = GOG and Epic games live in the host library. Run this without --portable.
update-flag-gog-only = { $flag } is for GOG games.
update-failed = Failed { $name }: { $reason }
update-no-gog-games = No GOG games to check.
update-needs-yes = Updating without a terminal needs --yes.
update-name-a-game = Name a game to update, or use --all.
update-needs-desktop = Updating a Windows game needs a graphical session. Run this from your desktop.
update-interrupted-while = { $name } was interrupted while updating
update-interrupted-while-repairing = { $name } was interrupted while repairing
update-interrupted = Update interrupted.
update-install-interrupted = Install interrupted.
update-repair-interrupted = Repair interrupted.
update-finish-update = Finish the interrupted update with: wineo update { $name }
update-finish-install = Finish the interrupted install with: wineo update { $name }
update-canceled = Update canceled.
update-repair-galaxy-only = Only Galaxy games can be repaired. Move it with: wineo update { $name } --reinstall --track galaxy
# $reason is core's English, or one of the lines here.
update-skipped = Skipped { $name }: { $reason }
update-finish-galaxy-install = Finish the interrupted install with: wineo import gog --game { $id }
update-game-warning = { $name }: { $warning }
update-up-to-date = Up to date.
update-dry-run = Dry run, nothing was updated.
update-would-fail = { $name }: would fail: { $reason }
update-updating = Updating { $name }
update-updated-summary =
    { $total ->
        [one] Updated { $done } of { $total } game.
       *[other] Updated { $done } of { $total } games.
    }
# $names are the environments that failed, joined with commas.
update-failed-summary = { $count } failed: { $names }
update-setup-stopped = Setting up { $title } stopped: { $label } failed ({ $detail }). Finish it with: wineo update { $name }
# $label is a product, $code a number.
update-installer-not-started-finish = { $label }'s installer never started (exit code { $code }). Finish the update with: wineo update { $name }
update-installer-not-started = { $label }'s installer never started (exit code { $code }), so nothing changed.
# $finished says what was done, with no full stop.
update-finished = { $finished }.
update-now-owns = { $name } now owns { $path }.
update-moved-aside = Moved your files aside where the new version has files:
update-moved-aside-file = { "  " }{ $path } -> { $saved }
update-kept-changed = Kept these old files you changed, which the new version no longer ships:
update-overwrote = Overwrote these files that differed from the new version:
update-desktop-failed = Couldn't update desktop entries: { $error }
update-main-program = { $name }'s main program is now { $path }.

## The check's table and the review's rows.

update-column-name = NAME
update-column-installed = INSTALLED
update-column-available = AVAILABLE
update-column-state = STATE
update-row-finish-install = { "  " }Finish the interrupted install with: wineo import gog --game { $id }
update-row-finish-update = { "  " }Finish the interrupted update with: wineo update { $name }
update-state-pinned = pinned
update-state-up-to-date = up to date
update-state-available = update available
update-state-on-gog = update on GOG
update-state-cant-compare = can't compare
dlc-version-unknown = version unknown
dlc-failed = failed
dlc-unavailable = unavailable
dlc-not-installed = not installed
# A DLC's version and the one GOG has, or "?" for one that isn't known.
dlc-version-change = { $installed } -> { $available }
# $state is one of the dlc words, or two versions. An unnamed DLC's $label says
# DLC already.
dlc-note = DLC { $label }: { $state }
dlc-note-unnamed = { $label }: { $state }
update-version-unknown = unknown
update-review-folder = folder
update-review-owner = owner
update-review-download = download
update-review-unpacked = unpacked
update-review-track = track
update-review-branch = branch
update-review-pin = pin
update-review-version = version
update-review-dlc = dlc
update-review-support = support
update-review-setup = setup
# $from and $to are update-track words.
update-review-track-move = { $from } -> { $to }
update-track-galaxy = Galaxy
update-track-installer = installer
update-review-record = record
update-review-record-rebuilt = missing, rebuilt from Legendary's
update-review-check = check
update-review-every-file = every file
update-review-only-damaged = only what's missing or damaged

## Epic. $command is what finishes the work.

update-epic-finish-install = Finish the interrupted install with: { $command }
update-epic-finish-update = Finish the interrupted update with: { $command }
update-epic-finish-repair = Finish the interrupted repair with: { $command }
update-epic-action-repair = Repair { $name }
update-epic-action-finish-repair = Finish the interrupted repair of { $name }
update-epic-action-finish-update = Finish the interrupted update of { $name }
update-epic-action-update = Update { $name }
update-epic-repaired = Repaired { $name }.
update-epic-finished-repair = Finished the interrupted repair of { $name }.
update-epic-finished-update = Finished the interrupted update of { $name }.
update-epic-updated = Updated { $name }.

## update --builds. $title is a game's title.

update-builds-none = GOG lists no Galaxy builds of { $title } that wineo can install.
update-builds-column-branch = BRANCH
update-builds-column-build = BUILD
update-builds-column-version = VERSION
update-builds-column-published = PUBLISHED
update-builds-default-branch = default
# What a build is, after its row. They're joined with the last of these.
update-builds-mark-installed = installed
update-builds-mark-latest = latest
update-builds-mark-pinned = pinned
update-builds-mark-followed = followed
update-builds-mark-private = private
update-builds-mark-separator = { ", " }
update-builds-private = GOG also has private branches. Name one with --branch NAME.

## GOG logins and unfinished installs.

gog-logged-out = Log in to GOG first: wineo import gog --login.
gog-install-unfinished = { $name }'s GOG install didn't finish.
# $message is the failure, ending in a period, and $command what finishes it.
gog-finish-hint = { $message } Finish it with: { $command }

## The update questions.

update-many =
    { $count ->
        [one] Update { $count } game?
       *[other] Update { $count } games?
    }
update-it = Update it?
# For an update that was cut short.
update-finish-it = Finish it?
update-repair-it = Repair it?
update-reinstall-it = Reinstall it?
# For a game that follows another build branch now.
update-change-it = Change it?
