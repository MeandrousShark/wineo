# status, list, and stats: what environments are doing and how much they've
# been played.

status-nothing-running = Nothing is wunning :3

## status <name>'s first line. $name is the environment, $state a state
## word, $at a date and time, $ago how long ago, and $code an exit code.

status-header = { $name }: { $state }
status-header-install-problem = { $name }: { $state } ({ $reason })
status-header-starting = { $name }: stawting since { $at } ({ $ago })
status-header-running = { $name }: wunning since { $at } ({ $ago })
status-header-running-attached = { $name }: wunning attached since { $at } ({ $ago })
status-header-failed-lost = { $name }: faiwed, wineo lost twack of the wun stawted at { $at } ({ $ago })
status-header-stopped-lost = { $name }: stopped, wineo lost twack of the wun at { $at } ({ $ago })
# Under the header of a lost CrossOver run whose bottle still runs something.
status-bottle-busy = Its bottwe is still wunning.
status-header-exited = { $name }: exited at { $at } ({ $ago })
status-header-exited-code = { $name }: exited with code { $code } at { $at } ({ $ago })
status-header-failed = { $name }: faiwed at { $at } ({ $ago })
status-header-failed-code = { $name }: faiwed with code { $code } at { $at } ({ $ago })
status-header-stopped = { $name }: stopped at { $at } ({ $ago })

## status <name>'s labels, padded to ten columns. Tool names and config
## words beside them stay as they are.

status-busy = busy
status-target = tawget
status-kind = kind
status-launcher = wauncher
status-app-id = app id
status-title = title
status-runner = wunner
status-prefix = pwefix
status-tags = tags
status-progress = pwogwess
status-notes = notes
status-hooks = hooks
status-store = stowe
status-desktop = desktop
status-played = pwayed
status-pid = pid

## status <name>'s values.

status-unresolved = an instawwer did not finish cweanwy, cwean it up with `wineo stop { $name }`
status-lost-run = wineo lost twack of the wast wun, cwean it up with `wineo stop { $name }`
# A winetricks verb the prefix doesn't have.
status-verb-missing = { $verb } (missing)
status-on = on
status-notes-more =
    { $count ->
        [one] { " " }({ $count } mowe line)
       *[other] { " " }({ $count } mowe lines)
    }
# $time is a duration, like 3 h 5 m, and $day a day, like today.
status-played-unknown = dunno
status-played-steam = { $time } on Steam
status-played-heroic = { $time } fwom Heroic
status-played-sessions =
    { $count ->
        [one] { $time } over { $count } session
       *[other] { $time } over { $count } sessions
    }
status-played-last = , wast { $day }
status-pid-exited = { $pid }, exited { $ago }
status-pid-exited-code = { $pid }, exited { $ago } with code { $code }
status-kept-running = other pwocesses are keeping { $name } wunning owo
status-prefix-kept-running = other pwocesses are keeping the pwefix wunning

## The time column of status and list. $at is a time of day or a date, and
## $ago how long ago.

table-since = since { $at } ({ $ago })
table-started = stawted { $ago }
table-ended = ended { $ago }

## list's lines when nothing shows. $tags are tags joined with list-and,
## $keys progress values joined with list-or, and $typed the search typed.

list-and = { " and " }
list-or = { " or " }
list-no-match = No enviwonments match "{ $typed }".
list-no-tagged-match = No enviwonments tagged { $tags } match "{ $typed }".
list-none-tagged = No enviwonments are tagged { $tags }
list-empty = No enviwonments. Cweate one with: wineo new
list-progress = No enviwonments with pwogwess { $keys }.
list-without-progress = No enviwonments without pwogwess.
list-progress-or-without = No enviwonments with pwogwess { $keys }, or without pwogwess.
list-tagged-progress = No enviwonments tagged { $tags } with pwogwess { $keys }.
list-tagged-without-progress = No enviwonments tagged { $tags } without pwogwess.
list-tagged-progress-or-without = No enviwonments tagged { $tags } with pwogwess { $keys }, or without pwogwess.
list-progress-match = No enviwonments with pwogwess { $keys } match "{ $typed }".
list-without-progress-match = No enviwonments without pwogwess match "{ $typed }".
list-progress-or-without-match = No enviwonments with pwogwess { $keys }, or without pwogwess, match "{ $typed }".
list-tagged-progress-match = No enviwonments tagged { $tags } with pwogwess { $keys } match "{ $typed }".
list-tagged-without-progress-match = No enviwonments tagged { $tags } without pwogwess match "{ $typed }".
list-tagged-progress-or-without-match = No enviwonments tagged { $tags } with pwogwess { $keys }, or without pwogwess, match "{ $typed }".
list-genre = No enviwonments with genwe { $keys }.
list-without-genre = No enviwonments without a genwe.
# With --genre beside another filter.
list-no-filtered-match = No enviwonments match all of these fiwtews.

## stats. Column and field labels line up with each other. $time and $total
## are durations, like 3 h 5 m, and $day a day, like today.

stats-untagged = (untagged)
stats-played = pwayed
stats-sessions = sessions
stats-played-by = pwayed by
stats-last-played = wast pwayed
# How many of a tag's environments were played.
stats-played-by-value = { $played } of { $total }
stats-several-tags = An enviwonment with sevewal tags counts under each.
stats-running-suffix = { " " }(wunning)
stats-never-played-total = { $count } never pwayed. Total { $total }.
stats-steam-note = Steam games count Steam's total, without sessions owo
stats-steam-unknown =
    { $count ->
        [one] { $count } Steam game's pwaytime isn't known.
       *[other] { $count } Steam games' pwaytime isn't known.
    }
stats-steam-unreadable = dunno (Steam's pwaytime can't be wead)
stats-never = never
stats-played-heroic = { $time }, all fwom Heroic
stats-played-sessions-heroic =
    { $count ->
        [one] { $time } over { $count } session, { $heroic } fwom Heroic
       *[other] { $time } over { $count } sessions, { $heroic } fwom Heroic
    }
stats-average = avewage
stats-longest = wongest
stats-first = fiwst
stats-last = wast
stats-this-week = this week
stats-this-month = this month
stats-targets = tawgets
stats-time-on-day = { $time }, { $day }
stats-day-for-time = { $day }, { $time }
# A target's playtime and its session count.
stats-target = { $target } { $time } ({ $sessions })

## stats --import-heroic. $error is core's English.

stats-heroic-unreadable-environment = could not wead { $name }: { $error }
stats-heroic-unreadable-playtime = could not wead Heroic's pwaytime for { $name }: { $error }
stats-heroic-import-failed = could not impowt pwaytime for { $name }: { $error }
stats-heroic-imported = { $name }: { $time } fwom Heroic
