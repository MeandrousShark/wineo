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
# $reason is as in details-failed.
details-rating-failed = The rating of { $name } couldn't be looked up: { $reason }. It can be tried again at { $when }.
details-rating-failed-before = The rating of { $name } couldn't be looked up last time. It can be tried again at { $when }, or now with --refresh.
details-rating-unsaved = the rating of { $name } couldn't be saved: { $reason }
# AreWeAntiCheatYet's list, for the whole library.
details-list-failed = The list of anti-cheat problems couldn't be downloaded: { $reason }. It can be tried again at { $when }.
details-list-unsaved = The list of anti-cheat problems couldn't be saved: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Waiting for a turn to go online...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = unknown genre `{ $value }`: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $games.
## $games is $count with its digits grouped.

details-progress =
    { $count ->
        [one] { $tried } of { $games } game
       *[other] { $tried } of { $games } games
    }
details-looked-up =
    { $count ->
        [one] Looked up { $games } game.
       *[other] Looked up { $games } games.
    }
# Counted in the line above too.
details-not-known = No details were found for { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $games } game failed before, and it's too soon to try it again.
       *[other] { $games } games failed before, and it's too soon to try them again.
    }
details-not-asked =
    { $count ->
        [one] { $games } game wasn't looked up.
       *[other] { $games } games weren't looked up.
    }

## details --app-id, the number a game has on Steam. $title is Steam's, and
## $number what was typed.

details-app-id-question = Use { $title } for this game?
# It doesn't exist, or it has left the store.
details-app-id-not-shown = Steam doesn't show a game with number { $number }. Use it anyway?
details-app-id-needs-yes = Giving a game a Steam number without a terminal needs --yes.
details-app-id-canceled = Nothing was changed.
details-app-id-not-a-game = Steam number { $number } isn't a game. It may be DLC or a demo.
details-app-id-set = { $name } has Steam number { $number } now, which is { $title }.
details-app-id-set-not-shown = { $name } has Steam number { $number } now. Steam doesn't show a game with it.
# $reason is a sentence: details-app-id-check-failed, or one of those above
# on when Steam can be asked again.
details-app-id-set-unchecked = { $name } has Steam number { $number } now, but it wasn't checked. { $reason }
# $reason is core's words, without a full stop.
details-app-id-check-failed = Steam couldn't be asked: { $reason }.
details-app-id-cleared = { $name } no longer has a Steam number you gave it.
details-app-id-none = { $name } has no Steam number you gave it.
details-app-id-gone = environment `{ $name }` changed before its Steam number could be saved

## The line on stderr before a game starts. $names are its anti-cheats, like
## BattlEye, and AreWeAntiCheatYet is the site that says so.

details-anticheat-start = { $title } may not work online. Its anti-cheat doesn't work on Linux, according to AreWeAntiCheatYet.
details-anticheat-start-named = { $title } may not work online. Its anti-cheat ({ $names }) doesn't work on Linux, according to AreWeAntiCheatYet.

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
        [one] { $tier }, { $reports } report
       *[other] { $tier }, { $reports } reports
    }
details-rated-lately =
    { $count ->
        [one] { $tier }, lately { $recent }, { $reports } report
       *[other] { $tier }, lately { $recent }, { $reports } reports
    }
details-rating-pending = Not enough reports yet
details-no-reports = No reports

## A game whose anti-cheat doesn't work on Linux: the label, and its value.

details-anticheat = anti-cheat
details-anticheat-broken = Doesn't work on Linux, according to AreWeAntiCheatYet
details-anticheat-broken-named = Doesn't work on Linux ({ $names }), according to AreWeAntiCheatYet
