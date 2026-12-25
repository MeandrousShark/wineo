# The GOG and Epic flows and the Version picker: choosing a game, reviewing
# an install, update, or migration, and what they report. $name is an
# environment's name, $title a game's, $error and $reason and $detail come
# from wineo's core in English, and $hint is a sentence from this file.

## Words the store flows share.

store-install-canceled = Instaww cancewed.
store-update-canceled = Update cancewed.
store-up-to-date = Up to date.
store-pick-folder = Sewect instaww fowder
store-password = Passwowd
store-continue = Onwawd
store-choose-runner = Choose a wunner
store-choose-arch = Choose an awch
store-downloading-build = Downwoading { $build }
store-env-new-native = { $name } (new native enviwonment)
store-env-new-windows = { $name } (new Windows enviwonment)
store-finish-install-library = Use Finish instaww on { $name } in the wibwawy, pwease.
store-finish-install-again = Instaww it again here to finish it :3
store-finish-update-hint = Use Finish update on { $name } to finish it, pwease.
store-install-interrupted = Oh noes, instaww intewwupted. { $hint }
store-update-interrupted = Update intewwupted. { $hint } ;w;
store-install-finished-interrupted = Yay, finished the intewwupted instaww of { $name }.
store-install-installed = Instawwed { $title } as { $name } ^w^
store-done-updated = Updated { $name } :3
store-done-update-finished = Finished the intewwupted update of { $name }.
store-done-repaired = Wepaiwed { $name } ^w^
store-done-repair-finished = Finished the intewwupted wepair of { $name }.
store-label-value = { $label }: { $change }
store-list-owned-failed = Oh noes, couldn't wist the games you own: { $error }
store-desktop-entries-failed = Couldn't update desktop entwies: { $error }
store-skipped-steamgriddb = Skipped SteamGridDB awt: { $error }
store-gamemode-off = Off (not instawwed)

## The labels of the rows a review lists.

store-row-environment = Enviwonment
store-row-folder = Fowder
store-row-platform = Pwatfowm
store-row-track = Twack
store-row-language = Wanguage
store-row-arch = Awch
store-row-runner = Wunner
store-row-installed = Instawwed
store-row-download = Downwoad
store-row-downloads = Downwoads
store-row-gamemode = Gamemode
store-row-version = Vewsion
store-row-dlc = DLC
store-row-prefix = Pwefix
store-row-folder-state = Fowder state
store-row-heroic = Heroic
store-row-branch = Bwanch
store-row-pin = Pin
store-row-support = Suppowt
store-row-setup = Setup
store-row-owner = Owner
store-row-unpacked = Unpacked
store-row-check = Peek
store-platform-linux = Linux

## GOG: the games grid and migrating Heroic's games.

gog-title-games = Choose a GOG game
gog-title-review = Weview GOG migwation
gog-title-working = Migwating fwom GOG
gog-title-finished = GOG migwation finished
gog-reading = Peeking at your GOG games...
gog-checking = Peeking { $title }...
gog-migrating = Migwating { $title }...
gog-owned-logged-out = Log in to GOG in Settings to instaww the games you own :3
gog-login-unreadable = Couldn't wead the GOG login: { $error }
gog-empty-heroic = Heroic has no GOG games.
gog-empty-owned = You don't own any GOG games owo
gog-tile-in-heroic = In Heroic
gog-tile-not-installed = Not instawwed
gog-tile-unfinished = Instaww didn't finish
gog-tile-installed = Instawwed as { $name }.
gog-tile-migrated = Awweady migwated as { $name }.
gog-issue-game = GOG game { $id }: { $message }
gog-issue-heroic = Heroic: { $message }
gog-issue-conflict =
    GOG game { $id } is instawwed in { $count ->
        [2] two
       *[other] { $count }
    } pwaces: { $places }.
gog-discard-ask = Toss this GOG impowt dwaft?
gog-migrate = Migwate
gog-build-missing = { $name } isn't instawwed yet owo
gog-import-canceled = Impowt cancewed.
gog-already-migrated = Awweady migwated. { $name } owns { $folder } owo
gog-migrated = Migwated { $title } as { $name } ^w^
gog-adding-extras = Adding GOG pwaytime and awt for { $title }...
gog-skipped-canceled = Skipped GOG pwaytime and awt: cancewed.
gog-skipped-playtime = Skipped GOG pwaytime: { $error }
gog-skipped-playtime-and-art = Skipped GOG pwaytime and awt: { $error }
gog-extras-failed = Couldn't impowt GOG pwaytime and awt: { $error }
gog-interrupted-install = Its instaww was intewwupted. Use Finish instaww on { $name } in the wibwawy.
gog-interrupted-update = Its wast update was intewwupted. Use Finish update on { $name } in the wibwawy.
gog-heroic-note = Wemove it fwom the wibwawy in Heroic, without deweting its fiwes, so both don't update it.

## GOG: installing a game you own.

gog-title-install = Weview GOG instaww
gog-title-installing = Instawwing fwom GOG
gog-title-program = Choose a pwogwam
gog-title-install-finished = GOG instaww finished
gog-checking-with-gog = Peeking { $title } with GOG...
gog-install = Instaww
gog-install-finish = Finish
gog-install-finishing = Finishing the instaww of { $title }...
gog-install-installing = Instawwing { $title }...
gog-install-prerequisite-installed = Instawwed { $name }. It stays instawwed if this instaww is cancewed.
gog-track-galaxy = Galaxy
gog-track-installer = Offline instawwer
gog-track-move = { $from } -> { $to }
gog-download-repair = onwy what's missing or damaged
gog-choose-platform = Choose a pwatfowm
gog-choose-track = Choose a twack
gog-row-installs-in = Instawws in
gog-download-offline = none, uses the packages awweady downwoaded
gog-installed-estimate = about { $size } (an estimate)
gog-version-unknown = dunno vewsion
gog-version-unavailable = unavaiwabwe
gog-dlc-version = { $label } { $version }
gog-press-enter-language = Pwess Enter to peek at the new wanguage or fowder.
gog-names-no-program = { $title } names no pwogwam to stawt. Choose one, pwease.
gog-nothing-found = Nothing instawwed was found ;w;
gog-program-path = Pwogwam path
gog-pick-program = Sewect pwogwam
gog-use-program = Use pwogwam
gog-choose-program-first = Choose a pwogwam fiwst.
gog-adding-program = Adding the pwogwam...
gog-add-program-hint = Add a pwogwam in { $name }'s settings to pway it.
gog-not-windows = { $name } isn't a Windows enviwonment.
gog-product-label = GOG pwoduct { $id }
gog-installer-opening = Opening { $label }'s setup window
gog-installer-running = Wunning { $label }'s instawwer
gog-install-canceled-hint = Instaww cancewed. { $hint }
gog-installer-stopped-early = { $label }'s instawwer stopped befowe instawwing anything (exit code { $code }). { $hint }
gog-setup-stopped-early = { $label }'s instawwer stopped befowe instawwing anything. { $hint }
gog-setup-step-failed-hint = Setting up { $title } stopped: { $label } faiwed ({ $detail }). { $hint }
gog-install-saved-aside = Moved your fiwes aside where the game has fiwes:
gog-install-kept = Kept these fiwes you changed, which the game no longer ships:
gog-install-overwrote = Overwrote these fiwes that diffewed fwom the game's:

## GOG: updating, repairing, and moving between tracks and branches.

gog-logged-out = Log in to GOG fiwst, in Settings.
gog-update-working = { $action }...
gog-update-action-update = Update { $name }
gog-update-action-update-finish = Finish the intewwupted update of { $name }
gog-update-action-repair = Wepair { $name }
gog-update-action-repair-finish = Finish the intewwupted wepair of { $name }
gog-update-action-reinstall = Weinstaww { $name }
gog-update-action-reinstall-finish = Finish the intewwupted weinstaww of { $name }
gog-update-action-install-finish = Finish the intewwupted instaww of { $name }
gog-update-action-pin = Pin { $name }
gog-update-action-switch-branch = Switch the bwanch of { $name }
gog-update-action-unpin = Unpin { $name }
gog-update-button-update = Update
gog-update-button-repair = Wepair
gog-update-button-reinstall = Weinstaww
gog-update-button-finish = Finish
gog-update-button-switch = Switch
gog-update-done-reinstalled = Weinstawwed { $name } :3
gog-update-done-reinstall-finished = Finished the intewwupted weinstaww of { $name }.
gog-update-done-install-finished = Finished the intewwupted instaww of { $name }.
gog-update-done-pinned = Pinned { $name } to buiwd { $build } ^w^
gog-update-done-default-branch = { $name } now fowwows the defauwt bwanch.
gog-update-done-branch = { $name } now fowwows bwanch { $branch }.
gog-update-done-follows-again = { $name } fowwows its bwanch again ^w^
gog-update-now-owns = { $name } now owns { $folder } :3
gog-update-branch-private = Bwanch { $branch } of { $title } is pwivate owo
gog-update-setup-canceling = Stopping setup...
gog-update-setup-killing = Fowce stopping setup...
gog-update-setup-warning = Setup wawning: { $error }
gog-update-saved-aside = Moved your fiwes aside where the new vewsion has fiwes:
gog-update-saved-aside-repair = Kept safe these fiwes aside, since they didn't match the GOG ones:
gog-update-kept = Kept these owd fiwes you changed, which the new vewsion no longer ships:
gog-update-overwrote = Overwrote these fiwes that diffewed fwom the new vewsion:
gog-setup-question = { $label }'s instawwer didn't stawt. Wun its own setup window?
gog-setup-run = Wun setup window
gog-setup-step-failed = Setting up { $title } stopped: { $label } faiwed ({ $detail }).
gog-install-didnt-finish = { $name }'s instaww didn't finish. Use Finish instaww on { $name } in the wibwawy.
gog-finish-install-hint = Use Finish instaww on { $name } to finish it.
gog-installer-never-started = { $label }'s instawwer never stawted (exit code { $code }), so nothing changed.
gog-installer-never-started-recovery = { $label }'s instawwer never stawted (exit code { $code }). { $hint }
gog-installer-partway = { $label }'s instawwer stopped pawtway ({ $detail }). { $hint }

## Epic: the games grid and installing a game you own.

epic-title-games = Choose an Epic game
epic-reading = Peeking at your Epic games...
epic-empty = You don't own any Epic games owo
epic-logged-out = Log in to Epic in Settings to instaww the games you own :3
epic-saved-list-no-legendary = Legendary isn't instawwed, so this is the saved wist owo
epic-saved-list = { $why } This is the saved wist.
epic-tile-not-installed = Not instawwed
epic-tile-unfinished = Instaww didn't finish
epic-tile-installed = Instawwed
epic-tile-downloaded = Downwoaded, but no enviwonment owns it owo
epic-why-managed = Another wauncher manages it
epic-why-no-windows = No Windows buiwd
epic-why-account = Needs an account at another wauncher
epic-title-review = Weview Epic instaww
epic-title-working = Instawwing fwom Epic
epic-title-finished = Epic instaww finished
epic-checking = Peeking { $title } with Epic...
epic-install = Instaww
epic-install-finish = Finish instaww
epic-install-finishing = Finishing the instaww of { $title }...
epic-install-installing = Instawwing { $title }...
epic-press-enter-folder = Pwess Enter to peek the new fowder.
epic-unknown = dunno
epic-size-plus-dlc = { $size } pwus { $count } DLC
epic-stalled =
    No downwoad pwogwess for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keeps twying; Nevewmind stops it, and instawwing again wesumes.
epic-downloading-started =
    { $total ->
        [1] Downwoading
       *[other] Downwoading { $index } of { $total }
    }: { $title }
epic-downloading-percent =
    { $total ->
        [1] Downwoading
       *[other] Downwoading { $index } of { $total }
    }: { $percent }%
epic-repairing-started =
    { $total ->
        [1] Wepaiwing
       *[other] Wepaiwing { $index } of { $total }
    }: { $title }
epic-repairing-percent =
    { $total ->
        [1] Wepaiwing
       *[other] Wepaiwing { $index } of { $total }
    }: { $percent }%
epic-already-installed = Awweady instawwed. { $name } owns { $folder }.
epic-legendary-gone-install = Oh noes, Legendary is gone. Instaww the game again to get it.
epic-adding-art = Adding Epic awt for { $title }...
epic-skipped-art = Skipped Epic awt: { $error }
epic-skipped-art-canceled = Skipped Epic awt: cancewed.

## Epic: updating and repairing.

epic-update-title-review = Weview Epic update
epic-update-title-review-repair = Weview Epic wepair
epic-update-title-working = Updating fwom Epic
epic-update-title-working-repair = Wepaiwing fwom Epic
epic-update-title-finished = Epic update finished
epic-update-title-finished-repair = Epic wepair finished
epic-update-button-update = Update
epic-update-button-repair = Wepair
epic-update-button-finish = Finish
epic-update-working-update = Updating { $name }...
epic-update-working-update-finish = Finishing the intewwupted update of { $name }...
epic-update-working-repair = Wepaiwing { $name }...
epic-update-working-repair-finish = Finishing the intewwupted wepair of { $name }...
epic-row-record = Wecowd
epic-record-rebuilt = missing, webuiwt fwom Legendary data
epic-not-installed = not instawwed
epic-version-change = { $from } -> { $to }
epic-check-every-file = evewy fiwe
epic-download-damaged = onwy what's missing or damaged
epic-legendary-gone-update = Legendary is gone, sowwy. Update the game again to get it.
epic-repair-interrupted = Wepair intewwupted. { $hint }
epic-main-program = { $name }'s main pwogwam is now { $exe } ^w^

## The Version picker in a GOG game's panel.

version-checking = Peeking buiwds with GOG...
version-branch-label = Bwanch:
version-branch-default = Defauwt
version-branch-private = { $name } (pwivate)
version-branch-name = Bwanch name
version-pinned = { $version } (pinned)
version-on-branch = { $version } (bwanch { $branch })
version-selected = sewected
version-mark-installed = instawwed
version-mark-latest = watest
version-mark-pinned = pinned
version-mark-followed = fowwowed
version-mark-private = pwivate
version-installers-only = { $title } updates fwom offline instawwers.
version-move-galaxy = Move to Galaxy
version-move-installers = Move to offline instawwers
version-private-branches = GOG awso has pwivate bwanches owo
version-enter-private = Enter a pwivate bwanch
version-list-builds = Wist buiwds
version-repair = Wepair
version-review = Weview
