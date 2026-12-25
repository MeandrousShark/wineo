# update: GOG and Epic games, checked, updated, and repaired. $name is an
# environment; $reason and $error are core's English unless said otherwise.

update-password-needs-branch = --password-stdin be no use without --branch.
# $flag is a flag, like --branch.
update-flag-galaxy-only = { $flag } be for Galaxy games, so leave off --track installer.
update-host-only = GOG an' Epic games be moored in the home library. Run this without --portable.
update-flag-gog-only = { $flag } be for GOG games only.
update-failed = { $name } ran aground: { $reason }
update-no-gog-games = No GOG games aboard to check on.
update-needs-yes = Refittin' without a terminal at the helm needs --yes.
update-name-a-game = Name a game to refit, or use --all.
update-needs-desktop = Refittin' a Windows game needs a graphical session. Run this from yer desktop.
update-interrupted-while = { $name } was cut short while bein' refitted
update-interrupted-while-repairing = { $name } was cut short while bein' patched up
update-interrupted = Refit cut short.
update-install-interrupted = Install cut short.
update-repair-interrupted = Patchin' up cut short.
update-finish-update = Finish the refit with: wineo update { $name }
update-finish-install = Finish the install with: wineo update { $name }
update-canceled = Refit belayed.
update-repair-galaxy-only = Only Galaxy games can be patched up. Move it over with: wineo update { $name } --reinstall --track galaxy
# $reason is core's English, or one of the lines here.
update-skipped = Passed over { $name }: { $reason }
update-finish-galaxy-install = Finish the install with: wineo import gog --game { $id }
update-game-warning = { $name }, mark ye: { $warning }
update-up-to-date = Shipshape.
update-dry-run = A dry run, nothin' was refitted.
update-would-fail = { $name }: would run aground: { $reason }
update-updating = Refittin' { $name }
update-updated-summary =
    { $total ->
        [one] Refitted { $done } o' { $total } game.
       *[other] Refitted { $done } o' { $total } games.
    }
# $names are the environments that failed, joined with commas.
update-failed-summary = { $count } ran aground: { $names }
update-setup-stopped = Riggin' { $title } stopped: { $label } ran aground ({ $detail }). Finish it with: wineo update { $name }
# $label is a product, $code a number.
update-installer-not-started-finish = { $label }'s installer never left port (exit code { $code }). Finish the refit with: wineo update { $name }
update-installer-not-started = { $label }'s installer never left port (exit code { $code }), so nothin' changed.
# $finished says what was done, with no full stop.
update-finished = { $finished }.
update-now-owns = { $name } now lays claim to { $path }.
update-moved-aside = Moved yer files aside where the new version has files o' its own:
update-moved-aside-file = { "  " }{ $path } -> { $saved }
update-kept-changed = Kept these old files ye changed, which the new version no longer carries:
update-overwrote = Wrote over these files that differed from the new version:
update-desktop-failed = Couldn't refit the desktop entries: { $error }
update-main-program = { $name }'s main program be { $path } now.

## The check's table and the review's rows.

update-column-name = NAME
update-column-installed = INSTALLED
update-column-available = AVAILABLE
update-column-state = STATE
update-row-finish-install = { "  " }Finish the install with: wineo import gog --game { $id }
update-row-finish-update = { "  " }Finish the refit with: wineo update { $name }
update-state-pinned = nailed down
update-state-up-to-date = shipshape
update-state-available = refit waitin'
update-state-on-gog = refit on GOG
update-state-cant-compare = can't tell
dlc-version-unknown = version unknown to all
dlc-failed = ran aground
dlc-unavailable = not to be had
dlc-not-installed = not aboard
# A DLC's version and the one GOG has, or "?" for one that isn't known.
dlc-version-change = { $installed } -> { $available }
# $state is one of the dlc words, or two versions. An unnamed DLC's $label says
# DLC already.
dlc-note = DLC { $label }: { $state }
dlc-note-unnamed = { $label }: { $state }
update-version-unknown = unknown to all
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
update-review-record-rebuilt = gone missin', rebuilt from Legendary's
update-review-check = check
update-review-every-file = every last file
update-review-only-damaged = only what's missin' or busted

## Epic. $command is what finishes the work.

update-epic-finish-install = Finish the install with: { $command }
update-epic-finish-update = Finish the refit with: { $command }
update-epic-finish-repair = Finish the patchin' up with: { $command }
update-epic-action-repair = Patch up { $name }
update-epic-action-finish-repair = Finish patchin' up { $name }
update-epic-action-finish-update = Finish refittin' { $name }
update-epic-action-update = Refit { $name }
update-epic-repaired = Patched up { $name }.
update-epic-finished-repair = Finished patchin' up { $name }.
update-epic-finished-update = Finished refittin' { $name }.
update-epic-updated = Refitted { $name }.

## update --builds. $title is a game's title.

update-builds-none = GOG has no Galaxy builds o' { $title } that wineo can bring aboard.
update-builds-column-branch = BRANCH
update-builds-column-build = BUILD
update-builds-column-version = VERSION
update-builds-column-published = PUBLISHED
update-builds-default-branch = standard
# What a build is, after its row. They're joined with the last of these.
update-builds-mark-installed = installed
update-builds-mark-latest = newest
update-builds-mark-pinned = nailed down
update-builds-mark-followed = tracked
update-builds-mark-private = under wraps
update-builds-mark-separator = { ", " }
update-builds-private = GOG has secret branches too. Name one with --branch NAME.

## GOG logins and unfinished installs.

gog-logged-out = Sign aboard GOG first: wineo import gog --login.
gog-install-unfinished = { $name }'s GOG install never finished.
# $message is the failure, ending in a period, and $command what finishes it.
gog-finish-hint = { $message } Wrap it up with: { $command }

## The update questions.

update-many =
    { $count ->
        [one] Refit { $count } game?
       *[other] Refit { $count } games?
    }
update-it = Refit it?
# For an update that was cut short.
update-finish-it = Finish refittin' it?
update-repair-it = Patch it up?
update-reinstall-it = Bring it aboard afresh?
# For a game that follows another build branch now.
update-change-it = Swap it over?
