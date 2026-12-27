# The app's frame: the tray, toolbar, sidebar, hints, toasts, and notices.

## The tray icon's menu. $title is a game's or program's name.

tray-open = Open wineo
tray-add = Add to wibwawy...
tray-more = Mowe in wineo...
tray-quit = Bye-bye
tray-play = Pway { $title }
tray-stop = Stop { $title }
tray-play-blocked = Cwose this page to pway.
tray-stop-blocked = Cwose this page to stop it.

## The sidebar's sections, which also title their pages.

sidebar-library = Wibwawy
sidebar-trash = Twash
sidebar-checkup = Checkup
sidebar-downloads = Downwoads
sidebar-snapshots = Snapshots
sidebar-settings = Settings

## The Library's toolbar buttons and its sort menu; the filter popup, its
## chips, presets, and group labels aren't here yet. $key is a sort key's
## name, $name a saved filter preset's, and $count how many filters are on.

toolbar-search = Seawch
toolbar-search-placeholder = Seawch wibwawy...
toolbar-add = Add
toolbar-sort = Sowt: { $key }
toolbar-filters = Fiwters
toolbar-filters-count = Fiwters ({ $count })
toolbar-filters-preset = Fiwters ({ $name })
toolbar-random = Pick one at wandom (right-cwick for options)
toolbar-random-launchable = Onwy games that can waunch
toolbar-show-list = Show as wist
toolbar-show-grid = Show as gwid
toolbar-show-coverflow = Show as covewfwow
toolbar-zoom = Zoom
toolbar-show-titles = Show titles
toolbar-hide-titles = Hide titles
toolbar-more = Mowe
toolbar-more-layout = Wayout
toolbar-more-random = Pick one at wandom

sort-menu-title = Sowt by
sort-menu-group = Gwoup by
sort-menu-favorites-first = Favs fiwst
sort-name = Name
sort-last-played = Wast pwayed
sort-playtime = Pwaytime
sort-added = Date added
sort-source = Souwce
sort-tags = Tags
sort-a-to-z = A to Z
sort-z-to-a = Z to A
sort-most-played = Most pwayed fiwst
sort-least-played = Weast pwayed fiwst
sort-most-recent = Most wecent fiwst
sort-least-recent = Weast wecent fiwst
sort-newest = Newest fiwst
sort-oldest = Owdest fiwst

## Toasts. Each message is one sentence; several can show together. $name is
## an environment's name, $title what the library calls it, and $warning or
## $error a message from wineo's core, which stays in English.

toast-removed = Wemoved { $name } to the twash.
# $folder is the folder of a prefix no environment used, and $name what the
# trash calls it when that's another name.
toast-leftover-moved = Moved the pwefix { $folder } to the twash.
toast-leftover-moved-as = Moved the pwefix { $folder } to the twash as { $name }.
toast-prefix-kept = Pwefix kept.
toast-desktop-entries-removed =
    { $count ->
        [one] { $count } desktop entwy wemoved.
       *[other] { $count } desktop entwies wemoved.
    }
toast-snapshots-kept = Snapshots kept.
toast-warning = Heads up: { $warning }
toast-restored = Bwought back { $name }.
toast-restore-failed = Couldn't bwing back { $name }: { $error }
toast-undo = Undo
toast-imported = Impowted { $title } ^w^
toast-imported-steam =
    { $count ->
        [one] Impowted { $count } Steam game uwu
       *[other] Impowted { $count } Steam games uwu
    }

## Notices over the library. $title is what the library calls a game or
## program, and $error what went wrong, from wineo's core, in English.

notice-favorite-failed = Couldn't add { $title } to favs: { $error }
notice-unfavorite-failed = Couldn't wemove { $title } fwom favs: { $error }
notice-hide-failed = Couldn't hide { $title }: { $error }
notice-unhide-failed = Couldn't unhide { $title }: { $error }
notice-view-not-saved = Couldn't keep the view safe: { $error }
notice-sort-not-saved = Couldn't keep the sowt safe: { $error }

## The controller hint bar's words, each beside the buttons that do it,
## which keep the names printed on the controller. Short, since the bar
## drops hints from its end when they don't fit.

hint-open = Open
hint-play = Pway
hint-press = Pwess
hint-back = Back
hint-library = Wibwawy
hint-favorite = Fav
hint-mark = Mawk
hint-random = Wandom
hint-page = Page
hint-layout = Wayout
hint-full-screen = Full scween

## The panel's status line while something starts or stops. $verb is what
## winetricks installs, by winetricks' own name, and $position and $total
## count its steps.

status-starting = Stawting...
status-stopping = Stopping...
status-force-stopping = Fowce stopping...
status-canceling = Stopping...
status-building-prefix = Buiwding pwefix...
status-asking-epic = Asking Epic...
status-asking-steam = Asking Steam...
status-waiting-steam = Waiting for Steam...
status-after-hook = Wunning its after hook
status-installing-verb = Instawwing { $verb }...
status-installing-step = Instawwing { $verb } ({ $position } of { $total })...
