# The library's cards, rows, and panel.

## A card's playtime and when it last played. Steam games whose numbers
## can't be read show them as unknown.

card-playtime-never = never played
card-playtime-unknown = unknown
card-last-played-never = never
card-last-played-unknown = unknown

## A card's state when it can't be read, or something else holds it.

card-state-error = error
card-state-busy = busy
card-state-linux-only = Linux only

## The library page itself. $error is what went wrong, from wineo's core,
## in English.

library-load-failed = Failed to load library: { $error }
library-empty = Your library is empty
library-add-something = Add something

## The panel beside a selected card. $owner is another environment's name.

panel-play = Play
panel-launch = Launch
panel-install = Install
panel-stop = Stop
panel-force-stop = Force stop
panel-cancel = Cancel
# In place of Stop, Force stop, or Cancel for a few seconds after a controller
# presses it, for a second press. At most as long as each of them.
panel-sure = Sure?
panel-finish-install = Finish install
panel-finish-update = Finish update
panel-launch-target = Launch target:
panel-state = State
panel-launcher = Launcher
panel-proton = Proton
panel-install-size = Install size
panel-update = Update
panel-playtime = Playtime
panel-sessions = Sessions
panel-last-played = Last played
panel-tags = Tags
panel-progress = Progress
panel-version = Version
panel-version-change = Change
panel-version-unknown = Unknown
panel-log = Log
panel-settings = Settings
panel-art = Art
panel-actions = Actions
panel-clean-up = Clean up
panel-switch-runner = Move to { $runner }
runner-switch-moved =
    { $count ->
        [one] Moved { $count } environment to { $to }.
       *[other] Moved { $count } environments to { $to }.
    }
runner-switch-running =
    { $count ->
        [one] { $count } is running and was skipped: { $names }
       *[other] { $count } are running and were skipped: { $names }
    }
runner-switch-none = No environments use { $from }.
runner-switch-refused = { $name } stays on { $from }: { $error }
runner-switch-changed = { $name } no longer uses { $from }, so it was skipped.
runner-switch-warned = { $name } moved to { $to }, but: { $error }
runner-switch-stale = That changed, so nothing moved.
panel-unresolved = an installer did not finish cleanly
panel-lost-run = wineo lost track of the last run
panel-install-interrupted = Its install was interrupted. Finish it before playing.
panel-update-interrupted = Its last update was interrupted. Finish it before playing.
panel-gog-blocked-install = { $owner }'s game folder is mid-install. Use Finish install on { $owner }.
panel-gog-blocked-update = { $owner }'s game folder is mid-update. Use Finish update on { $owner }.
panel-log-back = Back
panel-log-install = Install log
panel-log-output = Game output
panel-hook-kill-title = Kill the after hook?
panel-hook-kill = Kill
panel-after-hook-ended = The after hook already ended.

## A GOG or Epic game's update status in the panel.

update-up-to-date = Up to date
update-available = Update available
update-on-gog = Update on GOG
update-cant-compare = Can't compare
update-pinned = Pinned

## A game's progress, in the panel, the bar, filters, and sections.

progress-none = No progress
progress-playing = Playing
progress-on-hold = On hold
progress-plan-to-play = Plan to play
progress-beaten = Beaten
progress-completed = Completed
progress-abandoned = Abandoned

## What a store says about a game, in the panel. $store is the store's
## name, and $error is why the browser didn't open.

panel-about = About
panel-about-more = More
panel-developer = Developer
panel-publisher = Publisher
panel-genres = Genres
panel-released = Released
panel-on-steam-since = On Steam since
panel-links = Links
panel-store-page = { $store } page
panel-pcgamingwiki = PCGamingWiki
panel-link-failed = Couldn't open the page: { $error }

## A game's rating on ProtonDB and its anti-cheat, in the panel. $title is what
## Steam calls it, or its number there, $names are anti-cheats, like BattlEye,
## and $tier and $recent are ratings. $reports is $count with its digits
## grouped.

panel-number-given = For { $title } on Steam, set by you
panel-anticheat = Anti-cheat
panel-anticheat-broken = Doesn't work on Linux
panel-anticheat-broken-named = Doesn't work on Linux ({ $names })
panel-anticheat-details = Details
panel-protondb = ProtonDB
panel-rating-lately = { $tier }, lately { $recent }
panel-rating-reports =
    { $count ->
        [one] { $reports } report
       *[other] { $reports } reports
    }
panel-rating-pending = Not enough reports yet
panel-rating-none = No reports
rating-platinum = Platinum
rating-gold = Gold
rating-silver = Silver
rating-bronze = Bronze
rating-borked = Borked

## The question before a game with such an anti-cheat starts.

start-warning-title = { $title } may not work online
start-warning-note = Its anti-cheat doesn't work on Linux, according to AreWeAntiCheatYet. Parts without it, like a story mode, may still run.
start-warning-note-named = Its anti-cheat ({ $names }) doesn't work on Linux, according to AreWeAntiCheatYet. Parts without it, like a story mode, may still run.
start-warning-start = Start anyway
start-warning-changed = { $title } changed, so it wasn't started.
start-warning-busy = { $title } is busy, so it wasn't started.

## Notes in the panel and the view that edits them. $error is what went
## wrong, from wineo's core, in English.

notes-title = Notes
notes-add = Add notes
notes-edit = Edit
notes-reload = Reload
notes-save = Save
notes-save-anyway = Save anyway
notes-saving = Saving...
notes-cancel = Cancel
notes-keep-editing = Keep editing
notes-discard = Discard
notes-discard-question = Discard changes to notes?
notes-gone = Not saved: it's no longer in the library.
notes-changed-elsewhere = The notes were changed elsewhere.
notes-save-failed = Couldn't save the notes: { $error }

## A card's context menu, and what toggling a flag does.

menu-settings = Settings
menu-art = Art...
menu-update = Update
menu-version = Version...
menu-uninstall = Uninstall
menu-snapshots = Snapshots...
menu-copy-portable = Copy to portable folder...
menu-run-program = Run program...
menu-winetricks = Winetricks...
menu-check = Check for problems
menu-clone = Clone
menu-remove = Remove...
menu-close = Close menu
action-favorite = Add to favorites
action-unfavorite = Remove from favorites
action-hide = Hide
action-unhide = Unhide

## The bar over the library while games are marked. $count is how many.

bar-selected = { $count } selected
bar-tags = Tags
bar-progress = Progress
bar-favorite = Favorite
bar-unfavorite = Unfavorite
bar-hide = Hide
bar-show = Show
bar-clear = Clear selection
bar-new-tag = New tag

## The prompt when closing the window with work still running.

close-question = An operation is still running. Cancel it and close wineo?
close-finishing = Finishing changes...
close-canceling = Canceling and waiting for cleanup...
close-notes-still-saving = Still saving notes. Force stop closes without them.
close-waiting-for-change = Waiting for the change to finish...
close-waiting-for-cleanup = Waiting for cleanup...
close-force-stop = Force stop
close-keep-working = Keep working
close-cancel-and-close = Cancel and close

## The Filters popup. $count is how many hidden games there are.

filters-title = Filters
filters-presets = Presets
filters-store = Store
filters-platform = Platform
filters-progress = Progress
filters-genre = Genre
filters-no-genre = No genre
filters-tags = Tags
filters-clear = Clear filters
filters-show-hidden = Show hidden ({ $count })
filters-exclude-hint = Right-click or press X to exclude.

## The chips of the filters on, under the toolbar. $name is a store,
## platform, or tag, $filter a chip's own words, and $count how many chips
## don't fit.

chip-not = Not { $name }
chip-has-progress = Has progress
chip-not-playing = Not playing
chip-not-on-hold = Not on hold
chip-not-planned = Not planned
chip-not-beaten = Not beaten
chip-not-completed = Not completed
chip-not-abandoned = Not abandoned
chip-has-genre = Has a genre
chip-not-action = Not action
chip-not-adventure = Not adventure
chip-not-rpg = Not role-playing
chip-not-strategy = Not strategy
chip-not-simulation = Not simulation
chip-not-sports = Not sports
chip-not-racing = Not racing
chip-not-casual = Not casual
chip-not-indie = Not indie
chip-not-mmo = Not massively multiplayer
chip-not-shooter = Not a shooter
chip-not-platformer = Not a platformer
chip-not-puzzle = Not puzzle
chip-not-fighting = Not fighting
chip-not-hack-and-slash = Not hack and slash
chip-not-arcade = Not arcade
chip-not-music = Not music
chip-not-visual-novel = Not a visual novel
chip-not-horror = Not horror
chip-not-survival = Not survival
chip-remove = Remove filter: { $filter }
chip-more =
    { $count ->
        [one] { $count } more filter
       *[other] { $count } more filters
    }
chip-clear-all = Clear all filters

## Saved filter presets. $name is a preset's name, and $error what went
## wrong, from wineo's core, in English.

preset-save-as = Save as preset
preset-name = Preset name
preset-name-taken = The name { $name } is taken.
preset-update = Update "{ $name }"
preset-rename = Rename
preset-delete = Delete
preset-keep = Keep it
preset-delete-question = Delete "{ $name }"?
preset-open-checkup = Open Checkup
preset-save-failed = Couldn't save "{ $name }": { $error }
preset-rename-failed = Couldn't rename "{ $name }": { $error }
preset-delete-failed = Couldn't delete "{ $name }": { $error }

## Group by's choices, and the sections they make. Tags, stores, and
## platforms name their own sections.

group-none = None
group-recent = Recently played
group-tag = Tag
group-source = Source
group-state = State
group-progress = Progress
section-all = All
section-recent = Recently played
section-no-tag = No tag
section-no-source = No source
section-running = Running
section-other = Other
section-not-installed = Not installed
section-hidden = Hidden

## A card that can't load because of the trash.

card-trash-blocked = Blocked by an unreadable trash entry; open Checkup to fix it.

## The list view's column headers, and the coverflow's section counts.

list-title = Title
list-state = State
list-playtime = Playtime
list-last-played = Last played
list-source = Source
list-tags = Tags
coverflow-games =
    { $count ->
        [one] { $count } game
       *[other] { $count } games
    }

## The library's empty states and the warning strips over it. $problem is
## what's wrong with library.toml, from wineo's core, in English.

empty-all-hidden = Everything here is hidden
empty-all-hidden-count =
    { $count ->
        [one] { $count } hidden. Show it to unhide it.
       *[other] { $count } hidden. Show them to unhide any.
    }
empty-show-hidden = Show hidden
empty-no-matches = Nothing matches your filters
empty-no-matches-hint = Try another search or clear your filters.
empty-matches-hidden =
    { $count ->
        [one] { $count } match is hidden
       *[other] { $count } matches are hidden
    }
banner-trash-blocks-all = An unreadable trash entry blocks every environment.
banner-trash-blocks-one = An unreadable trash entry blocks { $name }.
banner-trash-blocks-some = Unreadable trash entries block some environments.
banner-open-checkup = Open Checkup
banner-library-newer = { $problem }. Favorites and hiding are off until then.
banner-library-broken = { $problem }. Favorites and hiding are off until it's fixed.

## Notices over the library. $title is what the library calls a game,
## $titles the games that failed, $count how many did, of $total, and
## $error or $reason what went wrong, from wineo's core, in English.

notice-progress-failed = Couldn't change the progress of { $title }: { $error }
bulk-progress-failed-some = Couldn't change the progress of { $count } of { $total } ({ $titles }): { $reason }
bulk-tag-failed = Couldn't tag { $title }: { $reason }
bulk-untag-failed = Couldn't untag { $title }: { $reason }
bulk-favorite-failed = Couldn't favorite { $title }: { $reason }
bulk-unfavorite-failed = Couldn't unfavorite { $title }: { $reason }
bulk-hide-failed = Couldn't hide { $title }: { $reason }
bulk-show-failed = Couldn't show { $title }: { $reason }
bulk-tag-failed-some = Couldn't tag { $count } of { $total } ({ $titles }): { $reason }
bulk-untag-failed-some = Couldn't untag { $count } of { $total } ({ $titles }): { $reason }
bulk-favorite-failed-some = Couldn't favorite { $count } of { $total } ({ $titles }): { $reason }
bulk-unfavorite-failed-some = Couldn't unfavorite { $count } of { $total } ({ $titles }): { $reason }
bulk-hide-failed-some = Couldn't hide { $count } of { $total } ({ $titles }): { $reason }
bulk-show-failed-some = Couldn't show { $count } of { $total } ({ $titles }): { $reason }

## The games a notice names: two, three, or three and how many more.

failed-titles-two = { $first }, { $second }
failed-titles-three = { $first }, { $second }, { $third }
failed-titles-more = { $first }, { $second }, { $third }, and { $count } more

## Steam games found that wineo hasn't dealt with. $title is a game's name.

steam-new-game = 1 new Steam game: { $title }
steam-new-games = { $count } new Steam games
steam-import = Import
steam-dismiss = Dismiss
steam-import-failed = Couldn't import new Steam games: { $error }
steam-dismiss-failed = Couldn't dismiss the Steam games: { $error }
steam-record-failed = Couldn't update the Steam game record: { $error }

## Looking up game details, in a strip over the library. $tried is how many
## games were tried so far, of $count, and $error is why the answer wasn't
## saved.

lookup-question = Look up descriptions, genres, and ratings for your games? This sends their store ids to Steam, GOG, and ProtonDB, and gets a list of anti-cheat problems from GitHub.
lookup-yes = Look them up
lookup-no = No thanks
lookup-progress =
    { $count ->
        [one] { $tried } of { $count } game
       *[other] { $tried } of { $count } games
    }
lookup-hide = Hide
lookup-answer-failed = Couldn't save your answer, so nothing is looked up: { $error }

## Why an action on an environment waits. $name is an environment's or a
## build's name.

reason-roll-back-restore = Roll back restore first.
reason-changing-files = Busy: changing files.
reason-stop-first = Stop it first
reason-stop-first-clean-up = Stop it first. Use Clean up in the panel.
reason-tool-running = Busy: a tool is running in this prefix.
reason-starting-or-stopping = Busy: starting or stopping this prefix.
busy-removing = Busy: removing { $name }
busy-restoring = Busy: restoring { $name }
busy-recovering = Busy: recovering { $name }
busy-pruning-trash = Busy: deleting trash entries
busy-deleting = Busy: deleting { $name }
busy-downloading = Busy: downloading { $name }
busy-checking-builds = Busy: checking for newer builds
busy-fixing = Busy: fixing { $name }
busy-fixing-problems = Busy: fixing problems
