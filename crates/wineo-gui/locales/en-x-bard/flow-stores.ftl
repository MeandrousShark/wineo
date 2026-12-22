# The GOG and Epic flows and the Version picker: choosing a game, reviewing
# an install, update, or migration, and what they report. $name is an
# environment's name, $title a game's, $error and $reason and $detail come
# from wineo's core in English, and $hint is a sentence from this file.

## Words the store flows share.

store-install-canceled = Install forborne.
store-update-canceled = Mending forborne.
store-up-to-date = Already the newest.
store-pick-folder = Elect install folder
store-password = Password
store-continue = Proceed
store-choose-runner = Elect a runner
store-choose-arch = Elect an arch
store-downloading-build = Fetching { $build }
store-env-new-native = { $name } (freshly forged native environment)
store-env-new-windows = { $name } (freshly forged Windows environment)
store-finish-install-library = Use End the install on { $name } in the library.
store-finish-install-again = Bring it hither once more here to end it.
store-finish-update-hint = Use End the mending on { $name } to end it.
store-install-interrupted = Install cut short. { $hint }
store-update-interrupted = Mending cut short. { $hint }
store-install-finished-interrupted = Ended the interrupted install of { $name }.
store-install-installed = Brought hither { $title } as { $name }.
store-done-updated = Mended { $name }.
store-done-update-finished = Ended the interrupted mending of { $name }.
store-done-repaired = Made whole { $name }.
store-done-repair-finished = Ended the interrupted repair of { $name }.
store-label-value = { $label }: { $change }
store-list-owned-failed = Could not call the roll of the games thou ownest: { $error }
store-desktop-entries-failed = Could not mend the desktop entries: { $error }
store-skipped-steamgriddb = Passed by SteamGridDB art: { $error }
store-gamemode-off = Nay (not brought hither)

## The labels of the rows a review lists.

store-row-environment = Environment
store-row-folder = Folder
store-row-platform = Platform
store-row-track = Track
store-row-language = Language
store-row-arch = Arch
store-row-runner = Runner
store-row-installed = Installed
store-row-download = Download
store-row-downloads = Downloads
store-row-gamemode = Gamemode
store-row-version = Version
store-row-dlc = DLC
store-row-prefix = Prefix
store-row-folder-state = Folder state
store-row-heroic = Heroic
store-row-branch = Branch
store-row-pin = Pin
store-row-support = Support
store-row-setup = Setup
store-row-owner = Owner
store-row-unpacked = Unpacked
store-row-check = Check
store-platform-linux = Linux

## GOG: the games grid and migrating Heroic's games.

gog-title-games = Elect a GOG game
gog-title-review = Peruse GOG migration
gog-title-working = Transplanting from GOG
gog-title-finished = GOG migration ended
gog-reading = Reading thy GOG games...
gog-checking = Looking over { $title }...
gog-migrating = Transplanting { $title }...
gog-owned-logged-out = Present thyself to GOG in thy settings to bring hither the games thou ownest.
gog-login-unreadable = Could not read the GOG login: { $error }
gog-empty-heroic = Heroic hath no GOG games.
gog-empty-owned = Thou ownest no GOG games.
gog-tile-in-heroic = Within Heroic
gog-tile-not-installed = Not installed
gog-tile-unfinished = Install did not end
gog-tile-installed = Brought hither as { $name }.
gog-tile-migrated = Already transplanted as { $name }.
gog-issue-game = GOG game { $id }: { $message }
gog-issue-heroic = Heroic: { $message }
gog-issue-conflict =
    GOG game { $id } is brought hither in { $count ->
        [2] two
       *[other] { $count }
    } places: { $places }.
gog-discard-ask = Cast away this GOG import draft?
gog-migrate = Transplant
gog-build-missing = { $name } is not brought hither yet.
gog-import-canceled = Import forborne.
gog-already-migrated = Already transplanted. { $name } owneth { $folder }.
gog-migrated = Transplanted { $title } as { $name }.
gog-adding-extras = Now adding GOG playtime and art for { $title }...
gog-skipped-canceled = Passed by GOG playtime and art: forborne.
gog-skipped-playtime = Passed by GOG playtime: { $error }
gog-skipped-playtime-and-art = Passed by GOG playtime and art: { $error }
gog-extras-failed = Could not welcome in GOG playtime and art: { $error }
gog-interrupted-install = Its install was cut short. Use End the install on { $name } in the library.
gog-interrupted-update = Its last mending was cut short. Use End the mending on { $name } in the library.
gog-heroic-note = Banish it from Heroic's library, without destroying its files, lest both should mend it.

## GOG: installing a game you own.

gog-title-install = Peruse GOG install
gog-title-installing = Bringing hither from GOG
gog-title-program = Elect a program
gog-title-install-finished = GOG install ended
gog-checking-with-gog = Looking over { $title } with GOG...
gog-install = Bring hither
gog-install-finish = End
gog-install-finishing = Ending the install of { $title }...
gog-install-installing = Bringing hither { $title }...
gog-install-prerequisite-installed = Brought hither { $name }. It stayeth, though this install be forborne.
gog-track-galaxy = Galaxy
gog-track-installer = Offline installer
gog-track-move = { $from } -> { $to }
gog-download-repair = only what is absent or marred
gog-choose-platform = Elect a platform
gog-choose-track = Elect a track
gog-row-installs-in = Brought hither in
gog-download-offline = nought, useth the packages already fetched
gog-installed-estimate = about { $size } (a reckoning)
gog-version-unknown = version none can tell
gog-version-unavailable = not to be had
gog-dlc-version = { $label } { $version }
gog-press-enter-language = Press Enter to look over the new language or folder.
gog-names-no-program = { $title } nameth no program to start. Choose one.
gog-nothing-found = Nought installed was found.
gog-program-path = Program path
gog-pick-program = Elect program
gog-use-program = Employ program
gog-choose-program-first = Thou must choose a program first.
gog-adding-program = Now adding the program...
gog-add-program-hint = Add a program in thy settings for { $name } to play it.
gog-not-windows = { $name } is not a Windows environment.
gog-product-label = GOG product { $id }
gog-installer-opening = Unfolding { $label }'s setup window
gog-installer-running = Now running { $label }'s installer
gog-install-canceled-hint = Install forborne. { $hint }
gog-installer-stopped-early = { $label }'s installer ceased ere bringing anything hither (exit code { $code }). { $hint }
gog-setup-stopped-early = { $label }'s installer ceased ere bringing anything hither. { $hint }
gog-setup-step-failed-hint = Setting up { $title } ceased: { $label } hath failed ({ $detail }). { $hint }
gog-install-saved-aside = Moved thy files aside where the game hath files:
gog-install-kept = Kept these files thou didst change, which the game no longer shippeth:
gog-install-overwrote = Wrote over these files that differed from the game's:

## GOG: updating, repairing, and moving between tracks and branches.

gog-logged-out = Present thyself to GOG first, in thy settings.
gog-update-working = { $action }...
gog-update-action-update = Mend { $name }
gog-update-action-update-finish = End the interrupted mending of { $name }
gog-update-action-repair = Make whole { $name }
gog-update-action-repair-finish = End the interrupted repair of { $name }
gog-update-action-reinstall = Bring { $name } hither anew
gog-update-action-reinstall-finish = End the interrupted reinstall of { $name }
gog-update-action-install-finish = End the interrupted install of { $name }
gog-update-action-pin = Hold fast { $name }
gog-update-action-switch-branch = Exchange the branch of { $name }
gog-update-action-unpin = Set free { $name }
gog-update-button-update = Mend
gog-update-button-repair = Make whole
gog-update-button-reinstall = Bring hither anew
gog-update-button-finish = End
gog-update-button-switch = Exchange
gog-update-done-reinstalled = Brought { $name } hither anew.
gog-update-done-reinstall-finished = Ended the interrupted reinstall of { $name }.
gog-update-done-install-finished = Ended the interrupted install of { $name }.
gog-update-done-pinned = Held { $name } fast to build { $build }.
gog-update-done-default-branch = { $name } now followeth the default branch.
gog-update-done-branch = { $name } now followeth branch { $branch }.
gog-update-done-follows-again = { $name } followeth its branch once more.
gog-update-now-owns = { $name } now owneth { $folder }.
gog-update-branch-private = Branch { $branch } of { $title } is held private.
gog-update-setup-canceling = Forbearing setup...
gog-update-setup-killing = Slaying setup...
gog-update-setup-warning = Warning from setup: { $error }
gog-update-saved-aside = Moved thy files aside where the new version hath files:
gog-update-saved-aside-repair = Laid aside these files, since they did not match GOG's:
gog-update-kept = Kept these old files thou didst change, which the new version no longer shippeth:
gog-update-overwrote = Wrote over these files that differed from the new version:
gog-setup-question = { $label }'s installer did not start. Wilt thou set on its own setup window?
gog-setup-run = Set the setup window on
gog-setup-step-failed = Setting up { $title } ceased: { $label } hath failed ({ $detail }).
gog-install-didnt-finish = { $name }'s install did not end. Use End the install on { $name } in the library.
gog-finish-install-hint = Use End the install on { $name } to end it.
gog-installer-never-started = { $label }'s installer ne'er started (exit code { $code }), so nought changed.
gog-installer-never-started-recovery = { $label }'s installer ne'er started (exit code { $code }). { $hint }
gog-installer-partway = { $label }'s installer ceased partway ({ $detail }). { $hint }

## Epic: the games grid and installing a game you own.

epic-title-games = Elect an Epic game
epic-reading = Reading thy Epic games...
epic-empty = Thou ownest no Epic games.
epic-logged-out = Present thyself to Epic in thy settings to bring hither the games thou ownest.
epic-saved-list-no-legendary = Legendary is not brought hither, so this is the inscribed list.
epic-saved-list = { $why } This is the inscribed list.
epic-tile-not-installed = Not installed
epic-tile-unfinished = Install did not end
epic-tile-installed = Installed
epic-tile-downloaded = Fetched, but no environment owneth it.
epic-why-managed = Another launcher manageth it
epic-why-no-windows = No build for Windows
epic-why-account = Needeth an account at another launcher
epic-title-review = Peruse Epic install
epic-title-working = Bringing hither from Epic
epic-title-finished = Epic install ended
epic-checking = Looking over { $title } with Epic...
epic-install = Bring hither
epic-install-finish = End the install
epic-install-finishing = Ending the install of { $title }...
epic-install-installing = Bringing hither { $title }...
epic-press-enter-folder = Press Enter to look over the new folder.
epic-unknown = none can tell
epic-size-plus-dlc = { $size } besides { $count } DLC
epic-stalled =
    No download progress for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keepeth trying; Forbear ceaseth it, and bringing it hither once more resumeth.
epic-downloading-started =
    { $total ->
        [1] Fetching
       *[other] Fetching { $index } of { $total }
    }: { $title }
epic-downloading-percent =
    { $total ->
        [1] Fetching
       *[other] Fetching { $index } of { $total }
    }: { $percent }%
epic-repairing-started =
    { $total ->
        [1] Making whole
       *[other] Making whole { $index } of { $total }
    }: { $title }
epic-repairing-percent =
    { $total ->
        [1] Making whole
       *[other] Making whole { $index } of { $total }
    }: { $percent }%
epic-already-installed = Already brought hither. { $name } owneth { $folder }.
epic-legendary-gone-install = Legendary is gone. Bring the game hither once more to get it.
epic-adding-art = Now adding Epic art for { $title }...
epic-skipped-art = Passed by Epic art: { $error }
epic-skipped-art-canceled = Passed by Epic art: forborne.

## Epic: updating and repairing.

epic-update-title-review = Peruse Epic mending
epic-update-title-review-repair = Peruse Epic repair
epic-update-title-working = Mending from Epic
epic-update-title-working-repair = Making whole from Epic
epic-update-title-finished = Epic mending ended
epic-update-title-finished-repair = Epic repair ended
epic-update-button-update = Mend
epic-update-button-repair = Make whole
epic-update-button-finish = End
epic-update-working-update = Mending { $name }...
epic-update-working-update-finish = Ending the interrupted mending of { $name }...
epic-update-working-repair = Making whole { $name }...
epic-update-working-repair-finish = Ending the interrupted repair of { $name }...
epic-row-record = Record
epic-record-rebuilt = absent, forged anew from Legendary's
epic-not-installed = not installed
epic-version-change = { $from } -> { $to }
epic-check-every-file = every last file
epic-download-damaged = only what is absent or marred
epic-legendary-gone-update = Legendary is gone. Mend the game once more to get it.
epic-repair-interrupted = Repair cut short. { $hint }
epic-main-program = { $name }'s main program is henceforth { $exe }.

## The Version picker in a GOG game's panel.

version-checking = Looking over builds with GOG...
version-branch-label = Branch:
version-branch-default = Customary
version-branch-private = { $name } (private)
version-branch-name = Branch name
version-pinned = { $version } (held fast)
version-on-branch = { $version } (branch { $branch })
version-selected = chosen
version-mark-installed = installed
version-mark-latest = newest
version-mark-pinned = held fast
version-mark-followed = followed
version-mark-private = private
version-installers-only = { $title } mendeth from offline installers.
version-move-galaxy = Carry to Galaxy
version-move-installers = Carry to offline installers
version-private-branches = GOG also hath private branches.
version-enter-private = Name a private branch
version-list-builds = Tally builds
version-repair = Make whole
version-review = Peruse
