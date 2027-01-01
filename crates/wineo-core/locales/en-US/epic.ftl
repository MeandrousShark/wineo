# Epic games, which wineo installs and starts through Legendary, a program of
# its own. $name is an environment's name, $app is Epic's id for a game,
# $title a game's title, and $folder and $path are paths. Commands, and
# [epic] legendary, a setting, are typed as they are.

core-epic-host-only = Epic games live in the host library. Run this without --portable.
core-epic-canceled = Canceled.
# A game no environment owns, where a name goes.
core-epic-game = Epic game { $app }
core-epic-python = Epic needs Python 3.10 or newer to run Legendary.
core-epic-cover-none = Epic has no cover for { $app }

## The setting that names a Legendary to use. $path is what it's set to, and
## $reason says why that can't be used: one of the messages after it, or an
## error.

core-epic-setting-unusable = [epic] legendary is set to { $path }, which can't be used: { $reason }.
core-epic-setting-empty = it is empty
core-epic-setting-missing = there is nothing there
core-epic-setting-not-file = it isn't a file
core-epic-setting-not-executable = it isn't executable
# $floor is the oldest version wineo runs.
core-epic-setting-too-old = [epic] legendary is set to { $path }, which is Legendary { $version }. wineo needs { $floor } or newer.
# $path is where the legendary command on PATH is.
core-epic-legendary-older = The legendary on PATH ({ $path }) is { $version }, older than { $floor }.

## wineo's own copy of Legendary, which it downloads. $version is
## Legendary's.

core-epic-legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Download it?
core-epic-legendary-unsupported = wineo can't download Legendary for this machine. Install Legendary yourself and set [epic] legendary.
core-epic-legendary-mismatch =
    Couldn't get Legendary { $version }: the download doesn't match what this wineo expects.
    Install Legendary yourself and set [epic] legendary, or update wineo.
core-epic-legendary-gone =
    Couldn't get Legendary { $version }: the download is no longer there.
    Install Legendary yourself and set [epic] legendary, or update wineo.
# $size is how many bytes there should be, and $received how many came.
core-epic-legendary-short =
    { $count ->
        [one] Couldn't get Legendary { $version }: the download ended after { $received } of { $size } byte.
       *[other] Couldn't get Legendary { $version }: the download ended after { $received } of { $size } bytes.
    }
# $reason is one of the messages after this one, or an error.
core-epic-legendary-failed = Couldn't get Legendary { $version }: { $reason }
core-epic-legendary-in-the-way = { $path } is in the way and isn't a regular file
# $status is a number, like 404.
core-epic-legendary-status = the server answered { $status }
core-epic-legendary-read = the download failed: { $error }
core-epic-legendary-create-in = failed to create a file in { $path }

## A command of Legendary's that didn't work. $command is what it was asked
## to do, like list or status.

# $detail is one of the messages after this one.
core-epic-command-failed = `legendary { $command }` failed: { $detail }
core-epic-command-not-started = couldn't start it: { $error }
core-epic-command-not-waited = couldn't wait for it: { $error }
core-epic-command-exit-code = exit code { $code }
core-epic-command-signal = killed by signal { $signal }
# $ended is how it ended: one of the two messages above. $line is the last
# line it printed.
core-epic-command-said = { $ended }: { $line }
# $most is a size, like 64 MiB.
core-epic-command-long = it printed more than { $most }
core-epic-command-timed-out =
    { $count ->
        [one] `legendary { $command }` didn't finish in { $seconds } second.
       *[other] `legendary { $command }` didn't finish in { $seconds } seconds.
    }

## Legendary printed something wineo can't read. $field is a name in what it
## printed.

# $problem is one of the messages after this one.
core-epic-command-output = Couldn't read what `legendary { $command }` printed: { $problem }.
core-epic-output-not-json = it isn't JSON
core-epic-output-not-list = it isn't a list
core-epic-output-not-launch = it isn't the launch answer wineo expects
core-epic-output-no-version = it didn't print a version
core-epic-output-no-account = `account` is empty
core-epic-output-field =
    { $kind ->
        [list] `{ $field }` is missing or isn't a list
        [object] `{ $field }` is missing or isn't an object
       *[text] `{ $field }` is missing or isn't text
    }
# $at is where it is, like [0] (Anemone).
core-epic-output-field-at =
    { $kind ->
        [list] { $at }: `{ $field }` is missing or isn't a list
        [object] { $at }: `{ $field }` is missing or isn't an object
       *[text] { $at }: `{ $field }` is missing or isn't text
    }

## The Epic login, and the games it owns.

core-epic-logged-out = Not logged in to Epic. Log in with wineo import epic --login.
core-epic-login-rejected = Epic didn't accept that login. Log in again and paste the new code.
# $detail is what Legendary said, in English.
core-epic-login-rejected-why = Epic didn't accept that login ({ $detail }). Log in again and paste the new code.
core-epic-login-not-a-code = That isn't an Epic login code. Paste the code, or the whole page Epic showed.
core-epic-logout-failed = Couldn't log out of Epic: Legendary still has { $account } logged in.
core-epic-owned-failed = Couldn't get owned Epic games: { $error }
core-epic-owned-unsaved = Couldn't save owned Epic games: { $error }
core-epic-owned-old = Couldn't refresh owned Epic games: { $error }

## An install, update, or repair that didn't finish, or that is running. The
## commands to type go to the end of the sentence, or to the comma.

core-epic-mid-install = { $name }'s Epic install didn't finish. Finish it with wineo import epic --game { $app }.
core-epic-mid-update = { $name }'s game folder is mid-update. Finish it with wineo update { $name }.
core-epic-mid-repair = { $name }'s game folder is mid-repair. Finish it with wineo update { $name } --repair.
core-epic-mid-unknown = { $name }'s game folder has Epic work that didn't finish. Repair it with wineo update { $name } --repair.
core-epic-ownerless-mid-install = Epic game { $app }'s install in { $folder } didn't finish. Finish it with wineo import epic --game { $app }.
core-epic-ownerless-mid-update = Epic game { $app }'s folder { $folder } is mid-update. Finish it from the environment that owns it.
core-epic-ownerless-mid-repair = Epic game { $app }'s folder { $folder } is mid-repair. Finish it from the environment that owns it.
core-epic-remove-mid-install = { $name }'s Epic install didn't finish. Finish it with wineo import epic --game { $app }, or remove it anyway with --force.
core-epic-remove-mid-update = { $name } is mid-update. Finish it with wineo update { $name }, or remove it anyway with --force.
core-epic-remove-mid-repair = { $name } is mid-repair. Finish it with wineo update { $name } --repair, or remove it anyway with --force.
# $name is an environment's name, or core-epic-game.
core-epic-busy =
    { $work ->
        [install] { $name }'s Epic game is being installed.
        [repair] { $name }'s Epic game is being repaired.
       *[update] { $name }'s Epic game is being updated.
    }
# $name is an environment's name, or core-epic-game.
core-epic-in-use-unknown = Something else is using { $name }'s game folder. Try again once it's done.
core-epic-taken = { $name }'s Epic game { $app } belongs to { $other } now.
core-epic-folders-changed = { $name }'s Epic game folders changed while locking; retry

## wineo's record of a game it installed, a file at $path, and Legendary's own
## record of what it installed.

core-epic-record-missing = { $name }'s Epic record is missing. Repair it with wineo update { $name } --repair.
# $name is an environment's name, or core-epic-game.
core-epic-record-unreadable = { $name }'s Epic record can't be checked: { $error }.
core-epic-record-invalid = { $path } isn't a valid Epic game record ({ $error })
core-epic-record-newer = Epic game record version { $version } is from a newer wineo
core-epic-folder-not-canonical = Epic game folder { $folder } isn't a canonical path
# $app is the game the record names, and $expected the one it should.
core-epic-record-names-other = { $path } names { $app }, not { $expected }
# The key is the record's file name.
core-epic-record-names-key = { $path } names { $app }, which isn't its key
core-epic-record-gone = { $path } disappeared
core-epic-record-wrong-lock = record for { $app } written under the wrong lock
core-epic-record-shared-lock = Epic game record changed under a shared lock
core-epic-installed-unreadable = { $path } doesn't parse

## Installing a game.

core-epic-install-not-owned = { $app } isn't one of your Epic games. See wineo import epic --list.
# $why is one of the three messages after this one.
core-epic-install-unavailable = { $title } can't be installed: { $why }.
core-epic-unavailable-third-party = another launcher manages it
core-epic-unavailable-no-windows = Epic has no Windows build of it
core-epic-unavailable-linking = it needs an account at another launcher
core-epic-install-downloaded = Epic game { $app } is already downloaded in { $folder }, and no environment owns it. Restore its environment with wineo restore, or forget it with wineo import epic --forget { $app }.
core-epic-install-elsewhere = { $title }'s install didn't finish, so --game finishes it in { $folder }. Leave out --dir.
core-epic-install-not-empty = { $folder } already exists and isn't empty.
# $other is Epic's id for another game.
core-epic-install-overlap = { $folder } overlaps Epic game { $other }'s folder { $other_folder }.
core-epic-install-already = { $app } is installed already
core-epic-install-running = Another install of { $title } is running. Try again once it's done.
# $what says what $name is: an Epic id, a folder, or an environment's name.
core-epic-install-changed =
    { $what ->
        [record] Epic game { $name }'s record changed since the install was planned; plan it again.
        [prefix] { $name }'s prefix changed since the install was planned; plan it again.
        [environment] environment { $name } changed since the install was planned; plan it again.
       *[folder] { $name } changed since the install was planned; plan it again.
    }
core-epic-install-config-changed = { $name }'s config changed while its target was being added
core-epic-folder-no-name = { $folder } has no name
core-epic-folder-not-utf8 = Legendary can't be given { $folder }, which isn't UTF-8

## Shown with an install or update that goes on.

core-epic-warn-anti-cheat = { $title } uses Easy Anti-Cheat, which may keep it from running under Wine or Proton.
core-epic-warn-ownership-token = { $title } checks an Epic ownership token, which usually means Denuvo.
# $what is the installer's file or name, or a list of ids.
core-epic-warn-prerequisite = { $title } ships a prerequisite installer that wineo doesn't run: { $what }.
core-epic-warn-online = { $title } isn't marked to run offline, so it starts only while Epic answers.
core-epic-install-no-program = Legendary names no program inside { $folder } to start, so { $name } has none yet. Pick one with: wineo setup { $name }
core-epic-update-no-program = Legendary names no program inside { $folder } to start, so { $name }'s main target wasn't changed.
# $title is a DLC's.
core-epic-dlc-not-installed = Couldn't install { $title }: { $error } The game installed without it.
# $title is a DLC's. A new one is installed as the game is updated.
core-epic-dlc-failed =
    { $work ->
        [repair] Couldn't repair { $title }: { $error } The game was repaired without it.
        [install] Couldn't install { $title }: { $error } The game was updated without it.
       *[update] Couldn't update { $title }: { $error } The game was updated without it.
    }

## Legendary said its work went well, and it didn't. $label is the title of a
## game or a DLC.

# $detail is one of the messages after this one, or an error.
core-epic-check-failed =
    { $work ->
        [install] Legendary didn't install { $label }: { $detail }.
        [repair] Legendary didn't repair { $label }: { $detail }.
       *[update] Legendary didn't update { $label }: { $detail }.
    }
# $line is what Legendary said, in English.
core-epic-check-logged = it logged an error ({ $line })
core-epic-check-interrupted = it was interrupted
core-epic-check-not-recorded = it isn't in Legendary's records afterwards
core-epic-check-elsewhere = Legendary's records put it somewhere other than { $folder }
core-epic-check-stopped-early = it stopped before fetching what its check found
core-epic-check-same-version = Legendary's records still show version { $version }
core-epic-check-unknown-version = Legendary's records still show version unknown

## Updating or repairing a game.

core-epic-update-not-epic = { $name } doesn't track an Epic game.
core-epic-update-unloadable = { $name } names an Epic game, but its config can't be read.
core-epic-update-not-owned = Epic doesn't list { $app } among your games, so { $name } can't be updated. See wineo import epic --list.
core-epic-update-no-windows = Epic has no Windows build of { $title } now, so { $name } can't be updated.
core-epic-update-not-in-legendary = Legendary has no record of { $name }'s Epic game { $app } either, so its record can't be rebuilt.
# $why is core-epic-update-overlaps, or an error.
core-epic-update-bad-folder = Legendary records { $name }'s Epic game in { $folder }, which isn't a folder wineo can use: { $why }.
# $other is Epic's id for another game.
core-epic-update-overlaps = it overlaps Epic game { $other }'s folder { $folder }
core-epic-update-needs-check = Legendary wants to check { $name }'s game files before it updates them. Repair it first with wineo update { $name } --repair.
# $what says what $name is: an Epic id, a folder, or an environment's name.
core-epic-update-changed =
    { $what ->
        [record] Epic game { $name }'s record changed since this was planned; run it again.
        [prefix] { $name }'s prefix changed since this was planned; run it again.
        [environment] environment { $name } changed since this was planned; run it again.
       *[folder] { $name } changed since this was planned; run it again.
    }
core-epic-update-unlisted = Epic doesn't list { $app } among your games now.
core-epic-update-no-build = Epic has no Windows build of { $title } now.
core-epic-update-no-version = wineo has no record of which version of { $title } is installed.

## Removing wineo's record of a game no environment owns.

core-epic-forget-no-record = wineo has no record of Epic game { $app }.
core-epic-forget-owned = Epic game { $app } belongs to { $name }, so it can't be forgotten.
core-epic-forget-trashed = Epic game { $app } belongs to { $name } in the trash, so it can't be forgotten. Restore it with wineo restore, or remove it for good with wineo prune.
core-epic-forget-needs-legendary = Forgetting Epic game { $app } needs Legendary, to drop its own record of it.
core-epic-forget-still-recorded = Legendary still has { $app } in its records after forgetting it

## Starting a game when Epic can't be asked.

core-epic-offline-no-answer = Epic didn't answer, so { $name } starts offline. Online features may not work.
core-epic-offline-logged-out = Not logged in to Epic, so { $name } starts offline. Online features may not work.
core-epic-offline-no-legendary = Legendary isn't installed, so { $name } starts offline. Online features may not work.
core-epic-offline-no-python = Legendary needs Python 3.10 or newer, so { $name } starts offline. Online features may not work.
core-epic-offline-unusable = Legendary can't be used, so { $name } starts offline. Online features may not work.
core-epic-needs-answer = { $name } isn't marked to run offline, and Epic didn't answer: { $error }
core-epic-needs-login = { $name } isn't marked to run offline, so it needs an Epic login. Log in with wineo import epic --login.
core-epic-needs-legendary = { $name } isn't marked to run offline, so it needs Legendary to start. Get it with wineo import epic --login.
core-epic-needs-python = { $name } isn't marked to run offline, and Epic needs Python 3.10 or newer to run Legendary.
core-epic-needs-usable = { $name } isn't marked to run offline, and Legendary can't be used: { $error }
core-epic-launch-offline-failed = Epic didn't answer, and { $name } couldn't start offline
core-epic-launch-folder = Legendary puts { $name }'s game in { $found }, not { $folder }. Repair it with wineo update { $name } --repair.
core-epic-launch-outside = Legendary names a program outside { $name }'s game folder.

## Artwork from Epic.

core-epic-art-other-game = { $name } doesn't run Epic game { $app }.
core-epic-art-failed =
    { $kind ->
        [icon] Couldn't fetch Epic icon artwork: { $error }
        [grid] Couldn't fetch Epic grid artwork: { $error }
        [hero] Couldn't fetch Epic hero artwork: { $error }
       *[logo] Couldn't fetch Epic logo artwork: { $error }
    }
