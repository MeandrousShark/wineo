# The app's frame: the tray, toolbar, sidebar, hints, toasts, and notices.

## The tray icon's menu. $title is a game's or program's name.

tray-open = Open wineo
tray-add = Add to library...
tray-more = More in wineo...
tray-quit = Quit
tray-play = Play { $title }
tray-stop = Stop { $title }
tray-play-blocked = Close this page to play.
tray-stop-blocked = Close this page to stop it.

## The sidebar's sections, which also title their pages.

sidebar-library = Library
sidebar-trash = Trash
sidebar-checkup = Checkup
sidebar-downloads = Downloads
sidebar-snapshots = Snapshots
sidebar-settings = Settings

## The Library's toolbar buttons and its sort menu; the filter popup, its
## chips, presets, and group labels aren't here yet. $key is a sort key's
## name, $name a saved filter preset's, and $count how many filters are on.

toolbar-search = Search
toolbar-search-placeholder = Search library...
toolbar-add = Add
toolbar-sort = Sort: { $key }
toolbar-filters = Filters
toolbar-filters-count = Filters ({ $count })
toolbar-filters-preset = Filters ({ $name })
toolbar-random = Pick one at random (right-click for options)
toolbar-random-launchable = Only games that can launch
toolbar-show-list = Show as list
toolbar-show-grid = Show as grid
toolbar-show-coverflow = Show as coverflow
toolbar-zoom = Zoom
toolbar-show-titles = Show titles
toolbar-hide-titles = Hide titles
toolbar-more = More
toolbar-more-layout = Layout
toolbar-more-random = Pick one at random

sort-menu-title = Sort by
sort-menu-group = Group by
sort-menu-favorites-first = Favorites first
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

toast-removed = Removed { $name } to the trash.
# $folder is the folder of a prefix no environment used, and $name what the
# trash calls it when that's another name.
toast-leftover-moved = Moved the prefix { $folder } to the trash.
toast-leftover-moved-as = Moved the prefix { $folder } to the trash as { $name }.
toast-prefix-kept = Prefix kept.
toast-desktop-entries-removed =
    { $count ->
        [one] { $count } desktop entry removed.
       *[other] { $count } desktop entries removed.
    }
toast-snapshots-kept = Snapshots kept.
toast-warning = Warning: { $warning }
toast-restored = Restored { $name }.
toast-restore-failed = Couldn't restore { $name }: { $error }
toast-undo = Undo
toast-imported = Imported { $title }
toast-imported-steam =
    { $count ->
        [one] Imported { $count } Steam game
       *[other] Imported { $count } Steam games
    }

## Notices over the library. $title is what the library calls a game or
## program, and $error what went wrong, from wineo's core, in English.

notice-favorite-failed = Couldn't add { $title } to favorites: { $error }
notice-unfavorite-failed = Couldn't remove { $title } from favorites: { $error }
notice-hide-failed = Couldn't hide { $title }: { $error }
notice-unhide-failed = Couldn't unhide { $title }: { $error }
notice-view-not-saved = Couldn't save the view: { $error }
notice-sort-not-saved = Couldn't save the sort: { $error }

## The controller hint bar's words, each beside the buttons that do it,
## which keep the names printed on the controller. Short, since the bar
## drops hints from its end when they don't fit.

hint-open = Open
hint-play = Play
hint-press = Press
hint-back = Back
hint-library = Library
hint-favorite = Favorite
hint-mark = Mark
hint-random = Random
hint-page = Page
hint-layout = Layout
hint-full-screen = Full screen

## The panel's status line while something starts or stops. $verb is what
## winetricks installs, by winetricks' own name, and $position and $total
## count its steps.

status-starting = Starting...
status-stopping = Stopping...
status-force-stopping = Force stopping...
status-canceling = Canceling...
status-building-prefix = Building prefix...
status-asking-epic = Asking Epic...
status-asking-steam = Asking Steam...
status-waiting-steam = Waiting for Steam...
status-after-hook = Running its after hook
status-installing-verb = Installing { $verb }...
status-installing-step = Installing { $verb } ({ $position } of { $total })...
