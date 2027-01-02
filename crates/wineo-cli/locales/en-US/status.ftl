# status, list, and stats: what environments are doing and how much they've
# been played.

status-nothing-running = Nothing is running

## status <name>'s first line. $name is the environment, $state a state
## word, $at a date and time, $ago how long ago, and $code an exit code.

status-header = { $name }: { $state }
status-header-install-problem = { $name }: { $state } ({ $reason })
status-header-starting = { $name }: starting since { $at } ({ $ago })
status-header-running = { $name }: running since { $at } ({ $ago })
status-header-running-attached = { $name }: running attached since { $at } ({ $ago })
status-header-failed-lost = { $name }: failed, wineo lost track of the run started at { $at } ({ $ago })
status-header-stopped-lost = { $name }: stopped, wineo lost track of the run at { $at } ({ $ago })
# Under the header of a lost CrossOver run whose bottle still runs something.
status-bottle-busy = Its bottle is still running.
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

status-unresolved = an installer did not finish cleanly, clean it up with `wineo stop { $name }`
status-lost-run = wineo lost track of the last run, clean it up with `wineo stop { $name }`
# A winetricks verb the prefix doesn't have.
status-verb-missing = { $verb } (missing)
status-on = on
status-notes-more =
    { $count ->
        [one] { " " }({ $count } more line)
       *[other] { " " }({ $count } more lines)
    }
# $time is a duration, like 3 h 5 m, and $day a day, like today.
status-played-unknown = unknown
status-played-steam = { $time } on Steam
status-played-heroic = { $time } from Heroic
status-played-sessions =
    { $count ->
        [one] { $time } over { $count } session
       *[other] { $time } over { $count } sessions
    }
status-played-last = , last { $day }
status-pid-exited = { $pid }, exited { $ago }
status-pid-exited-code = { $pid }, exited { $ago } with code { $code }
status-kept-running = other processes are keeping { $name } running
status-prefix-kept-running = other processes are keeping the prefix running

## The time column of status without a name. $at is a time of day or a date, and
## $ago how long ago.

table-since = since { $at } ({ $ago })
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
        [one] { $shown } game
       *[other] { $shown } games
    }
list-count-of =
    { $total ->
        [one] { $shown } of { $all } game
       *[other] { $shown } of { $all } games
    }
# $state is a state word, like running or not installed.
list-count-state = { $count } { $state }
# The state word for a game something like a snapshot is holding.
list-count-busy = busy

## Values list doesn't know. $ids and $keys are typed as they are.

list-source-unknown = unknown source `{ $value }`: use one of { $ids }
list-sort-unknown = unknown sort key `{ $value }`: use one of { $keys }

## list's lines when nothing shows. $tags are tags joined with list-and,
## $keys progress values joined with list-or, and $typed the search typed.

list-and = { " and " }
list-or = { " or " }
list-no-match = No environments match "{ $typed }".
list-no-tagged-match = No environments tagged { $tags } match "{ $typed }".
list-none-tagged = No environments are tagged { $tags }
list-empty = No environments. Create one with: wineo new
list-progress = No environments with progress { $keys }.
list-without-progress = No environments without progress.
list-progress-or-without = No environments with progress { $keys }, or without progress.
list-tagged-progress = No environments tagged { $tags } with progress { $keys }.
list-tagged-without-progress = No environments tagged { $tags } without progress.
list-tagged-progress-or-without = No environments tagged { $tags } with progress { $keys }, or without progress.
list-progress-match = No environments with progress { $keys } match "{ $typed }".
list-without-progress-match = No environments without progress match "{ $typed }".
list-progress-or-without-match = No environments with progress { $keys }, or without progress, match "{ $typed }".
list-tagged-progress-match = No environments tagged { $tags } with progress { $keys } match "{ $typed }".
list-tagged-without-progress-match = No environments tagged { $tags } without progress match "{ $typed }".
list-tagged-progress-or-without-match = No environments tagged { $tags } with progress { $keys }, or without progress, match "{ $typed }".
list-genre = No environments with genre { $keys }.
list-without-genre = No environments without a genre.
# With filters that have no sentence together.
list-no-filtered-match = No environments match all of these filters.
# $ids are sources, like steam, joined with list-or.
list-no-source = No environments are from { $ids }.
list-none-installed = No environments are installed.
list-none-running = No environments are running.

## stats. Column and field labels line up with each other. $time and $total
## are durations, like 3 h 5 m, and $day a day, like today.

stats-untagged = (untagged)
stats-played = played
stats-sessions = sessions
stats-played-by = played by
stats-last-played = last played
# How many of a tag's environments were played.
stats-played-by-value = { $played } of { $total }
stats-several-tags = An environment with several tags counts under each.
stats-running-suffix = { " " }(running)
stats-never-played-total = { $count } never played. Total { $total }.
stats-steam-note = Steam games count Steam's total, without sessions.
stats-steam-unknown =
    { $count ->
        [one] { $count } Steam game's playtime is unknown.
       *[other] { $count } Steam games' playtime is unknown.
    }
stats-steam-unreadable = unknown (Steam's playtime can't be read)
stats-never = never
stats-played-heroic = { $time }, all from Heroic
stats-played-sessions-heroic =
    { $count ->
        [one] { $time } over { $count } session, { $heroic } from Heroic
       *[other] { $time } over { $count } sessions, { $heroic } from Heroic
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

stats-heroic-unreadable-environment = could not read { $name }: { $error }
stats-heroic-unreadable-playtime = could not read Heroic's playtime for { $name }: { $error }
stats-heroic-import-failed = could not import playtime for { $name }: { $error }
stats-heroic-imported = { $name }: { $time } from Heroic
