# details, and what status shows of a game's details. $name is an
# environment, $source the service asked, like Steam, and $when a time of day,
# or a date and time.

details-no-id = { $name } hath no store id wineo can seek.
details-none = No tale is told of { $name }.
# $reason is why the request failed, in core's words, without a full stop.
details-failed = No tidings came of { $name }: { $reason }. Thou mayst try again at { $when }.
details-failed-before = No tidings came of { $name } when last we asked. Thou mayst try again at { $when }, or now with --refresh.
details-slow-down = { $source } hath bid wineo make less haste. Thou mayst ask again at { $when }.
details-unreachable = { $source } answereth not our call. Thou mayst ask again at { $when }.
# The source failed or asked to slow down a while ago, and the wait isn't over.
details-paused = wineo leaveth { $source } in peace a while. Thou mayst ask again at { $when }.
# $reason is one of the sentences above, or core's words.
details-not-refreshed = this is the copy we keep, for no fresher could be had: { $reason }
details-unsaved = the details of { $name } could not be kept: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Awaiting our turn to go online...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = genre `{ $value }` is unknown: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $count.

details-progress =
    { $count ->
        [one] { $tried } of { $count } game sought
       *[other] { $tried } of { $count } games sought
    }
details-looked-up =
    { $count ->
        [one] Sought tidings of { $count } game.
       *[other] Sought tidings of { $count } games.
    }
# Counted in the line above too.
details-not-known = No tale is told of { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $count } game hath failed before, and 'tis too soon to try it again.
       *[other] { $count } games have failed before, and 'tis too soon to try them again.
    }
details-not-asked =
    { $count ->
        [one] { $count } game remaineth unsought.
       *[other] { $count } games remain unsought.
    }

## Labels, padded to ten columns in status.

details-about = about
details-developer = developer
details-publisher = publisher
details-genres = genres
details-released = released
details-on-steam = on Steam
# $date is like 2020-09-17.
details-since = e'er since { $date }
details-store-page = store page
