# Epic games, which wineo installs and starts through Legendary, a program of
# its own. $name is an environment's name, $app is Epic's id for a game,
# $title a game's title, and $folder and $path are paths. Commands, and
# [epic] legendary, a setting, are typed as they are.

core-epic-host-only = Epic games live in the host wibwawy. Wun this without --portable, pwease.
core-epic-canceled = Cancewed.
# A game no environment owns, where a name goes.
core-epic-game = Epic game { $app }
core-epic-python = Epic needs Python 3.10 or newer to wun Legendary.
core-epic-cover-none = Oh noes, Epic has no cover for { $app }

## The setting that names a Legendary to use. $path is what it's set to, and
## $reason says why that can't be used: one of the messages after it, or an
## error.

core-epic-setting-unusable = [epic] legendary is set to { $path }, which can't be used: { $reason }.
core-epic-setting-empty = it is empty
core-epic-setting-missing = there is nothing there
core-epic-setting-not-file = it isn't a fiwe
core-epic-setting-not-executable = it isn't executabwe
# $floor is the oldest version wineo runs.
core-epic-setting-too-old = [epic] legendary is set to { $path }, which is Legendary { $version }. wineo needs { $floor } or newer.
# $path is where the legendary command on PATH is.
core-epic-legendary-older = The legendary on PATH ({ $path }) is { $version }, owder than { $floor }.

## wineo's own copy of Legendary, which it downloads. $version is
## Legendary's.

core-epic-legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, fwom its GitHub weweases). Downwoad it?
core-epic-legendary-unsupported = wineo can't downwoad Legendary for this machine. Instaww Legendary youwsewf and set [epic] legendary, pwease.
core-epic-legendary-mismatch =
    Couldn't get Legendary { $version }: the downwoad doesn't match what this wineo expects.
    Instaww Legendary youwsewf and set [epic] legendary, or update wineo.
core-epic-legendary-gone =
    Couldn't get Legendary { $version }: the downwoad is no longer there.
    Instaww Legendary youwsewf and set [epic] legendary, or update wineo.
# $size is how many bytes there should be, and $received how many came.
core-epic-legendary-short =
    { $count ->
        [one] Couldn't get Legendary { $version }: the downwoad ended after { $received } of { $size } bytes.
       *[other] Couldn't get Legendary { $version }: the downwoad ended after { $received } of { $size } bytes.
    }
# $reason is one of the messages after this one, or an error.
core-epic-legendary-failed = Couldn't get Legendary { $version }: { $reason }
core-epic-legendary-in-the-way = { $path } is in the way and isn't a weguwar fiwe
# $status is a number, like 404.
core-epic-legendary-status = the sewver answewed { $status }
core-epic-legendary-read = the downwoad faiwed: { $error }
core-epic-legendary-create-in = faiwed to cweate a fiwe in { $path }

## A command of Legendary's that didn't work. $command is what it was asked
## to do, like list or status.

# $detail is one of the messages after this one.
core-epic-command-failed = `legendary { $command }` faiwed: { $detail }
core-epic-command-not-started = couldn't stawt it: { $error }
core-epic-command-not-waited = couldn't wait for it: { $error }
core-epic-command-exit-code = exit code { $code }
core-epic-command-signal = kiwwed by signal { $signal }
# $ended is how it ended: one of the two messages above. $line is the last
# line it printed.
core-epic-command-said = { $ended }: { $line }
core-epic-command-long = it pwinted mowe than { $size } MiB
core-epic-command-timed-out =
    { $count ->
        [one] Oh noes, `legendary { $command }` didn't finish in { $seconds } seconds.
       *[other] Oh noes, `legendary { $command }` didn't finish in { $seconds } seconds.
    }

## Legendary printed something wineo can't read. $field is a name in what it
## printed.

# $problem is one of the messages after this one.
core-epic-command-output = Couldn't wead what `legendary { $command }` pwinted: { $problem }.
core-epic-output-not-json = it isn't JSON
core-epic-output-not-list = it isn't a wist
core-epic-output-not-launch = it isn't the waunch answer wineo expects
core-epic-output-no-version = it didn't pwint a vewsion
core-epic-output-no-account = `account` is empty
core-epic-output-field =
    { $kind ->
        [list] `{ $field }` is missing or isn't a wist
        [object] `{ $field }` is missing or isn't an object
       *[text] `{ $field }` is missing or isn't text
    }
# $at is where it is, like [0] (Anemone).
core-epic-output-field-at =
    { $kind ->
        [list] { $at }: `{ $field }` is missing or isn't a wist
        [object] { $at }: `{ $field }` is missing or isn't an object
       *[text] { $at }: `{ $field }` is missing or isn't text
    }

## The Epic login, and the games it owns.

core-epic-logged-out = Oh noes, not logged in to Epic. Log in with wineo import epic --login.
core-epic-login-rejected = Epic didn't accept that login. Log in again and paste the new code.
# $detail is what Legendary said, in English.
core-epic-login-rejected-why = Epic didn't accept that login ({ $detail }). Log in again and paste the new code.
core-epic-login-not-a-code = That isn't an Epic login code. Paste the code, or the whole page Epic showed.
core-epic-logout-failed = Couldn't log out of Epic: Legendary still has { $account } logged in.
core-epic-owned-failed = Couldn't get owned Epic games: { $error }
core-epic-owned-unsaved = Couldn't keep owned Epic games safe: { $error }
core-epic-owned-old = Couldn't wefwesh owned Epic games: { $error }

## An install, update, or repair that didn't finish, or that is running. The
## commands to type go to the end of the sentence, or to the comma.

core-epic-mid-install = { $name }'s Epic instaww didn't finish. Finish it with wineo import epic --game { $app }.
core-epic-mid-update = { $name }'s game fowder is mid-update. Finish it with wineo update { $name }.
core-epic-mid-repair = { $name }'s game fowder is mid-wepair. Finish it with wineo update { $name } --repair.
core-epic-mid-unknown = { $name }'s game fowder has Epic wowk that didn't finish. Wepair it with wineo update { $name } --repair.
core-epic-ownerless-mid-install = Epic game { $app }'s instaww in { $folder } didn't finish. Finish it with wineo import epic --game { $app }.
core-epic-ownerless-mid-update = Epic game { $app }'s fowder { $folder } is mid-update. Finish it fwom the enviwonment that owns it.
core-epic-ownerless-mid-repair = Epic game { $app }'s fowder { $folder } is mid-wepair. Finish it fwom the enviwonment that owns it.
core-epic-remove-mid-install = { $name }'s Epic instaww didn't finish. Finish it with wineo import epic --game { $app }, or wemove it anyway with --force.
core-epic-remove-mid-update = { $name } is mid-update. Finish it with wineo update { $name }, or wemove it anyway with --force.
core-epic-remove-mid-repair = { $name } is mid-wepair. Finish it with wineo update { $name } --repair, or wemove it anyway with --force.
# $name is an environment's name, or core-epic-game.
core-epic-busy =
    { $work ->
        [install] { $name }'s Epic game is being instawwed.
        [repair] { $name }'s Epic game is being wepaiwed.
       *[update] { $name }'s Epic game is being updated.
    }
# $name is an environment's name, or core-epic-game.
core-epic-in-use-unknown = Something ewse is using { $name }'s game fowder. Twy again once it's done. :3
core-epic-taken = { $name }'s Epic game { $app } bewongs to { $other } now.
core-epic-folders-changed = { $name }'s Epic game fowders changed whiwe wocking; twy again

## wineo's record of a game it installed, a file at $path, and Legendary's own
## record of what it installed.

core-epic-record-missing = { $name }'s Epic wecowd is missing. Wepair it with wineo update { $name } --repair. ;w;
# $name is an environment's name, or core-epic-game.
core-epic-record-unreadable = { $name }'s Epic wecowd can't be checked: { $error }.
core-epic-record-invalid = { $path } isn't a vawid Epic game wecowd ({ $error })
core-epic-record-newer = Epic game wecowd vewsion { $version } is fwom a newer wineo >w<
core-epic-folder-not-canonical = Epic game fowder { $folder } isn't a canonical path
# $app is the game the record names, and $expected the one it should.
core-epic-record-names-other = { $path } names { $app }, not { $expected }
# The key is the record's file name.
core-epic-record-names-key = { $path } names { $app }, which isn't its key
core-epic-record-gone = { $path } disappeawed
core-epic-record-wrong-lock = wecowd for { $app } witten under the wong wock
core-epic-record-shared-lock = Epic game wecowd changed under a shawed wock
core-epic-installed-unreadable = { $path } doesn't parse

## Installing a game.

core-epic-install-not-owned = { $app } isn't one of your Epic games. See wineo import epic --list, pwease.
# $why is one of the three messages after this one.
core-epic-install-unavailable = { $title } can't be instawwed: { $why }.
core-epic-unavailable-third-party = another wauncher manages it
core-epic-unavailable-no-windows = Epic has no Windows buiwd of it
core-epic-unavailable-linking = it needs an account at another wauncher
core-epic-install-downloaded = Epic game { $app } is awweady downwoaded in { $folder }, and no enviwonment owns it. Bwing back its enviwonment with wineo restore, or fowget it with wineo import epic --forget { $app }.
core-epic-install-elsewhere = { $title }'s instaww didn't finish, so --game finishes it in { $folder }. Leave out --dir.
core-epic-install-not-empty = { $folder } awweady exists and isn't empty.
# $other is Epic's id for another game.
core-epic-install-overlap = { $folder } ovewwaps Epic game { $other }'s fowder { $other_folder }.
core-epic-install-already = { $app } is instawwed awweady :3
core-epic-install-running = Another instaww of { $title } is wunning. Twy again once it's done. ^w^
# $what says what $name is: an Epic id, a folder, or an environment's name.
core-epic-install-changed =
    { $what ->
        [record] Epic game { $name }'s wecowd changed since the instaww was pwanned; pwan it again.
        [prefix] { $name }'s pwefix changed since the instaww was pwanned; pwan it again.
        [environment] enviwonment { $name } changed since the instaww was pwanned; pwan it again.
       *[folder] { $name } changed since the instaww was pwanned; pwan it again.
    }
core-epic-install-config-changed = { $name }'s config changed whiwe its tawget was being added
core-epic-folder-no-name = { $folder } has no name
core-epic-folder-not-utf8 = Legendary can't be given { $folder }, which isn't UTF-8

## Shown with an install or update that goes on.

core-epic-warn-anti-cheat = { $title } uses Easy Anti-Cheat, which may keep it fwom wunning under Wine or Proton owo
core-epic-warn-ownership-token = { $title } checks an Epic ownewship token, which usuawwy means Denuvo.
# $what is the installer's file or name, or a list of ids.
core-epic-warn-prerequisite = { $title } ships a pwewequisite instawwer that wineo doesn't wun: { $what }.
core-epic-warn-online = { $title } isn't mawked to wun offline, so it stawts onwy whiwe Epic answers.
core-epic-install-no-program = Legendary names no pwogwam inside { $folder } to stawt, so { $name } has none yet. Pick one with: wineo setup { $name }
core-epic-update-no-program = Legendary names no pwogwam inside { $folder } to stawt, so { $name }'s main tawget wasn't changed.
# $title is a DLC's.
core-epic-dlc-not-installed = Couldn't instaww { $title }: { $error } The game instawwed without it.
# $title is a DLC's. A new one is installed as the game is updated.
core-epic-dlc-failed =
    { $work ->
        [repair] Couldn't wepair { $title }: { $error } The game was wepaiwed without it.
        [install] Couldn't instaww { $title }: { $error } The game was updated without it.
       *[update] Couldn't update { $title }: { $error } The game was updated without it.
    }

## Legendary said its work went well, and it didn't. $label is the title of a
## game or a DLC.

# $detail is one of the messages after this one, or an error.
core-epic-check-failed =
    { $work ->
        [install] Legendary didn't instaww { $label }: { $detail }.
        [repair] Legendary didn't wepair { $label }: { $detail }.
       *[update] Legendary didn't update { $label }: { $detail }.
    }
# $line is what Legendary said, in English.
core-epic-check-logged = it logged an ewwor ({ $line })
core-epic-check-interrupted = it was intewwupted
core-epic-check-not-recorded = it isn't in the wecowds of Legendary aftewwawds
core-epic-check-elsewhere = the wecowds of Legendary put it somewhewe other than { $folder }
core-epic-check-stopped-early = it stopped befowe fetching what its check found
core-epic-check-same-version = the wecowds of Legendary still show vewsion { $version }
core-epic-check-unknown-version = the wecowds of Legendary still show vewsion dunno

## Updating or repairing a game.

core-epic-update-not-epic = { $name } doesn't twack an Epic game.
core-epic-update-unloadable = { $name } names an Epic game, but its config can't be wead.
core-epic-update-not-owned = Epic doesn't wist { $app } among your games, so { $name } can't be updated. See wineo import epic --list.
core-epic-update-no-windows = Epic has no Windows buiwd of { $title } now, so { $name } can't be updated.
core-epic-update-not-in-legendary = Legendary has no wecowd of { $name }'s Epic game { $app } either, so its wecowd can't be webuiwt.
# $why is core-epic-update-overlaps, or an error.
core-epic-update-bad-folder = Legendary wecowds { $name }'s Epic game in { $folder }, which isn't a fowder wineo can use: { $why }.
# $other is Epic's id for another game.
core-epic-update-overlaps = it ovewwaps Epic game { $other }'s fowder { $folder }
core-epic-update-needs-check = Legendary wants to check { $name }'s game fiwes befowe it updates them. Wepair it fiwst with wineo update { $name } --repair.
# $what says what $name is: an Epic id, a folder, or an environment's name.
core-epic-update-changed =
    { $what ->
        [record] Epic game { $name }'s wecowd changed since this was pwanned; wun it again.
        [prefix] { $name }'s pwefix changed since this was pwanned; wun it again.
        [environment] enviwonment { $name } changed since this was pwanned; wun it again.
       *[folder] { $name } changed since this was pwanned; wun it again.
    }
core-epic-update-unlisted = Epic doesn't wist { $app } among your games now.
core-epic-update-no-build = Epic has no Windows buiwd of { $title } now.
core-epic-update-no-version = wineo has no wecowd of which vewsion of { $title } is instawwed.

## Removing wineo's record of a game no environment owns.

core-epic-forget-no-record = wineo has no wecowd of Epic game { $app }.
core-epic-forget-owned = Epic game { $app } bewongs to { $name }, so it can't be fowgotten.
core-epic-forget-trashed = Epic game { $app } bewongs to { $name } in the twash, so it can't be fowgotten. Bwing it back with wineo restore, or wemove it for good with wineo prune.
core-epic-forget-needs-legendary = Fowgetting Epic game { $app } needs Legendary, to dwop its own wecowd of it.
core-epic-forget-still-recorded = Legendary still has { $app } in its wecowds after fowgetting it

## Starting a game when Epic can't be asked.

core-epic-offline-no-answer = Epic didn't answer, so { $name } stawts offline. Online featuwes may not wowk. ;w;
core-epic-offline-logged-out = Not logged in to Epic, so { $name } stawts offline. Online featuwes may not wowk.
core-epic-offline-no-legendary = Legendary isn't instawwed, so { $name } stawts offline. Online featuwes may not wowk.
core-epic-offline-no-python = Legendary needs Python 3.10 or newer, so { $name } stawts offline. Online featuwes may not wowk.
core-epic-offline-unusable = Legendary can't be used, so { $name } stawts offline. Online featuwes may not wowk.
core-epic-needs-answer = { $name } isn't mawked to wun offline, and Epic didn't answer: { $error }
core-epic-needs-login = { $name } isn't mawked to wun offline, so it needs an Epic login. Log in with wineo import epic --login.
core-epic-needs-legendary = { $name } isn't mawked to wun offline, so it needs Legendary to stawt. Get it with wineo import epic --login, pwease.
core-epic-needs-python = { $name } isn't mawked to wun offline, and Epic needs Python 3.10 or newer to wun Legendary.
core-epic-needs-usable = { $name } isn't mawked to wun offline, and Legendary can't be used: { $error }
core-epic-launch-offline-failed = Oh noes, Epic didn't answer, and { $name } couldn't stawt offline
core-epic-launch-folder = Legendary puts { $name }'s game in { $found }, not { $folder }. Wepair it with wineo update { $name } --repair.
core-epic-launch-outside = Legendary names a pwogwam outside { $name }'s game fowder.

## Artwork from Epic.

core-epic-art-other-game = { $name } doesn't wun Epic game { $app }.
core-epic-art-failed =
    { $kind ->
        [icon] Couldn't fetch Epic icon awtwowk: { $error }
        [grid] Couldn't fetch Epic gwid awtwowk: { $error }
        [hero] Couldn't fetch Epic hewo awtwowk: { $error }
       *[logo] Couldn't fetch Epic wogo awtwowk: { $error }
    }
