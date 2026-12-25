# Steam's files and its Web API, and importing, installing, and uninstalling
# its games. $path is a whole path, $name an environment's name, and $app_id
# Steam's number for a game, all shown as they are.

core-steam-app-id-invalid = `{ $app_id }` isn't a Steam app id

## Steam's files.

# $error is the system's words, or one of the core-steam-vdf messages.
core-steam-file-unreadable = { $path } can't be read: { $error }
core-steam-file-unparsed = { $path } can't be parsed: { $error }
# $problem is one of the messages below, up to the account's.
core-steam-file-problem = { $path }: { $problem }

# Where a file goes wrong. $problem is one of the messages after it.
core-steam-vdf-at = line { $line }, column { $column }: { $problem }
core-steam-vdf-unexpected-close = unexpected `{ "}" }`
core-steam-vdf-block-open = this `{ "{" }` is never closed
core-steam-vdf-key-expected = expected a key before `{ "{" }`
core-steam-vdf-key-or-value-expected = expected a key or a value
# $key is a name from the file.
core-steam-vdf-no-value = `{ $key }` has no value
core-steam-vdf-quote-open = this text has no closing `"`
core-steam-vdf-tag-open = this `[` tag has no closing `]`
# $levels is a number.
core-steam-vdf-too-deep = blocks nested deeper than { $levels } levels

## What's wrong in a file that could be parsed. The game's own file says it's
## installed. AppState, StateFlags, and appid are words from the file.

core-steam-manifest-no-state = has no AppState section
core-steam-manifest-other-id = says appid { $stated }, but its file name says { $app_id }
core-steam-manifest-flags-missing = has no StateFlags
core-steam-manifest-flags-bad = has a bad StateFlags
core-steam-manifest-flags-range = has a StateFlags out of range
# $key is a name from the file.
core-steam-number = { $key } isn't a number
core-steam-app-not-block = app { $app_id } isn't a block

## Which Steam account to go by.

core-steam-account-none = Steam has no logged-in account
core-steam-account-unknown = Steam doesn't say which account was used last
# A SteamID64 is Steam's number for an account.
core-steam-account-id = { $id } isn't a SteamID64

## appinfo.vdf, Steam's list of what it knows about every game. $error is the
## system's words, and $problem one of the messages after core-steam-appinfo-malformed.

core-steam-appinfo-unreadable = appinfo.vdf can't be read: { $error }
core-steam-appinfo-too-large = appinfo.vdf is larger than { $limit } bytes
# $format is a number like 0x07564429.
core-steam-appinfo-format = appinfo.vdf has an unknown format ({ $format })
core-steam-appinfo-malformed = appinfo.vdf is malformed: { $problem }
core-steam-appinfo-header-short = header is cut short
core-steam-appinfo-table-range = string table is out of range
core-steam-appinfo-table-short = string table is cut short
core-steam-appinfo-table-count = string table count is out of range
core-steam-appinfo-entries-short = entry list is cut short
core-steam-appinfo-entries-many = too many entries
core-steam-appinfo-entry-long = an entry runs past the end of the list

## Asking Steam's Web API, which needs a key.

core-steam-api-connect = can't reach Steam
core-steam-api-timeout = Steam didn't answer in time
core-steam-api-request = the request to Steam failed
core-steam-api-rejected = Steam rejected the Web API key
# $status is an HTTP status, like 503.
core-steam-api-status = Steam answered with status { $status }
core-steam-api-body = Steam's answer couldn't be read
core-steam-api-too-large = Steam's answer is too large
core-steam-api-json = Steam's answer isn't valid JSON

## The games an account owns. $reason is one of the messages above, or one of
## the first two here.

core-steam-owned-hidden = the key can't see this library
core-steam-owned-malformed = Steam's answer isn't shaped as expected
core-steam-owned-failed = Couldn't get owned games: { $reason }
core-steam-owned-stale = Couldn't refresh owned games: { $reason }
core-steam-owned-unsaved = Couldn't save owned games: { $reason }

## Importing a game.

core-steam-import-portable = Steam games can't be imported into a portable folder.
core-steam-import-no-steam = Steam wasn't found.
core-steam-import-tool = Steam lists { $app_id } as a tool.
core-steam-import-not-owned = App { $app_id } isn't installed or owned.
core-steam-import-not-installed = Steam lists { $app_id } as not installed.
# $reason is why wineo can't tell what state a game is in.
core-steam-state-unknown = { $reason }.
# $error is why library.toml couldn't be written.
core-steam-import-record = Can't update library.toml: { $error }. { $name } may be offered as a new game if it's removed.
core-steam-import-stopped = can't update library.toml: { $error }

## Its artwork, from Steam's own cache. $error is one of the last two, or the
## system's words.

core-steam-import-art =
    { $kind ->
        [icon] Could not import icon art: { $error }.
        [grid] Could not import grid art: { $error }.
        [hero] Could not import hero art: { $error }.
       *[logo] Could not import logo art: { $error }.
    }
core-steam-art-too-large = { $path } is too large
core-steam-art-invalid = { $path } isn't a valid image

## Installing and uninstalling, which Steam does itself when it's asked.

core-steam-install-only = Only Steam games can be installed.
core-steam-uninstall-only = Only Steam games can be uninstalled.
core-steam-install-done = Already installed.
core-steam-install-running = Steam is already installing { $name }.
core-steam-uninstall-done = Not installed.
core-steam-uninstall-stop = Stop { $name } before uninstalling it.

## Watching and stopping a running game. These come after a sentence that says
## what wineo was doing.

core-steam-process-unsupported = Steam games aren't supported on this system
core-steam-process-still-running = Steam game's process tree did not stop
core-steam-process-bad-stat = invalid process stat
core-steam-process-bad-pid = invalid pid
core-steam-process-no-uptime = empty /proc/uptime

## Why a game's playtime isn't known.

core-steam-playtime-no-steam = Steam was not found
# $error is why.
core-steam-playtime-config = global config can't be read: { $error }
