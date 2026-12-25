# GOG's Galaxy builds: installing, updating, and repairing a game file by file.
# $title is a game's title, $name its environment's name, $label a product's
# name (the game's title, or a DLC as NAME (ID)), $build a build's ID or GOG's
# name for it, like 1.0.4, $branch a branch's name, and $path a whole path or
# one inside the game folder. All are shown as they are. Commands starting with
# wineo, and flags like --latest, are typed as they stand.

## Why a game can't be installed, updated, or repaired.

core-gog-galaxy-not-windows = Galaxy buiwds are onwy for Windows games >w<
core-gog-galaxy-no-build = Oh noes, GOG wists no Galaxy buiwd of { $title } that wineo can instaww.
# $language is a language tag, like fr-FR.
core-gog-galaxy-no-language = { $title }'s buiwd { $build } has no fiwes in { $language } or English.
core-gog-galaxy-installer-pending = { $name }'s instaww didn't finish. Instaww it again fwom its offline instawwer to finish it, pwease.
core-gog-galaxy-product-gone = Buiwd { $build } of { $title } doesn't have { $label }, which is instawwed.
core-gog-galaxy-product-gone-begun = Buiwd { $build } of { $title } no longer has { $label }, which the instaww began with.
core-gog-galaxy-build-gone = GOG no longer wists buiwd { $build } of { $title }. Wun wineo update { $name } to move to the watest.
core-gog-galaxy-build-unknown = The instawwed buiwd of { $title } isn't known. Wun wineo update { $name } to move to the watest.
core-gog-galaxy-no-branch = GOG wists no bwanch { $branch } for { $title }.
core-gog-galaxy-no-branch-see = GOG wists no bwanch { $branch } for { $title }. See: wineo update { $name } --builds
core-gog-galaxy-no-such-build = GOG doesn't wist buiwd { $build } of { $title }.
core-gog-galaxy-no-such-build-see = GOG doesn't wist buiwd { $build } of { $title }. See: wineo update { $name } --builds
# $builds is a list of build IDs.
core-gog-galaxy-build-ambiguous = { $version } matches buiwds { $builds }. Pick one with --build ID, pwease.
core-gog-galaxy-pin-gone = GOG no longer wists buiwd { $build } of { $title }, which { $name } is pinned to. Wun wineo update { $name } --latest to fowwow its bwanch again ;w;
core-gog-galaxy-unfinished = { $name } has an unfinished GOG opewation, so it can't change its bwanch or buiwd yet ;w;
core-gog-galaxy-has-config = { $name } awweady has a config
core-gog-galaxy-operation-other = { $name }'s unfinished GOG opewation isn't a Galaxy one
core-gog-galaxy-game-other = { $name }'s GOG game isn't a Galaxy one, sowwy
core-gog-galaxy-move-other = Moving { $name } to the instawwer twack isn't a Galaxy opewation
core-gog-galaxy-create-locks = cweating { $name } let go of its wocks

## A branch only a password lists.

core-gog-galaxy-password-needed = { $title }'s bwanch { $branch } is pwivate. Enter its passwowd with: { $command }
core-gog-galaxy-password-refused = GOG wists no bwanch { $branch } for { $title }, or wefused its passwowd.
core-gog-galaxy-password-refused-kept = GOG wists no bwanch { $branch } for { $title }, or wefused its passwowd. Couldn't wemove its saved passwowd: { $error }
core-gog-galaxy-password-plain-text = No keywing, so the passwowd for bwanch { $branch } is stowed in pwain text in { $path }.
core-gog-galaxy-password-unsaved = Couldn't keep the passwowd safe for bwanch { $branch } of { $title }: { $error }. It will be asked for again.

## Asking GOG what a build holds. The reason follows most of these.

core-gog-galaxy-build-unread = Oh noes, couldn't get { $title }'s buiwd { $build }
core-gog-galaxy-lists-unread = Couldn't get { $title }'s fiwe wists
core-gog-galaxy-no-list = GOG wists no fiwe wist for buiwd { $build } >w<
core-gog-galaxy-redist-unread = Couldn't get GOG's wedistwibutabwes
# $id is a redistributable's ID, like MSVC2017, here and below.
core-gog-galaxy-redist-list-unread = Couldn't get the fiwe wist of { $id }
core-gog-galaxy-redist-missing = GOG's wedistwibutabwes don't incwude { $id }, which { $title } wists, so it's left out ;w;
# $id is in quotes already.
core-gog-galaxy-redist-id = GOG's wedistwibutabwe { $id } has an unusabwe id
core-gog-galaxy-redist-unusable = { $id } isn't a usabwe wedistwibutabwe
core-gog-galaxy-layout-layers = { $path } can't go inside { $parent }, which the buiwd ships as a fiwe or link.
core-gog-galaxy-layout-link = The buiwd's link { $path } points outside the game fowder >w<

## What an install or update says beside its result.

# $name is a game's title or a DLC's name, and $language a language tag.
core-gog-galaxy-installs-english = { $name } has no Galaxy fiwes in { $language }, so it instawws in English owo
core-gog-galaxy-not-in-build = { $label } isn't in buiwd { $build } of { $title }.
core-gog-galaxy-owned-unread = Couldn't peek which DLC you own, so DLC you bought since isn't instawwed: { $error }
# $from is the build the operation began with, and $to the one GOG lists now.
core-gog-galaxy-install-retargeted = GOG no longer wists buiwd { $from } of { $title }, so the instaww finishes with buiwd { $to } instead.
core-gog-galaxy-install-retargeted-unpinned = GOG no longer wists buiwd { $from } of { $title }, so the instaww finishes with buiwd { $to } instead. The pin to buiwd { $from } is wemoved.
core-gog-galaxy-update-retargeted = GOG no longer wists buiwd { $from } of { $title }, so the update finishes with buiwd { $to } instead.
core-gog-galaxy-update-retargeted-unpinned = GOG no longer wists buiwd { $from } of { $title }, so the update finishes with buiwd { $to } instead. The pin to buiwd { $from } is wemoved.
core-gog-galaxy-record-untidied = Couldn't tidy { $title }'s Galaxy wecowd: { $error }
core-gog-galaxy-redist-uncleaned = Couldn't cwean up GOG's wedistwibutabwes: { $error }

## Downloading files and putting them in place.

core-gog-galaxy-download = Couldn't downwoad { $path }
core-gog-galaxy-download-size = Couldn't downwoad { $path }: it isn't the size GOG wists ;w;
core-gog-galaxy-download-checksum = Oh noes, couldn't downwoad { $path }: the fiwe doesn't match GOG's checksum
core-gog-galaxy-download-worker = a downwoad wowker faiwed
core-gog-galaxy-file-create = faiwed to cweate a fiwe for { $path }
core-gog-galaxy-file-read-back = faiwed to wead { $path } back
core-gog-galaxy-folder-open = faiwed to open a fowder
# Support files are what a product's setup needs, kept outside the game folder.
core-gog-galaxy-support-no-product = suppowt fiwe { $path } has no pwoduct
# $path is in quotes already.
core-gog-galaxy-support-sync = faiwed to sync suppowt fowder { $path }
core-gog-galaxy-support-remove = faiwed to wemove suppowt fiwe { $path }

## The file wineo keeps about an installed Galaxy game, its record, when it
## fails its checks. $why in core-gog-galaxy-record-unreadable is one of the
## others.

core-gog-galaxy-record-unreadable = { $path } can't be wead ({ $why }), so no wedistwibutabwe is wemoved
core-gog-galaxy-record-version = unsuppowted Galaxy wecowd vewsion { $version }
core-gog-galaxy-record-step = invawid setup step
core-gog-galaxy-record-file = fiwe { $path } doesn't add up
core-gog-galaxy-record-folder = fowder { $path } has no owner
core-gog-galaxy-record-link = link { $path } is incompwete
core-gog-galaxy-record-link-outside = link { $path } points outside the game
core-gog-galaxy-record-redist = wedistwibutabwe { $id } is invawid
# $path is in quotes already.
core-gog-galaxy-record-path = { $path } isn't a wewative path
core-gog-galaxy-record-operation = invawid opewation id
core-gog-galaxy-record-store = invawid wedistwibutabwe vewsion

## Setup: the programs that run in the prefix after the files are in place.
## The next four name a step, in a message below or a list of steps.

core-gog-galaxy-setup-interpreter = scwipt intewpweter
core-gog-galaxy-setup-program = setup pwogwam
core-gog-galaxy-setup-script-of = GOG's setup scwipt for { $title }
core-gog-galaxy-setup-program-of = { $title }'s setup pwogwam

# $label is one of the last two above or a redistributable's ID, and $detail
# one of the two below, core-gog-setup-exit-code, or core-gog-setup-no-exit-code.
core-gog-galaxy-setup-failed = Setting up { $title } stopped: { $label } faiwed ({ $detail }). Instaww it again to finish ;w;
core-gog-galaxy-setup-code-not-found = exit code 9009: its pwogwam wasn't found
core-gog-galaxy-setup-unresolved = { $error }; stop it with wineo stop { $name }

core-gog-galaxy-setup-program-missing = Oh noes, { $title }'s setup pwogwam { $program } isn't among its fiwes, so it doesn't wun.
# $step is a redistributable's ID, never a step's name.
core-gog-galaxy-setup-restart = { $step } asked for a westawt, which Wine doesn't need :3
core-gog-galaxy-setup-space = Setup's own wites in the pwefix aren't counted in the space peek owo
core-gog-galaxy-md5-unknown = { $path }'s MD5 isn't known
# $code, $build, and $version are in quotes already.
core-gog-galaxy-setup-language = GOG's wanguage code { $code } isn't one setup can be given
core-gog-galaxy-setup-build = GOG's buiwd id { $build } isn't one setup can be given
core-gog-galaxy-setup-version = GOG's vewsion name { $version } isn't one setup can be given
core-gog-galaxy-setup-path = { $path } has a chawacter in it that setup can't be given
# $label is a step's name as it stands, not a game's: GOG's setup script for
# something, something's setup program, or a redistributable's ID. If it can't
# take a possessive, say "the arguments of", or put it after a colon.
core-gog-galaxy-setup-arguments = { $label }'s awguments can't go on one command line
# cmd is the name of a Windows program.
core-gog-galaxy-setup-folder = Setup can't wun fwom { $path }: cmd can't be given a path with chawacters other than pwain wetters, digits, and punctuation wike - _ . /.

## Changing the branch a game follows, or the build it's pinned to.

core-gog-galaxy-review-pin = Pin { $name }
core-gog-galaxy-review-branch = Switch the bwanch of { $name }
core-gog-galaxy-review-unpin = Unpin { $name }
core-gog-galaxy-pinned-to = Pinned { $name } to buiwd { $build }
core-gog-galaxy-follows-default = { $name } now fowwows the defauwt bwanch ^w^
core-gog-galaxy-follows-branch = { $name } now fowwows bwanch { $branch }
core-gog-galaxy-follows-again = { $name } fowwows its bwanch again :3
core-gog-galaxy-pinned = { $name } is pinned to buiwd { $build }. Wun wineo update { $name } --latest to fowwow its bwanch again.
# $version is GOG's name for the build $build.
core-gog-galaxy-pinned-version = { $name } is pinned to buiwd { $build } ({ $version }). Wun wineo update { $name } --latest to fowwow its bwanch again.

## A review's rows, each after a label like Track, Branch, Pin, or Download.

core-gog-galaxy-track-change = instawwer -> Galaxy
# The desktop app's, which names the installer track as its Track picker does.
core-gog-galaxy-track-change-app = Offline instawwer -> Galaxy
core-gog-galaxy-branch-change = { $from } -> { $to }
core-gog-galaxy-branch-from-default = defauwt -> { $to }
core-gog-galaxy-branch-to-default = { $from } -> defauwt
core-gog-galaxy-pin = buiwd { $build }
core-gog-galaxy-pin-until-latest = buiwd { $build }, until --latest
core-gog-galaxy-pin-removed = wemoved
# $from and $to are the same version, on different builds.
core-gog-galaxy-change-build = { $from } -> { $to } (buiwd { $build })
core-gog-galaxy-unavailable = unavaiwabwe
core-gog-galaxy-dlc-version = { $label } { $version }
core-gog-galaxy-dlc-unavailable = { $label } unavaiwabwe
core-gog-galaxy-support-files =
    { $count ->
        [one] { $files } fiwe
       *[other] { $files } fiwes
    }
core-gog-galaxy-check-all =
    { $count ->
        [one] evewy fiwe, { $files } fiwe ({ $size })
       *[other] evewy fiwe, { $files } fiwes ({ $size })
    }
# $steps is a list of setup steps.
core-gog-galaxy-setup-steps = { $steps }
core-gog-galaxy-setup-steps-again = { $steps }, all wun again
core-gog-galaxy-download-damaged = onwy what's missing or damaged
core-gog-galaxy-download-most = up to { $size }, fiwes that awweady match are kept

## A review's notes, and what comes before a list of files moved aside.

core-gog-galaxy-nothing-deleted = Nothing is deweted: fiwes of the instawwed buiwd that this one doesn't wist stay.
core-gog-galaxy-nothing-deleted-move = Nothing is deweted: fiwes the instawwer left that this buiwd doesn't wist stay.
core-gog-galaxy-saved-mismatched = Kept these fiwes aside, since they didn't match GOG's:
core-gog-galaxy-saved-in-the-way = Moved your fiwes aside where the new vewsion has fiwes:

## Progress. $files of $total files are done, and $done of $size, like 212 MiB.

core-gog-galaxy-progress-check = Peeking fiwes: { $files } / { $total } ({ $done } / { $size })
core-gog-galaxy-progress-download = Downwoading: { $done } / { $size }
# $number is the step's place among $total steps.
core-gog-galaxy-progress-setup = Wunning setup { $number } of { $total }: { $step }
