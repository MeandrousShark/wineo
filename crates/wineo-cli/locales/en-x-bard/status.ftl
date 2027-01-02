# status, list, and stats: what environments are doing and how much they've
# been played.

status-nothing-running = Nought runneth

## status <name>'s first line. $name is the environment, $state a state
## word, $at a date and time, $ago how long ago, and $code an exit code.

status-header = { $name }: { $state }
status-header-install-problem = { $name }: { $state } ({ $reason })
status-header-starting = { $name }: starting e'er since { $at } ({ $ago })
status-header-running = { $name }: running e'er since { $at } ({ $ago })
status-header-running-attached = { $name }: running attached e'er since { $at } ({ $ago })
status-header-failed-lost = { $name }: failed, wineo hath lost the trail of the run started at { $at } ({ $ago })
status-header-stopped-lost = { $name }: stopped, wineo hath lost the trail of the run at { $at } ({ $ago })
# Under the header of a lost CrossOver run whose bottle still runs something.
status-bottle-busy = Its bottle still runneth.
status-header-exited = { $name }: exited at { $at } ({ $ago })
status-header-exited-code = { $name }: exited with code { $code } at { $at } ({ $ago })
status-header-failed = { $name }: failed at { $at } ({ $ago })
status-header-failed-code = { $name }: failed with code { $code } at { $at } ({ $ago })
status-header-stopped = { $name }: stopped at { $at } ({ $ago })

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
status-lost-run = wineo hath lost the trail of the last run, tidy it up with `wineo stop { $name }`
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
status-played-last = , last played { $day }
status-pid-exited = { $pid }, exited { $ago }
status-pid-exited-code = { $pid }, exited { $ago } with code { $code }
status-kept-running = other processes keep { $name } running
status-prefix-kept-running = other processes keep the prefix running

## The time column of status without a name. $at is a time of day or a date, and
## $ago how long ago.

table-since = e'er since { $at } ({ $ago })
table-started = started { $ago }
table-ended = ended { $ago }

## list's table. Column labels, then what the last column says of a game that's
## running, where $time is a duration like 3 h 5 m.

list-column-title = Title
list-column-name = Name
list-column-source = Source
list-column-played = Played
list-column-last-played = Last played
list-running-for = running, { $time }

## The line under the table, parts joined with commas: how many games it lists,
## or how many of $total with a filter, then how many are in each state.
## $shown and $all are $count and $total with their digits grouped.

list-count =
    { $count ->
        [one] { $shown } game in all
       *[other] { $shown } games in all
    }
list-count-of =
    { $total ->
        [one] { $shown } game out of { $all }
       *[other] { $shown } games out of { $all }
    }
# $state is a state word, like running or not installed.
list-count-state = { $count } { $state }
# The state word for a game something like a snapshot is holding.
list-count-busy = busy

## Values list doesn't know. $ids and $keys are typed as they are.

list-source-unknown = source `{ $value }` is unknown: use one of { $ids }
list-sort-unknown = sort key `{ $value }` is unknown: use one of { $keys }

## list's lines when nothing shows. $tags are tags joined with list-and,
## $keys progress values joined with list-or, and $typed the search typed.

list-and = { " and " }
list-or = { " or " }
list-no-match = No environment matcheth "{ $typed }".
list-no-tagged-match = No environment tagged { $tags } matcheth "{ $typed }".
list-none-tagged = No environment beareth the tag { $tags }
list-empty = No environments. Forge one with: wineo new
list-progress = No environment hath progress { $keys }.
list-without-progress = No environment lacketh progress.
list-progress-or-without = No environment hath progress { $keys }, or lacketh progress.
list-tagged-progress = No environment tagged { $tags } hath progress { $keys }.
list-tagged-without-progress = No environment tagged { $tags } lacketh progress.
list-tagged-progress-or-without = No environment tagged { $tags } hath progress { $keys }, or lacketh progress.
list-progress-match = No environment with progress { $keys } matcheth "{ $typed }".
list-without-progress-match = No environment without progress matcheth "{ $typed }".
list-progress-or-without-match = No environment with progress { $keys }, or without progress, matcheth "{ $typed }".
list-tagged-progress-match = No environment tagged { $tags } with progress { $keys } matcheth "{ $typed }".
list-tagged-without-progress-match = No environment tagged { $tags } without progress matcheth "{ $typed }".
list-tagged-progress-or-without-match = No environment tagged { $tags } with progress { $keys }, or without progress, matcheth "{ $typed }".
list-genre = No environment is of genre { $keys }.
list-without-genre = No environment lacketh a genre.
# With filters that have no sentence together.
list-no-filtered-match = No environment satisfieth all these filters.
# $ids are sources, like steam, joined with list-or.
list-no-source = No environment hails from { $ids }.
list-none-installed = No environment is installed.
list-none-running = No environment runneth.

## stats. Column and field labels line up with each other. $time and $total
## are durations, like 3 h 5 m, and $day a day, like today.

stats-untagged = (untagged)
stats-played = played
stats-sessions = sessions
stats-played-by = played by
stats-last-played = last played
# How many of a tag's environments were played.
stats-played-by-value = { $played } of { $total }
stats-several-tags = An environment with several tags counteth under each.
stats-running-suffix = { " " }(running)
stats-never-played-total = { $count } ne'er played. Total { $total }.
stats-steam-note = Steam games count Steam's total, sans sessions.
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

stats-heroic-unreadable-environment = none could read { $name }: { $error }
stats-heroic-unreadable-playtime = none could read Heroic's playtime for { $name }: { $error }
stats-heroic-import-failed = could not welcome in playtime for { $name }: { $error }
stats-heroic-imported = { $name }: { $time } welcomed in from Heroic
