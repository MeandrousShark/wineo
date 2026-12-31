# details, and what status shows of a game's details. $name is an
# environment, $source the service asked, like Steam, and $when a time of day,
# or a date and time.

details-no-id = { $name } carries no store id wineo can look up.
details-none = Nary a detail found for { $name }.
# $reason is why the request failed, in core's words, without a full stop.
details-failed = Couldn't get word o' { $name }: { $reason }. Ye can try again at { $when }.
details-failed-before = Couldn't get word o' { $name } last time. Ye can try again at { $when }, or now with --refresh.
details-slow-down = { $source } bade wineo ease the sails. Ye can hail it again at { $when }.
details-unreachable = { $source } be beyond hailin'. Ye can hail it again at { $when }.
# The source failed or asked to slow down a while ago, and the wait isn't over.
details-paused = wineo be leavin' { $source } in peace for now. Ye can hail it again at { $when }.
# $reason is one of the sentences above, or core's words.
details-not-refreshed = this be the stowed copy, an' no fresher one could be had: { $reason }
details-unsaved = the details o' { $name } couldn't be stowed: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waitin' for a turn to hail the stores...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = never heard o' genre `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $count.

details-progress =
    { $count ->
        [one] { $tried } o' { $count } game
       *[other] { $tried } o' { $count } games
    }
details-looked-up =
    { $count ->
        [one] Got word o' { $count } game.
       *[other] Got word o' { $count } games.
    }
# Counted in the line above too.
details-not-known = Nary a detail turned up for { $count } o' them.
details-wait-longer =
    { $count ->
        [one] { $count } game ran aground before, an' it be too soon to try it again.
       *[other] { $count } games ran aground before, an' it be too soon to try 'em again.
    }
details-not-asked =
    { $count ->
        [one] { $count } game be left without word.
       *[other] { $count } games be left without word.
    }

## Labels, padded to ten columns in status.

details-about = about
details-developer = developer
details-publisher = publisher
details-genres = genres
details-released = released
details-on-steam = on Steam
# $date is like 2020-09-17.
details-since = aboard since { $date }
details-store-page = store page
