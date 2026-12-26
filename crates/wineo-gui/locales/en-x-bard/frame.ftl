# The app's frame: the tray, toolbar, sidebar, hints, toasts, and notices.

## The tray icon's menu. $title is a game's or program's name.

tray-open = Unfold wineo
tray-add = Add to library...
tray-more = Further within wineo...
tray-quit = Exit the stage
tray-play = Play on { $title }
tray-stop = Cease { $title }
tray-play-blocked = Shut this page to play on.
tray-stop-blocked = Shut this page to cease it.

## The sidebar's sections, which also title their pages.

sidebar-library = Library
sidebar-trash = Trash
sidebar-checkup = Checkup
sidebar-downloads = Downloads
sidebar-snapshots = Snapshots
sidebar-settings = Thy settings

## The Library's toolbar buttons and its sort menu; the filter popup, its
## chips, presets, and group labels aren't here yet. $key is a sort key's
## name, $name a saved filter preset's, and $count how many filters are on.

toolbar-search = Seek
toolbar-search-placeholder = Seek within library...
toolbar-add = Add
toolbar-sort = Ordered by: { $key }
toolbar-filters = Filters
toolbar-filters-count = Filters ({ $count })
toolbar-filters-preset = Filters ({ $name })
toolbar-random = Elect one at random (right-click for options)
toolbar-random-launchable = Only games that can be sent forth
toolbar-show-list = Reveal as list
toolbar-show-grid = Reveal as grid
toolbar-show-coverflow = Reveal as coverflow
toolbar-zoom = Magnify
toolbar-show-titles = Reveal titles
toolbar-hide-titles = Cloak titles
toolbar-more = Further
toolbar-more-layout = Layout
toolbar-more-random = Elect one at random

sort-menu-title = Order by
sort-menu-group = Gather by
sort-menu-favorites-first = Beloved first
sort-name = Name
sort-last-played = Last played
sort-playtime = Playtime
sort-added = Date added
sort-source = Source
sort-tags = Tags
sort-a-to-z = A to Z
sort-z-to-a = Z to A
sort-most-played = Most played first
sort-least-played = Least played first
sort-most-recent = Most recent first
sort-least-recent = Least recent first
sort-newest = Newest first
sort-oldest = Oldest first

## Toasts. Each message is one sentence; several can show together. $name is
## an environment's name, $title what the library calls it, and $warning or
## $error a message from wineo's core, which stays in English.

toast-removed = Banished { $name } to the trash.
# $folder is the folder of a prefix no environment used, and $name what the
# trash calls it when that's another name.
toast-leftover-moved = Sent the prefix { $folder } unto the trash.
toast-leftover-moved-as = Sent the prefix { $folder } unto the trash as { $name }.
toast-prefix-kept = The prefix abideth.
toast-desktop-entries-removed =
    { $count ->
        [one] { $count } desktop entry banished.
       *[other] { $count } desktop entries banished.
    }
toast-snapshots-kept = The snapshots abide.
toast-warning = Beware: { $warning }
toast-restored = Called back { $name }.
toast-restore-failed = Could not call back { $name }: { $error }
toast-undo = Undo
toast-imported = Welcomed in { $title }
toast-imported-steam =
    { $count ->
        [one] Welcomed in { $count } Steam game
       *[other] Welcomed in { $count } Steam games
    }

## Notices over the library. $title is what the library calls a game or
## program, and $error what went wrong, from wineo's core, in English.

notice-favorite-failed = Could not add { $title } to the beloved: { $error }
notice-unfavorite-failed = Could not banish { $title } from the beloved: { $error }
notice-hide-failed = Could not cloak { $title }: { $error }
notice-unhide-failed = Could not uncloak { $title }: { $error }
notice-view-not-saved = Could not inscribe the view: { $error }
notice-sort-not-saved = Could not inscribe the order: { $error }

## The controller hint bar's words, each beside the buttons that do it,
## which keep the names printed on the controller. Short, since the bar
## drops hints from its end when they don't fit.

hint-open = Unfold
hint-play = Play on
hint-press = Strike
hint-back = Turn back
hint-library = Library
hint-favorite = Beloved
hint-mark = Mark
hint-random = At random
hint-page = Page
hint-layout = Layout
hint-full-screen = Full screen

## The panel's status line while something starts or stops. $verb is what
## winetricks installs, by winetricks' own name, and $position and $total
## count its steps.

status-starting = Setting forth...
status-stopping = Ceasing...
status-force-stopping = Slaying it...
status-canceling = Forbearing...
status-building-prefix = Forging the prefix...
status-asking-epic = Asking Epic...
status-asking-steam = Asking Steam...
status-waiting-steam = Awaiting Steam...
status-after-hook = Running its after hook
status-installing-verb = Bringing hither { $verb }...
status-installing-step = Bringing hither { $verb } ({ $position } of { $total })...
