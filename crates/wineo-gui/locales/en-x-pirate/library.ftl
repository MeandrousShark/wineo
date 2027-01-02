# The library's cards, rows, and panel.

## A card's playtime and when it last played. Steam games whose numbers
## can't be read show them as unknown.

card-playtime-never = ne'er set sail
card-playtime-unknown = no tellin'
card-last-played-never = ne'er
card-last-played-unknown = no tellin'

## A card's state when it can't be read, or something else holds it.

card-state-error = hull breached
card-state-busy = busy aboard
card-state-linux-only = Linux waters only

## The library page itself. $error is what went wrong, from wineo's core,
## in English.

library-load-failed = Arr, couldn't load yer library: { $error }
library-empty = Yer library be empty
library-add-something = Add some booty

## The panel beside a selected card. $owner is another environment's name.

panel-play = Set sail
panel-launch = Hoist it
panel-install = Bring aboard
panel-stop = Drop anchor
panel-force-stop = Cut the line
panel-cancel = Belay that
# In place of Stop, Force stop, or Cancel for a few seconds after a controller
# presses it, for a second press. At most as long as each of them.
panel-sure = Aye?
panel-finish-install = Finish loadin'
panel-finish-update = Finish refittin'
panel-launch-target = Target to launch:
panel-state = State
panel-launcher = Launcher
panel-proton = Proton
panel-install-size = Install size
panel-update = Refit
panel-playtime = Playtime
panel-sessions = Sessions
panel-last-played = Last sailed
panel-tags = Tags
panel-progress = Progress
panel-version = Version
panel-version-change = Swap
panel-version-unknown = No tellin'
panel-log = Ship's log
panel-settings = Settin's
panel-art = Art
panel-actions = Actions
panel-clean-up = Swab up
panel-switch-runner = Sail to { $runner }
runner-switch-moved =
    { $count ->
        [one] Shifted { $count } environment over to { $to }.
       *[other] Shifted { $count } environments over to { $to }.
    }
runner-switch-running =
    { $count ->
        [one] { $count } be underway an' was passed over: { $names }
       *[other] { $count } be underway an' were passed over: { $names }
    }
runner-switch-none = No environments sail with { $from }.
runner-switch-refused = { $name } stays aboard { $from }: { $error }
runner-switch-changed = { $name } no longer sails with { $from }, so it was passed over.
runner-switch-warned = { $name } sailed over to { $to }, but: { $error }
runner-switch-stale = That changed course, so nothin' moved.
panel-unresolved = an installer ran aground and didn't finish
panel-lost-run = wineo lost sight of the last run
panel-install-interrupted = Its install was cut short. Finish it afore ye sail.
panel-update-interrupted = Its last update was cut short. Finish it afore ye sail.
panel-gog-blocked-install = { $owner }'s game folder be mid-install. Use Finish loadin' on { $owner }.
panel-gog-blocked-update = { $owner }'s game folder be mid-update. Use Finish refittin' on { $owner }.
panel-log-back = Back out
panel-log-install = Install logbook
panel-log-output = Game's chatter
panel-hook-kill-title = Finish off the after hook?
panel-hook-kill = Finish it off
panel-after-hook-ended = The after hook be done already.

## A GOG or Epic game's update status in the panel.

update-up-to-date = Shipshape
update-available = Update ahoy
update-on-gog = Refit waitin' on GOG
update-cant-compare = Can't reckon
update-pinned = Nailed down

## A game's progress, in the panel, the bar, filters, and sections.

progress-none = Uncharted
progress-playing = Underway
progress-on-hold = Becalmed
progress-plan-to-play = On the horizon
progress-beaten = Vanquished
progress-completed = Plundered dry
progress-abandoned = Marooned

## What a store says about a game, in the panel. $store is the store's
## name, and $error is why the browser didn't open.

panel-about = The yarn
panel-about-more = Spin the rest
panel-developer = Shipwright
panel-publisher = Backed by
panel-genres = Genres
panel-released = Set sail
panel-on-steam-since = On Steam since
panel-links = Bearin's
panel-store-page = { $store } page
panel-pcgamingwiki = PCGamingWiki
panel-link-failed = Couldn't get the page open: { $error }

## A game's rating on ProtonDB and its anti-cheat, in the panel. $title is what
## Steam calls it, or its number there, $names are anti-cheats, like BattlEye,
## and $tier and $recent are ratings. $reports is $count with its digits
## grouped.

panel-number-given = Fer { $title } on Steam, by yer own hand
panel-anticheat = Anti-cheat
panel-anticheat-broken = Sinks on Linux
panel-anticheat-broken-named = Sinks on Linux ({ $names })
panel-anticheat-details = Details
panel-protondb = ProtonDB
panel-rating-lately = { $tier }, o' late { $recent }
panel-rating-reports =
    { $count ->
        [one] { $reports } report
       *[other] { $reports } reports
    }
panel-rating-pending = Too few reports yet
panel-rating-none = Nary a report
rating-platinum = Platinum
rating-gold = Gold
rating-silver = Silver
rating-bronze = Bronze
rating-borked = Borked

## The question before a game with such an anti-cheat starts.

start-warning-title = { $title } may not sail online
start-warning-note = Its anti-cheat sinks on Linux, so says AreWeAntiCheatYet. Parts without it, like a story mode, may yet float.
start-warning-note-named = Its anti-cheat ({ $names }) sinks on Linux, so says AreWeAntiCheatYet. Parts without it, like a story mode, may yet float.
start-warning-start = Set sail anyway
start-warning-changed = { $title } changed, so it never set sail.
start-warning-busy = { $title } be busy, so it never set sail.

## Notes in the panel and the view that edits them. $error is what went
## wrong, from wineo's core, in English.

notes-title = Notes
notes-add = Scribble notes
notes-edit = Change it
notes-reload = Fetch it afresh
notes-save = Save it
notes-save-anyway = Save it, come what may
notes-saving = Lockin' it in...
notes-cancel = Belay that
notes-keep-editing = Keep tinkerin'
notes-discard = Toss it
notes-discard-question = Toss yer note changes?
notes-gone = Not saved: it be gone from the library.
notes-changed-elsewhere = The notes were changed by another hand.
notes-save-failed = Couldn't get the notes saved: { $error }

## A card's context menu, and what toggling a flag does.

menu-settings = Settin's
menu-art = Art...
menu-update = Refit
menu-version = Pick a version...
menu-uninstall = Unload
menu-snapshots = Snapshots...
menu-copy-portable = Copy it over to a portable folder...
menu-run-program = Run any program ye like...
menu-winetricks = Winetricks...
menu-check = Check fer problems
menu-clone = Clone it
menu-remove = Cast off...
menu-close = Shut the menu
action-favorite = Add to yer treasures
action-unfavorite = Take from yer treasures
action-hide = Stow below
action-unhide = Bring up

## The bar over the library while games are marked. $count is how many.

bar-selected = { $count } marked
bar-tags = Tags
bar-progress = Progress
bar-favorite = Treasure
bar-unfavorite = Treasure it no more
bar-hide = Stow below
bar-show = Bring up
bar-clear = Clear the marks
bar-new-tag = Fresh tag

## The prompt when closing the window with work still running.

close-question = There be work still runnin'. Belay it and close wineo?
close-finishing = Wrappin' up changes...
close-canceling = Cancelin' and waitin' fer cleanup...
close-notes-still-saving = Still savin' notes. Cut the line closes without 'em.
close-waiting-for-change = Waitin' fer the change to finish...
close-waiting-for-cleanup = Waitin' fer cleanup...
close-force-stop = Cut the line
close-keep-working = Keep at it
close-cancel-and-close = Belay that and close

## The Filters popup. $count is how many hidden games there are.

filters-title = Filters
filters-presets = Presets
filters-store = Store
filters-platform = Platform
filters-progress = Progress
filters-genre = Genre
filters-no-genre = Flyin' no genre
filters-tags = Tags
filters-clear = Wipe the filters
filters-show-hidden = Show the hidden ones ({ $count })
filters-exclude-hint = Right-click or press X to keep it out.

## The chips of the filters on, under the toolbar. $name is a store,
## platform, or tag, $filter a chip's own words, and $count how many chips
## don't fit.

chip-not = Anythin' but { $name }
chip-has-progress = Makin' headway
chip-not-playing = Anythin' but underway
chip-not-on-hold = Anythin' but becalmed
chip-not-planned = Anythin' but on the horizon
chip-not-beaten = Anythin' but vanquished
chip-not-completed = Anythin' but plundered dry
chip-not-abandoned = Anythin' but marooned
chip-has-genre = Flyin' a genre
chip-not-action = Anythin' but action
chip-not-adventure = Anythin' but adventure
chip-not-rpg = Anythin' but role-playing
chip-not-strategy = Anythin' but strategy
chip-not-simulation = Anythin' but simulation
chip-not-sports = Anythin' but sports
chip-not-racing = Anythin' but racing
chip-not-casual = Anythin' but casual
chip-not-indie = Anythin' but indie
chip-not-mmo = Anythin' but massively multiplayer
chip-not-shooter = Anythin' but a shooter
chip-not-platformer = Anythin' but a platformer
chip-not-puzzle = Anythin' but puzzle
chip-not-fighting = Anythin' but fighting
chip-not-hack-and-slash = Anythin' but hack and slash
chip-not-arcade = Anythin' but arcade
chip-not-music = Anythin' but music
chip-not-visual-novel = Anythin' but a visual novel
chip-not-horror = Anythin' but horror
chip-not-survival = Anythin' but survival
chip-remove = Cast off the filter: { $filter }
chip-more =
    { $count ->
        [one] { $count } more filter aboard
       *[other] { $count } more filters aboard
    }
chip-clear-all = Clear every filter

## Saved filter presets. $name is a preset's name, and $error what went
## wrong, from wineo's core, in English.

preset-save-as = Save it as a fresh preset
preset-name = Preset name
preset-name-taken = The name { $name } be spoken fer already.
preset-update = Refit "{ $name }"
preset-rename = Rechristen
preset-delete = Scuttle
preset-keep = Keep 'er
preset-delete-question = Scuttle "{ $name }"?
preset-open-checkup = Open Checkup
preset-save-failed = Couldn't get "{ $name }" saved: { $error }
preset-rename-failed = Couldn't rechristen "{ $name }": { $error }
preset-delete-failed = Couldn't scuttle "{ $name }": { $error }

## Group by's choices, and the sections they make. Tags, stores, and
## platforms name their own sections.

group-none = None
group-recent = Recently sailed
group-tag = Tag
group-source = Source
group-state = State
group-progress = Progress
section-all = All
section-recent = Recently sailed
section-no-tag = No tag
section-no-source = No source
section-running = Running
section-other = Other
section-not-installed = Not installed
section-hidden = Hidden

## A card that can't load because of the trash.

card-trash-blocked = Blocked by a garbled trash entry; open Checkup to mend it.

## The list view's column headers, and the coverflow's section counts.

list-title = Title
list-state = State
list-playtime = Playtime
list-last-played = Last sailed
list-source = Source
list-tags = Tags
coverflow-games =
    { $count ->
        [one] { $count } game aboard
       *[other] { $count } games aboard
    }

## The library's empty states and the warning strips over it. $problem is
## what's wrong with library.toml, from wineo's core, in English.

empty-all-hidden = Everythin' here be stowed below
empty-all-hidden-count =
    { $count ->
        [one] { $count } stowed below. Show the hidden ones to bring it up.
       *[other] { $count } stowed below. Show the hidden ones to bring any up.
    }
empty-show-hidden = Show the hidden ones
empty-no-matches = Nothin' matches yer filters
empty-no-matches-hint = Try another search or clear yer filters.
empty-matches-hidden =
    { $count ->
        [one] { $count } match be stowed below
       *[other] { $count } matches be stowed below
    }
banner-trash-blocks-all = A garbled trash entry blocks every environment.
banner-trash-blocks-one = A garbled trash entry blocks { $name }.
banner-trash-blocks-some = Garbled trash entries block some environments.
banner-open-checkup = Open Checkup
banner-library-newer = { $problem }. Treasures and stowin' be off till then.
banner-library-broken = { $problem }. Treasures and stowin' be off till it's mended.

## Notices over the library. $title is what the library calls a game,
## $titles the games that failed, $count how many did, of $total, and
## $error or $reason what went wrong, from wineo's core, in English.

notice-progress-failed = Couldn't change the progress o' { $title }: { $error }
bulk-progress-failed-some = Couldn't change the progress o' { $count } of { $total } ({ $titles }): { $reason }
bulk-tag-failed = Couldn't slap a tag on { $title }: { $reason }
bulk-untag-failed = Couldn't strip the tag off { $title }: { $reason }
bulk-favorite-failed = Couldn't make { $title } a treasure: { $reason }
bulk-unfavorite-failed = Couldn't take { $title } from yer treasures: { $reason }
bulk-hide-failed = Couldn't stow { $title } below: { $reason }
bulk-show-failed = Couldn't bring { $title } up: { $reason }
bulk-tag-failed-some = Couldn't slap a tag on { $count } of { $total } ({ $titles }): { $reason }
bulk-untag-failed-some = Couldn't strip the tag off { $count } of { $total } ({ $titles }): { $reason }
bulk-favorite-failed-some = Couldn't make { $count } of { $total } treasures ({ $titles }): { $reason }
bulk-unfavorite-failed-some = Couldn't take { $count } of { $total } from yer treasures ({ $titles }): { $reason }
bulk-hide-failed-some = Couldn't stow { $count } of { $total } below ({ $titles }): { $reason }
bulk-show-failed-some = Couldn't bring { $count } of { $total } up ({ $titles }): { $reason }

## The games a notice names: two, three, or three and how many more.

failed-titles-two = { $first }, { $second }
failed-titles-three = { $first }, { $second }, { $third }
failed-titles-more = { $first }, { $second }, { $third }, an' { $count } more

## Steam games found that wineo hasn't dealt with. $title is a game's name.

steam-new-game = 1 new Steam game sighted: { $title }
steam-new-games = { $count } new Steam games sighted
steam-import = Haul in
steam-dismiss = Pay 'em no heed
steam-import-failed = Couldn't bring new Steam games aboard: { $error }
steam-dismiss-failed = Couldn't wave off the Steam games: { $error }
steam-record-failed = Couldn't update the Steam game log: { $error }

## Looking up game details, in a strip over the library. $tried is how many
## games were tried so far, of $count, and $error is why the answer wasn't
## saved.

lookup-question = Shall we scout out descriptions, genres, and ratings for yer games? This sends their store ids to Steam, GOG, and ProtonDB, and fetches a list o' anti-cheat troubles from GitHub.
lookup-yes = Scout 'em out
lookup-no = Nay, thank ye
lookup-progress =
    { $count ->
        [one] { $tried } o' { $count } game
       *[other] { $tried } o' { $count } games
    }
lookup-hide = Stow it
lookup-answer-failed = Couldn't log yer answer, so nothin' be scouted: { $error }

## Why an action on an environment waits. $name is an environment's or a
## build's name.

reason-roll-back-restore = Wind back the restore first.
reason-changing-files = Busy: shiftin' files.
reason-stop-first = Halt it first
reason-stop-first-clean-up = Halt it first. Use Swab up in the panel.
reason-tool-running = Busy: a tool be runnin' in this prefix.
reason-starting-or-stopping = Busy: startin' or haltin' this prefix.
busy-removing = Busy: castin' off { $name }
busy-restoring = Busy: bringin' back { $name }
busy-recovering = Busy: salvagin' { $name }
busy-pruning-trash = Busy: scuttlin' trash entries
busy-deleting = Busy: scuttlin' { $name }
busy-downloading = Busy: haulin' down { $name }
busy-checking-builds = Busy: checkin' fer newer builds
busy-fixing = Busy: mendin' { $name }
busy-fixing-problems = Busy: mendin' problems
