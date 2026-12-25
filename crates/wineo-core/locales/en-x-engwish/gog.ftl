# GOG itself: the account, its games, and what Heroic says about them.

## A request to GOG that failed. $reason is one of the core-gog-reason
## messages below.

core-gog-request-failed =
    { $request ->
        [setup] GOG cwient setup faiwed: { $reason }
        [token] GOG token wequest faiwed: { $reason }
        [owned] GOG owned games wequest faiwed: { $reason }
        [owned-ids] GOG owned pwoducts wequest faiwed: { $reason }
        [product] GOG pwoduct wequest faiwed: { $reason }
        [link] GOG downwoad link wequest faiwed: { $reason }
        [builds] GOG buiwd wist wequest faiwed: { $reason }
        [playtime] GOG pwaytime wequest faiwed: { $reason }
        [game-art] GOG awtwowk wequest faiwed: { $reason }
        [profile] GOG pwofiwe wequest faiwed: { $reason }
        [download] GOG fiwe downwoad faiwed: { $reason }
        [checksum] GOG checksum wequest faiwed: { $reason }
        [cache] GOG downwoad cache faiwed: { $reason }
        [repository] GOG buiwd manifest wequest faiwed: { $reason }
        [depot-manifest] GOG depot manifest wequest faiwed: { $reason }
        [dependencies] GOG wedistwibutabwes wequest faiwed: { $reason }
        [secure-link] GOG secuwe link wequest faiwed: { $reason }
       *[chunk] GOG chunk downwoad faiwed: { $reason }
    }

core-gog-reason-connect = can't weach GOG
core-gog-reason-timeout = GOG didn't answer in time
core-gog-reason-request = the wequest didn't go thwough
core-gog-reason-invalid-grant = GOG no longer accepts this login
core-gog-reason-unauthorized = GOG wejected the login
core-gog-reason-rate-limited = GOG is wimiting wequests
# $status is an HTTP status, like 404.
core-gog-reason-status = GOG answewed with status { $status }
core-gog-reason-body = the answer fwom GOG couldn't be wead
core-gog-reason-too-large = the answer fwom GOG is too wawge
core-gog-reason-json = the answer fwom GOG isn't vawid JSON
core-gog-reason-malformed = the answer fwom GOG isn't shaped as expected
core-gog-reason-untrusted-link = the downwoad link doesn't point at GOG
core-gog-reason-canceled = the downwoad was cancewed
# $error is the system's own words.
core-gog-reason-disk = a cached fiwe couldn't be wead or witten: { $error }
core-gog-reason-wrong-size = the fiwe doesn't match its expected size
core-gog-reason-unknown-size = the downwoad sewver fwom GOG didn't say how wawge the fiwe is
core-gog-reason-wrong-checksum = the fiwe doesn't match the checksum fwom GOG
core-gog-reason-wrong-range = the downwoad sewver fwom GOG sent the wong pawt of the fiwe

## What was pasted after logging in isn't a login.

core-gog-paste-empty = Nothing was pasted >w<
core-gog-paste-not-a-login = That isn't the addwess the GOG login ended on, or a login code.
core-gog-paste-no-code = That addwess has no login code. Log in again and paste the addwess you land on.

## Heroic, another launcher. $origin is which kind of it: native, flatpak, or
## folder, one whose folder was picked by hand. $folder is a path.

# Which Heroic a game is moved from. $others is a list of the two messages
# below it.
core-gog-heroic-note =
    { $origin ->
        [native] native ({ $folder }), awso wisted by { $others }
        [flatpak] Flatpak ({ $folder }), awso wisted by { $others }
       *[folder] Heroic ({ $folder }), awso wisted by { $others }
    }
core-gog-heroic-other =
    { $origin ->
        [native] native Heroic
        [flatpak] Flatpak Heroic
       *[folder] Heroic
    }
core-gog-heroic-other-at =
    { $origin ->
        [native] native Heroic ({ $folder })
        [flatpak] Flatpak Heroic ({ $folder })
       *[folder] Heroic ({ $folder })
    }

# The folders a game is listed at, for a sentence of a front end's. $places is a
# list of core-gog-heroic-place.
core-gog-heroic-places = { $places }
core-gog-heroic-place =
    { $origin ->
        [native] { $folder } (native Heroic)
        [flatpak] { $folder } (Flatpak Heroic)
       *[folder] { $folder } (Heroic)
    }

## The GOG login. Everything after a colon is a command to type.

core-gog-account-logged-out = Log in to GOG again, pwease: wineo import gog --login.
core-gog-account-code-rejected = GOG didn't accept that login. Log in again and paste the new addwess.
core-gog-account-unreadable = The saved GOG login can't be wead. Log in again: wineo import gog --login.
core-gog-account-changed = The GOG login changed whiwe it was being wenewed. Twy again.
core-gog-account-switched = Another GOG account logged in whiwe this was wunning. Twy again.

## The list of games an account owns, and GOG's details of one game. $error is
## why GOG didn't answer, or why the answer couldn't be saved.

core-gog-owned-failed = Oh noes, couldn't get owned GOG games: { $error }
core-gog-owned-old = Couldn't wefwesh owned GOG games: { $error }
core-gog-owned-unsaved = Couldn't keep owned GOG games safe: { $error }
core-gog-product-failed = Couldn't get GOG pwoduct details: { $error }
core-gog-product-old = Couldn't wefwesh GOG pwoduct details: { $error }
core-gog-product-unsaved = Couldn't keep GOG pwoduct details safe: { $error }

# A DLC. $name is what GOG calls it, and $id its number on GOG.
core-gog-dlc-named = { $name } ({ $id })
# A DLC with no name. $id is its number on GOG.
core-gog-dlc-unnamed = DLC ({ $id })

## Playtime and artwork added to a game. $name is an environment's name, $title
## the game's, and $gog_id its number on GOG.

core-gog-extras-other-game = { $name } doesn't wun GOG game { $gog_id } >w<
# A part that was skipped since the work was canceled.
core-gog-extras-canceled =
    { $what ->
        [playtime] Skipped GOG pwaytime: cancewed.
        [artwork] Skipped GOG awtwowk: cancewed.
        [icon] Skipped icon awtwowk: cancewed.
        [grid] Skipped gwid awtwowk: cancewed.
        [hero] Skipped hewo awtwowk: cancewed.
       *[logo] Skipped wogo awtwowk: cancewed.
    }

core-gog-playtime-hours =
    { $count ->
        [one] Impowted { $hours } h of GOG pwaytime.
       *[other] Impowted { $hours } h of GOG pwaytime.
    }
core-gog-playtime-minutes =
    { $count ->
        [one] Impowted { $minutes } min of GOG pwaytime.
       *[other] Impowted { $minutes } min of GOG pwaytime.
    }
core-gog-playtime-not-logged-in = Skipped GOG pwaytime: not logged in to GOG.
core-gog-playtime-none = GOG has no pwaytime for { $title } owo
core-gog-playtime-failed = Couldn't impowt GOG pwaytime: { $error }
core-gog-playtime-out-of-range = Couldn't impowt GOG pwaytime: the total is out of range.
core-gog-playtime-library = Skipped GOG pwaytime: library.toml can't be wead, so { $name } couldn't be checked.
core-gog-playtime-changed = Skipped GOG pwaytime: { $name } changed whiwe it was being fetched.
core-gog-playtime-unsaved = Couldn't keep GOG pwaytime safe: { $error }

# $store is where it came from: GOG, Epic, or SteamGridDB. $kinds is a list of
# core-gog-art-kind.
core-gog-art-added = Added { $store } awt: { $kinds } :3
core-gog-art-kind =
    { $kind ->
        [grid] poster
        [hero] hewo
        [logo] wogo
       *[icon] icon
    }
core-gog-art-unavailable = Skipped GOG awtwowk: { $error }.
core-gog-art-skipped =
    { $kind ->
        [icon] Skipped icon awtwowk: { $error }
        [grid] Skipped gwid awtwowk: { $error }
        [hero] Skipped hewo awtwowk: { $error }
       *[logo] Skipped wogo awtwowk: { $error }
    }
core-gog-art-failed = Couldn't get GOG awtwowk: { $error }
core-gog-art-kind-failed =
    { $kind ->
        [icon] Couldn't fetch GOG icon awtwowk: { $error }
        [grid] Couldn't fetch GOG gwid awtwowk: { $error }
        [hero] Couldn't fetch GOG hewo awtwowk: { $error }
       *[logo] Couldn't fetch GOG wogo awtwowk: { $error }
    }

# Why an image wasn't used, after something like "Couldn't fetch GOG icon
# artwork:". $formats is image formats, like PNG, JPEG, or WebP.
core-gog-art-format = it isn't a { $formats } image
core-gog-art-canceled = cancewed
core-gog-cover-none = GOG has no cover for game { $gog_id } owo

## SteamGridDB, a website of artwork, for what a store has none of.

core-gog-steamgriddb-search = Couldn't seawch SteamGridDB: { $error }
core-gog-steamgriddb-no-game = SteamGridDB has no game titled { $title }.
core-gog-steamgriddb-unsaved = Couldn't keep the SteamGridDB game safe: { $error }
core-gog-steamgriddb-skipped = Skipped SteamGridDB awtwowk: { $error }
core-gog-steamgriddb-none =
    { $kind ->
        [icon] SteamGridDB has no icon awtwowk for { $title }.
        [grid] SteamGridDB has no gwid awtwowk for { $title }.
        [hero] SteamGridDB has no hewo awtwowk for { $title }.
       *[logo] SteamGridDB has no wogo awtwowk for { $title }.
    }
core-gog-steamgriddb-failed =
    { $kind ->
        [icon] Couldn't fetch icon awtwowk fwom SteamGridDB: { $error }
        [grid] Couldn't fetch gwid awtwowk fwom SteamGridDB: { $error }
        [hero] Couldn't fetch hewo awtwowk fwom SteamGridDB: { $error }
       *[logo] Couldn't fetch wogo awtwowk fwom SteamGridDB: { $error }
    }

## Said about any GOG game.

core-gog-canceled = Cancewed.
core-gog-host-only = GOG games live in the host wibwawy. Wun this without --portable.
# A game nothing better is known about. $gog_id is its number on GOG.
core-gog-game = GOG game { $gog_id }

## Moving a game from Heroic. $folder is the game's, $info a file in it that
## says how the game starts, and $gog_id, $found, $expected, and $other are
## games' numbers on GOG.

core-gog-migrate-running = { $name } is wunning. Stop it befowe migwating, pwease.
core-gog-migrate-no-folder = Oh noes, the Heroic game fowder { $folder } doesn't exist.
core-gog-migrate-no-info = { $folder } has no { $file }.
core-gog-migrate-id-mismatch = { $folder } howds GOG game { $found }, not { $expected }.
core-gog-migrate-id-none = { $folder } howds GOG game none, not { $expected }.
core-gog-migrate-no-task = { $info } names no game to waunch owo
# $detail is one of the core-gog-migrate-task messages.
core-gog-migrate-bad-task = { $info } has a pway task wineo can't use: { $detail }.
core-gog-migrate-task-no-path = it has no path
core-gog-migrate-task-program = { $path } isn't a pwogwam in the game
core-gog-migrate-task-outside = { $folder } is outside the game
# $error is one of the messages in heroic-args.ftl.
core-gog-migrate-task-arguments = its awguments can't be wead ({ $error })
# $names is a list of environments.
core-gog-migrate-ambiguous = GOG game { $gog_id } matches mowe than one enviwonment: { $names }.
core-gog-migrate-other-game = { $name } wuns GOG game { $other }, not { $gog_id }.
core-gog-migrate-unreadable = { $name } wecowds GOG game { $gog_id }, but its config can't be wead ({ $error }).
core-gog-migrate-state-other = { $folder } howds the state of GOG game { $other }, not { $gog_id }.
core-gog-migrate-state-none = { $folder } howds the state of GOG game none, not { $gog_id }.
core-gog-migrate-needs-runner = A Windows game needs a wunner.
core-gog-migrate-prefix-copied = A migwated game keeps the pwefix fwom Heroic where it is ^w^
core-gog-migrate-changed =
    { $what ->
        [heroic] The fiwes fwom Heroic changed whiwe migwating; wun it again.
        [folder] The game fowder changed whiwe migwating; wun it again.
       *[environment] The enviwonment changed whiwe migwating; wun it again.
    }
core-gog-migrate-changed-named = { $name } changed whiwe migwating; wun it again.
core-gog-migrate-runner-new-only = onwy a new Windows enviwonment needs a wunner
core-gog-migrate-id-invalid = { $id } isn't a GOG game id
core-gog-migrate-json = { $path } isn't vawid JSON

## The rows of that move's review, each beside a label.

# $environment is a name, or a question mark for none yet.
core-gog-review-environment =
    { $kind ->
        [existing] { $environment } (existing)
        [windows] { $environment } (new Windows enviwonment)
       *[native] { $environment } (new native enviwonment)
    }
# How the game's updates are found: by GOG's offline installers or its Galaxy
# builds.
core-gog-track =
    { $track ->
        [installer] instawwer
       *[galaxy] galaxy
    }
core-gog-version-unknown = dunno
core-gog-version-build = buiwd { $build }
core-gog-review-prefix = { $path } (fwom Heroic, kept where it is)
core-gog-review-state = kept fwom befowe
core-gog-review-state-interrupted = kept fwom befowe, with an intewwupted update
