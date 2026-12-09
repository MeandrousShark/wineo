# The library's cards, rows, and panel.

## A card's playtime and when it last played. Steam games whose numbers
## can't be read show them as unknown.

card-playtime-never = ne'er set sail
card-playtime-unknown = uncharted
card-last-played-never = ne'er
card-last-played-unknown = uncharted

## A card's state when it can't be read, or something else holds it.

card-state-error = hull breached
card-state-busy = busy aboard

## The library page itself. $error is what went wrong, from wineo's core,
## in English.

library-load-failed = Arr, couldn't load yer library: { $error }
library-empty = Yer library be empty
library-add-something = Add somethin'

## The panel beside a selected card. $owner is another environment's name.

panel-play = Play
panel-launch = Launch
panel-install = Install
panel-stop = Stop
panel-force-stop = Force stop
panel-cancel = Belay
panel-finish-install = Finish install
panel-finish-update = Finish update
panel-launch-target = Launch target:
panel-state = State
panel-launcher = Launcher
panel-proton = Proton
panel-install-size = Install size
panel-update = Update
panel-playtime = Playtime
panel-sessions = Voyages
panel-last-played = Last sailed
panel-tags = Tags
panel-progress = Progress
panel-version = Version
panel-version-change = Change
panel-version-unknown = Uncharted
panel-log = Log
panel-settings = Settin's
panel-art = Art
panel-actions = Actions
panel-clean-up = Swab up
panel-waiting-for-steam = Waitin' on Steam...
panel-asking-steam = Hailin' Steam...
panel-unresolved = an installer ran aground and didn't finish
panel-install-interrupted = Its install was cut short. Finish it afore ye sail.
panel-update-interrupted = Its last update was cut short. Finish it afore ye sail.
panel-gog-blocked-install = { $owner }'s game folder be mid-install. Use Finish install on { $owner }.
panel-gog-blocked-update = { $owner }'s game folder be mid-update. Use Finish update on { $owner }.
panel-log-back = Back
panel-log-install = Install log
panel-log-output = Game's chatter
panel-hook-kill-title = Scuttle the after hook?
panel-hook-kill = Scuttle

## A GOG or Epic game's update status in the panel.

update-up-to-date = Shipshape
update-available = Update ahoy
update-on-gog = Update on GOG
update-cant-compare = Can't reckon
update-pinned = Pinned

## A game's progress, in the panel, the bar, filters, and sections.

progress-none = No progress
progress-playing = Sailin'
progress-on-hold = Becalmed
progress-plan-to-play = Plan to sail
progress-beaten = Conquered
progress-completed = Plundered
progress-abandoned = Abandoned

## Notes in the panel and the view that edits them. $error is what went
## wrong, from wineo's core, in English.

notes-title = Notes
notes-add = Add notes
notes-edit = Edit
notes-reload = Reload
notes-save = Save
notes-save-anyway = Save it anyway
notes-saving = Savin'...
notes-cancel = Belay
notes-keep-editing = Keep scribblin'
notes-discard = Discard
notes-discard-question = Throw yer note changes overboard?
notes-gone = Not saved: it be gone from the library.
notes-changed-elsewhere = The notes were changed by another hand.
notes-save-failed = Couldn't save the notes: { $error }

## A card's context menu, and what toggling a flag does.

menu-settings = Settin's
menu-art = Art...
menu-update = Update
menu-version = Version...
menu-uninstall = Uninstall
menu-snapshots = Snapshots...
menu-copy-portable = Copy to a portable folder...
menu-run-program = Run a program...
menu-winetricks = Winetricks...
menu-check = Check fer problems
menu-clone = Clone
menu-remove = Remove...
menu-close = Close the menu
action-favorite = Add to favorites
action-unfavorite = Take from favorites
action-hide = Stow below
action-unhide = Bring up from below

## The bar over the library while games are marked. $count is how many.

bar-selected = { $count } marked
bar-tags = Tags
bar-progress = Progress
bar-favorite = Favorite
bar-unfavorite = Unfavorite
bar-hide = Stow
bar-show = Unstow
bar-clear = Clear the marks
bar-new-tag = New tag

## The prompt when closing the window with work still running.

close-question = There be work still runnin'. Cancel it and close wineo?
close-finishing = Finishin' changes...
close-canceling = Cancelin' and waitin' fer cleanup...
close-notes-still-saving = Still savin' notes. Force stop closes without 'em.
close-waiting-for-change = Waitin' fer the change to finish...
close-waiting-for-cleanup = Waitin' fer cleanup...
close-force-stop = Force stop
close-keep-working = Keep workin'
close-cancel-and-close = Cancel and close

## The Filters popup. $count is how many hidden games there are.

filters-title = Filters
filters-presets = Presets
filters-store = Store
filters-platform = Platform
filters-progress = Progress
filters-tags = Tags
filters-clear = Clear the filters
filters-show-hidden = Show stowed ({ $count })
filters-exclude-hint = Right-click or press X to keep it out.

## The chips of the filters on, under the toolbar. $name is a store,
## platform, or tag, $filter a chip's own words, and $count how many chips
## don't fit.

chip-not = Not { $name }
chip-has-progress = Has progress
chip-not-playing = Not sailin'
chip-not-on-hold = Not becalmed
chip-not-planned = Not planned
chip-not-beaten = Not conquered
chip-not-completed = Not plundered
chip-not-abandoned = Not abandoned
chip-remove = Toss the filter: { $filter }
chip-more =
    { $count ->
        [one] { $count } more filter
       *[other] { $count } more filters
    }
chip-clear-all = Clear every filter

## Saved filter presets. $name is a preset's name, and $error what went
## wrong, from wineo's core, in English.

preset-save-as = Save as a preset
preset-name = Preset name
preset-update = Update "{ $name }"
preset-rename = Rename
preset-delete = Scuttle
preset-keep = Keep it
preset-delete-question = Scuttle "{ $name }"?
preset-open-checkup = Open Checkup
preset-save-failed = Couldn't save "{ $name }": { $error }
preset-rename-failed = Couldn't rename "{ $name }": { $error }
preset-delete-failed = Couldn't scuttle "{ $name }": { $error }

## Group by's choices, and the sections they make. Tags, stores, and
## platforms name their own sections.

group-none = None
group-recent = Recently sailed
group-tag = Tag
group-source = Source
group-state = State
group-progress = Progress
section-all = All hands
section-recent = Recently sailed
section-no-tag = No tag
section-no-source = No source
section-running = Sailin'
section-other = Other
section-not-installed = Not aboard
section-hidden = Stowed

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
        [one] { $count } game
       *[other] { $count } games
    }

## The library's empty states and the warning strips over it. $problem is
## what's wrong with library.toml, from wineo's core, in English.

empty-all-hidden = Everythin' here be stowed below
empty-all-hidden-count =
    { $count ->
        [one] { $count } stowed. Show it to bring it up.
       *[other] { $count } stowed. Show 'em to bring any up.
    }
empty-show-hidden = Show stowed
empty-no-matches = Nothin' matches yer filters
empty-no-matches-hint = Try another search or clear yer filters.
empty-matches-hidden =
    { $count ->
        [one] { $count } match be stowed
       *[other] { $count } matches be stowed
    }
banner-trash-blocks-all = A garbled trash entry blocks every environment.
banner-trash-blocks-one = A garbled trash entry blocks { $name }.
banner-trash-blocks-some = Garbled trash entries block some environments.
banner-open-checkup = Open Checkup
banner-library-newer = { $problem }. Favorites and stowin' be off till then.
banner-library-broken = { $problem }. Favorites and stowin' be off till it's mended.

## Notices over the library. $title is what the library calls a game,
## $titles the games that failed, $count how many did, of $total, and
## $error or $reason what went wrong, from wineo's core, in English.

notice-progress-failed = Couldn't change the progress o' { $title }: { $error }
bulk-progress-failed-some = Couldn't change the progress o' { $count } of { $total } ({ $titles }): { $reason }
bulk-tag-failed = Couldn't tag { $title }: { $reason }
bulk-untag-failed = Couldn't untag { $title }: { $reason }
bulk-favorite-failed = Couldn't make { $title } a favorite: { $reason }
bulk-unfavorite-failed = Couldn't take { $title } from favorites: { $reason }
bulk-hide-failed = Couldn't stow { $title } below: { $reason }
bulk-show-failed = Couldn't bring { $title } up: { $reason }
bulk-tag-failed-some = Couldn't tag { $count } of { $total } ({ $titles }): { $reason }
bulk-untag-failed-some = Couldn't untag { $count } of { $total } ({ $titles }): { $reason }
bulk-favorite-failed-some = Couldn't make { $count } of { $total } favorites ({ $titles }): { $reason }
bulk-unfavorite-failed-some = Couldn't take { $count } of { $total } from favorites ({ $titles }): { $reason }
bulk-hide-failed-some = Couldn't stow { $count } of { $total } below ({ $titles }): { $reason }
bulk-show-failed-some = Couldn't bring { $count } of { $total } up ({ $titles }): { $reason }

## The games a notice names: two, three, or three and how many more.

failed-titles-two = { $first }, { $second }
failed-titles-three = { $first }, { $second }, { $third }
failed-titles-more = { $first }, { $second }, { $third }, an' { $count } more

## Steam games found that wineo hasn't dealt with. $title is a game's name.

steam-new-game = 1 new Steam game sighted: { $title }
steam-new-games = { $count } new Steam games sighted
steam-import = Import
steam-dismiss = Dismiss
steam-import-failed = Couldn't bring new Steam games aboard: { $error }
steam-dismiss-failed = Couldn't dismiss the Steam games: { $error }
steam-record-failed = Couldn't update the Steam game log: { $error }

## Why an action on an environment waits. $name is an environment's or a
## build's name.

reason-roll-back-restore = Roll back the restore first.
reason-changing-files = Busy: shiftin' files.
reason-stop-first = Halt it first
reason-stop-first-clean-up = Halt it first. Use Swab up in the panel.
reason-tool-running = Busy: a tool be runnin' in this prefix.
reason-starting-or-stopping = Busy: startin' or haltin' this prefix.
busy-removing = Busy: removin' { $name }
busy-restoring = Busy: restorin' { $name }
busy-recovering = Busy: recoverin' { $name }
busy-pruning-trash = Busy: deletin' trash entries
busy-deleting = Busy: deletin' { $name }
busy-downloading = Busy: downloadin' { $name }
busy-checking-builds = Busy: checkin' fer newer builds
busy-fixing = Busy: mendin' { $name }
busy-fixing-problems = Busy: mendin' problems
