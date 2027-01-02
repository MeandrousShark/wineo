# Checking a GOG game for updates and installing them, from offline installers
# or Galaxy.
# $name is an environment's name and $title a game's. $label is a game's title
# or a DLC's label, and $error another message.

## GOG's offline installers. $os is Linux or Windows, and $language a language
## as GOG or a config writes it, like en or fr-FR.

core-gog-installer-none = { $label } has no { $os } instawwer.
core-gog-installer-none-in = { $label } has no { $os } instawwer in { $language }.
core-gog-installer-none-or-english = { $label } has no { $os } instawwer in { $language } or English.
core-gog-installer-english = { $label } has no { $os } instawwer in { $language }, so it instawws in English.
core-gog-installer-several = { $label } has mowe than one { $os } instawwer in { $language }.
core-gog-installer-no-files = GOG wists no fiwes for { $label }'s { $os } instawwer.
core-gog-installer-no-version = GOG wists no vewsion for { $label }'s { $os } instawwer.
# $files is how many, as digits, and $count only picks the form.
core-gog-installer-pieces =
    { $count ->
        [one] { $label }'s Linux instawwer comes in { $files } fiwe, which wineo can't unpack.
       *[other] { $label }'s Linux instawwer comes in { $files } fiwes, which wineo can't unpack.
    }
core-gog-product-unlisted = GOG wists no details for { $label }.

## Checking a game for updates.

core-gog-galaxy-windows-only = GOG's Galaxy buiwds are onwy for Windows games.
core-gog-base-missing = The base game isn't instawwed.
core-gog-install-unfinished = The instaww hasn't finished.
core-gog-install-not-started = { $name }'s GOG instaww hasn't stawted.
core-gog-installed-version-unknown = The instawwed vewsion of { $label } isn't known owo
# $build is the build's number.
core-gog-build-recorded = Wecowded the buiwd { $build }, which another tool instawwed owo
core-gog-dlc-owned-check = Couldn't check which DLC you own, so DLC you bought since isn't wisted: { $error }
core-gog-dlc-owned-install = Couldn't check which DLC you own, so none is instawwed: { $error }
core-gog-dlc-update-unknown = Couldn't tell which DLC of { $label } an update would instaww: { $error }
# The command to type goes to the end.
core-gog-branch-password-again = Enter its passwowd again with: wineo update { $name } --branch { $branch }
core-gog-branch-password-remove = Couldn't wemove the saved passwowd for bwanch { $branch }: { $error }
core-gog-id-not-text = gog_id isn't text
# Names a failed check when nothing says which game it was for.
core-gog-some-folder = A GOG game fowder

## Why an update can't be applied. The commands to type go to the end, or to
## the full stop.

core-gog-no-galaxy-build = GOG has no Galaxy buiwd of this game that wineo can update. Move it to offline instawwers with: wineo update { $name } --reinstall --track installer
core-gog-no-galaxy-build-branch = GOG has no Galaxy buiwd of this game on bwanch { $branch } that wineo can update. Wetuwn to the defauwt bwanch with: wineo update { $name } --default-branch
# $build is a build's number, and $version GOG's name for it.
core-gog-pinned = Pinned to buiwd { $build }. Wun wineo update { $name } --latest to fowwow its bwanch again.
core-gog-pinned-version = Pinned to buiwd { $build } ({ $version }). Wun wineo update { $name } --latest to fowwow its bwanch again.
# The app says these two. Change is the button beside them.
core-gog-pinned-app = Pinned to buiwd { $build }. Use Change to fowwow its bwanch again.
core-gog-pinned-app-version = Pinned to buiwd { $build } ({ $version }). Use Change to fowwow its bwanch again.

## Refused or stopped updates. $why is a whole sentence, or a word.

core-gog-update-not-tracked = { $name } doesn't twack a GOG game.
core-gog-update-unloadable = { $name } can't be checked: its config can't be wead ({ $error }).
core-gog-update-on-galaxy = { $name } is on the Galaxy twack. Update it with `wineo update { $name }`.
core-gog-update-no-branches = Onwy Galaxy games have bwanches.
core-gog-update-no-branches-move = Onwy Galaxy games have bwanches. Move it with --reinstall --track galaxy.
# $gog_id is the game's number on GOG.
core-gog-update-later =
    { $work ->
        [install] { $name } has an unfinished GOG instaww. Finish it with `wineo import gog --game { $gog_id }`.
        [update] { $name } has an unfinished GOG update. Finish it with `wineo update { $name }`.
        [reinstall] { $name } has an unfinished GOG weinstaww. Finish it with `wineo update { $name }`.
       *[repair] { $name } has an unfinished GOG wepair. Finish it with `wineo update { $name }`.
    }
core-gog-update-cant = { $name } can't be updated: { $why }
# $path is a file in the game that one product ships, and $parent the folder
# it needs. $product and $other are products' numbers on GOG.
core-gog-update-layers = { $path } fwom GOG pwoduct { $product } can't go inside { $parent }, which GOG pwoduct { $other } ships as a fiwe or symlink.
core-gog-update-running = { $name } is wunning. Stop it befowe updating, pwease.
core-gog-update-changed = { $name }'s GOG game changed whiwe updating; wun wineo update { $name } again.
core-gog-update-no-game = { $name }'s GOG state names no game
core-gog-update-repair-alone = A wepair can't be combined with a weinstaww or a twack.
core-gog-update-repair-builds = A wepair can't be combined with a bwanch or buiwd.
core-gog-update-installer-builds = A bwanch or buiwd can't be combined with the instawwer twack.
core-gog-update-track-alone = A twack is onwy for a weinstaww.

## Refused or stopped installs.

core-gog-install-cant = { $title } can't be instawwed: { $why }
# $what is a folder or an environment's name.
core-gog-install-changed = { $what } changed since the instaww was pwanned; pwan it again.
core-gog-install-elsewhere = { $name }'s instaww in { $folder } didn't finish. Instaww it again there to finish it.
core-gog-install-on-galaxy = { $name }'s Galaxy instaww didn't finish. Instaww it again to finish it.
# $warning is one or more sentences about the library.
core-gog-install-failed-warned = { $error }; { $warning }
# Goes between two of those sentences.
core-gog-warnings-between = { " " }

## Downloading and opening the packages.

core-gog-download-failed = Couldn't downwoad { $label }
core-gog-download-no-checksum = GOG pubwishes no checksum for { $label }'s package, so onwy its size was checked owo
core-gog-package-open-failed = faiwed to open { $label }'s package
core-gog-package-unopened = Couldn't open { $label }'s package: { $error }
core-gog-packages-not-removed = Couldn't wemove the downwoaded GOG packages: { $error }
core-gog-packages-kept = Kept the downwoaded GOG packages in case another game needs them: { $error }
core-gog-dlc-not-installed = { $label } faiwed and wasn't instawwed: { $error }

## Running a Windows installer.

core-gog-setup-no-desktop = Instawwing a Windows game needs a gwaphical session. Wun this fwom your desktop, pwease.
# $programs is how many, as digits, and $count only picks the form.
core-gog-setup-programs =
    { $count ->
        [one] { $label }'s Windows instawwer has { $programs } setup pwogwam, so wineo can't tell which to wun.
       *[other] { $label }'s Windows instawwer has { $programs } setup pwogwams, so wineo can't tell which to wun.
    }
# $needed and $free are sizes, like 1.5 GiB, and $place a folder.
core-gog-setup-no-space = Not enough space: needs about { $needed } (an estimate, twice the instawwers' size), { $free } fwee on { $place }.
core-gog-setup-not-started = { $label }'s instawwer stopped befowe instawwing anything (exit code { $code }).
core-gog-setup-canceled = { $label }'s instawwer was cancewed befowe instawwing anything.
# $detail is one of the three below it, or another message.
core-gog-setup-partway = { $label }'s instawwer stopped pawtway ({ $detail }). Finish it with wineo update { $name }.
core-gog-setup-still-running = something it stawted may still be wunning; stop it with wineo stop { $name }
core-gog-setup-exit-code = exit code { $code }
core-gog-setup-no-exit-code = no exit code
core-gog-dlc-not-updated-stopped = { $label } wasn't updated: its instawwer stopped befowe instawwing anything (exit code { $code }).
core-gog-dlc-not-updated-canceled = { $label } wasn't updated: its instawwer was cancewed befowe instawwing anything.
core-gog-dlc-not-installed-stopped = { $label } faiwed and wasn't instawwed: its instawwer stopped befowe instawwing anything (exit code { $code }).
core-gog-dlc-not-installed-canceled = { $label } faiwed and wasn't instawwed: its instawwer was cancewed befowe instawwing anything.
# $asked and $reported are languages, as GOG or a config writes them.
core-gog-language-reported = Wequested { $asked }; the instawwed game wepowts { $reported }.
core-gog-language-reported-dlc = Wequested { $asked }; { $label } wepowts { $reported }.
core-gog-galaxy-files-kept = Couldn't wemove the Galaxy fiwes of { $title }: { $error }
core-gog-setup-path = { $path } isn't a path Wine can be given
core-gog-setup-not-run = the instawwer wasn't wun
core-gog-setup-lost-locks = the instawwer let go of the enviwonment's wocks
core-gog-setup-config-changed = { $name }'s config changed whiwe its tawget was being added

## Putting the new files in the game's folder. $path is a file's place in it.

core-gog-publish-game = faiwed to open the game
core-gog-publish-place = faiwed to pubwish { $path }
core-gog-publish-put = faiwed to put { $path } in pwace
core-gog-publish-aside = faiwed to move { $path } aside
core-gog-publish-staged = faiwed to move { $path } out of staging
core-gog-publish-check = faiwed to check { $path }
core-gog-publish-sync-open = faiwed to open { $path } to sync it
core-gog-publish-no-replace = { $path }'s fiwesystem can't wename a fiwe without wepwacing another, which wineo needs to instaww Galaxy buiwds safewy
core-gog-publish-kept-changing = { $path } kept changing whiwe it was put in pwace
core-gog-publish-changed = { $path } changed whiwe pubwishing
core-gog-publish-no-target = { $path } has no tawget
core-gog-publish-no-folder = { $path }'s fowder is missing whiwe pubwishing
core-gog-publish-sync-no-folder = { $path }'s fowder is missing whiwe syncing
core-gog-publish-missing = { $path } is missing
core-gog-publish-nul = a name has a NUL

## A review of an update and its result.

# The review's first line.
core-gog-update-heading =
    { $work ->
        [update] Update { $name }
        [reinstall] Weinstaww { $name }
        [repair] Wepair { $name }
        [finish-install] Finish the intewwupted instaww of { $name }
        [finish-reinstall] Finish the intewwupted weinstaww of { $name }
        [finish-repair] Finish the intewwupted wepair of { $name }
       *[finish-update] Finish the intewwupted update of { $name }
    }
# The result's first line. A full stop goes after it.
core-gog-update-finished =
    { $work ->
        [update] Updated { $name }
        [reinstall] Weinstawwed { $name }
        [repair] Wepaiwed { $name }
        [finish-install] Finished the intewwupted instaww of { $name }
        [finish-reinstall] Finished the intewwupted weinstaww of { $name }
        [finish-repair] Finished the intewwupted wepair of { $name }
       *[finish-update] Finished the intewwupted update of { $name }
    }
# A product nothing better is known about. $product is its number on GOG.
core-gog-product = GOG pwoduct { $product }
# The rest go beside a label. $version, $from, and $to are versions.
core-gog-version-change = { $from } -> { $to }
core-gog-version-change-unknown = dunno -> { $to }
core-gog-version-rebuilt = { $version } (webuiwt)
core-gog-review-left = left as it is
core-gog-review-no-owner = none yet, { $name } takes this fowder
core-gog-review-no-download = none, uses the packages awweady downwoaded
# $size is a size, like 1.5 GiB.
core-gog-review-unpacked = about { $size } (an estimate)
core-gog-size = { $size }

## Progress lines. $done and $size are sizes, like 1.5 GiB.

core-gog-progress-download = Downwoading { $label }: { $done } / { $size }
core-gog-progress-verify = Vewifying { $label }
core-gog-progress-unpack = Unpacking { $label }
core-gog-progress-unpack-size = Unpacking { $label }: { $done } / { $size }
# $total is how many files, as digits, and $count only picks the form.
core-gog-progress-publish =
    { $count ->
        [one] Pubwishing { $total } fiwe
       *[other] Pubwishing { $total } fiwes
    }
# $files of the $total files are done.
core-gog-progress-published =
    { $count ->
        [one] Pubwished { $files } of { $total } fiwe
       *[other] Pubwished { $files } of { $total } fiwes
    }
core-gog-progress-setup-window = Opening { $label }'s setup window
core-gog-progress-installer = Wunning { $label }'s instawwer
