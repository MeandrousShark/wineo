# details, and what status shows of a game's details. $name is an
# environment, $source the service asked, like Steam, and $when a time of day,
# or a date and time.

details-no-id = { $name } has no stowe id wineo can wook up.
details-none = No detaiws found fow { $name }.
# $reason is why the request failed, in core's words, without a full stop.
details-failed = { $name } couwdn't be wooked up: { $reason }. It can be twied again at { $when }.
details-failed-before = { $name } couwdn't be wooked up wast time. It can be twied again at { $when }, or now with --refresh.
details-slow-down = { $source } asked wineo to swow down. It can be asked again at { $when }.
details-unreachable = { $source } can't be weached. It can be asked again at { $when }.
# The source failed or asked to slow down a while ago, and the wait isn't over.
details-paused = wineo isn't asking { $source } anything fow now. It can be asked again at { $when }.
# $reason is one of the sentences above, or core's words.
details-not-refreshed = this is the saved copy, which couwdn't be wefweshed: { $reason }
details-unsaved = the detaiws of { $name } couwdn't be saved: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waiting fow a tuwn to go onwine...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = unknown genwe `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $count.

details-progress =
    { $count ->
        [one] { $tried } of { $count } game
       *[other] { $tried } of { $count } games
    }
details-looked-up =
    { $count ->
        [one] Wooked up { $count } game.
       *[other] Wooked up { $count } games.
    }
# Counted in the line above too.
details-not-known = No detaiws wewe found fow { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $count } game faiwed befowe, and it's too soon to twy it again.
       *[other] { $count } games faiwed befowe, and it's too soon to twy them again.
    }
details-not-asked =
    { $count ->
        [one] { $count } game wasn't wooked up.
       *[other] { $count } games wewen't wooked up.
    }

## Labels, padded to ten columns in status.

details-about = about
details-developer = devewopew
details-publisher = pubwishew
details-genres = genwes
details-released = weweased
details-on-steam = on Steam
# $date is like 2020-09-17.
details-since = since { $date }
details-store-page = stowe page
