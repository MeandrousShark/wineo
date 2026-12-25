# update: GOG and Epic games, checked, updated, and repaired. $name is an
# environment; $reason and $error are core's English unless said otherwise.

update-password-needs-branch = --password-stdin needs --branch.
# $flag is a flag, like --branch.
update-flag-galaxy-only = { $flag } is for Galaxy games, so leave out --track installer.
update-host-only = GOG and Epic games live in the host wibwawy. Wun this without --portable.
update-flag-gog-only = { $flag } is for GOG games.
update-failed = Faiwed { $name }: { $reason }
update-no-gog-games = No GOG games to peek.
update-needs-yes = Updating without a tewminal needs --yes.
update-name-a-game = Pwease name a game to update, or use --all.
update-needs-desktop = Updating a Windows game needs a gwaphical session. Wun this fwom your desktop.
update-interrupted-while = { $name } was intewwupted whiwe updating
update-interrupted-while-repairing = { $name } was intewwupted whiwe wepaiwing
update-interrupted = Update intewwupted.
update-install-interrupted = Instaww intewwupted.
update-repair-interrupted = Wepair intewwupted.
update-finish-update = Finish the intewwupted update with: wineo update { $name }
update-finish-install = Finish the intewwupted instaww with: wineo update { $name }
update-canceled = Update cancewed.
update-repair-galaxy-only = Onwy Galaxy games can be wepaiwed. Move it with: wineo update { $name } --reinstall --track galaxy
# $reason is core's English, or one of the lines here.
update-skipped = Skipped { $name }: { $reason }
update-finish-galaxy-install = Finish the intewwupted instaww with: wineo import gog --game { $id }
update-game-warning = { $name }: { $warning }
update-up-to-date = Up to date ^w^
update-dry-run = Dwy wun, nothing was updated.
update-would-fail = { $name }: would fail: { $reason }
update-updating = Updating { $name }
update-updated-summary =
    { $total ->
        [one] Updated { $done } of { $total } game.
       *[other] Updated { $done } of { $total } games.
    }
# $names are the environments that failed, joined with commas.
update-failed-summary = { $count } faiwed: { $names }
update-setup-stopped = Setting up { $title } stopped: { $label } faiwed ({ $detail }). Finish it with: wineo update { $name }
# $label is a product, $code a number.
update-installer-not-started-finish = { $label }'s instawwer never stawted (exit code { $code }). Finish the update with: wineo update { $name }
update-installer-not-started = { $label }'s instawwer never stawted (exit code { $code }), so nothing changed.
# $finished says what was done, with no full stop.
update-finished = { $finished }.
update-now-owns = { $name } now owns { $path }.
update-moved-aside = Moved your fiwes aside where the new vewsion has fiwes:
update-moved-aside-file = { "  " }{ $path } -> { $saved }
update-kept-changed = Kept these owd fiwes you changed, which the new vewsion no longer ships:
update-overwrote = Overwrote these fiwes that diffewed fwom the new vewsion:
update-desktop-failed = Oh noes, couldn't update desktop entwies: { $error }
update-main-program = { $name }'s main pwogwam is now { $path } owo

## The check's table and the review's rows.

update-column-name = NAME
update-column-installed = INSTAWWED
update-column-available = AVAIWABWE
update-column-state = STATE
update-row-finish-install = { "  " }Finish the intewwupted instaww with: wineo import gog --game { $id }
update-row-finish-update = { "  " }Finish the intewwupted update with: wineo update { $name }
update-state-pinned = pinned
update-state-up-to-date = up to date
update-state-available = update avaiwabwe
update-state-on-gog = update on GOG
update-state-cant-compare = can't compawe
dlc-version-unknown = vewsion dunno
dlc-failed = faiwed
dlc-unavailable = unavaiwabwe
dlc-not-installed = not instawwed
# A DLC's version and the one GOG has, or "?" for one that isn't known.
dlc-version-change = { $installed } -> { $available }
# $state is one of the dlc words, or two versions. An unnamed DLC's $label says
# DLC already.
dlc-note = DLC { $label }: { $state }
dlc-note-unnamed = { $label }: { $state }
update-version-unknown = dunno
update-review-folder = fowder
update-review-owner = owner
update-review-download = downwoad
update-review-unpacked = unpacked
update-review-track = twack
update-review-branch = bwanch
update-review-pin = pin
update-review-version = vewsion
update-review-dlc = dlc
update-review-support = suppowt
update-review-setup = setup
# $from and $to are update-track words.
update-review-track-move = { $from } -> { $to }
update-track-galaxy = Galaxy
update-track-installer = installer
update-review-record = wecowd
update-review-record-rebuilt = missing, webuiwt fwom Legendary
update-review-check = peek
update-review-every-file = evewy fiwe
update-review-only-damaged = onwy what's missing or damaged

## Epic. $command is what finishes the work.

update-epic-finish-install = Finish the intewwupted instaww with: { $command }
update-epic-finish-update = Finish the intewwupted update with: { $command }
update-epic-finish-repair = Finish the intewwupted wepair with: { $command }
update-epic-action-repair = Wepair { $name }
update-epic-action-finish-repair = Finish the intewwupted wepair of { $name }
update-epic-action-finish-update = Finish the intewwupted update of { $name }
update-epic-action-update = Update { $name }
update-epic-repaired = Wepaiwed { $name } :3
update-epic-finished-repair = Finished the intewwupted wepair of { $name }.
update-epic-finished-update = Finished the intewwupted update of { $name }.
update-epic-updated = Updated { $name } yay.

## update --builds. $title is a game's title.

update-builds-none = GOG wists no Galaxy buiwds of { $title } that wineo can instaww.
update-builds-column-branch = BWANCH
update-builds-column-build = BUIWD
update-builds-column-version = VEWSION
update-builds-column-published = PUBWISHED
update-builds-default-branch = defauwt
# What a build is, after its row, in a list.
update-builds-mark-installed = instawwed
update-builds-mark-latest = watest
update-builds-mark-pinned = pinned
update-builds-mark-followed = fowwowed
update-builds-mark-private = pwivate
update-builds-private = GOG awso has pwivate bwanches. Name one with --branch NAME.

## GOG logins and unfinished installs.

gog-logged-out = Log in to GOG fiwst: wineo import gog --login.
gog-install-unfinished = { $name }'s GOG instaww didn't finish.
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
update-repair-it = Wepair it?
update-reinstall-it = Weinstaww it?
# For a game that follows another build branch now.
update-change-it = Change it?
