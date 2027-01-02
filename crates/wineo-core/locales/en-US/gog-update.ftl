# Checking a GOG game for updates and installing them, from offline installers
# or Galaxy.
# $name is an environment's name and $title a game's. $label is a game's title
# or a DLC's label, and $error another message.

## GOG's offline installers. $os is Linux or Windows, and $language a language
## as GOG or a config writes it, like en or fr-FR.

core-gog-installer-none = { $label } has no { $os } installer.
core-gog-installer-none-in = { $label } has no { $os } installer in { $language }.
core-gog-installer-none-or-english = { $label } has no { $os } installer in { $language } or English.
core-gog-installer-english = { $label } has no { $os } installer in { $language }, so it installs in English.
core-gog-installer-several = { $label } has more than one { $os } installer in { $language }.
core-gog-installer-no-files = GOG lists no files for { $label }'s { $os } installer.
core-gog-installer-no-version = GOG lists no version for { $label }'s { $os } installer.
# $files is how many, as digits, and $count only picks the form.
core-gog-installer-pieces =
    { $count ->
        [one] { $label }'s Linux installer comes in { $files } file, which wineo can't unpack.
       *[other] { $label }'s Linux installer comes in { $files } files, which wineo can't unpack.
    }
core-gog-product-unlisted = GOG lists no details for { $label }.

## Checking a game for updates.

core-gog-galaxy-windows-only = GOG's Galaxy builds are only for Windows games.
core-gog-base-missing = The base game isn't installed.
core-gog-install-unfinished = The install hasn't finished.
core-gog-install-not-started = { $name }'s GOG install hasn't started.
core-gog-installed-version-unknown = The installed version of { $label } isn't known.
# $build is the build's number.
core-gog-build-recorded = Recorded the build { $build }, which another tool installed.
core-gog-dlc-owned-check = Couldn't check which DLC you own, so DLC you bought since isn't listed: { $error }
core-gog-dlc-owned-install = Couldn't check which DLC you own, so none is installed: { $error }
core-gog-dlc-update-unknown = Couldn't tell which DLC of { $label } an update would install: { $error }
# The command to type goes to the end.
core-gog-branch-password-again = Enter its password again with: wineo update { $name } --branch { $branch }
core-gog-branch-password-remove = Couldn't remove the saved password for branch { $branch }: { $error }
core-gog-id-not-text = gog_id isn't text
# Names a failed check when nothing says which game it was for.
core-gog-some-folder = A GOG game folder

## Why an update can't be applied. The commands to type go to the end, or to
## the full stop.

core-gog-no-galaxy-build = GOG has no Galaxy build of this game that wineo can update. Move it to offline installers with: wineo update { $name } --reinstall --track installer
core-gog-no-galaxy-build-branch = GOG has no Galaxy build of this game on branch { $branch } that wineo can update. Return to the default branch with: wineo update { $name } --default-branch
# $build is a build's number, and $version GOG's name for it.
core-gog-pinned = Pinned to build { $build }. Run wineo update { $name } --latest to follow its branch again.
core-gog-pinned-version = Pinned to build { $build } ({ $version }). Run wineo update { $name } --latest to follow its branch again.
# The app says these two. Change is the button beside them.
core-gog-pinned-app = Pinned to build { $build }. Use Change to follow its branch again.
core-gog-pinned-app-version = Pinned to build { $build } ({ $version }). Use Change to follow its branch again.

## Refused or stopped updates. $why is a whole sentence, or a word.

core-gog-update-not-tracked = { $name } doesn't track a GOG game.
core-gog-update-unloadable = { $name } can't be checked: its config can't be read ({ $error }).
core-gog-update-on-galaxy = { $name } is on the Galaxy track. Update it with `wineo update { $name }`.
core-gog-update-no-branches = Only Galaxy games have branches.
core-gog-update-no-branches-move = Only Galaxy games have branches. Move it with --reinstall --track galaxy.
# $gog_id is the game's number on GOG.
core-gog-update-later =
    { $work ->
        [install] { $name } has an unfinished GOG install. Finish it with `wineo import gog --game { $gog_id }`.
        [update] { $name } has an unfinished GOG update. Finish it with `wineo update { $name }`.
        [reinstall] { $name } has an unfinished GOG reinstall. Finish it with `wineo update { $name }`.
       *[repair] { $name } has an unfinished GOG repair. Finish it with `wineo update { $name }`.
    }
core-gog-update-cant = { $name } can't be updated: { $why }
# $path is a file in the game that one product ships, and $parent the folder
# it needs. $product and $other are products' numbers on GOG.
core-gog-update-layers = { $path } from GOG product { $product } can't go inside { $parent }, which GOG product { $other } ships as a file or symlink.
core-gog-update-running = { $name } is running. Stop it before updating.
core-gog-update-changed = { $name }'s GOG game changed while updating; run wineo update { $name } again.
core-gog-update-no-game = { $name }'s GOG state names no game
core-gog-update-repair-alone = A repair can't be combined with a reinstall or a track.
core-gog-update-repair-builds = A repair can't be combined with a branch or build.
core-gog-update-installer-builds = A branch or build can't be combined with the installer track.
core-gog-update-track-alone = A track is only for a reinstall.

## Refused or stopped installs.

core-gog-install-cant = { $title } can't be installed: { $why }
# $what is a folder or an environment's name.
core-gog-install-changed = { $what } changed since the install was planned; plan it again.
core-gog-install-elsewhere = { $name }'s install in { $folder } didn't finish. Install it again there to finish it.
core-gog-install-on-galaxy = { $name }'s Galaxy install didn't finish. Install it again to finish it.
# $warning is one or more sentences about the library.
core-gog-install-failed-warned = { $error }; { $warning }
# Goes between two of those sentences.
core-gog-warnings-between = { " " }

## Downloading and opening the packages.

core-gog-download-failed = Couldn't download { $label }
core-gog-download-no-checksum = GOG publishes no checksum for { $label }'s package, so only its size was checked.
core-gog-package-open-failed = failed to open { $label }'s package
core-gog-package-unopened = Couldn't open { $label }'s package: { $error }
core-gog-packages-not-removed = Couldn't remove the downloaded GOG packages: { $error }
core-gog-packages-kept = Kept the downloaded GOG packages in case another game needs them: { $error }
core-gog-dlc-not-installed = { $label } failed and wasn't installed: { $error }

## Running a Windows installer.

core-gog-setup-no-desktop = Installing a Windows game needs a graphical session. Run this from your desktop.
# $programs is how many, as digits, and $count only picks the form.
core-gog-setup-programs =
    { $count ->
        [one] { $label }'s Windows installer has { $programs } setup program, so wineo can't tell which to run.
       *[other] { $label }'s Windows installer has { $programs } setup programs, so wineo can't tell which to run.
    }
# $needed and $free are sizes, like 1.5 GiB, and $place a folder.
core-gog-setup-no-space = Not enough space: needs about { $needed } (an estimate, twice the installers' size), { $free } free on { $place }.
core-gog-setup-not-started = { $label }'s installer stopped before installing anything (exit code { $code }).
core-gog-setup-canceled = { $label }'s installer was canceled before installing anything.
# $detail is one of the three below it, or another message.
core-gog-setup-partway = { $label }'s installer stopped partway ({ $detail }). Finish it with wineo update { $name }.
core-gog-setup-still-running = something it started may still be running; stop it with wineo stop { $name }
core-gog-setup-exit-code = exit code { $code }
core-gog-setup-no-exit-code = no exit code
core-gog-dlc-not-updated-stopped = { $label } wasn't updated: its installer stopped before installing anything (exit code { $code }).
core-gog-dlc-not-updated-canceled = { $label } wasn't updated: its installer was canceled before installing anything.
core-gog-dlc-not-installed-stopped = { $label } failed and wasn't installed: its installer stopped before installing anything (exit code { $code }).
core-gog-dlc-not-installed-canceled = { $label } failed and wasn't installed: its installer was canceled before installing anything.
# $asked and $reported are languages, as GOG or a config writes them.
core-gog-language-reported = Requested { $asked }; the installed game reports { $reported }.
core-gog-language-reported-dlc = Requested { $asked }; { $label } reports { $reported }.
core-gog-galaxy-files-kept = Couldn't remove the Galaxy files of { $title }: { $error }
core-gog-setup-path = { $path } isn't a path Wine can be given
core-gog-setup-not-run = the installer wasn't run
core-gog-setup-lost-locks = the installer let go of the environment's locks
core-gog-setup-config-changed = { $name }'s config changed while its target was being added

## Putting the new files in the game's folder. $path is a file's place in it.

core-gog-publish-game = failed to open the game
core-gog-publish-place = failed to publish { $path }
core-gog-publish-put = failed to put { $path } in place
core-gog-publish-aside = failed to move { $path } aside
core-gog-publish-staged = failed to move { $path } out of staging
core-gog-publish-check = failed to check { $path }
core-gog-publish-sync-open = failed to open { $path } to sync it
core-gog-publish-no-replace = { $path }'s filesystem can't rename a file without replacing another, which wineo needs to install Galaxy builds safely
core-gog-publish-kept-changing = { $path } kept changing while it was put in place
core-gog-publish-changed = { $path } changed while publishing
core-gog-publish-no-target = { $path } has no target
core-gog-publish-no-folder = { $path }'s folder is missing while publishing
core-gog-publish-sync-no-folder = { $path }'s folder is missing while syncing
core-gog-publish-missing = { $path } is missing
core-gog-publish-nul = a name has a NUL

## A review of an update and its result.

# The review's first line.
core-gog-update-heading =
    { $work ->
        [update] Update { $name }
        [reinstall] Reinstall { $name }
        [repair] Repair { $name }
        [finish-install] Finish the interrupted install of { $name }
        [finish-reinstall] Finish the interrupted reinstall of { $name }
        [finish-repair] Finish the interrupted repair of { $name }
       *[finish-update] Finish the interrupted update of { $name }
    }
# The result's first line. A full stop goes after it.
core-gog-update-finished =
    { $work ->
        [update] Updated { $name }
        [reinstall] Reinstalled { $name }
        [repair] Repaired { $name }
        [finish-install] Finished the interrupted install of { $name }
        [finish-reinstall] Finished the interrupted reinstall of { $name }
        [finish-repair] Finished the interrupted repair of { $name }
       *[finish-update] Finished the interrupted update of { $name }
    }
# A product nothing better is known about. $product is its number on GOG.
core-gog-product = GOG product { $product }
# The rest go beside a label. $version, $from, and $to are versions.
core-gog-version-change = { $from } -> { $to }
core-gog-version-change-unknown = unknown -> { $to }
core-gog-version-rebuilt = { $version } (rebuilt)
core-gog-review-left = left as it is
core-gog-review-no-owner = none yet, { $name } takes this folder
core-gog-review-no-download = none, uses the packages already downloaded
# $size is a size, like 1.5 GiB.
core-gog-review-unpacked = about { $size } (an estimate)
core-gog-size = { $size }

## Progress lines. $done and $size are sizes, like 1.5 GiB.

core-gog-progress-download = Downloading { $label }: { $done } / { $size }
core-gog-progress-verify = Verifying { $label }
core-gog-progress-unpack = Unpacking { $label }
core-gog-progress-unpack-size = Unpacking { $label }: { $done } / { $size }
# $total is how many files, as digits, and $count only picks the form.
core-gog-progress-publish =
    { $count ->
        [one] Publishing { $total } file
       *[other] Publishing { $total } files
    }
# $files of the $total files are done.
core-gog-progress-published =
    { $count ->
        [one] Published { $files } of { $total } file
       *[other] Published { $files } of { $total } files
    }
core-gog-progress-setup-window = Opening { $label }'s setup window
core-gog-progress-installer = Running { $label }'s installer
