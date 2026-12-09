# The app's frame: the tray, toolbar, sidebar, hints, toasts, and notices.

## The tray icon's menu. $title is a game's or program's name.

tray-open = Board wineo
tray-add = Bring aboard yer library...
tray-more = More aboard wineo...
tray-quit = Abandon ship
tray-play = Sail { $title }
tray-stop = Halt { $title }
tray-play-blocked = Close this page to set sail.
tray-stop-blocked = Close this page to halt it.

## The sidebar's sections, which also title their pages.

sidebar-library = Library
sidebar-trash = Trash
sidebar-checkup = Checkup
sidebar-downloads = Downloads
sidebar-snapshots = Snapshots
sidebar-settings = Settin's

## The Library's toolbar buttons and its sort menu; the filter popup, its
## chips, presets, and group labels aren't here yet. $key is a sort key's
## name, $name a saved filter preset's, and $count how many filters are on.

toolbar-search = Search
toolbar-search-placeholder = Search yer library...
toolbar-add = Add
toolbar-sort = Order: { $key }
toolbar-filters = Filters
toolbar-filters-count = Filters ({ $count })
toolbar-filters-preset = Filters ({ $name })
toolbar-random = Roll the bones fer one (right-click fer options)
toolbar-random-launchable = Only games that can set sail
toolbar-show-list = Show as a manifest
toolbar-show-grid = Show as a grid
toolbar-show-coverflow = Show as coverflow
toolbar-zoom = Spyglass
toolbar-show-titles = Show names
toolbar-hide-titles = Hide names
toolbar-more = More
toolbar-more-layout = Layout
toolbar-more-random = Roll the bones fer one

sort-menu-title = Order by
sort-menu-group = Muster by
sort-menu-favorites-first = Treasures first
sort-name = Name
sort-last-played = Last sailed
sort-playtime = Time at sea
sort-added = Date brought aboard
sort-source = Port o' call
sort-tags = Tags
sort-a-to-z = A to Z
sort-z-to-a = Z to A
sort-most-played = Most sailed first
sort-least-played = Least sailed first
sort-most-recent = Freshest voyage first
sort-least-recent = Stalest voyage first
sort-newest = Newest aboard first
sort-oldest = Oldest aboard first

## Toasts. Each message is one sentence; several can show together. $name is
## an environment's name, $title what the library calls it, and $warning or
## $error a message from wineo's core, which stays in English.

toast-removed = Tossed { $name } in the trash.
toast-prefix-kept = Prefix kept aboard.
toast-desktop-entries-removed =
    { $count ->
        [one] { $count } desktop entry scuttled.
       *[other] { $count } desktop entries scuttled.
    }
toast-snapshots-kept = Snapshots kept aboard.
toast-warning = Avast: { $warning }
toast-restored = Hauled { $name } back aboard.
toast-restore-failed = Couldn't haul { $name } back: { $error }
toast-undo = Belay that
toast-imported = Brought { $title } aboard
toast-imported-steam =
    { $count ->
        [one] Brought { $count } Steam game aboard
       *[other] Brought { $count } Steam games aboard
    }

## Notices over the library. $title is what the library calls a game or
## program, and $error what went wrong, from wineo's core, in English.

notice-favorite-failed = Couldn't add { $title } to yer treasures: { $error }
notice-unfavorite-failed = Couldn't take { $title } from yer treasures: { $error }
notice-hide-failed = Couldn't stow { $title } below: { $error }
notice-unhide-failed = Couldn't bring { $title } up from below: { $error }
notice-view-not-saved = Couldn't keep the view: { $error }
notice-sort-not-saved = Couldn't keep the order: { $error }

## The controller hint bar's words, each beside the buttons that do it,
## which keep the names printed on the controller. Short, since the bar
## drops hints from its end when they don't fit.

hint-open = Board
hint-play = Sail
hint-back = Retreat
hint-favorite = Treasure
hint-mark = Mark
hint-random = Roll
hint-page = Page
hint-layout = Layout
hint-full-screen = Full screen

## The panel's status line while something starts or stops. $verb is what
## winetricks installs, by winetricks' own name, and $position and $total
## count its steps.

status-starting = Hoisting the sails...
status-stopping = Dropping anchor...
status-force-stopping = Cutting the anchor line...
status-canceling = Turning back...
status-building-prefix = Building the prefix...
status-asking-epic = Hailing Epic...
status-asking-steam = Hailing Steam...
status-waiting-steam = Waitin' on Steam...
status-after-hook = Running its after hook, arr
status-installing-verb = Loading { $verb } aboard...
status-installing-step = Loading { $verb } aboard ({ $position } of { $total })...
