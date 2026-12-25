# GOG's Galaxy builds: installing, updating, and repairing a game file by file.
# $title is a game's title, $name its environment's name, $label a product's
# name (the game's title, or a DLC as NAME (ID)), $build a build's ID or GOG's
# name for it, like 1.0.4, $branch a branch's name, and $path a whole path or
# one inside the game folder. All are shown as they are. Commands starting with
# wineo, and flags like --latest, are typed as they stand.

## Why a game can't be installed, updated, or repaired.

core-gog-galaxy-not-windows = Galaxy builds are only for Windows games.
core-gog-galaxy-no-build = GOG lists no Galaxy build of { $title } that wineo can install.
# $language is a language tag, like fr-FR.
core-gog-galaxy-no-language = { $title }'s build { $build } has no files in { $language } or English.
core-gog-galaxy-installer-pending = { $name }'s install didn't finish. Install it again from its offline installer to finish it.
core-gog-galaxy-product-gone = Build { $build } of { $title } doesn't have { $label }, which is installed.
core-gog-galaxy-product-gone-begun = Build { $build } of { $title } no longer has { $label }, which the install began with.
core-gog-galaxy-build-gone = GOG no longer lists build { $build } of { $title }. Run wineo update { $name } to move to the latest.
core-gog-galaxy-build-unknown = The installed build of { $title } isn't known. Run wineo update { $name } to move to the latest.
core-gog-galaxy-no-branch = GOG lists no branch { $branch } for { $title }.
core-gog-galaxy-no-branch-see = GOG lists no branch { $branch } for { $title }. See: wineo update { $name } --builds
core-gog-galaxy-no-such-build = GOG doesn't list build { $build } of { $title }.
core-gog-galaxy-no-such-build-see = GOG doesn't list build { $build } of { $title }. See: wineo update { $name } --builds
# $builds is a list of build IDs.
core-gog-galaxy-build-ambiguous = { $version } matches builds { $builds }. Pick one with --build ID.
core-gog-galaxy-pin-gone = GOG no longer lists build { $build } of { $title }, which { $name } is pinned to. Run wineo update { $name } --latest to follow its branch again.
core-gog-galaxy-unfinished = { $name } has an unfinished GOG operation, so it can't change its branch or build yet.
core-gog-galaxy-has-config = { $name } already has a config
core-gog-galaxy-operation-other = { $name }'s unfinished GOG operation isn't a Galaxy one
core-gog-galaxy-game-other = { $name }'s GOG game isn't a Galaxy one
core-gog-galaxy-move-other = Moving { $name } to the installer track isn't a Galaxy operation
core-gog-galaxy-create-locks = creating { $name } let go of its locks

## A branch only a password lists.

core-gog-galaxy-password-needed = { $title }'s branch { $branch } is private. Enter its password with: { $command }
core-gog-galaxy-password-refused = GOG lists no branch { $branch } for { $title }, or refused its password.
core-gog-galaxy-password-refused-kept = GOG lists no branch { $branch } for { $title }, or refused its password. Couldn't remove its saved password: { $error }
core-gog-galaxy-password-plain-text = No keyring, so the password for branch { $branch } is stored in plain text in { $path }.
core-gog-galaxy-password-unsaved = Couldn't save the password for branch { $branch } of { $title }: { $error }. It will be asked for again.

## Asking GOG what a build holds. The reason follows most of these.

core-gog-galaxy-build-unread = Couldn't get { $title }'s build { $build }
core-gog-galaxy-lists-unread = Couldn't get { $title }'s file lists
core-gog-galaxy-no-list = GOG lists no file list for build { $build }
core-gog-galaxy-redist-unread = Couldn't get GOG's redistributables
# $id is a redistributable's ID, like MSVC2017, here and below.
core-gog-galaxy-redist-list-unread = Couldn't get the file list of { $id }
core-gog-galaxy-redist-missing = GOG's redistributables don't include { $id }, which { $title } lists, so it's left out.
# $id is in quotes already.
core-gog-galaxy-redist-id = GOG's redistributable { $id } has an unusable id
core-gog-galaxy-redist-unusable = { $id } isn't a usable redistributable
core-gog-galaxy-layout-layers = { $path } can't go inside { $parent }, which the build ships as a file or link.
core-gog-galaxy-layout-link = The build's link { $path } points outside the game folder.

## What an install or update says beside its result.

# $name is a game's title or a DLC's name, and $language a language tag.
core-gog-galaxy-installs-english = { $name } has no Galaxy files in { $language }, so it installs in English.
core-gog-galaxy-not-in-build = { $label } isn't in build { $build } of { $title }.
core-gog-galaxy-owned-unread = Couldn't check which DLC you own, so DLC you bought since isn't installed: { $error }
# $from is the build the operation began with, and $to the one GOG lists now.
core-gog-galaxy-install-retargeted = GOG no longer lists build { $from } of { $title }, so the install finishes with build { $to } instead.
core-gog-galaxy-install-retargeted-unpinned = GOG no longer lists build { $from } of { $title }, so the install finishes with build { $to } instead. The pin to build { $from } is removed.
core-gog-galaxy-update-retargeted = GOG no longer lists build { $from } of { $title }, so the update finishes with build { $to } instead.
core-gog-galaxy-update-retargeted-unpinned = GOG no longer lists build { $from } of { $title }, so the update finishes with build { $to } instead. The pin to build { $from } is removed.
core-gog-galaxy-record-untidied = Couldn't tidy { $title }'s Galaxy record: { $error }
core-gog-galaxy-redist-uncleaned = Couldn't clean up GOG's redistributables: { $error }

## Downloading files and putting them in place.

core-gog-galaxy-download = Couldn't download { $path }
core-gog-galaxy-download-size = Couldn't download { $path }: it isn't the size GOG lists
core-gog-galaxy-download-checksum = Couldn't download { $path }: the file doesn't match GOG's checksum
core-gog-galaxy-download-worker = a download worker failed
core-gog-galaxy-file-create = failed to create a file for { $path }
core-gog-galaxy-file-read-back = failed to read { $path } back
core-gog-galaxy-folder-open = failed to open a folder
# Support files are what a product's setup needs, kept outside the game folder.
core-gog-galaxy-support-no-product = support file { $path } has no product
# $path is in quotes already.
core-gog-galaxy-support-sync = failed to sync support folder { $path }
core-gog-galaxy-support-remove = failed to remove support file { $path }

## The file wineo keeps about an installed Galaxy game, its record, when it
## fails its checks. $why in core-gog-galaxy-record-unreadable is one of the
## others.

core-gog-galaxy-record-unreadable = { $path } can't be read ({ $why }), so no redistributable is removed
core-gog-galaxy-record-version = unsupported Galaxy record version { $version }
core-gog-galaxy-record-step = invalid setup step
core-gog-galaxy-record-file = file { $path } doesn't add up
core-gog-galaxy-record-folder = folder { $path } has no owner
core-gog-galaxy-record-link = link { $path } is incomplete
core-gog-galaxy-record-link-outside = link { $path } points outside the game
core-gog-galaxy-record-redist = redistributable { $id } is invalid
# $path is in quotes already.
core-gog-galaxy-record-path = { $path } isn't a relative path
core-gog-galaxy-record-operation = invalid operation id
core-gog-galaxy-record-store = invalid redistributable version

## Setup: the programs that run in the prefix after the files are in place.
## The next four name a step, in a message below or a list of steps.

core-gog-galaxy-setup-interpreter = script interpreter
core-gog-galaxy-setup-program = setup program
core-gog-galaxy-setup-script-of = GOG's setup script for { $title }
core-gog-galaxy-setup-program-of = { $title }'s setup program

# $label is one of the last two above or a redistributable's ID, and $detail
# one of the two below, core-gog-setup-exit-code, or core-gog-setup-no-exit-code.
core-gog-galaxy-setup-failed = Setting up { $title } stopped: { $label } failed ({ $detail }). Install it again to finish.
core-gog-galaxy-setup-code-not-found = exit code 9009: its program wasn't found
core-gog-galaxy-setup-unresolved = { $error }; stop it with wineo stop { $name }

core-gog-galaxy-setup-program-missing = { $title }'s setup program { $program } isn't among its files, so it doesn't run.
# $step is a redistributable's ID, never a step's name.
core-gog-galaxy-setup-restart = { $step } asked for a restart, which Wine doesn't need.
core-gog-galaxy-setup-space = Setup's own writes in the prefix aren't counted in the space check.
core-gog-galaxy-md5-unknown = { $path }'s MD5 isn't known
# $code, $build, and $version are in quotes already.
core-gog-galaxy-setup-language = GOG's language code { $code } isn't one setup can be given
core-gog-galaxy-setup-build = GOG's build id { $build } isn't one setup can be given
core-gog-galaxy-setup-version = GOG's version name { $version } isn't one setup can be given
core-gog-galaxy-setup-path = { $path } has a character in it that setup can't be given
# $label is a step's name as it stands, not a game's: GOG's setup script for
# something, something's setup program, or a redistributable's ID. If it can't
# take a possessive, say "the arguments of", or put it after a colon.
core-gog-galaxy-setup-arguments = { $label }'s arguments can't go on one command line
# cmd is the name of a Windows program.
core-gog-galaxy-setup-folder = Setup can't run from { $path }: cmd can't be given a path with characters other than plain letters, digits, and punctuation like - _ . /.

## Changing the branch a game follows, or the build it's pinned to.

core-gog-galaxy-review-pin = Pin { $name }
core-gog-galaxy-review-branch = Switch the branch of { $name }
core-gog-galaxy-review-unpin = Unpin { $name }
core-gog-galaxy-pinned-to = Pinned { $name } to build { $build }
core-gog-galaxy-follows-default = { $name } now follows the default branch
core-gog-galaxy-follows-branch = { $name } now follows branch { $branch }
core-gog-galaxy-follows-again = { $name } follows its branch again
core-gog-galaxy-pinned = { $name } is pinned to build { $build }. Run wineo update { $name } --latest to follow its branch again.
# $version is GOG's name for the build $build.
core-gog-galaxy-pinned-version = { $name } is pinned to build { $build } ({ $version }). Run wineo update { $name } --latest to follow its branch again.

## A review's rows, each after a label like Track, Branch, Pin, or Download.

core-gog-galaxy-track-change = installer -> Galaxy
# The desktop app's, which names the installer track as its Track picker does.
core-gog-galaxy-track-change-app = Offline installer -> Galaxy
core-gog-galaxy-branch-change = { $from } -> { $to }
core-gog-galaxy-branch-from-default = default -> { $to }
core-gog-galaxy-branch-to-default = { $from } -> default
core-gog-galaxy-pin = build { $build }
core-gog-galaxy-pin-until-latest = build { $build }, until --latest
core-gog-galaxy-pin-removed = removed
# $from and $to are the same version, on different builds.
core-gog-galaxy-change-build = { $from } -> { $to } (build { $build })
core-gog-galaxy-unavailable = unavailable
core-gog-galaxy-dlc-version = { $label } { $version }
core-gog-galaxy-dlc-unavailable = { $label } unavailable
core-gog-galaxy-support-files =
    { $count ->
        [one] { $files } file
       *[other] { $files } files
    }
core-gog-galaxy-check-all =
    { $count ->
        [one] every file, { $files } file ({ $size })
       *[other] every file, { $files } files ({ $size })
    }
# $steps is a list of setup steps.
core-gog-galaxy-setup-steps = { $steps }
core-gog-galaxy-setup-steps-again = { $steps }, all run again
core-gog-galaxy-download-damaged = only what's missing or damaged
core-gog-galaxy-download-most = up to { $size }, files that already match are kept

## A review's notes, and what comes before a list of files moved aside.

core-gog-galaxy-nothing-deleted = Nothing is deleted: files of the installed build that this one doesn't list stay.
core-gog-galaxy-nothing-deleted-move = Nothing is deleted: files the installer left that this build doesn't list stay.
core-gog-galaxy-saved-mismatched = Saved these files aside, since they didn't match GOG's:
core-gog-galaxy-saved-in-the-way = Moved your files aside where the new version has files:

## Progress. $files of $total files are done, and $done of $size, like 212 MiB.

core-gog-galaxy-progress-check = Checking files: { $files } / { $total } ({ $done } / { $size })
core-gog-galaxy-progress-download = Downloading: { $done } / { $size }
# $number is the step's place among $total steps.
core-gog-galaxy-progress-setup = Running setup { $number } of { $total }: { $step }
