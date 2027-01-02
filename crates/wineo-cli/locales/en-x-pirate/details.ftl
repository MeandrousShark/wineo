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
# $reason is as in details-failed.
details-rating-failed = Couldn't get word o' how { $name } be rated: { $reason }. Ye can try again at { $when }.
details-rating-failed-before = Couldn't get word o' how { $name } be rated last time. Ye can try again at { $when }, or now with --refresh.
details-rating-unsaved = the ratin' o' { $name } couldn't be stowed: { $reason }
# AreWeAntiCheatYet's list, for the whole library.
details-list-failed = The list o' anti-cheat troubles couldn't be hauled down: { $reason }. Ye can try again at { $when }.
details-list-unsaved = The list o' anti-cheat troubles couldn't be stowed: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waitin' for a turn to hail the stores...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = never heard o' genre `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $games.
## $games is $count with its digits grouped.

details-progress =
    { $count ->
        [one] { $tried } o' { $games } game
       *[other] { $tried } o' { $games } games
    }
details-looked-up =
    { $count ->
        [one] Got word o' { $games } game.
       *[other] Got word o' { $games } games.
    }
# Counted in the line above too.
details-not-known = Nary a detail turned up for { $count } o' them.
details-wait-longer =
    { $count ->
        [one] { $games } game ran aground before, an' it be too soon to try it again.
       *[other] { $games } games ran aground before, an' it be too soon to try 'em again.
    }
details-not-asked =
    { $count ->
        [one] { $games } game be left without word.
       *[other] { $games } games be left without word.
    }

## details --app-id, the number a game has on Steam. $title is Steam's, and
## $number what was typed.

details-app-id-question = Be { $title } the right one for this game?
# It doesn't exist, or it has left the store.
details-app-id-not-shown = Steam shows no game with number { $number }. Use it all the same?
details-app-id-needs-yes = Givin' a game a Steam number without a terminal at the helm needs --yes.
details-app-id-canceled = Nothin' was changed.
details-app-id-not-a-game = Steam number { $number } be no game. It may be DLC or a demo.
details-app-id-set = { $name } sails with Steam number { $number } now, which be { $title }.
details-app-id-set-not-shown = { $name } sails with Steam number { $number } now. Steam shows no game with it.
# $reason is a sentence: details-app-id-check-failed, or one of those above
# on when Steam can be asked again.
details-app-id-set-unchecked = { $name } sails with Steam number { $number } now, but nobody checked it. { $reason }
# $reason is core's words, without a full stop.
details-app-id-check-failed = Steam couldn't be hailed: { $reason }.
details-app-id-cleared = { $name } no longer carries a Steam number ye gave it.
details-app-id-none = { $name } carries no Steam number ye gave it.
details-app-id-gone = environment `{ $name }` changed hands before its Steam number could be logged

## The line on stderr before a game starts. $names are its anti-cheats, like
## BattlEye, and AreWeAntiCheatYet is the site that says so.

details-anticheat-start = { $title } may founder online. Its anti-cheat won't sail on Linux, by AreWeAntiCheatYet's word.
details-anticheat-start-named = { $title } may founder online. Its anti-cheat ({ $names }) won't sail on Linux, by AreWeAntiCheatYet's word.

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

## ProtonDB's rating, beside its name. $tier and $recent are details-tier, and
## $recent is the one from recent reports. $reports is $count with its digits
## grouped.

details-tier =
    { $tier ->
        [platinum] Platinum
        [gold] Gold
        [silver] Silver
        [bronze] Bronze
       *[borked] Borked
    }
details-rated =
    { $count ->
        [one] { $tier }, by { $reports } sailor's word
       *[other] { $tier }, by { $reports } sailors' word
    }
details-rated-lately =
    { $count ->
        [one] { $tier }, o' late { $recent }, by { $reports } sailor's word
       *[other] { $tier }, o' late { $recent }, by { $reports } sailors' word
    }
details-rating-pending = Too few sailors have spoken yet
details-no-reports = Nary a sailor has spoken

## A game whose anti-cheat doesn't work on Linux: the label, and its value.

details-anticheat = anti-cheat
details-anticheat-broken = Won't sail on Linux, by AreWeAntiCheatYet's word
details-anticheat-broken-named = Won't sail on Linux ({ $names }), by AreWeAntiCheatYet's word
