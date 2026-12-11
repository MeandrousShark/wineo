# The GOG and Epic flows and the Version picker: choosing a game, reviewing
# an install, update, or migration, and what they report. $name is an
# environment's name, $title a game's, $error and $reason and $detail come
# from wineo's core in English, and $hint is a sentence from this file.

## Words the store flows share.

store-install-canceled = Install belayed.
store-update-canceled = Update belayed.
store-up-to-date = Shipshape already.
store-pick-folder = Pick the folder to load it into
store-password = Yer password
store-continue = Press on
store-choose-runner = Pick a runner
store-choose-arch = Pick an arch
store-downloading-build = Haulin' down { $build }
store-env-new-native = { $name } (a fresh native environment)
store-env-new-windows = { $name } (a fresh Windows environment)
store-finish-install-library = Use Finish loadin' on { $name } in the library.
store-finish-install-again = Use Bring aboard here again to finish the job.
store-finish-update-hint = Use Finish refittin' on { $name } to finish the job.
store-install-interrupted = The install were interrupted. { $hint }
store-update-interrupted = The update were interrupted. { $hint }
store-install-finished-interrupted = Finished the interrupted install o' { $name }.
store-install-installed = Got { $title } installed as { $name }.
store-done-updated = Brought { $name } up to date.
store-done-update-finished = Finished the interrupted update o' { $name }.
store-done-repaired = Patched up { $name }.
store-done-repair-finished = Finished the interrupted repair o' { $name }.
store-label-value = { $label }: { $change }
store-list-owned-failed = Couldn't list the games ye own: { $error }
store-desktop-entries-failed = Couldn't refit the desktop entries: { $error }
store-skipped-steamgriddb = Passed over SteamGridDB art: { $error }
store-gamemode-off = Off (not aboard)

## The labels of the rows a review lists.

store-row-environment = Environment
store-row-folder = Folder
store-row-platform = Platform
store-row-track = Track
store-row-language = Language
store-row-arch = Arch
store-row-runner = Runner
store-row-installed = Installed
store-row-download = Haul down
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

gog-title-games = Pick a GOG game
gog-title-review = Look over the GOG migration
gog-title-working = Shiftin' over from GOG
gog-title-finished = GOG migration be done
gog-reading = Readin' yer GOG games...
gog-checking = Havin' a look at { $title }...
gog-migrating = Shiftin' { $title } over...
gog-owned-logged-out = Sign aboard GOG in Settin's to install the games ye own.
gog-login-unreadable = Couldn't make out the GOG login: { $error }
gog-empty-heroic = Heroic holds no GOG games.
gog-empty-owned = Ye don't own any GOG games.
gog-tile-in-heroic = Found in Heroic
gog-tile-not-installed = Not installed
gog-tile-unfinished = Install never finished
gog-tile-installed = Installed under the name { $name }.
gog-tile-migrated = Already moved over as { $name }.
gog-issue-game = Trouble with GOG game { $id }: { $message }
gog-issue-heroic = Trouble in Heroic: { $message }
gog-issue-conflict =
    GOG game { $id } be installed in { $count ->
        [2] two
       *[other] { $count }
    } places: { $places }.
gog-discard-ask = Toss this GOG import draft?
gog-migrate = Move it over
gog-build-missing = { $name } ain't installed yet.
gog-import-canceled = Import belayed.
gog-already-migrated = It be migrated already. { $name } owns { $folder }.
gog-migrated = Moved { $title } over as { $name }.
gog-adding-extras = Lashin' on GOG playtime an' art fer { $title }...
gog-skipped-canceled = Passed over GOG playtime and art: belayed.
gog-skipped-playtime = Passed over GOG playtime: { $error }
gog-skipped-playtime-and-art = Passed over GOG playtime and art: { $error }
gog-extras-failed = Couldn't bring in GOG playtime and art: { $error }
gog-interrupted-install = Its install were interrupted. Use Finish loadin' on { $name } in the library.
gog-interrupted-update = Its last update were interrupted. Use Finish refittin' on { $name } in the library.
gog-heroic-note = Remove it from Heroic's library, without scuttlin' its files, so both don't update it.

## GOG: installing a game you own.

gog-title-install = Look over the GOG install
gog-title-installing = Bringin' aboard from GOG
gog-title-program = Pick a program to run
gog-title-install-finished = GOG install be done
gog-checking-with-gog = Havin' a look at { $title } with GOG...
gog-install = Bring aboard
gog-install-finish = Finish loadin'
gog-install-finishing = Finishin' the install o' { $title }...
gog-install-installing = Bringin' aboard { $title }...
gog-install-prerequisite-installed = Installed { $name }. It stays aboard if ye belay this install.
gog-track-galaxy = Galaxy
gog-track-installer = Offline installer
gog-track-move = { $from } -> { $to }
gog-download-repair = only what's lost or battered
gog-choose-platform = Pick a platform
gog-choose-track = Pick a track
gog-row-installs-in = Loads into
gog-download-offline = none, it uses the packages already hauled down
gog-installed-estimate = about { $size } (a rough guess)
gog-version-unknown = version a mystery
gog-version-unavailable = not to be had
gog-dlc-version = { $label } { $version }
gog-press-enter-language = Press Enter to look over the new language or folder.
gog-names-no-program = { $title } names no program to start. Pick one.
gog-nothing-found = Nothin' installed were found.
gog-program-path = Path to the program
gog-pick-program = Pick the program
gog-use-program = Use this program
gog-choose-program-first = Pick a program first.
gog-adding-program = Lashin' on the program...
gog-add-program-hint = Add a program in { $name }'s settin's afore ye play it.
gog-not-windows = { $name } ain't a Windows environment.
gog-product-label = GOG product { $id }
gog-installer-opening = Crackin' open { $label }'s setup window
gog-installer-running = Gettin' { $label }'s installer goin'
gog-install-canceled-hint = Install belayed. { $hint }
gog-installer-stopped-early = { $label }'s installer stopped afore installin' anythin' (exit code { $code }). { $hint }
gog-setup-stopped-early = { $label }'s installer stopped afore installin' anythin'. { $hint }
gog-setup-step-failed-hint = Riggin' { $title } stopped: { $label } ran aground ({ $detail }). { $hint }
gog-install-saved-aside = Shifted yer files aside where the game has files:
gog-install-kept = Kept these files ye changed, which the game no longer ships:
gog-install-overwrote = Wrote over these files that differed from the game's:

## GOG: updating, repairing, and moving between tracks and branches.

gog-logged-out = Sign aboard GOG first, over in Settin's.
gog-update-working = { $action }...
gog-update-action-update = Bring { $name } up to date
gog-update-action-update-finish = Finish the interrupted update o' { $name }
gog-update-action-repair = Patch up { $name }
gog-update-action-repair-finish = Finish the interrupted repair o' { $name }
gog-update-action-reinstall = Install { $name } afresh
gog-update-action-reinstall-finish = Finish the interrupted reinstall o' { $name }
gog-update-action-install-finish = Finish the interrupted install o' { $name }
gog-update-action-pin = Nail { $name } down
gog-update-action-switch-branch = Switch the branch o' { $name }
gog-update-action-unpin = Pry { $name } loose
gog-update-button-update = Refit
gog-update-button-repair = Patch up
gog-update-button-reinstall = Bring aboard afresh
gog-update-button-finish = Finish refittin'
gog-update-button-switch = Switch course
gog-update-done-reinstalled = Installed { $name } afresh.
gog-update-done-reinstall-finished = Finished the interrupted reinstall o' { $name }.
gog-update-done-install-finished = Finished the interrupted install o' { $name }.
gog-update-done-pinned = Nailed { $name } down to build { $build }.
gog-update-done-default-branch = { $name } now tracks the default branch.
gog-update-done-branch = { $name } now tracks branch { $branch }.
gog-update-done-follows-again = { $name } tracks its branch again.
gog-update-now-owns = { $name } now claims { $folder }.
gog-update-branch-private = Branch { $branch } o' { $title } be private.
gog-update-setup-canceling = Turnin' back the setup...
gog-update-setup-killing = Cuttin' the line on the setup...
gog-update-setup-warning = The setup warns: { $error }
gog-update-saved-aside = Shifted yer files aside where the new version has files:
gog-update-saved-aside-repair = Shifted these files aside, since they didn't match GOG's:
gog-update-kept = Kept these old files ye changed, which the new version no longer ships:
gog-update-overwrote = Wrote over these files that differed from the new version:
gog-setup-question = { $label }'s installer wouldn't start. Run its own setup window instead?
gog-setup-run = Fire up the setup window
gog-setup-step-failed = Riggin' { $title } stopped: { $label } ran aground ({ $detail }).
gog-install-didnt-finish = { $name }'s install never finished. Use Finish loadin' on { $name } in the library.
gog-finish-install-hint = Use Finish loadin' on { $name } to finish the job.
gog-installer-never-started = { $label }'s installer never got goin' (exit code { $code }), so nothin' changed.
gog-installer-never-started-recovery = { $label }'s installer ne'er started (exit code { $code }). { $hint }
gog-installer-partway = { $label }'s installer gave up partway ({ $detail }). { $hint }

## Epic: the games grid and installing a game you own.

epic-title-games = Pick an Epic game
epic-reading = Readin' yer Epic games...
epic-empty = Ye don't own any Epic games.
epic-logged-out = Sign aboard Epic in Settin's to install the games ye own.
epic-saved-list-no-legendary = Legendary ain't installed, so this be the saved list.
epic-saved-list = { $why } This be the saved list.
epic-tile-not-installed = Not installed
epic-tile-unfinished = Install never finished
epic-tile-installed = Installed
epic-tile-downloaded = Hauled down, but no environment owns it.
epic-why-managed = Another launcher looks after it
epic-why-no-windows = No Windows build to be had
epic-why-account = Wants an account at another launcher
epic-title-review = Look over the Epic install
epic-title-working = Bringin' aboard from Epic
epic-title-finished = Epic install be done
epic-checking = Havin' a look at { $title } with Epic...
epic-install = Bring aboard
epic-install-finish = Finish loadin'
epic-install-finishing = Finishin' the install o' { $title }...
epic-install-installing = Bringin' aboard { $title }...
epic-press-enter-folder = Press Enter to look over the new folder.
epic-unknown = a mystery
epic-size-plus-dlc = { $size } and { $count } DLC on top
epic-stalled =
    No download progress for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keeps tryin'; Belay that stops it, and installin' again resumes.
epic-downloading-started =
    { $total ->
        [1] Haulin' down
       *[other] Haulin' down { $index } of { $total }
    }: { $title }
epic-downloading-percent =
    { $total ->
        [1] Haulin' down
       *[other] Haulin' down { $index } of { $total }
    }: { $percent }%
epic-repairing-started =
    { $total ->
        [1] Patchin' up
       *[other] Patchin' up { $index } of { $total }
    }: { $title }
epic-repairing-percent =
    { $total ->
        [1] Patchin' up
       *[other] Patchin' up { $index } of { $total }
    }: { $percent }%
epic-already-installed = It be installed already. { $name } owns { $folder }.
epic-legendary-gone-install = Legendary be gone. Use Bring aboard again to get it.
epic-adding-art = Lashin' on Epic art fer { $title }...
epic-skipped-art = Passed over Epic art: { $error }
epic-skipped-art-canceled = Passed over Epic art: belayed.

## Epic: updating and repairing.

epic-update-title-review = Look over the Epic update
epic-update-title-review-repair = Look over the Epic repair
epic-update-title-working = Refittin' from Epic
epic-update-title-working-repair = Patchin' up from Epic
epic-update-title-finished = Epic update be done
epic-update-title-finished-repair = Epic repair be done
epic-update-button-update = Refit
epic-update-button-repair = Patch up
epic-update-button-finish = Finish refittin'
epic-update-working-update = Refittin' { $name }...
epic-update-working-update-finish = Finishin' the interrupted update o' { $name }...
epic-update-working-repair = Patchin' up { $name }...
epic-update-working-repair-finish = Finishin' the interrupted repair o' { $name }...
epic-row-record = Record
epic-record-rebuilt = lost, rebuilt from Legendary's
epic-not-installed = not installed
epic-version-change = { $from } -> { $to }
epic-check-every-file = every last file
epic-download-damaged = only what's lost or battered
epic-legendary-gone-update = Legendary be gone. Update the game again to get it.
epic-repair-interrupted = The repair were interrupted. { $hint }
epic-main-program = { $name }'s main program be now { $exe }.

## The Version picker in a GOG game's panel.

version-checking = Havin' a look at builds with GOG...
version-branch-label = Branch:
version-branch-default = Standard
version-branch-private = { $name } (under wraps)
version-branch-name = Name o' the branch
version-pinned = { $version } (nailed down)
version-on-branch = { $version } (on branch { $branch })
version-selected = picked
version-mark-installed = installed
version-mark-latest = newest
version-mark-pinned = nailed down
version-mark-followed = tracked
version-mark-private = under wraps
version-installers-only = { $title } gets its updates from offline installers.
version-move-galaxy = Sail to Galaxy
version-move-installers = Sail to offline installers
version-private-branches = GOG keeps private branches too.
version-enter-private = Type in a private branch
version-list-builds = Chart the builds
version-repair = Patch up
version-review = Look it over
