# details, and what status shows of a game's details. $name is an
# environment, $source the service asked, like Steam, and $when a time of day,
# or a date and time.

details-no-id = { $name } has no store id wineo can look up.
details-none = No details found for { $name }.
# $reason is why the request failed, in core's words, without a full stop.
details-failed = { $name } couldn't be looked up: { $reason }. It can be tried again at { $when }.
details-failed-before = { $name } couldn't be looked up last time. It can be tried again at { $when }, or now with --refresh.
details-slow-down = { $source } asked wineo to slow down. It can be asked again at { $when }.
details-unreachable = { $source } can't be reached. It can be asked again at { $when }.
# The source failed or asked to slow down a while ago, and the wait isn't over.
details-paused = wineo isn't asking { $source } anything for now. It can be asked again at { $when }.
# $reason is one of the sentences above, or core's words.
details-not-refreshed = this is the saved copy, which couldn't be refreshed: { $reason }
details-unsaved = the details of { $name } couldn't be saved: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waiting for a turn to go online...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = unknown genre `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $count.

details-progress =
    { $count ->
        [one] { $tried } of { $count } game
       *[other] { $tried } of { $count } games
    }
details-looked-up =
    { $count ->
        [one] Looked up { $count } game.
       *[other] Looked up { $count } games.
    }
# Counted in the line above too.
details-not-known = No details were found for { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $count } game failed before, and it's too soon to try it again.
       *[other] { $count } games failed before, and it's too soon to try them again.
    }
details-not-asked =
    { $count ->
        [one] { $count } game wasn't looked up.
       *[other] { $count } games weren't looked up.
    }

## Labels, padded to ten columns in status.

details-about = about
details-developer = developer
details-publisher = publisher
details-genres = genres
details-released = released
details-on-steam = on Steam
# $date is like 2020-09-17.
details-since = since { $date }
details-store-page = store page
