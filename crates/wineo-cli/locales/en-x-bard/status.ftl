# status, list, and stats: what environments are doing and how much they've
# been played.

status-nothing-running = Nought runneth

## status <name>'s first line. $name is the environment, $state a state
## word, $at a date and time, $ago how long ago, and $code an exit code.

status-header = { $name }: { $state }
status-header-install-problem = { $name }: { $state } ({ $reason })
status-header-starting = { $name }: starting sith { $at } ({ $ago })
status-header-running = { $name }: running sith { $at } ({ $ago })
status-header-running-attached = { $name }: running attached sith { $at } ({ $ago })
status-header-failed-lost = { $name }: failed, wineo hath lost the trail of the run begun upon { $at } ({ $ago })
status-header-stopped-lost = { $name }: stopped, wineo hath lost the trail of the run upon { $at } ({ $ago })
# Under the header of a lost CrossOver run whose bottle still runs something.
status-bottle-busy = Its bottle still runneth.
status-header-exited = { $name }: exited upon { $at } ({ $ago })
status-header-exited-code = { $name }: exited with code { $code } upon { $at } ({ $ago })
status-header-failed = { $name }: failed upon { $at } ({ $ago })
status-header-failed-code = { $name }: failed with code { $code } upon { $at } ({ $ago })
status-header-stopped = { $name }: stopped upon { $at } ({ $ago })

## status <name>'s labels, padded to ten columns. Tool names and config
## words beside them stay as they are.

status-busy = busy
status-target = target
status-kind = kind
status-launcher = launcher
status-app-id = app id
status-title = title
status-runner = runner
status-prefix = prefix
status-tags = tags
status-progress = progress
status-notes = notes
status-hooks = hooks
status-store = store
status-desktop = desktop
status-played = played
status-pid = pid

## status <name>'s values.

status-unresolved = an installer hath met a most untidy end, tidy it up with `wineo stop { $name }`
# A winetricks verb the prefix doesn't have.
status-verb-missing = { $verb } (absent)
status-on = yea
status-notes-more =
    { $count ->
        [one] { " " }({ $count } further line)
       *[other] { " " }({ $count } further lines)
    }
# $time is a duration, like 3 h 5 m, and $day a day, like today.
status-played-unknown = none can tell
status-played-steam = { $time } reckoned by Steam
status-played-heroic = { $time } reckoned by Heroic
status-played-sessions =
    { $count ->
        [one] { $time } across { $count } session
       *[other] { $time } across { $count } sessions
    }
status-played-last = , last upon the stage { $day }
status-pid-exited = { $pid }, exited the stage { $ago }
status-pid-exited-code = { $pid }, exited the stage { $ago } with code { $code }
status-kept-running = other processes keep { $name } afoot
status-prefix-kept-running = other processes keep the prefix afoot

## The time column of status and list. $at is a time of day or a date, and
## $ago how long ago.

table-since = sith { $at } ({ $ago })
table-started = begun { $ago }
table-ended = concluded { $ago }

## list's lines when nothing shows. $tags are tags joined with list-and,
## $keys progress values joined with list-or, and $typed the search typed.

list-and = { " with " }
list-or = { " or " }
list-no-match = No environments suit "{ $typed }".
list-no-tagged-match = No environments tagged { $tags } suit "{ $typed }".
list-none-tagged = No environments bear the tag { $tags }
list-empty = No environments. Forge one with: wineo new
list-progress = No environments of progress { $keys }.
list-without-progress = No environments lacking progress.
list-progress-or-without = No environments of progress { $keys }, or lacking progress.
list-tagged-progress = No environments tagged { $tags } of progress { $keys }.
list-tagged-without-progress = No environments tagged { $tags } lacking progress.
list-tagged-progress-or-without = No environments tagged { $tags } of progress { $keys }, or lacking progress.
list-progress-match = No environments of progress { $keys } suit "{ $typed }".
list-without-progress-match = No environments lacking progress suit "{ $typed }".
list-progress-or-without-match = No environments of progress { $keys }, or lacking progress, suit "{ $typed }".
list-tagged-progress-match = No environments tagged { $tags } of progress { $keys } suit "{ $typed }".
list-tagged-without-progress-match = No environments tagged { $tags } lacking progress suit "{ $typed }".
list-tagged-progress-or-without-match = No environments tagged { $tags } of progress { $keys }, or lacking progress, suit "{ $typed }".

## stats. Column and field labels line up with each other. $time and $total
## are durations, like 3 h 5 m, and $day a day, like today.

stats-untagged = (unmarked)
stats-played = played
stats-sessions = sessions
stats-played-by = played by
stats-last-played = last played
# How many of a tag's environments were played.
stats-played-by-value = { $played } out of { $total }
stats-several-tags = An environment with several tags reckoneth under each.
stats-running-suffix = { " " }(afoot)
stats-never-played-total = { $count } ne'er played. Total { $total }.
stats-steam-note = Steam games reckon Steam's total, without sessions.
stats-steam-unknown =
    { $count ->
        [one] None can tell the playtime of { $count } Steam game.
       *[other] None can tell the playtime of { $count } Steam games.
    }
stats-steam-unreadable = none can tell (Steam's playtime cannot be read)
stats-never = ne'er
stats-played-heroic = { $time }, all reckoned by Heroic
stats-played-sessions-heroic =
    { $count ->
        [one] { $time } across { $count } session, { $heroic } reckoned by Heroic
       *[other] { $time } across { $count } sessions, { $heroic } reckoned by Heroic
    }
stats-average = average
stats-longest = longest
stats-first = first
stats-last = last
stats-this-week = this week
stats-this-month = this month
stats-targets = targets
stats-time-on-day = { $time }, { $day }
stats-day-for-time = { $day }, { $time }
# A target's playtime and its session count.
stats-target = { $target } { $time } ({ $sessions })

## stats --import-heroic. $error is core's English.

stats-heroic-unreadable-environment = could not peruse { $name }: { $error }
stats-heroic-unreadable-playtime = could not peruse Heroic's playtime for { $name }: { $error }
stats-heroic-import-failed = could not welcome in playtime for { $name }: { $error }
stats-heroic-imported = { $name }: { $time } welcomed in from Heroic
