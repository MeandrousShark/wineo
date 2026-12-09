# The GOG and Epic flows and the Version picker: choosing a game, reviewing
# an install, update, or migration, and what they report. $name is an
# environment's name, $title a game's, $error and $reason and $detail come
# from wineo's core in English, and $hint is a sentence from this file.

## Words the store flows share.

store-force-stop-requested = Force stop requested...
store-install-canceled = Install canceled.
store-update-canceled = Update canceled.
store-up-to-date = Up to date.
store-pick-folder = Select install folder
store-no = No
store-password = Password
store-continue = Continue
store-choose-runner = Choose a runner
store-choose-arch = Choose an arch
store-download-ge-proton = Download latest GE-Proton
store-building-prefix = Building prefix in { $dir }
store-downloading-build = Downloading { $build }
store-env-new-native = { $name } (new native environment)
store-env-new-windows = { $name } (new Windows environment)
store-finish-install-library = Use Finish install on { $name } in the library.
store-finish-install-again = Install it again here to finish it.
store-finish-update-hint = Use Finish update on { $name } to finish it.
store-install-interrupted = Install interrupted. { $hint }
store-update-interrupted = Update interrupted. { $hint }
store-install-finished-interrupted = Finished the interrupted install of { $name }.
store-install-installed = Installed { $title } as { $name }.
store-done-updated = Updated { $name }.
store-done-update-finished = Finished the interrupted update of { $name }.
store-done-repaired = Repaired { $name }.
store-done-repair-finished = Finished the interrupted repair of { $name }.
store-label-value = { $label }: { $change }
store-list-owned-failed = Couldn't list the games you own: { $error }
store-desktop-entry-failed = Desktop entry: { $error }
store-desktop-entries-failed = Couldn't update desktop entries: { $error }
store-skipped-steamgriddb = Skipped SteamGridDB art: { $error }
store-gamemode-off = Off (not installed)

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

gog-title-games = Choose a GOG game
gog-title-review = Review GOG migration
gog-title-working = Migrating from GOG
gog-title-finished = GOG migration finished
gog-reading = Reading your GOG games...
gog-checking = Checking { $title }...
gog-migrating = Migrating { $title }...
gog-owned-logged-out = Log in to GOG in Settings to install the games you own.
gog-login-unreadable = Couldn't read the GOG login: { $error }
gog-empty-heroic = Heroic has no GOG games.
gog-empty-owned = You don't own any GOG games.
gog-tile-in-heroic = In Heroic
gog-tile-not-installed = Not installed
gog-tile-unfinished = Install didn't finish
gog-tile-installed = Installed as { $name }.
gog-tile-migrated = Already migrated as { $name }.
gog-issue-game = GOG game { $id }: { $message }
gog-issue-heroic = Heroic: { $message }
gog-issue-conflict =
    GOG game { $id } is installed in { $count ->
        [2] two
       *[other] { $count }
    } places: { $places }.
gog-discard-ask = Discard this GOG import draft?
gog-migrate = Migrate
gog-heroic-runner = Heroic has runner { $name } at { $path }
gog-copy-runner = Copy Heroic runner
gog-choose-proton = Choose a compatible Proton runner
gog-choose-wine = Choose a compatible Wine runner
gog-copy-blocked = Heroic runner cannot be copied: { $reason }
gog-build-missing = { $name } isn't installed yet.
gog-build-download = Download { $name } build
gog-prerequisite-installed = Installed { $name }. It stays installed if this import is canceled.
gog-import-canceled = Import canceled.
gog-already-migrated = Already migrated. { $name } owns { $folder }.
gog-migrated = Migrated { $title } as { $name }.
gog-adding-extras = Adding GOG playtime and art for { $title }...
gog-skipped-canceled = Skipped GOG playtime and art: canceled.
gog-skipped-playtime = Skipped GOG playtime: { $error }
gog-skipped-playtime-and-art = Skipped GOG playtime and art: { $error }
gog-extras-failed = Couldn't import GOG playtime and art: { $error }
gog-interrupted-install = Its install was interrupted. Use Finish install on { $name } in the library.
gog-interrupted-update = Its last update was interrupted. Use Finish update on { $name } in the library.
gog-heroic-note = Remove it from Heroic's library, without deleting its files, so both don't update it.

## GOG: installing a game you own.

gog-title-install = Review GOG install
gog-title-installing = Installing from GOG
gog-title-program = Choose a program
gog-title-install-finished = GOG install finished
gog-checking-with-gog = Checking { $title } with GOG...
gog-install = Install
gog-install-finish = Finish
gog-install-finishing = Finishing the install of { $title }...
gog-install-installing = Installing { $title }...
gog-install-prerequisite-installed = Installed { $name }. It stays installed if this install is canceled.
gog-track-galaxy = Galaxy
gog-track-installer = Offline installer
gog-track-move = { $from } -> { $to }
gog-choose-platform = Choose a platform
gog-choose-track = Choose a track
gog-row-installs-in = Installs in
gog-download-offline = none, uses the packages already downloaded
gog-installed-estimate = about { $size } (an estimate)
gog-version-unknown = unknown version
gog-version-unavailable = unavailable
gog-dlc-version = { $label } { $version }
gog-press-enter-language = Press Enter to check the new language or folder.
gog-names-no-program = { $title } names no program to start. Choose one.
gog-nothing-found = Nothing installed was found.
gog-program-path = Program path
gog-pick-program = Select program
gog-use-program = Use program
gog-choose-program-first = Choose a program first.
gog-adding-program = Adding the program...
gog-add-program-hint = Add a program in { $name }'s settings to play it.
gog-not-windows = { $name } isn't a Windows environment.
gog-targets-changed = Targets changed on disk. Open Settings and review them.
gog-product-label = GOG product { $id }
gog-installer-opening = Opening { $label }'s setup window
gog-installer-running = Running { $label }'s installer
gog-installer-canceling = Canceling installer...
gog-installer-killing = Force stopping installer...
gog-installer-warning = Installer warning: { $error }
gog-install-canceled-hint = Install canceled. { $hint }
gog-installer-stopped-early = { $label }'s installer stopped before installing anything (exit code { $code }). { $hint }
gog-setup-stopped-early = { $label }'s installer stopped before installing anything. { $hint }
gog-setup-step-failed-hint = Setting up { $title } stopped: { $label } failed ({ $detail }). { $hint }
gog-install-saved-aside = Moved your files aside where the game has files:
gog-install-kept = Kept these files you changed, which the game no longer ships:
gog-install-overwrote = Overwrote these files that differed from the game's:

## GOG: updating, repairing, and moving between tracks and branches.

gog-logged-out = Log in to GOG first, in Settings.
gog-update-working = { $action }...
gog-update-action-update = Update { $name }
gog-update-action-update-finish = Finish the interrupted update of { $name }
gog-update-action-repair = Repair { $name }
gog-update-action-repair-finish = Finish the interrupted repair of { $name }
gog-update-action-reinstall = Reinstall { $name }
gog-update-action-reinstall-finish = Finish the interrupted reinstall of { $name }
gog-update-action-install-finish = Finish the interrupted install of { $name }
gog-update-action-pin = Pin { $name }
gog-update-action-switch-branch = Switch the branch of { $name }
gog-update-action-unpin = Unpin { $name }
gog-update-button-update = Update
gog-update-button-repair = Repair
gog-update-button-reinstall = Reinstall
gog-update-button-finish = Finish
gog-update-button-switch = Switch
gog-update-done-reinstalled = Reinstalled { $name }.
gog-update-done-reinstall-finished = Finished the interrupted reinstall of { $name }.
gog-update-done-install-finished = Finished the interrupted install of { $name }.
gog-update-done-pinned = Pinned { $name } to build { $build }.
gog-update-done-default-branch = { $name } now follows the default branch.
gog-update-done-branch = { $name } now follows branch { $branch }.
gog-update-done-follows-again = { $name } follows its branch again.
gog-update-now-owns = { $name } now owns { $folder }.
gog-update-branch-private = Branch { $branch } of { $title } is private.
gog-update-setup-canceling = Canceling setup...
gog-update-setup-killing = Force stopping setup...
gog-update-setup-warning = Setup warning: { $error }
gog-update-saved-aside = Moved your files aside where the new version has files:
gog-update-saved-aside-repair = Saved these files aside, since they didn't match GOG's:
gog-update-kept = Kept these old files you changed, which the new version no longer ships:
gog-update-overwrote = Overwrote these files that differed from the new version:
gog-setup-question = { $label }'s installer didn't start. Run its own setup window?
gog-setup-run = Run setup window
gog-setup-step-failed = Setting up { $title } stopped: { $label } failed ({ $detail }).
gog-install-didnt-finish = { $name }'s install didn't finish. Use Finish install on { $name } in the library.
gog-finish-install-hint = Use Finish install on { $name } to finish it.
gog-installer-never-started = { $label }'s installer never started (exit code { $code }), so nothing changed.
gog-installer-never-started-recovery = { $label }'s installer never started (exit code { $code }). { $hint }
gog-installer-partway = { $label }'s installer stopped partway ({ $detail }). { $hint }

## Epic: the games grid and installing a game you own.

epic-title-games = Choose an Epic game
epic-reading = Reading your Epic games...
epic-empty = You don't own any Epic games.
epic-logged-out = Log in to Epic in Settings to install the games you own.
epic-saved-list-no-legendary = Legendary isn't installed, so this is the saved list.
epic-saved-list = { $why } This is the saved list.
epic-tile-not-installed = Not installed
epic-tile-unfinished = Install didn't finish
epic-tile-installed = Installed
epic-tile-downloaded = Downloaded, but no environment owns it.
epic-why-managed = Another launcher manages it
epic-why-no-windows = No Windows build
epic-why-account = Needs an account at another launcher
epic-title-review = Review Epic install
epic-title-working = Installing from Epic
epic-title-finished = Epic install finished
epic-checking = Checking { $title } with Epic...
epic-install = Install
epic-install-finish = Finish install
epic-install-finishing = Finishing the install of { $title }...
epic-install-installing = Installing { $title }...
epic-press-enter-folder = Press Enter to check the new folder.
epic-unknown = unknown
epic-size-plus-dlc = { $size } plus { $count } DLC
epic-stalled =
    No download progress for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keeps trying; Cancel stops it, and installing again resumes.
epic-downloading-started =
    { $total ->
        [1] Downloading
       *[other] Downloading { $index } of { $total }
    }: { $title }
epic-downloading-percent =
    { $total ->
        [1] Downloading
       *[other] Downloading { $index } of { $total }
    }: { $percent }%
epic-repairing-started =
    { $total ->
        [1] Repairing
       *[other] Repairing { $index } of { $total }
    }: { $title }
epic-repairing-percent =
    { $total ->
        [1] Repairing
       *[other] Repairing { $index } of { $total }
    }: { $percent }%
epic-already-installed = Already installed. { $name } owns { $folder }.
epic-legendary-gone-install = Legendary is gone. Install the game again to get it.
epic-adding-art = Adding Epic art for { $title }...
epic-skipped-art = Skipped Epic art: { $error }
epic-skipped-art-canceled = Skipped Epic art: canceled.

## Epic: updating and repairing.

epic-update-title-review = Review Epic update
epic-update-title-review-repair = Review Epic repair
epic-update-title-working = Updating from Epic
epic-update-title-working-repair = Repairing from Epic
epic-update-title-finished = Epic update finished
epic-update-title-finished-repair = Epic repair finished
epic-update-button-update = Update
epic-update-button-repair = Repair
epic-update-button-finish = Finish
epic-update-working-update = Updating { $name }...
epic-update-working-update-finish = Finishing the interrupted update of { $name }...
epic-update-working-repair = Repairing { $name }...
epic-update-working-repair-finish = Finishing the interrupted repair of { $name }...
epic-row-record = Record
epic-record-rebuilt = missing, rebuilt from Legendary's
epic-not-installed = not installed
epic-version-change = { $from } -> { $to }
epic-check-every-file = every file
epic-download-damaged = only what's missing or damaged
epic-legendary-gone-update = Legendary is gone. Update the game again to get it.
epic-repair-interrupted = Repair interrupted. { $hint }
epic-main-program = { $name }'s main program is now { $exe }.

## The Version picker in a GOG game's panel.

version-checking = Checking builds with GOG...
version-branch-label = Branch:
version-branch-default = Default
version-branch-private = { $name } (private)
version-branch-name = Branch name
version-pinned = { $version } (pinned)
version-on-branch = { $version } (branch { $branch })
version-selected = selected
version-mark-installed = installed
version-mark-latest = latest
version-mark-pinned = pinned
version-mark-followed = followed
version-mark-private = private
version-installers-only = { $title } updates from offline installers.
version-move-galaxy = Move to Galaxy
version-move-installers = Move to offline installers
version-private-branches = GOG also has private branches.
version-enter-private = Enter a private branch
version-list-builds = List builds
version-repair = Repair
version-review = Review
