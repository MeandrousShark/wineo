# update: GOG and Epic games, checked, updated, and repaired. $name is an
# environment; $reason and $error are core's English unless said otherwise.

update-password-needs-branch = --password-stdin needeth --branch.
# $flag is a flag, like --branch.
update-flag-galaxy-only = { $flag } serveth Galaxy games, so leave out --track installer.
update-host-only = GOG and Epic games dwell in the host library. Run this without --portable.
update-flag-gog-only = { $flag } serveth GOG games.
update-failed = { $name } hath failed: { $reason }
update-no-gog-games = No GOG games to look over.
update-needs-yes = Mending without a terminal needeth --yes.
update-name-a-game = Name a game to mend, or use --all.
update-needs-desktop = Mending a Windows game needeth a graphical session. Run this from thy desktop.
update-interrupted-while = { $name } was cut short while being mended
update-interrupted-while-repairing = { $name } was cut short while being made whole
update-interrupted = Mending cut short.
update-install-interrupted = Install cut short.
update-repair-interrupted = Repair cut short.
update-finish-update = End the interrupted mending with: wineo update { $name }
update-finish-install = End the interrupted install with: wineo update { $name }
update-canceled = Mending forborne.
update-repair-galaxy-only = Only Galaxy games can be made whole. Carry it with: wineo update { $name } --reinstall --track galaxy
# $reason is core's English, or one of the lines here.
update-skipped = Passed by { $name }: { $reason }
update-finish-galaxy-install = End the interrupted install with: wineo import gog --game { $id }
update-game-warning = { $name }: { $warning }
update-up-to-date = Already the newest.
update-dry-run = Dry run, nought was mended.
update-would-fail = { $name }: would fail: { $reason }
update-updating = Mending { $name }
update-updated-summary =
    { $total ->
        [one] Mended { $done } of { $total } game.
       *[other] Mended { $done } of { $total } games.
    }
# $names are the environments that failed, joined with commas.
update-failed-summary = { $count } did fail: { $names }
update-setup-stopped = Setting up { $title } ceased: { $label } hath failed ({ $detail }). End it with: wineo update { $name }
# $label is a product, $code a number.
update-installer-not-started-finish = { $label }'s installer ne'er started (exit code { $code }). End the mending with: wineo update { $name }
update-installer-not-started = { $label }'s installer ne'er started (exit code { $code }), so nought changed.
# $finished says what was done, with no full stop.
update-finished = { $finished }.
update-now-owns = { $name } now owneth { $path }.
update-moved-aside = Moved thy files aside where the new version hath files:
update-moved-aside-file = { "  " }{ $path } -> { $saved }
update-kept-changed = Kept these old files thou didst change, which the new version no longer shippeth:
update-overwrote = Wrote over these files that differed from the new version:
update-desktop-failed = Could not mend the desktop entries: { $error }
update-main-program = { $name }'s main program is henceforth { $path }.

## The check's table and the review's rows.

update-column-name = NAME
update-column-installed = INSTALLED
update-column-available = AVAILABLE
update-column-state = STATE
update-row-finish-install = { "  " }End the interrupted install with: wineo import gog --game { $id }
update-row-finish-update = { "  " }End the interrupted mending with: wineo update { $name }
update-state-pinned = held fast
update-state-up-to-date = already the newest
update-state-available = mending awaiteth
update-state-on-gog = mending on GOG
update-state-cant-compare = cannot compare
dlc-version-unknown = version none can tell
dlc-failed = failed
dlc-unavailable = not to be had
dlc-not-installed = not installed
# A DLC's version and the one GOG has, or "?" for one that isn't known.
dlc-version-change = { $installed } -> { $available }
# $state is one of the dlc words, or two versions. An unnamed DLC's $label says
# DLC already.
dlc-note = DLC { $label }: { $state }
dlc-note-unnamed = { $label }: { $state }
update-version-unknown = none can tell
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
update-review-record-rebuilt = absent, forged anew from Legendary's
update-review-check = check
update-review-every-file = every last file
update-review-only-damaged = only what is absent or marred

## Epic. $command is what finishes the work.

update-epic-finish-install = End the interrupted install with: { $command }
update-epic-finish-update = End the interrupted mending with: { $command }
update-epic-finish-repair = End the interrupted repair with: { $command }
update-epic-action-repair = Make whole { $name }
update-epic-action-finish-repair = End the interrupted repair of { $name }
update-epic-action-finish-update = End the interrupted mending of { $name }
update-epic-action-update = Mend { $name }
update-epic-repaired = Made whole { $name }.
update-epic-finished-repair = Ended the interrupted repair of { $name }.
update-epic-finished-update = Ended the interrupted mending of { $name }.
update-epic-updated = Mended { $name }.

## update --builds. $title is a game's title.

update-builds-none = On GOG's roll are no Galaxy builds of { $title } that wineo can bring hither.
update-builds-column-branch = BRANCH
update-builds-column-build = BUILD
update-builds-column-version = VERSION
update-builds-column-published = PUBLISHED
update-builds-default-branch = customary
# What a build is, after its row. They're joined with the last of these.
update-builds-mark-installed = installed
update-builds-mark-latest = newest
update-builds-mark-pinned = held fast
update-builds-mark-followed = followed
update-builds-mark-private = private
update-builds-mark-separator = { ", " }
update-builds-private = GOG also hath private branches. Name one with --branch NAME.

## GOG logins and unfinished installs.

gog-logged-out = Present thyself to GOG first: wineo import gog --login.
gog-install-unfinished = { $name }'s GOG install did not end.
# $message is the failure, ending in a period, and $command what finishes it.
gog-finish-hint = { $message } End it with: { $command }

## The update questions.

update-many =
    { $count ->
        [one] Mend { $count } game?
       *[other] Mend { $count } games?
    }
update-it = Mend it?
# For an update that was cut short.
update-finish-it = End it?
update-repair-it = Make it whole?
update-reinstall-it = Bring it hither anew?
# For a game that follows another build branch now.
update-change-it = Exchange it?
