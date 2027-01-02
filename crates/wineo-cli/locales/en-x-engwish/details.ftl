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
# $reason is as in details-failed.
details-rating-failed = The wating of { $name } couwdn't be wooked up: { $reason }. It can be twied again at { $when }.
details-rating-failed-before = The wating of { $name } couwdn't be wooked up wast time. It can be twied again at { $when }, or now with --refresh.
details-rating-unsaved = the wating of { $name } couwdn't be saved: { $reason }
# AreWeAntiCheatYet's list, for the whole library.
details-list-failed = The wist of anti-cheat pwobwems couwdn't be downwoaded: { $reason }. It can be twied again at { $when }.
details-list-unsaved = The wist of anti-cheat pwobwems couwdn't be saved: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waiting fow a tuwn to go onwine...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = unknown genwe `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $games.
## $games is $count with its digits grouped.

details-progress =
    { $count ->
        [one] { $tried } of { $games } game
       *[other] { $tried } of { $games } games
    }
details-looked-up =
    { $count ->
        [one] Wooked up { $games } game.
       *[other] Wooked up { $games } games.
    }
# Counted in the line above too.
details-not-known = No detaiws wewe found fow { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $games } game faiwed befowe, and it's too soon to twy it again.
       *[other] { $games } games faiwed befowe, and it's too soon to twy them again.
    }
details-not-asked =
    { $count ->
        [one] { $games } game wasn't wooked up.
       *[other] { $games } games wewen't wooked up.
    }

## details --app-id, the number a game has on Steam. $title is Steam's, and
## $number what was typed.

details-app-id-question = Use { $title } fow this game?
# It doesn't exist, or it has left the store.
details-app-id-not-shown = Steam doesn't show a game with numbew { $number }. Use it anyway?
details-app-id-needs-yes = Giving a game a Steam numbew without a tewminal needs --yes.
details-app-id-canceled = Nothing was changed owo
details-app-id-not-a-game = Steam numbew { $number } isn't a game. It may be DLC or a demo.
details-app-id-set = { $name } has Steam numbew { $number } now, which is { $title }.
details-app-id-set-not-shown = { $name } has Steam numbew { $number } now. Steam doesn't show a game with it.
# $reason is a sentence: details-app-id-check-failed, or one of those above
# on when Steam can be asked again.
details-app-id-set-unchecked = { $name } has Steam numbew { $number } now, but it wasn't checked. { $reason }
# $reason is core's words, without a full stop.
details-app-id-check-failed = Steam couwdn't be asked: { $reason }.
details-app-id-cleared = { $name } no wongew has a Steam numbew you gave it.
details-app-id-none = { $name } has no Steam numbew you gave it.
details-app-id-gone = enviwonment `{ $name }` changed befowe its Steam numbew could be saved

## The line on stderr before a game starts. $names are its anti-cheats, like
## BattlEye, and AreWeAntiCheatYet is the site that says so.

details-anticheat-start = { $title } may not wowk onwine. Its anti-cheat doesn't wowk on Linux, accowding to AreWeAntiCheatYet.
details-anticheat-start-named = { $title } may not wowk onwine. Its anti-cheat ({ $names }) doesn't wowk on Linux, accowding to AreWeAntiCheatYet.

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

## ProtonDB's rating, beside its name. $tier and $recent are details-tier, and
## $recent is the one from recent reports. $reports is $count with its digits
## grouped.

details-tier =
    { $tier ->
        [platinum] Pwatinum
        [gold] Gowd
        [silver] Siwvew
        [bronze] Bwonze
       *[borked] Bowked
    }
details-rated =
    { $count ->
        [one] { $tier }, { $reports } wepowt
       *[other] { $tier }, { $reports } wepowts
    }
details-rated-lately =
    { $count ->
        [one] { $tier }, watewy { $recent }, { $reports } wepowt
       *[other] { $tier }, watewy { $recent }, { $reports } wepowts
    }
details-rating-pending = Not enough wepowts yet
details-no-reports = No wepowts

## A game whose anti-cheat doesn't work on Linux: the label, and its value.

details-anticheat = anti-cheat
details-anticheat-broken = Doesn't wowk on Linux, accowding to AreWeAntiCheatYet
details-anticheat-broken-named = Doesn't wowk on Linux ({ $names }), accowding to AreWeAntiCheatYet
