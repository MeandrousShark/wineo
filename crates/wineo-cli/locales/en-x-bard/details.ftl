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
# $reason is as in details-failed.
details-rating-failed = No tidings came of the rating of { $name }: { $reason }. Thou mayst try again at { $when }.
details-rating-failed-before = No tidings came of the rating of { $name } when last we asked. Thou mayst try again at { $when }, or now with --refresh.
details-rating-unsaved = the rating of { $name } could not be kept: { $reason }
# AreWeAntiCheatYet's list, for the whole library.
details-list-failed = The roll of anti-cheat woes could not be fetched: { $reason }. Thou mayst try again at { $when }.
details-list-unsaved = The roll of anti-cheat woes could not be kept: { $reason }
# Another lookup, maybe the desktop app's, is under way or has just ended.
details-waiting = Awaiting our turn to go online...
# $value is what was typed, and $keys and $none what can be.
details-unknown-genre = genre `{ $value }` is unknown: use { $keys }, or { $none }

## details --missing. The first is a count that's redrawn, out of $games.
## $games is $count with its digits grouped.

details-progress =
    { $count ->
        [one] { $tried } of { $games } game sought
       *[other] { $tried } of { $games } games sought
    }
details-looked-up =
    { $count ->
        [one] Sought tidings of { $games } game.
       *[other] Sought tidings of { $games } games.
    }
# Counted in the line above too.
details-not-known = No tale is told of { $count } of them.
details-wait-longer =
    { $count ->
        [one] { $games } game hath failed before, and 'tis too soon to try it again.
       *[other] { $games } games have failed before, and 'tis too soon to try them again.
    }
details-not-asked =
    { $count ->
        [one] { $games } game remaineth unsought.
       *[other] { $games } games remain unsought.
    }

## details --app-id, the number a game has on Steam. $title is Steam's, and
## $number what was typed.

details-app-id-question = Is { $title } the one thou meanest for this game?
# It doesn't exist, or it has left the store.
details-app-id-not-shown = Steam showeth no game with number { $number }. Wilt thou use it even so?
details-app-id-needs-yes = Giving a game a Steam number without a terminal needeth --yes.
details-app-id-canceled = Nought was changed.
details-app-id-not-a-game = Steam number { $number } is no game. Perchance 'tis DLC or a demo.
details-app-id-set = { $name } hath Steam number { $number } now, which is { $title }.
details-app-id-set-not-shown = { $name } hath Steam number { $number } now. Steam showeth no game with it.
# $reason is a sentence: details-app-id-check-failed, or one of those above
# on when Steam can be asked again.
details-app-id-set-unchecked = { $name } hath Steam number { $number } now, yet none hath proved it. { $reason }
# $reason is core's words, without a full stop.
details-app-id-check-failed = Steam could not be asked: { $reason }.
details-app-id-cleared = { $name } hath no more the Steam number thou gavest it.
details-app-id-none = { $name } hath no Steam number of thy giving.
details-app-id-gone = environment `{ $name }` changed ere its Steam number could be inscribed

## The line on stderr before a game starts. $names are its anti-cheats, like
## BattlEye, and AreWeAntiCheatYet is the site that says so.

details-anticheat-start = { $title } may fail thee online. Its anti-cheat worketh not on Linux, as AreWeAntiCheatYet telleth.
details-anticheat-start-named = { $title } may fail thee online. Its anti-cheat ({ $names }) worketh not on Linux, as AreWeAntiCheatYet telleth.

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
        [one] { $tier }, by { $reports } witness
       *[other] { $tier }, by { $reports } witnesses
    }
details-rated-lately =
    { $count ->
        [one] { $tier }, of late { $recent }, by { $reports } witness
       *[other] { $tier }, of late { $recent }, by { $reports } witnesses
    }
details-rating-pending = Too few witnesses as yet
details-no-reports = No witness hath spoken

## A game whose anti-cheat doesn't work on Linux: the label, and its value.

details-anticheat = anti-cheat
details-anticheat-broken = Worketh not on Linux, as AreWeAntiCheatYet telleth
details-anticheat-broken-named = Worketh not on Linux ({ $names }), as AreWeAntiCheatYet telleth
