# status, list, and stats: what environments are doing and how much they've
# been played.

status-nothing-running = Nothin' be runnin'

## status <name>'s first line. $name is the environment, $state a state
## word, $at a date and time, $ago how long ago, and $code an exit code.

status-header = { $name }: { $state }
status-header-install-problem = { $name }: { $state } ({ $reason })
status-header-starting = { $name }: gettin' goin' since { $at } ({ $ago })
status-header-running = { $name }: on the go since { $at } ({ $ago })
status-header-running-attached = { $name }: runnin' lashed to the terminal since { $at } ({ $ago })
status-header-failed-lost = { $name }: failed, wineo lost sight o' the run started at { $at } ({ $ago })
status-header-stopped-lost = { $name }: stopped, wineo lost sight o' the run at { $at } ({ $ago })
# Under the header of a lost CrossOver run whose bottle still runs something.
status-bottle-busy = Her bottle still be sailin'.
status-header-exited = { $name }: came ashore at { $at } ({ $ago })
status-header-exited-code = { $name }: came ashore with code { $code } at { $at } ({ $ago })
status-header-failed = { $name }: ran aground at { $at } ({ $ago })
status-header-failed-code = { $name }: ran aground with code { $code } at { $at } ({ $ago })
status-header-stopped = { $name }: dropped anchor at { $at } ({ $ago })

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

status-unresolved = an installer didn't finish clean, swab it up with `wineo stop { $name }`
status-lost-run = wineo lost sight of the last run, swab it up with `wineo stop { $name }`
# A winetricks verb the prefix doesn't have.
status-verb-missing = { $verb } (gone overboard)
status-on = aye
status-notes-more =
    { $count ->
        [one] { " " }({ $count } more line below)
       *[other] { " " }({ $count } more lines below)
    }
# $time is a duration, like 3 h 5 m, and $day a day, like today.
status-played-unknown = nobody knows
status-played-steam = { $time } aboard Steam
status-played-heroic = { $time } brought over from Heroic
status-played-sessions =
    { $count ->
        [one] { $time } over { $count } voyage
       *[other] { $time } over { $count } voyages
    }
status-played-last = , last sailed { $day }
status-pid-exited = { $pid }, came ashore { $ago }
status-pid-exited-code = { $pid }, came ashore { $ago } with code { $code }
status-kept-running = other processes be keepin' { $name } afloat
status-prefix-kept-running = other processes be keepin' the prefix afloat

## The time column of status without a name. $at is a time of day or a date, and
## $ago how long ago.

table-since = afloat since { $at } ({ $ago })
table-started = set out { $ago }
table-ended = came ashore { $ago }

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
        [one] { $shown } game aboard
       *[other] { $shown } games aboard
    }
list-count-of =
    { $total ->
        [one] { $shown } o' { $all } game aboard
       *[other] { $shown } o' { $all } games aboard
    }
# $state is a state word, like running or not installed.
list-count-state = { $count } { $state }
# The state word for a game something like a snapshot is holding.
list-count-busy = busy

## Values list doesn't know. $ids and $keys are typed as they are.

list-source-unknown = never heard o' source `{ $value }`: use one o' { $ids }
list-sort-unknown = never heard o' sort key `{ $value }`: use one o' { $keys }

## list's lines when nothing shows. $tags are tags joined with list-and,
## $keys progress values joined with list-or, and $typed the search typed.

list-and = { " an' " }
list-or = { " or " }
list-no-match = No environments be matchin' "{ $typed }".
list-no-tagged-match = No environments tagged { $tags } be matchin' "{ $typed }".
list-none-tagged = No environments be tagged { $tags }
list-empty = Nary an environment. Build one with: wineo new
list-progress = No environments with progress { $keys } in the hold.
list-without-progress = No environments without progress in the hold.
list-progress-or-without = No environments with progress { $keys }, or without progress, in the hold.
list-tagged-progress = No environments tagged { $tags } with progress { $keys } in the hold.
list-tagged-without-progress = No environments tagged { $tags } without progress in the hold.
list-tagged-progress-or-without = No environments tagged { $tags } with progress { $keys }, or without progress, in the hold.
list-progress-match = No environments with progress { $keys } be matchin' "{ $typed }".
list-without-progress-match = No environments without progress be matchin' "{ $typed }".
list-progress-or-without-match = No environments with progress { $keys }, or without progress, be matchin' "{ $typed }".
list-tagged-progress-match = No environments tagged { $tags } with progress { $keys } be matchin' "{ $typed }".
list-tagged-without-progress-match = No environments tagged { $tags } without progress be matchin' "{ $typed }".
list-tagged-progress-or-without-match = No environments tagged { $tags } with progress { $keys }, or without progress, be matchin' "{ $typed }".
list-genre = No environments o' genre { $keys } in the hold.
list-without-genre = No environments without a genre in the hold.
# With filters that have no sentence together.
list-no-filtered-match = No environments be matchin' all o' these filters.
# $ids are sources, like steam, joined with list-or.
list-no-source = No environments from { $ids } in the hold.
list-none-installed = No environments be installed.
list-none-running = No environments be runnin'.

## stats. Column and field labels line up with each other. $time and $total
## are durations, like 3 h 5 m, and $day a day, like today.

stats-untagged = (no tag)
stats-played = played
stats-sessions = sessions
stats-played-by = played by
stats-last-played = last played
# How many of a tag's environments were played.
stats-played-by-value = { $played } o' { $total }
stats-several-tags = An environment flyin' several tags be counted under each.
stats-running-suffix = { " " }(under way)
stats-never-played-total = { $count } never set sail. All told { $total }.
stats-steam-note = Steam games count Steam's own tally, without voyages.
stats-steam-unknown =
    { $count ->
        [one] Nobody knows { $count } Steam game's playtime.
       *[other] Nobody knows { $count } Steam games' playtime.
    }
stats-steam-unreadable = nobody knows (Steam's playtime can't be read)
stats-never = never sailed
stats-played-heroic = { $time }, all brought over from Heroic
stats-played-sessions-heroic =
    { $count ->
        [one] { $time } over { $count } voyage, { $heroic } brought over from Heroic
       *[other] { $time } over { $count } voyages, { $heroic } brought over from Heroic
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

stats-heroic-unreadable-environment = couldn't make out { $name }: { $error }
stats-heroic-unreadable-playtime = couldn't make out Heroic's playtime for { $name }: { $error }
stats-heroic-import-failed = couldn't haul in playtime for { $name }: { $error }
stats-heroic-imported = { $name }: { $time } brought over from Heroic
