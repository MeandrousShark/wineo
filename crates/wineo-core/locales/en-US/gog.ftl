# GOG itself: the account, its games, and what Heroic says about them.

## A request to GOG that failed. $reason is one of the core-gog-reason
## messages below.

core-gog-request-failed =
    { $request ->
        [setup] GOG client setup failed: { $reason }
        [token] GOG token request failed: { $reason }
        [owned] GOG owned games request failed: { $reason }
        [owned-ids] GOG owned products request failed: { $reason }
        [product] GOG product request failed: { $reason }
        [link] GOG download link request failed: { $reason }
        [builds] GOG build list request failed: { $reason }
        [playtime] GOG playtime request failed: { $reason }
        [game-art] GOG artwork request failed: { $reason }
        [profile] GOG profile request failed: { $reason }
        [download] GOG file download failed: { $reason }
        [checksum] GOG checksum request failed: { $reason }
        [cache] GOG download cache failed: { $reason }
        [repository] GOG build manifest request failed: { $reason }
        [depot-manifest] GOG depot manifest request failed: { $reason }
        [dependencies] GOG redistributables request failed: { $reason }
        [secure-link] GOG secure link request failed: { $reason }
       *[chunk] GOG chunk download failed: { $reason }
    }

core-gog-reason-connect = can't reach GOG
core-gog-reason-timeout = GOG didn't answer in time
core-gog-reason-request = the request didn't go through
core-gog-reason-invalid-grant = GOG no longer accepts this login
core-gog-reason-unauthorized = GOG rejected the login
core-gog-reason-rate-limited = GOG is limiting requests
# $status is an HTTP status, like 404.
core-gog-reason-status = GOG answered with status { $status }
core-gog-reason-body = GOG's answer couldn't be read
core-gog-reason-too-large = GOG's answer is too large
core-gog-reason-json = GOG's answer isn't valid JSON
core-gog-reason-malformed = GOG's answer isn't shaped as expected
core-gog-reason-untrusted-link = the download link doesn't point at GOG
core-gog-reason-canceled = the download was canceled
# $error is the system's own words.
core-gog-reason-disk = a cached file couldn't be read or written: { $error }
core-gog-reason-wrong-size = the file doesn't match its expected size
core-gog-reason-unknown-size = GOG's download server didn't say how large the file is
core-gog-reason-wrong-checksum = the file doesn't match GOG's checksum
core-gog-reason-wrong-range = GOG's download server sent the wrong part of the file

## What was pasted after logging in isn't a login.

core-gog-paste-empty = Nothing was pasted.
core-gog-paste-not-a-login = That isn't the address GOG's login ended on, or a login code.
core-gog-paste-no-code = That address has no login code. Log in again and paste the address you land on.

## Heroic, another launcher. $origin is which kind of it: native, flatpak, or
## folder, one whose folder was picked by hand. $folder is a path.

# Which Heroic a game is moved from. $others is a list of the two messages
# below it.
core-gog-heroic-note =
    { $origin ->
        [native] native ({ $folder }), also listed by { $others }
        [flatpak] Flatpak ({ $folder }), also listed by { $others }
       *[folder] Heroic ({ $folder }), also listed by { $others }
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

core-gog-account-logged-out = Log in to GOG again: wineo import gog --login.
core-gog-account-code-rejected = GOG didn't accept that login. Log in again and paste the new address.
core-gog-account-unreadable = The saved GOG login can't be read. Log in again: wineo import gog --login.
core-gog-account-changed = The GOG login changed while it was being renewed. Try again.
core-gog-account-switched = Another GOG account logged in while this was running. Try again.

## The list of games an account owns, and GOG's details of one game. $error is
## why GOG didn't answer, or why the answer couldn't be saved.

core-gog-owned-failed = Couldn't get owned GOG games: { $error }
core-gog-owned-old = Couldn't refresh owned GOG games: { $error }
core-gog-owned-unsaved = Couldn't save owned GOG games: { $error }
core-gog-product-failed = Couldn't get GOG product details: { $error }
core-gog-product-old = Couldn't refresh GOG product details: { $error }
core-gog-product-unsaved = Couldn't save GOG product details: { $error }

# A DLC. $name is what GOG calls it, and $id its number on GOG.
core-gog-dlc-named = { $name } ({ $id })
# A DLC with no name. $id is its number on GOG.
core-gog-dlc-unnamed = DLC ({ $id })

## Playtime and artwork added to a game. $name is an environment's name, $title
## the game's, and $gog_id its number on GOG.

core-gog-extras-other-game = { $name } doesn't run GOG game { $gog_id }.
# A part that was skipped since the work was canceled.
core-gog-extras-canceled =
    { $what ->
        [playtime] Skipped GOG playtime: canceled.
        [artwork] Skipped GOG artwork: canceled.
        [icon] Skipped icon artwork: canceled.
        [grid] Skipped grid artwork: canceled.
        [hero] Skipped hero artwork: canceled.
       *[logo] Skipped logo artwork: canceled.
    }

core-gog-playtime-hours =
    { $count ->
        [one] Imported { $hours } h of GOG playtime.
       *[other] Imported { $hours } h of GOG playtime.
    }
core-gog-playtime-minutes =
    { $count ->
        [one] Imported { $minutes } min of GOG playtime.
       *[other] Imported { $minutes } min of GOG playtime.
    }
core-gog-playtime-not-logged-in = Skipped GOG playtime: not logged in to GOG.
core-gog-playtime-none = GOG has no playtime for { $title }.
core-gog-playtime-failed = Couldn't import GOG playtime: { $error }
core-gog-playtime-out-of-range = Couldn't import GOG playtime: the total is out of range.
core-gog-playtime-library = Skipped GOG playtime: library.toml can't be read, so { $name } couldn't be checked.
core-gog-playtime-changed = Skipped GOG playtime: { $name } changed while it was being fetched.
core-gog-playtime-unsaved = Couldn't save GOG playtime: { $error }

# $store is where it came from: GOG, Epic, or SteamGridDB. $kinds is a list of
# core-gog-art-kind.
core-gog-art-added = Added { $store } art: { $kinds }.
core-gog-art-kind =
    { $kind ->
        [grid] poster
        [hero] hero
        [logo] logo
       *[icon] icon
    }
core-gog-art-unavailable = Skipped GOG artwork: { $error }.
core-gog-art-skipped =
    { $kind ->
        [icon] Skipped icon artwork: { $error }
        [grid] Skipped grid artwork: { $error }
        [hero] Skipped hero artwork: { $error }
       *[logo] Skipped logo artwork: { $error }
    }
core-gog-art-failed = Couldn't get GOG artwork: { $error }
core-gog-art-kind-failed =
    { $kind ->
        [icon] Couldn't fetch GOG icon artwork: { $error }
        [grid] Couldn't fetch GOG grid artwork: { $error }
        [hero] Couldn't fetch GOG hero artwork: { $error }
       *[logo] Couldn't fetch GOG logo artwork: { $error }
    }

# Why an image wasn't used, after something like "Couldn't fetch GOG icon
# artwork:". $formats is image formats, like PNG, JPEG, or WebP.
core-gog-art-format = it isn't a { $formats } image
core-gog-art-canceled = canceled
core-gog-cover-none = GOG has no cover for game { $gog_id }

## SteamGridDB, a website of artwork, for what a store has none of.

core-gog-steamgriddb-search = Couldn't search SteamGridDB: { $error }
core-gog-steamgriddb-no-game = SteamGridDB has no game titled { $title }.
core-gog-steamgriddb-unsaved = Couldn't save the SteamGridDB game: { $error }
core-gog-steamgriddb-skipped = Skipped SteamGridDB artwork: { $error }
core-gog-steamgriddb-none =
    { $kind ->
        [icon] SteamGridDB has no icon artwork for { $title }.
        [grid] SteamGridDB has no grid artwork for { $title }.
        [hero] SteamGridDB has no hero artwork for { $title }.
       *[logo] SteamGridDB has no logo artwork for { $title }.
    }
core-gog-steamgriddb-failed =
    { $kind ->
        [icon] Couldn't fetch icon artwork from SteamGridDB: { $error }
        [grid] Couldn't fetch grid artwork from SteamGridDB: { $error }
        [hero] Couldn't fetch hero artwork from SteamGridDB: { $error }
       *[logo] Couldn't fetch logo artwork from SteamGridDB: { $error }
    }

## Said about any GOG game.

core-gog-canceled = Canceled.
core-gog-host-only = GOG games live in the host library. Run this without --portable.
# A game nothing better is known about. $gog_id is its number on GOG.
core-gog-game = GOG game { $gog_id }

## Moving a game from Heroic. $folder is the game's, $info a file in it that
## says how the game starts, and $gog_id, $found, $expected, and $other are
## games' numbers on GOG.

core-gog-migrate-running = { $name } is running. Stop it before migrating.
core-gog-migrate-no-folder = Heroic's game folder { $folder } doesn't exist.
core-gog-migrate-no-info = { $folder } has no { $file }.
core-gog-migrate-id-mismatch = { $folder } holds GOG game { $found }, not { $expected }.
core-gog-migrate-id-none = { $folder } holds GOG game none, not { $expected }.
core-gog-migrate-no-task = { $info } names no game to launch.
# $detail is one of the core-gog-migrate-task messages.
core-gog-migrate-bad-task = { $info } has a play task wineo can't use: { $detail }.
core-gog-migrate-task-no-path = it has no path
core-gog-migrate-task-program = { $path } isn't a program in the game
core-gog-migrate-task-outside = { $folder } is outside the game
# $error is one of the messages in heroic-args.ftl.
core-gog-migrate-task-arguments = its arguments can't be read ({ $error })
# $names is a list of environments.
core-gog-migrate-ambiguous = GOG game { $gog_id } matches more than one environment: { $names }.
core-gog-migrate-other-game = { $name } runs GOG game { $other }, not { $gog_id }.
core-gog-migrate-unreadable = { $name } records GOG game { $gog_id }, but its config can't be read ({ $error }).
core-gog-migrate-state-other = { $folder } holds the state of GOG game { $other }, not { $gog_id }.
core-gog-migrate-state-none = { $folder } holds the state of GOG game none, not { $gog_id }.
core-gog-migrate-needs-runner = A Windows game needs a runner.
core-gog-migrate-prefix-copied = A migrated game keeps Heroic's prefix where it is.
core-gog-migrate-changed =
    { $what ->
        [heroic] Heroic's files changed while migrating; run it again.
        [folder] The game folder changed while migrating; run it again.
       *[environment] The environment changed while migrating; run it again.
    }
core-gog-migrate-changed-named = { $name } changed while migrating; run it again.
core-gog-migrate-runner-new-only = only a new Windows environment needs a runner
core-gog-migrate-id-invalid = { $id } isn't a GOG game id
core-gog-migrate-json = { $path } isn't valid JSON

## The rows of that move's review, each beside a label.

# $environment is a name, or a question mark for none yet.
core-gog-review-environment =
    { $kind ->
        [existing] { $environment } (existing)
        [windows] { $environment } (new Windows environment)
       *[native] { $environment } (new native environment)
    }
# How the game's updates are found: by GOG's offline installers or its Galaxy
# builds.
core-gog-track =
    { $track ->
        [installer] installer
       *[galaxy] galaxy
    }
core-gog-version-unknown = unknown
core-gog-version-build = build { $build }
core-gog-review-prefix = { $path } (Heroic's, kept where it is)
core-gog-review-state = kept from before
core-gog-review-state-interrupted = kept from before, with an interrupted update
