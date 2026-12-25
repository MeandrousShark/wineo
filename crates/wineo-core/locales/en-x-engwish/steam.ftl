# Steam's files and its Web API, and importing, installing, and uninstalling
# its games. $path is a whole path, $name an environment's name, and $app_id
# Steam's number for a game, all shown as they are.

core-steam-app-id-invalid = `{ $app_id }` isn't a Steam app id >w<

## Steam's files.

# $error is the system's words, or one of the core-steam-vdf messages.
core-steam-file-unreadable = { $path } can't be wead: { $error }
core-steam-file-unparsed = { $path } can't be pawsed: { $error }
# $problem is one of the messages below, up to the account's.
core-steam-file-problem = { $path }: { $problem }

# Where a file goes wrong. $problem is one of the messages after it.
core-steam-vdf-at = line { $line }, cowumn { $column }: { $problem }
core-steam-vdf-unexpected-close = unexpected `{ "}" }`
core-steam-vdf-block-open = this `{ "{" }` is never cwosed
core-steam-vdf-key-expected = expected a key befowe `{ "{" }`
core-steam-vdf-key-or-value-expected = expected a key or a vawue
# $key is a name from the file.
core-steam-vdf-no-value = `{ $key }` has no vawue
core-steam-vdf-quote-open = this text has no cwosing `"`
core-steam-vdf-tag-open = this `[` tag has no cwosing `]`
# $levels is a number.
core-steam-vdf-too-deep = bwocks nested deeper than { $levels } wevels

## What's wrong in a file that could be parsed. The game's own file says it's
## installed. AppState, StateFlags, and appid are words from the file.

core-steam-manifest-no-state = has no AppState section
core-steam-manifest-other-id = says appid { $stated }, but its fiwe name says { $app_id }
core-steam-manifest-flags-missing = has no StateFlags
core-steam-manifest-flags-bad = has a bad StateFlags
core-steam-manifest-flags-range = has a StateFlags out of range
# $key is a name from the file.
core-steam-number = { $key } isn't a number
core-steam-app-not-block = app { $app_id } isn't a bwock

## Which Steam account to go by.

core-steam-account-none = Steam has no logged-in account
core-steam-account-unknown = Steam doesn't say which account was used wast
# A SteamID64 is Steam's number for an account.
core-steam-account-id = { $id } isn't a SteamID64

## appinfo.vdf, Steam's list of what it knows about every game. $error is the
## system's words, and $problem one of the messages after core-steam-appinfo-malformed.

core-steam-appinfo-unreadable = appinfo.vdf can't be wead: { $error }
core-steam-appinfo-too-large = appinfo.vdf is wawger than { $limit } bytes
# $format is a number like 0x07564429.
core-steam-appinfo-format = appinfo.vdf has an unknown fowmat ({ $format })
core-steam-appinfo-malformed = appinfo.vdf is mawfowmed: { $problem }
core-steam-appinfo-header-short = header is cut showt
core-steam-appinfo-table-range = stwing tabwe is out of range
core-steam-appinfo-table-short = stwing tabwe is cut showt
core-steam-appinfo-table-count = stwing tabwe count is out of range
core-steam-appinfo-entries-short = entwy wist is cut showt
core-steam-appinfo-entries-many = too many entwies
core-steam-appinfo-entry-long = an entwy wuns past the end of the wist

## Asking Steam's Web API, which needs a key.

core-steam-api-connect = can't weach Steam
core-steam-api-timeout = Steam didn't answer in time ;w;
core-steam-api-request = the wequest to Steam faiwed
core-steam-api-rejected = Steam wejected the Web API key
# $status is an HTTP status, like 503.
core-steam-api-status = Steam answewed with status { $status }
core-steam-api-body = Steam's answer couldn't be wead
core-steam-api-too-large = Steam's answer is too wawge
core-steam-api-json = Steam's answer isn't vawid JSON

## The games an account owns. $reason is one of the messages above, or one of
## the first two here.

core-steam-owned-hidden = the key can't see this wibwawy
core-steam-owned-malformed = Steam's answer isn't shaped as expected
core-steam-owned-failed = Couldn't get owned games: { $reason }
core-steam-owned-stale = Couldn't wefwesh owned games: { $reason }
core-steam-owned-unsaved = Couldn't keep owned games safe: { $reason }

## Importing a game.

core-steam-import-portable = Steam games can't be impowted into a powtabwe fowder.
core-steam-import-no-steam = Oh noes, Steam wasn't found.
core-steam-import-tool = Steam wists { $app_id } as a tool owo
core-steam-import-not-owned = App { $app_id } isn't instawwed or owned.
core-steam-import-not-installed = Steam wists { $app_id } as not instawwed.
# $reason is why wineo can't tell what state a game is in.
core-steam-state-unknown = { $reason }.
# $error is why library.toml couldn't be written.
core-steam-import-record = Can't update library.toml: { $error }. { $name } may be offewed as a new game if it's wemoved.
core-steam-import-stopped = can't update library.toml: { $error }

## Its artwork, from Steam's own cache. $error is one of the last two, or the
## system's words.

core-steam-import-art =
    { $kind ->
        [icon] Could not impowt icon awt: { $error }.
        [grid] Could not impowt gwid awt: { $error }.
        [hero] Could not impowt hewo awt: { $error }.
       *[logo] Could not impowt wogo awt: { $error }.
    }
core-steam-art-too-large = { $path } is too wawge
core-steam-art-invalid = { $path } isn't a vawid image

## Installing and uninstalling, which Steam does itself when it's asked.

core-steam-install-only = Onwy Steam games can be instawwed.
core-steam-uninstall-only = Onwy Steam games can be uninstawwed.
core-steam-install-done = Awweady instawwed :3
core-steam-install-running = Steam is awweady instawwing { $name } ^w^
core-steam-uninstall-done = Not instawwed.
core-steam-uninstall-stop = Stop { $name } befowe uninstawwing it.

## Watching and stopping a running game. These come after a sentence that says
## what wineo was doing.

core-steam-process-unsupported = Steam games aren't suppowted on this system
core-steam-process-still-running = Steam game's pwocess twee did not stop ;w;
core-steam-process-bad-stat = invawid pwocess stat
core-steam-process-bad-pid = invawid pid
core-steam-process-no-uptime = empty /proc/uptime

## Why a game's playtime isn't known.

core-steam-playtime-no-steam = Steam was not found
# $error is why.
core-steam-playtime-config = gwobal config can't be wead: { $error }
