# Desktop app

`wineo-gui` is wineo's desktop app. It shows every environment as a library
of cards with its art, whether it's running, and how long it's been played,
and it starts and stops applications and games. It was added in
plan 0036.

Plan 0037 added settings pages for each
environment and for the global config, covering what `wineo set` and the
target half of `wineo setup` do. The GUI also has guided flows for creating,
importing, and cloning environments.
Plan 0039 added removal, the trash,
and checking for problems.
Plan 0042 adds compact controls, panel
motion, and grouped review and management layouts. Future GUI changes follow
the [GUI style guide](gui-style.md), which includes the original visual preview.

A sidebar on the left has **Library** at the top. **Trash**, **Checkup**,
**Downloads**, and **Snapshots** sit at the bottom, above a divider and
**Settings**. Add opens
from the Library.

On a Mac, some of these pages and settings aren't there, and a few things
work differently. See [The desktop app on macOS](macos.md#the-desktop-app).

## Starting it

Run `wineo-gui`, or open "wineo" from your desktop's app menu. The Arch
package installs both binaries and the menu entry. The release tarball has
the binaries only, so start it from a terminal or add your own entry.

It uses the same configs, prefixes, and run state as the CLI, including a
portable folder set with `WINEO_PORTABLE_DIR`. There's no `--portable` flag
yet.

One app runs at a time for each library (plan 0063). Starting it again
while it's running, from the app menu or a terminal, brings the open one
forward instead, showing its window if it was in the tray, and the new
launch exits. A portable folder, or a custom `XDG_CONFIG_HOME` or
`XDG_DATA_HOME`, is a library of its own, so each runs its own app. It
finds the running one on the session bus as
`io.github.MeandrousShark.wineo.Gui` (with `_` and a short hash of the
folders for a library that isn't the default). Without a session bus, it
runs without this or a tray icon. An app that's quitting lets go as soon
as the quit can't be undone, so starting it again then opens a fresh one.
A Mac also runs one app for each library. It needs no session bus, and
ignores the `XDG_*` folders.

## The tray icon

On a Mac, [the Dock](macos.md#the-desktop-app) does this instead.

The app puts an icon in the desktop's tray by default (plan 0063); turn it
off in Settings under **Desktop**. A tray that starts after the app still
gets it. Clicking the icon shows the window, or brings it forward. Its menu:

- **Open wineo** shows the window where it was.
- **Add to library...** shows the window and opens the Add chooser. If a
  page or a flow is open, the window just shows, so nothing is lost.
- **Play NAME**, up to three rows: the most recently played games, newest
  first, leaving out hidden, trashed, and running ones and ones never
  played. A game you start moves to Stop, and the next one fills in. A
  Play that can't start right away (something else is running, it needs a
  target picked, or Play is off for it) shows the window on that game's
  panel, where the reason is. With a page or a flow open, the window shows
  as it is with "Close this page to play."
- **Stop NAME**, one row for each running game in the library's order, up
  to eight, then **More in wineo...**. It's a normal stop; Force stop and
  the hook prompts stay in the panel. A stop that fails while the window
  is closed keeps its message for that game's panel. The rows are hidden
  when nothing runs.
- **Quit** closes the app the same way the window's close button does, so
  work in progress still asks first.

Names with `_` show it as is, and long names are cut at 40 characters.

**Closing the window** can keep the app running in the tray instead of
quitting. With **When something starts** set to **Hide to the tray**,
starting a game from the window or the tray closes the window, and it
comes back where it was, at the same size, once everything it hid for has
stopped. Only a game wineo starts itself hides it: one that was already
running, a Steam launch, or a start from the CLI leaves the window alone.
Opening the window yourself in the meantime ends the wait. **When
everything stops** set to **Always show the window** also brings back a
window you closed yourself, once everything you started from the app has
stopped. If the tray goes away while the window is closed, the window
comes back at once, so the app is never left where you can't reach it.

## The library

Each environment gets a card with its grid art, or its name when it has
none. Posters are 160 x 240 px at the usual size (see
[Zoom and poster-only](#zoom-and-poster-only)), with the title and compact
metadata below. The grid is centered, so the space left over beside the
last column splits evenly between the two sides.
The title is the one you set in Settings, then a Steam game's name from
Steam, then the default target's explicit desktop entry name when that entry
is enabled, and otherwise the environment name. The environment
name remains visible as muted context when different, and choosing another
launch target does not rename the card.
Art comes from `wineo art`, using the default target's art when it
has its own. See [Art](art.md) for adding and fetching it.

Art bigger than the app shows it is shrunk once and kept in
`$XDG_CACHE_HOME/wineo/art` (default `~/.cache/wineo/art`), so later starts
don't decode the full-size file again. The original in the art store is
never changed. Each size is made from the original, and replacing art makes
a new copy. The app removes copies of changed or deleted art when it starts.
A portable folder uses the host's cache too. Deleting the folder is always
safe.

Under the art are the environment's state and playtime, the same numbers
`wineo list` and `wineo stats` show. An environment whose config can't be
read gets a warning dot, and its panel shows the error.

[Steam games](steam.md) have a small Steam mark on their card. One Steam
lists as not installed, or whose install is only queued, is grayed out and
dimmed, and its panel shows **Install** in place of Play. A game Steam is
installing gets a thin progress bar along the bottom of its poster once
Steam knows the size, and the panel's State says `installing 42%`. One
whose library is unavailable, or whose Steam files can't be read, gets a
warning dot instead, since it may still be on disk. A Steam game's title is
the one Steam has, and its playtime is Steam's total, with `-` for sessions.

The library refreshes every 2 seconds, so a game started or stopped from
the CLI shows up without doing anything.

Type in the search field to filter by card title, environment name, or
tag, so `rpg` finds games tagged `rpg`. Search also finds a game the way
people say its name:

- Initials of a run of title words: `gta` finds Grand Theft Auto, and
  `sf2` finds StarForge II.
- The starts of title words, in any order: `auto gr` and `civ 6` work.
- Numbers by value, as digits or Roman numerals: `gta 4` finds Grand
  Theft Auto IV, and `fallout iv` finds Fallout 4. A Roman numeral in the
  search counts as a number only when the search has more than one word,
  so a lone `v` is just a letter.
- Case, accents, and punctuation don't matter: `eclair` finds Éclair
  Tactics, and `skyrunner` finds Sky-Runner.

Anything that matched before still matches. Search only filters, so the
cards keep the sort you picked; there's no best match first, and a typo
or letters out of order find nothing.

When the window is too narrow for the whole toolbar, like at a bigger
interface size, the controls at its right end move into a **More** menu
(the three-dot button), from the right: Hide titles, zoom, the layout
switch, the dice, then Filters. They work the same there. Narrower still,
search becomes an icon; click it, or press `/` or Ctrl+F, to type in a
field that drops down under it. While a search is typed in, the icon is
highlighted and its tooltip shows the text.

### Sorting

**Sort** beside the search field picks the order: Name (the title shown on
the card), Last played, Playtime, Date added, Source, or Tags. Picking one
starts it in its natural direction: Name, Source, and Tags A to Z, Last
played most recent first, Playtime most played first, and Date added newest
first. Source goes by the label a game's list row shows, like GOG, Steam,
Windows, or an [emulated game's](native.md#emulated-games) emulator, like
Dolphin. Tags compares each game's tags in A to Z order, one by one, so
`co-op, rpg` comes before `rpg`; untagged games come last either way, as do
games with no source. The arrow button next to it
flips the direction, and its tooltip names the order you have, like "Most
played first" or "A to Z". **Favorites first**, at the bottom of
the Sort menu, puts favorites ahead of everything else in the same order.

A game with no date added (one made before wineo recorded it) or a playtime
wineo can't read goes last in either direction. A game never played is a
real value: it's least played and least recent. Ties go to the title,
A to Z.

The sort, its direction, and Favorites first are saved in `library.toml`
(see [Library state](config-files.md#library-state)), so the next launch
opens the same way. A window keeps its own order while it's open, even if
another window changes the saved one. If the save fails, the window keeps
the order you picked and says why.

### Grouping

**Group by**, in the Sort menu between the sorts and **Favorites first**,
splits the library into sections: by **Recently played**, **Tag**,
**Source**, **State**, or **Progress**, or **None** for one flat grid as before. Press it, or Enter or Space on it, to
open its list beside the menu; Esc or Left goes back.

- **Recently played** keeps the whole library together in **All**, in the
  same order as None, with Recently played above it. A game you played
  lately shows in both.
- **Tag** gives each tag its own section, A to Z, and a game with several
  tags shows in each of them, with **No tag** last. The copies are one game:
  starring, marking, or hiding one does all of them, and the panel stays open
  when you move between them.
- **Source** follows the Source sort's labels, with **No source** last.
- **State** shows **Running**, then **Other**, then **Not installed**. A game
  moves as it starts or stops, or as Steam installs or removes it.
- **Progress** shows **Playing**, **On hold**, **Plan to play**, **Beaten**,
  **Completed**, and **Abandoned**, in that order, then **No progress**. A
  game moves as soon as its progress changes, in the panel or in a terminal.

While grouped, **Recently played** comes first, with the ten games you played
last, newest first, and hidden games sit together in **Hidden** at the end
when Show hidden is on. Inside each section, games follow the sort and
Favorites first.

Each section has a header with its name and count, like **rpg (12)**. Click
it, or Tab to it and press Enter or Space, to collapse it to just the
header, and again to open it. Collapsed sections stay that way until you
close wineo. Marks, Ctrl+A, and the dice only count what you can see: a game
whose every copy is collapsed loses its mark, and Ctrl+A and the dice skip
it.

Group by is saved with the sort in `library.toml`, so the next launch opens
grouped the same way.

### Filters and hidden games

**Filters** opens a popup with the stores your games came from (Steam,
GOG, Epic, Amazon), the platforms they run on (Native, Windows, and the
emulators your emulated games use, with Emulated for a custom one),
progress, genres, your tags, **Show hidden**, and **Clear filters**. Stores,
platforms, genres, and tags list only what's in your library; **Progress**
always lists **No progress** and the six values. Within each group, a game has to match any of the checked
entries, and with checks in more than one group, it has to match each of
them.

Right-click an entry, or focus it and press X, to exclude it instead: the
library then shows everything except what matches, like every game without
the co-op tag. An excluded entry shows a box or chip with an x in the
theme's danger color. A game has to match none of the excluded entries, in
any group. Right-click or X on a checked or excluded entry turns it off, so
excluding a checked entry takes two presses. A plain click also turns
either off. A game with no store or platform doesn't match an exclude, so
excluding Windows keeps a game that's not known to be Windows.

**Genre** lists the genres of your games A to Z, then **No genre**, which
also matches a game whose [details](#looking-up-game-details) haven't been
looked up yet. The group is left out while no game has a genre. While a
genre filter is on, the game whose panel is open stays where it is even if
its genres change under it, until you select another game or change the
genre filters.

The button counts checked and excluded entries, as in **Filters (2)**.
Clear filters clears the search, stores, platforms, progress, genres, and
tags, excludes included, and leaves the sort and Show hidden alone. Filters and Show
hidden start fresh at every launch, unless you save them in a preset.

### Presets

A preset is a saved view: the filters, excludes included, Show hidden, the
sort and its direction, Favorites first, Group by, and the layout. Presets
are at the top of the Filters popup, A to Z, above the filters. The popup
still opens on the first filter, so Up or Shift+Tab reaches them.

- **Apply** a preset by clicking it, or Enter or Space on it. Everything it
  holds changes at once and the popup closes. Applying saves nothing: the
  view you had saved stays saved, and the next launch opens it, until you
  change a setting yourself. The search, zoom, and titles stay as they were.
  While the view still matches, the button names the preset, as in
  **Filters (Couch co-op)**.
- **Save as preset** turns into a name field; type a name and press Enter.
  A name is up to 60 characters. If another preset already has the name, in
  any case, it says so and offers **Update** instead.
- **Update "X"** shows once you change the view after applying or saving X,
  and saves the view you have now over it.
- **Rename** and **Delete**: right-click a preset, or press Shift+F10 or the
  Menu key on it, for both under it. R renames it and Delete asks first,
  with **Keep it** focused.

Presets live in `library.toml` (see
[Library state](config-files.md#library-state)), so every window and the
next launch see them. A name you've typed stays when you close the popup,
until you save or cancel it. If a save fails, the reason shows under the
presets.

An installed Steam game goes under Native or Windows from the start, even
before its first run. See [Platforms](steam.md#platforms). One Steam doesn't
say enough about has no platform, so only the Store filter finds it, and so
does a game that isn't fully installed.

While a store, platform, progress, genre, or tag filter is on, a tab hangs under
**Filters** with a chip for each, in the popup's order. An excluded one
reads **Not co-op**, with a danger-colored border and tint. An excluded
progress value reads **Not playing**, **Not on hold**, **Not planned**,
**Not beaten**, **Not completed**, or **Not abandoned**, and excluding No
progress reads **Has progress**. An excluded genre has its own words too,
like **Not role-playing** or **Not a shooter**, and excluding No genre reads
**Has a genre**. A chip's x
removes that filter, and the larger x at the end clears them all but
leaves the search. When the chips don't fit, the last one becomes **+N**,
which opens the popup. Tab reaches the x's right after Filters. The grid
scrolls under the tab, and the tab steps aside while a notice shows under
the toolbar.

A hidden game leaves the grid and search. Show hidden brings it back
dimmed, with a crossed-out eye on its poster, so you can unhide it.

### Picking at random

The dice after **Filters**, or R, picks one of the shown games when you
can't decide. It selects the game, opens its panel, and scrolls to it, but
never starts it. Every game has the same chance. It skips games that can't
start right now, like one that's running, busy, not installed, or blocked,
unless none of the shown games can. It never picks the selected game while
there's another choice. Hidden games only come up with Show hidden on, and
with nothing shown, the dice is off.

Right-click the dice, or press Shift+F10 or the Menu key on it, for its
menu. **Only games that can launch** is on by default; turn it off and every
shown game is a candidate, including ones that can't start. Either way the
selected game is skipped while there's another choice. The choice is saved
in `library.toml` (`random` under `[view]`) and kept between launches.

### Favorites

Star a game with the star beside its title in the panel, **Add to
favorites** in its right-click menu, `F` on the selected card, or the
outlined star that fades in at a poster's top-right corner when you point
at it. Favorites show a filled star there, and clicking it removes the
favorite without opening the panel. Hide a game with **Hide** in the same menu; there's
no key for it, since the game disappears. Both save to `library.toml` right
away. If a save fails, the card goes back to what's saved and a notice says
why, like `Couldn't hide Hades: ...`.

### Marking several games

Ctrl+click a card to mark it, or press Space on the selected card when no
button or field has focus. Ctrl+click or Space again unmarks it. Shift+click
marks every shown card from the last one you marked, or from the selected
card, to the one you click, in the order they're shown. When a game shows in
several sections, the range starts at the copy you marked. Another Shift+click
replaces that range and keeps your other marks, and Ctrl+Shift+click adds a
range instead. Ctrl+A marks every shown game. A marked poster gets a wash in
the theme's primary color and a check in its top-left corner, which moves the
running light and GOG or Epic pill along to its right.

Marking never opens the panel or launches anything, even when the clicks
land as a double-click. A plain click clears the marks and selects as usual.
Esc clears them too, once the log, version picker, results, and menus are
closed.
A filter or search that hides a marked game drops its mark, and so does
removing it. Sorting, rescans, and tag changes keep the rest. Marks last
until you close wineo and are never saved.

While games are marked, a bar at the bottom of the Library says how many,
like **3 selected**, with **Tags**, **Progress**, **Favorite**, **Hide**,
and an x that clears the marks. The grid leaves room under its last row so
the bar never covers a card. When the window is too narrow for the whole
bar, the count shows as the number alone.

**Favorite** stars every marked game. Once they all are, it reads
**Unfavorite** and takes the star off all of them. **Hide** and **Show** work
the same way. Hiding games while hidden ones aren't shown takes them out of
view, so their marks go too, and if the panel's game was one of them, the
panel moves on to the next game, as a single hide does.

**Tags** opens a list of every tag in the library. A tag's box is checked
when every marked game has it, shows a dash when some do, and is empty when
none do. Click a dash or an empty box to add the tag to all of them, and a
checked box to remove it from all of them. Type a new tag in the field under
the list and press Enter to add it; a name wineo can't use says why under
the field. A tag you just took off every marked game stays listed until the
list closes, so you can put it back.

**Progress** opens the same seven values as the panel's Progress row, No
progress first. The one every marked game already has is highlighted; when
they differ, none is. Pick a value and every marked game gets it, and the
menu closes. If the Library
is filtered or grouped by progress, the games move or leave right away, and
a game that leaves the view loses its mark.

Each change saves right away, like a single favorite. If some can't be
saved, those go back to what they had and a notice names them,
like `Couldn't tag 2 of 3 (Hades, Celeste): ...`, `Couldn't untag ...`, or
`Couldn't favorite ...`, or `Couldn't change the progress of ...`.

### List view

The switch left of the zoom slider shows the library as a grid of posters,
a list, or [coverflow](#coverflow), and Ctrl+L cycles through them in that
order: list, grid, coverflow. The list has one 56 px row per
game: a small poster, the title with the environment name under it when
they differ, then State, Playtime, Last played, Source, and Tags. A row
shows what its poster does: the star, the eye, the Steam mark, a GOG or Epic pill,
the install bar, the state's dot, and the dim for a hidden or not installed
game. Text that doesn't fit ends in an ellipsis.

Click **Title**, **Playtime**, **Last played**, **Source**, or **Tags** in
the header to sort by it, the same as picking it in the Sort menu. Click
it again to flip the direction, and a third time to go back to sorting by
title. Date added stays in the Sort menu. As the window or the panel
narrows the list, columns leave from the right: Tags, then Source, Last
played, and Playtime. Title and State always stay.

Drag the divider on the left of State, Playtime, Last played, Source, or
Tags to make that column narrower or wider; Title takes up the
difference. The dividers show while the pointer is on the header, and the
column a divider resizes lights up as you point at it. A column can't widen once Title is down to its minimum, so a
drag never pushes a column out, and narrowing can bring back a column the
list had dropped when you let go. Double-click a divider to put its column
back to its default width. When the list only has room for Title and
State, a widened State is drawn narrower, down to its default width, so
titles stay readable; it goes back to your width when there's room. The
widths are kept in `library.toml`
(`[view.list_columns]`), one setting for every preset, and read when wineo
starts. A drag that gets cut short keeps the width it had reached: the
window losing focus, closing, or hiding, a switch to another layout, or a
dialog opening over the Library.

Rows work like cards: click to select, double-click to play, right-click
for the menu, the arrow keys to move, and the same marking, Tags bar,
favorites, and random pick. The zoom slider and the titles button leave the
toolbar in the list, and the zoom keys do nothing there; the zoom is kept
for the way back. Switching keeps the sort, the marks, and the selection,
and keeps your place: the selected game if it's in view, otherwise
whatever was at the same spot. The choice saves to `library.toml`
(`layout` under `[view]`).

### Coverflow

Coverflow shows the same games in the same order as the grid and list, with
the same sort, filters, search, presets, and hidden games, as one strip of
covers. The selected game sits in the middle at about 55% of the Library's
height, with up to four neighbors on each side, each smaller, overlapping,
tilted toward the middle, and dimmed. A tall narrow window shrinks the middle
cover so it's at most 40% of the strip's width. The strip centers in the
space beside the panel.

Under the middle cover are its title and the state the list shows in its
State column, like `running` or `not installed`. In a short window they move
up clear of the marks and controller bars, and the cover shrinks only when
that isn't enough. A game without art gets its name card at cover size. A
not installed or hidden game is gray and faded, as in the grid, and a cover
shows only two badges: the mark check and the favorite star. The rest are in
the panel and the state line.

Left and Right move one cover and stop at the ends. Grouped, Up and Down
jump to the first game of the previous or next section, whose name shows
above the strip; ungrouped, they do nothing. Home and End go to the first
and last cover, and PageUp and PageDown move by the number of covers on
screen. The middle cover is always the selection, so Enter, F, Space, R,
Delete, and search work as in the grid. With nothing selected, the first
cover becomes the selection.

A collapsed section is one stacked card: its first game's cover with two
blank cards behind it, and the section's name and game count under it.
Enter or a click opens it, landing on its first game, and the section name
above the strip collapses it again (Tab reaches it like the grid's
headers). F, Space, and Delete do nothing on a card. While a card is in the
middle, the panel hides, so it never shows a game you can't see, and comes
back on the next game if it was open. Esc and Back on a card don't close it.

Click a side cover to bring it to the middle. A click on the middle cover
does what a click on a grid card does, a double click plays it, and a right
click opens its menu. The wheel, up and down or sideways, moves one cover
per notch.

The strip glides to each move on the same spring as the grid's cards, and a
held key or stick glides straight through. With reduced motion (see
[Appearance](#appearance)) it jumps instead, and the middle title still
fades. The zoom slider and the titles button leave the toolbar, as in the
list.

### Full screen

F11, or Start on a controller, makes the window full screen in any layout
and back. With **Open coverflow in full screen** on in Global settings,
switching to coverflow goes full screen too, and leaving coverflow leaves
it, unless you were already full screen when you switched. Full screen
started by F11 stays until you press F11 again. If the desktop takes the
window out of full screen, wineo goes along, and the window returns to the
size it had before. A window hidden to the tray comes back full screen if it
was. Only the setting is saved: F11's full screen isn't remembered between
starts, while the setting opens coverflow full screen at startup.

### Zoom and poster-only

The slider at the right of the toolbar sizes the posters, from 60% to 200%
of the usual 160 x 240 px, and snaps to the usual size when you drag near
it. Ctrl+= (or Ctrl++) and Ctrl+- step 10 points at a time, and Ctrl+0
goes back to the usual size. Ctrl+wheel over the grid or the slider zooms
too, and a trackpad works. A zoom keeps your place: the selected card, or
the first one in view, stays where it was on screen.

Below 90%, only the title shows under each poster. A game that's running,
busy, installing, or has a problem gets a status dot in its poster's
top-left corner instead, and a GOG or Epic badge that doesn't fit beside it becomes
a small arrow; the panel has the details. Zooming across 90% fades the
extra lines out or in, rather than cutting them.

The button beside the slider hides the titles. Each card is then just its
poster, and hovering or selecting one shows its title over the bottom. The
zoom and the titles setting save to `library.toml` (`zoom` and
`poster_only` under `[view]`; see [config files](config-files.md)).

Sorting, filtering, searching, and favorites that move a card animate the
cards to their new places: cards that stay slide, new ones fade in, and
ones that leave fade out.

### When nothing shows

An empty grid always says why, so it never looks like a deleted library:

- **Nothing matches your filters**, with **Clear filters**, when a search
  or filter rules everything out. If hidden games would match, it says so,
  as in "2 matches are hidden", with **Show hidden** beside it.
- **Everything here is hidden**, with the count and **Show hidden**, when
  every game is hidden.
- **Your library is empty**, with **Add something**, when there's nothing
  yet.

The buttons can be reached with Tab.

### A library.toml that can't be read

If `library.toml` doesn't parse, a banner above the grid names the problem
and its line, says favorites and hiding are off until it's fixed, and
offers **Open Checkup**, where it can be repaired. Every game still shows
and launches, without stars or hidden flags. A file written by a newer
wineo gets the same banner without the button, since the fix is updating
wineo. The banner clears on its own once the file reads again.

### New Steam games

When Steam finishes installing something new, a banner above the grid offers
it: `1 new Steam game: Hades`, or `2 new Steam games`. It sits below any
problem banner, and shows even in an empty library or under a filter.

- **Import** opens the usual [Steam import](#add-import-and-clone) with just
  those games, ready to review. One game opens at its name, and **Back**
  reaches the list if you'd rather leave one out. Cancel and the banner stays.
- **Dismiss** means no for good: those games are never offered again, even
  after a reinstall. Add > Import from Steam still lists them.

Soundtracks, demos, tools, DLC, and Steam's own runtimes aren't offered. Games
you had before this appeared aren't either, and neither are a library's games
the first time wineo sees it, so a drive you plug in later stays quiet. Each is
a [Steam import](#add-import-and-clone) away. See
[New installs](steam.md#new-installs).

With **Import new Steam games automatically** on in [Settings](#settings),
those games are imported on their own instead, and a note at the bottom of the
Library says so for 8 seconds: `Imported Hades`, which you can click to open its
details, or `Imported 3 Steam games`. If you're on another page, it waits until
you're back. A game that fails stays in the banner for you, and wineo doesn't
try it again until the next launch.

### Looking up game details

The first time the Library holds a game from a store, a strip at its top
asks: `Look up descriptions, genres, and ratings for your games? This sends
their store ids to Steam, GOG, and ProtonDB, and gets a list of anti-cheat
problems from GitHub.` **Look them up** says yes and **No thanks** says no.
Either is saved, so it's asked once, and until you answer nothing is looked
up. Change your mind any time under [Settings](#global-settings), General,
**Game details**.

After a yes, wineo looks up every game with nothing saved, newest first,
whether or not its window is showing, and the game whose panel is open goes
ahead of the rest. A strip shows how far along it is, like `12 of 140
games`, with **Hide**. That strip is for this first run only: hidden or
finished, it doesn't come back, and a game you import later, from the app or
the terminal, is looked up quietly. In a narrow window the strip folds onto
two lines. A controller reaches the strips' buttons by pushing up past the
star while a game's panel is open.

When a site asks wineo to slow down or can't be reached, wineo waits and
asks again by itself, and Settings says when. A portable folder never asks
the question and never looks anything up. See [Game details](details.md).

### An unreadable trash entry

If a trash entry can't be verified, a banner above the grid says what it
blocks (one environment, some, or every environment) and offers
**Open Checkup**. It shows even when no environments are left. A blocked
card's panel says why and it can't be launched until the entry is dealt
with; every other environment keeps working. The Trash page lists the entry
under **Unreadable entries** with its reason. When everything it kept is
inside the trash folder, **Delete this entry** deletes it after a
confirmation, here or in Checkup; otherwise the page names the folder to
inspect and remove by hand.

## The detail panel

Click a card to open its panel, and click it again, click unused Library space,
or press Esc to close it. Double-click a card to open it and launch it right
away. The panel shows
the hero art with the logo in its corner, the state, playtime, sessions,
when it was last played, its progress, its tags,
[what's known about the game](#game-details), and its notes.

Play/Launch and Stop occupy the first action row, with Log, Settings, Art,
and Actions on a quieter row below. They share compact rounded controls.
The panel slides and fades over about 160 ms. Library cards glide to their
new slots with a lightly staggered spring and a small jiggle, settling in
about 300 ms. A poster's hover star and its poster-only title fade in and
out. Closing takes effect immediately, including stopping log follows.
Switching cards while open changes the details without replaying the entrance.

- **Play** or **Launch** starts the environment's default target. The label
  is Play for a game and Launch otherwise. A game is anything with the exact
  `game` tag, from a store (Steam, GOG, Epic, Amazon), imported from Heroic,
  or emulated. New environments from the built-in `gaming` template receive
  the tag; anything else can add it in Settings.
  An environment with more than one target has a **Launch target:** dropdown.
- **Stop** stops it, like `wineo stop`. If it's still running 3 seconds
  later, the button turns into **Force stop**, which kills it right away like
  `wineo stop --force`. The wait keeps a double-click from killing it.
- **Log** shows the run's log, the one `wineo logs` shows, and follows it
  while the game runs. Drag to select text, or click into the log and use
  Ctrl+A and Ctrl+C. **Copy** copies the whole log. Scrolling up or
  selecting pauses following; **Jump to end** resumes it. **Back** returns
  to the details.

Starting can take a while the first time, since it builds a missing prefix
and installs missing winetricks packages first. The panel shows what it's
doing, including which package is installing, like "Installing gdiplus
(2 of 3)...". **Log** is available during the install and follows the
install log, labeled **Install log**; once the game runs, **Log** shows its
**Game output** instead. **Cancel** stops the start cleanly, and pressing it again as
**Force stop** kills it right away, like pressing Ctrl+C twice in the CLI.
Creation and imports work the same way: **Force stop** replaces **Cancel**
only after you cancel. A problem the start can work around, like
RetroArch's quit settings that couldn't be written, shows as a `Warning:`
line in the panel, one per problem, until the next start.

A [Steam game](steam.md) starts through Steam, so the panel says
**Waiting for Steam...** until the game appears, with **Stop** available.
Steam may be starting or updating first. A game started from the Steam
client shows as running too, and **Stop** and **Force stop** work on it. The
panel also shows **Launcher** (Steam), the **Proton** build of a Windows
game, and its **Install size**. A native game has no Proton row.

**Install** opens Steam's install dialog. The panel says **Asking Steam...**
and then `Asked Steam to install NAME.`, or a note like `Already
installed.`. Play stays off while a game is queued, installing, or
uninstalling. Right-click an installed Steam game for **Uninstall**, which
opens its panel and Steam's uninstall dialog; Steam asks for confirmation,
so wineo doesn't. A running game is refused: `Stop NAME before
uninstalling it.` The panel's hero and logo art are dimmed for a game that
isn't installed, like its card.

A [GOG game](gog.md) shows an **Update** row in its panel: **Up to date**,
**Update available**, **Update on GOG**, or **Can't compare**. Games with
an update, on either track, get an **Update available** badge on their
poster or list row and **Update** in the Actions and right-click menus.
Clicking the badge, or the panel's **Update available** button, does the
same as **Update**; Coverflow covers have no badge. **Update**
opens a page with the same review as `wineo update NAME`, then progress,
then what changed and the lists of your files it moved aside, kept, or
overwrote. On the installer track the review shows versions, the download
size, and the unpacked estimate, and progress goes through download,
verify, unpack, and publish; a Windows game's update shows each installer
as it runs, and if one quits before installing anything, the page asks
once whether to open its own setup window. A Galaxy game's review shows
its track, versions, support files, setup steps, and download size, with
the notes `wineo update` prints, and progress goes through downloading
and each setup step, after checking every file when it finishes a repair
or reinstall the CLI started. A warning in the review, like a build
GOG no longer lists, is accepted by pressing **Update**. The page's main
button names what it does: **Update**, **Repair**, **Reinstall**,
**Switch**, or **Finish**. When the branch a game follows is private and
its password isn't saved, the page asks for it (`Branch NAME of TITLE is
private.`) with a hidden Password field and **Continue**; a password GOG
refuses asks again. Planning and updating both count as work for Back,
Cancel, and closing the window. When the page finishes, the game is
checked with GOG again, so its Update row stays current. A game whose last update was interrupted has a **Finish
update** badge and button in place of Play (**Finish install** for an
interrupted install), which finishes it on the update page, or for a
Galaxy install on the install page; when something fails, the page says
which button finishes it.

A GOG Windows game's panel has a **Version** row: on the Galaxy track the
installed build's name, with `(pinned)` or the branch it follows, and on
the installer track the installer version. Until GOG has been asked, it's
read from the game's own record. Its **Change** button, or **Version...**
in the Actions menu, opens the version picker in the panel, like **Log**;
**Back** or Esc returns to the details. The picker asks GOG for the
game's builds (the ones `wineo update NAME --builds` lists) and shows a
**Branch** dropdown, then the branch's builds with their dates and marks.
Picking the newest build on a branch follows that branch; picking an
older one pins the game to it, like `--build`. **Review** opens the update
page with the change, and a change that moves no files, like unpinning
the build that's installed, reviews with **Switch** in place of
**Update**. A pinned game's note says `Use Change to follow its branch
again.`

The picker also has **Repair** and **Move to offline installers**, which
review like `--repair` and `--reinstall --track installer`. A game on the
installer track instead says so and offers **Move to Galaxy** when GOG
has a Galaxy build of it. When GOG says the game has private branches,
**Enter a private branch** asks for a branch's name and password and
lists its builds; GOG answers a wrong password like a missing branch, so
either says `GOG lists no branch NAME for TITLE, or refused its
password.` A password GOG accepts is saved, as in the CLI. Logged out, or
with an update unfinished, the picker says why, and **Finish update**
stays. A portable folder has no Version row, like the panel's other GOG
rows. Another environment running
from its folder can't play and says which game to finish. Once after the
app starts, when you're logged in to GOG and not in a portable folder, it
checks your GOG games for updates in the background; a failure only goes to
the terminal.

An [Epic game](epic.md) gets the same: an **Update** row (**Up to date**,
**Update available**, or **Can't compare**), the **Update available** badge
and panel button, **Update** in the Actions and right-click menus, and
**Finish update** or **Finish install** in place of Play when one was
interrupted. **Update**
reviews each run (`1.0 -> 1.1`, `not installed -> 1.1` for a new DLC)
before it downloads. Repair is `wineo update NAME --repair` in the
terminal; the app only finishes a repair that was interrupted. Once after
the app starts, when you're logged in to Epic and not in a portable
folder, it checks your Epic games in the background. While the app asks
Epic how to start a game, the status line reads `Asking Epic...`.

Games keep running after you close the app, the same as games started with
`wineo start`. Reopen it to see or stop them.

If wineo lost track of a run, for example after a crash, the error has a
**Clean up** button that does what `wineo stop` does.

**Settings** opens the environment's settings page, and **Art** opens its
[Art](#art) page.

Each card's right-click menu starts with **Add to favorites** (or
**Remove from favorites**) and **Hide** (or **Unhide**). The detail actions
menu and the right-click menu also offer
**Settings**, **Art...**, **Clone**, **Check for problems**, and
**Remove...**. While the menu is open, keys that would act on the library
behind it do nothing, and Esc closes it; app-wide shortcuts like Ctrl+N
still work. Closing a menu opened from the panel's **Actions** button puts
keyboard focus back on it. Cloning
has a review page; Wine clones copy the prefix and art, while native clones
share the game files. Both keep external game paths, disable desktop
entries, clear the Heroic id, and reset playtime. Steam games don't offer
Snapshots, Run program, Winetricks, Clone, or Copy to portable, since Steam
owns their prefix.

### Game details

Once you've said yes to [looking up game details](#looking-up-game-details),
a game's panel shows what its store knows about it, between the tags and the
notes:

- **About:** a short description, cut at four lines. **More** under it opens
  the whole text over the panel, with **Back**. Esc closes it, and the arrow
  keys, Page Up and Page Down, and Home and End scroll it.
- **Developer**, **Publisher**, and **Genres**.
- **Released:** the day it came out. A Steam game that only says when it
  reached Steam shows **On Steam since** instead.
- **Links:** the game's **Steam page** or **GOG page**, **ProtonDB**, and
  **PCGamingWiki**, each opening in your browser. An Epic game has no store
  page link, and a GOG game has one only once wineo has its page saved.

A row with nothing to show is left out, and a game with no details still has
its links. The text comes from Steam for a Steam game, and from GOG for GOG
and Epic games, which have it in English only. Any other Windows game has
details once you [give it a Steam number](#environment-settings). What's
saved keeps showing after you turn lookups off. Details that arrive while
the panel is open never move what you've focused or what's under the
pointer.

On Linux, a Steam game, unless it's known to run natively, and a Wine or
Proton game of any other kind, can have two more rows:

- **ProtonDB:** its rating, as a colored dot and a word: Platinum, Gold,
  Silver, Bronze, or Borked, then how many reports it rests on. Green is for
  Platinum and Gold, amber for Silver and Bronze, and red for Borked. When
  recent reports differ it says so, like `Gold, lately Silver`. A game with
  too few reports says `Not enough reports yet`, and one ProtonDB doesn't
  know says `No reports`.
- **Anti-cheat:** only for a game whose anti-cheat is known not to work,
  like `Doesn't work on Linux (Easy Anti-Cheat)`, with **Details**, which
  opens AreWeAntiCheatYet. See
  [The anti-cheat warning](#the-anti-cheat-warning). This row needs lookups
  turned on; the rest of what's saved shows either way.

A GOG or Epic game is rated by the Steam number GOG lists for it, and only
when Steam shows a game with the same title and developer under that number.
When that's missing or wrong, give the game its number yourself, and the
panel says so under the rating: `For Portal 2 on Steam, set by you`. Native
and emulated games have neither row, and no game has them on a Mac. See
[Game details](details.md) for what's looked up, what's sent, and the same
in the terminal.

### The anti-cheat warning

When a game's anti-cheat is known not to work on Linux, wineo asks before it
starts the game from the app:

> **Apex Legends may not work online**
>
> Its anti-cheat (Easy Anti-Cheat) doesn't work on Linux, according to
> AreWeAntiCheatYet. Parts without it, like a story mode, may still run.

**Cancel** holds the focus, and Esc, or B on a controller, cancels too.
**Start anyway** starts the game and is remembered, so that game isn't asked
about again. Cancel isn't remembered. wineo asks again only if the game
turns out to be a different one on the list, say after you change its
[Steam number](#environment-settings), or if it left the list and came back.

Every way of starting from the app asks: Play, Enter, a double-click, a
controller, **Launch** after adding or installing a game, and Play in the
tray or Dock menu, which opens the window to ask. If a Settings page, an
import, or another question is open then, the window says `Close this page
to play.` and nothing starts. Choosing Play again while the question is
showing only brings the window forward.

What you confirm is what starts. If the game, its number, or what its target
runs changes while the question is open or just after you answer, nothing
starts, and a notice says so: `Apex Legends changed, so it wasn't started.`
If it's already running by then, the notice says it's busy.

The warning needs [lookups](#looking-up-game-details) turned on, and goes by
the list wineo last saved, so it never waits for the network and never
keeps a game from starting. Nothing on a Mac is asked about. In the
terminal, `wineo start`, `run`, and `restart` print a line and start the
game; see [Game details](details.md#the-anti-cheat-warning).

### Progress and notes

The **Progress** row says where you are with a game: No progress, Playing,
On hold, Plan to play, Beaten, Completed, or Abandoned. Pick one from its
menu and it's saved right away, like the star. It's the value
`wineo progress` sets. The row shows for games, the same ones that say
Play, and for anything else that already has a value.

Under the details, **Add notes** turns the panel into the notes editor, a
view as tall as the window over the panel, titled with the environment's
name, to write the notes `wineo notes` shows. The rest of the Library dims
until it closes. Once there are notes, the panel
shows their first eight lines with **Edit** beside them, and longer notes
end in `...`.

In the editor, Enter starts a new line and Ctrl+Enter saves. Esc and
**Cancel** close it, asking "Discard changes to notes?" first if the text
changed. Notes hold up to 4,000 characters. A count appears past 3,500,
and past 4,000 it turns to the warning color and **Save** is off until the
text fits. The editor fills the view's height, so a taller window shows more
lines; long notes scroll with the mouse wheel or the arrow keys.

If a save can't finish, the editor stays open with the text and one line
saying why. When the notes were changed somewhere else in the meantime,
like in a terminal, **Reload** takes the stored notes and **Save anyway**
keeps yours.

Closing the window to the tray, or a game starting, keeps the editor and
its text. Quitting with unsaved changes asks the discard question first.
A quit during a save waits for it; if the save takes more than a few
seconds, the prompt says "Still saving notes. Force stop closes without
them."

### Removing

**Remove...** asks first. Its config, art, and playtime go to the trash, like
`wineo rm`. **Also trash the prefix and snapshots** is off by default and
does what `--include-prefix` does; the dialog shows the prefix's path and
size. Native environments have no prefix, so the box isn't there. Remove is
unavailable while the environment is running or busy, or after a lost run
until **Clean up**.

If wine is still running in the prefix, the dialog waits for it to exit,
and **Cancel** stops the removal without changing anything. Once data starts
moving, it can't be canceled. If the removal fails, the dialog gives the
whole reason.

Afterward, a bar at the bottom says what was removed and what was left in
place, with **Undo** for 10 seconds. The timer pauses while the pointer is
over it or **Undo** has focus, and Ctrl+Z works too. Removed environments
can also be restored from the Trash later.

### Checking for problems

**Check for problems** runs `wineo validate` for that environment and shows
the results in the panel, like **Log**. Each problem uses the CLI's message.
A problem with a fix has a checkbox under it, checked by default. Two
problems fixed the same way, like two games missing the same DXVK build,
share one fix, and their boxes toggle together.

**Fix N problems** applies the checked fixes one at a time, so one failing
doesn't stop the rest. Downloads show their progress, and installing
winetricks packages shows "Installing gdiplus (2 of 3)..." with
**Install log**, like Play. **Cancel** stops the running fix and skips the
rest; fixes that already finished stay done. **Force stop** kills winetricks
right away. When the fixes end, the check runs again, and a short summary of
what was fixed, what failed, and what was skipped stays until the next check.

Closing the panel leaves the results; reopening the environment shows its
details. A running batch keeps going and shows its status there.

## Trash

The Trash lists removed environments, newest first, with how long ago they
were removed and whether the prefix went with them. Hover a row for its ID
and anything left in place. The sidebar shows how many entries can be
restored.

- **Restore** brings an entry back under its old name and paths, like
  `wineo restore`. It refuses when something has taken the name or the
  prefix was replaced, and says why on the row.
- **Delete forever**, **Delete entries older than N days**, and
  **Empty trash** prune, like `wineo prune`. Each shows what it will delete
  and asks first, and confirming deletes exactly that list. A prefix left
  in place by a plain remove isn't part of the trash and stays where it is.
  Results for each entry stay on the page until your next action there.
  Pruning can't be canceled.

If a removal, restore, or prune was interrupted, the Trash page shows a
banner with **Recover** for each one, the same recovery as
`wineo validate --fix`, and the sidebar shows a warning dot. Those entries
can't be restored or deleted until they're recovered. Entries wineo can't
verify are listed under **Unreadable entries** (see
[An unreadable trash entry](#an-unreadable-trash-entry)). If the trash can't
be read at all, the page shows the error and **Check again**.

## Checkup

Checkup runs `wineo validate` for everything when you open it: the global
config, templates, every environment, and leftovers from environments that
no longer exist. Problems are grouped like the CLI's report, and healthy
environments aren't listed. Click an environment's heading to open it in
the Library. Fixes, progress, and Cancel work as in the panel, and
interrupted trash work can be recovered here too. An unreadable trash entry
can be deleted here with **Delete this entry** when that's safe. The summary of the last
batch stays until you press **Check again** or fix more, even if the batch
finished while you were on another page.

[Prefixes no environment uses](validate.md#prefixes-no-environment-uses) each
have their own buttons, and fixing problems never touches them:

- **Use again** opens the import on that prefix, where it is, and makes it an
  environment.
- **Move to trash** shows its size, when Windows last changed it, what's in it
  that isn't Windows' own, and which snapshots go along. Then it asks, like
  [`wineo rm --leftover`](trash.md#removing-a-leftover-prefix). wineo reads every
  file before it moves anything, and **Cancel** works until the move starts. If
  you cancel while it reads, the prefix stays where it is, as an environment in
  the Library. The bar at the bottom has **Undo** afterward.

One whose config is missing only has **Use again**. When a prefix can't be used
again or moved, that button isn't there and the page says why.

## Downloads

**Downloads** lists the installed runners, DXVK builds, and vkd3d-proton
builds, each with what uses it: "used by hades, celeste (GE-Proton-Latest)"
or "unused". The uses are the same ones `wineo runners remove` checks; see
[Remove a runner or graphics component](downloads-and-imports.md#remove-a-runner-or-graphics-component).
Directories that aren't usable builds are listed under **Not usable** with
the reason.

With [builds from other launchers](downloads-and-imports.md#use-builds-from-steam-heroic-and-lutris)
on, a read-only **From Steam, Heroic, and Lutris** section follows the
runners, with each build's source and what uses it, like "Steam, used by
celeste". It never offers Delete, and neither does a build in a runners
folder you pointed inside a launcher's own folder. A row whose name hides a
different build elsewhere says so, like "Heroic has a different build".

**Delete** shows only on unused builds. It asks first with how much space
it frees, and refuses on the row if something started using the build in
the meantime. A config that can't be read is skipped with a warning naming
the file, the same as the CLI.

**Download...** picks a provider and a release, newest stable first, with
**Load more** for older ones, then **Install** downloads it with progress
and **Cancel**, like `wineo runners download`, `wineo dxvk download`, and
`wineo vkd3d download`. A canceled download leaves nothing behind; one
canceled after it finished installing stays installed.

**Update all** gets the newest release of every family wineo has a build
of (GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton), by the same rules
as `wineo runners update`. Nothing checks on its own. While it asks
GitHub, the status line reads `Checking for newer builds` with **Cancel**,
and the page's other actions wait; **Cancel** stops between two families.
When nothing is newer it says `Everything is up to date.`, and with
nothing installed `Nothing to update.` Newer builds open **Update downloads**, listing each build and
its size with the build it replaces; **Download** fetches them one after
another (`1 of 2: Downloaded 120 MiB of 498 MiB`), and older builds are
kept. A family that couldn't be checked or downloaded gets its own line in
the page's error line, like `Couldn't check DXVK: ...`, and the rest still
update. Cancel or closing the window stops the current download and skips
the rest; finished builds stay, and the notice names what installed. If a
check answers while the page isn't showing (another section, Settings, or
a flow over it), its dialog and notices are dropped, but its errors stay
for when you come back.

Downloads and deletes keep running when you switch sections, with a spinner
next to **Downloads**. Closing the window cancels a download and waits for a
delete to finish. The list reloads when the page opens and after its own
changes; **Refresh** reloads it after a game exits or a change from the
CLI.

## Art

**Art** in the panel, or **Art...** in the menus, opens an environment's art
page. It replaces the library like a settings page, and **Back** or Esc
returns.

Each kind has a row: the art at its own shape, where it came from
(SteamGridDB with its asset ID, Manual, or None) and its size, and where it
appears:

| Kind | Appears |
|---|---|
| Icon | App menu and desktop entry |
| Grid | The library card |
| Hero | The top of the detail panel |
| Logo | Over the hero, in the panel corner |

- **Browse...** picks a local file, through the desktop's file chooser or a
  typed path when there isn't one. Its contents decide the format, like
  `wineo art set`.
- **Find...** opens the SteamGridDB picker.
- **Remove** deletes that kind's art, like `wineo art rm`.

Changes apply right away. The card, panel, and desktop entry update to
match.

The page belongs to the environment it was opened for. Editing that
environment elsewhere, in its settings, with `wineo set`, or by restoring a
snapshot, leaves the page open and a download under way still lands. If the
environment is removed and another is made under its name, the page closes,
and a change that was under way isn't stored: `` `hades` was replaced.
Artwork wasn't stored. `` An environment from before 1.10 is recognized this
way from its first art change on; until then an edit closes its page, as
before. `wineo art` follows the same rules; see
[Fetching during new and import](art.md#fetching-during-new-and-import).

If `library.toml` can't be read, the page stays open and a change says
`` library.toml can't be read. Artwork for `hades` wasn't stored. `` When an
icon was stored but the environment couldn't be confirmed afterward, it says
the desktop entries weren't updated; a portable folder has no desktop
entries, so it never says that there.

The header shows the SteamGridDB game the art comes from, looked up by its
saved ID, and **Change** searches for a different one, like `wineo art fetch
--search`. Its search starts from the title the card shows, or the
environment name when it has none. Without a key, it shows the ID, and **Find...** and **Change**
are off, with a **Settings** button to add one.

**Showing** switches between the environment and its targets. On a target,
kinds it inherits are dimmed and say "From the environment". **Browse...**
and **Find...** set an override for that target, and **Remove** on an
override reads **Use environment art**.

**Fetch missing**, at the end of the Showing row, fills every kind that
has no art from the header's game, like a plain `wineo art fetch`, and
leaves art you already have alone, manual files included. It always fills
the environment, never a target, and switches **Showing** to the
environment so each kind's result shows on its row, like `No logo artwork
found for Hades`. With no game chosen yet, it opens **Change** first and
fills once one is picked. While it runs, the row shows its progress and
**Cancel**, and the other art buttons wait. A cancel keeps the kinds
already stored. Without a key it's off, like **Find...**.

### Finding art on SteamGridDB

The picker shows every image SteamGridDB has for that kind, as thumbnails
ranked best first. The first is marked **Best match**, and it's the one
`wineo art fetch` would pick. **Load more** shows more rows.

**Filters** reveals switches for **Animated**, **NSFW**, **Humor**, and, for
grids, **Other sizes**: images the ranked fetch leaves out. They're off
each time the picker opens. Images they add are tagged.

Click a thumbnail to see its ID, author, size, style, and score. **Use**, a
double click, or Enter downloads that image and replaces the kind's art,
with progress and **Cancel**. Leaving the page doesn't stop the download.
Closing the window cancels it, and canceled downloads change nothing.

## Running changes

Only one filesystem change runs at a time, including snapshots and portable
copies alongside removal, trash, downloads, and Checkup fixes.
While one runs, the others are unavailable and say what's busy. Games still
start and pages still open. Switching sections doesn't stop it, and its
result is waiting when you come back. Closing the window offers
**Keep working** or **Cancel and close**; the latter cancels what can be
canceled and waits for the rest.

Program runs and winetricks use per-environment workers. They block changes
to their own environment and other registrations sharing its prefix, while
unrelated environments stay usable. Switching pages keeps their workers,
output, and results. Closing cancels every active worker and waits for cleanup.
While it waits, **Force stop** kills what can be killed and closes the window.
Once a snapshot swap or portable publication starts, the app says
**Finishing changes...** and waits; those changes have no Force stop.

The app ends within about 10 seconds of closing, even if something is stuck.
It prints `wineo-gui: gave up after 10 s on` and what it left, and exits 0.
While something is stuck, the window stays on screen, frozen, until then. Work
ended this way doesn't clean up: a write leaves the old file and a stray
`.tmp`, an import leaves its staging folder beside the destination, and a
hook's program keeps running.

## Snapshots

Open **Snapshots** in the sidebar (Ctrl+5), or choose **Snapshots...** from a
Wine environment's Actions menu. Pick an environment, enter a label, then
review **Create snapshot...**. Snapshots require reflinks and exclude external
files, art, and playtime. The page lists labels and creation times in label
order, with Restore, Delete, and Refresh.

Snapshot lists and review reports scroll inside bounded areas. During review,
the list and create form are hidden so the confirmation buttons stay close to
the report. Review details, expanded config text, and completion results are
read-only and selectable; use Ctrl+C for a selection or **Copy** for the whole
report.

Restore reviews the saved and current runner, prefix, and config. Expand
**Show config changes** to read both exact config texts. Restore replaces the
prefix and config, preserving art and playtime. The result retains any old
subvolume path that needs manual removal and offers **Check for problems**.
Desktop entries reconcile on the next run or through Checkup.

An interrupted restore shows **Roll back restore**, even when the ordinary
environment report cannot load. Checkup offers the same fix with its own
confirmation. Batch fixing skips rollback; it only runs when explicitly
chosen by itself. Malformed markers show an error. See [Snapshots](snapshots.md).

## Copy to a portable folder

Choose **Copy to portable folder...** from Actions, type a destination or
browse for one, then Review and Copy. Wine reviews include the prefix,
runner/layout, targets, snapshots, art, playtime, config/templates policy,
external links, and source paths that may need manual changes. Native reviews
copy the registration, art, and playtime; program files stay where they are.

Copies can use full space when reflinks aren't available. Future snapshot
create/restore still needs reflinks. Desktop entries are disabled in the
destination. Collisions and changed reviews require a fresh review; partial
publication errors retain the paths to move aside before retrying.

The result names the destination and the app keeps the current library. Use
**Copy to another folder...** to start another copy. A portable session says
**Copy from the standard library.** See [Portable folders](portable.md).

## Run program and winetricks

Wine Actions offers **Run program...** and **Winetricks...**, including in
portable sessions. Native environments don't show these actions.

Run program accepts a Wine name such as `winecfg`, a Windows path, or a Unix
path that is absolute or begins with `~/`. Browse supplies an absolute path.
Each argument chip is one exact argument, including spaces, and the preview
shows argv. Temporary KEY/VALUE overrides apply only to this run. No shell is
involved, and bare names never resolve against the GUI's working directory.

Exec can run beside a tracked application. It builds a missing prefix and
reconciles components and desktop entries, but doesn't install declared
winetricks verbs, apply target wrappers, register a target, or count playtime.
Output and the exit result stay on the page. Cancel stops only the process
group wineo started; programs handed off to Wine may remain running.
[CrossOver](macos.md#stopping) differs. If the
GUI crashes, the program keeps running and the GUI's locks are released.

Winetricks shows declared verbs as Installed or Missing. **Install missing**
builds a missing prefix and installs declarations without opening the picker.
**Edit in Settings** changes declarations. One-off verbs and Additional
arguments run without changing them; **Open winetricks** opens its own window.
An installer window may open. Cancel and Force stop settle the exclusive run,
and the installed record refreshes even after failure or cancellation.
Completed verbs stay installed; removing a declaration doesn't uninstall it.

## Add, import, and clone

The new-environment review groups Application, Source, and Runtime details
as applicable, with warnings and missing prerequisites below. Long paths
remain complete. On every Add, import, and clone step that can go back,
Back sits at the top and the forward action (Next, Review, Import, Create,
Clone) in a strip pinned at the bottom, so both stay reachable in a short
window while the content scrolls between them.

**Add** opens a compact overlay for **New environment**, **Import prefix**,
**Import from Heroic**, **Import from Steam**, **Import from GOG**,
**Import from Epic**, or **Add emulated games**, keeping the library visible
behind it. The same choices are available when the library is empty. Back preserves entries;
leaving an initial draft returns to Add choices and asks before discarding
edits.

New environment opens on a choice page with five rows in two sections,
**Windows** (Run an installer, Existing install, Empty) and **Native Linux**
(Existing install, Empty), each its own grouped surface under its heading. Pick one with a click, the arrows and Enter, its number
key, or Ctrl+Enter on the focused row. Details is titled with the pick, like
"New environment - Windows installer", and **Back** returns to the choice
page with the draft kept and that row focused. Picking
another row keeps the Name and environment name, but clears the path, since
an installer and a program are different files. Back from the choice page
asks before discarding a draft only if you typed or changed something on
Details; the row you picked and the art checkbox don't count.

Details has no separate review page. A **Summary** at its bottom shows the
Application, Source, and Runtime rows and any notes, checked on its own
when Details opens and a moment after you stop typing. While a check runs,
the last Summary stays in place, dimmed, under "Checking...". **Create** is
pinned at the bottom left, and stays off with the reason beside it while a
check runs, while a runner or component is missing, or while a field needs
fixing; reasons for fields you haven't touched yet ("Enter a name") stay
quiet. Once it's ready, the notes that change what Create does, like
registering an existing prefix in place, show beside it. Downloads run on
their own page and come back to Details, and the finished page's **Back to
details** returns there with the draft.

Installer setup sets up DXVK and
vkd3d-proton in the prefix before the installer runs, then scans installed
programs once it's done, even if it exited with an error, so you can choose
the program to run rather than registering the installer. **Choose a
target** has Back alone at the top, which skips the target like **Skip for
now**, and keeps **Confirm** and **Skip for now** pinned at the bottom left
while the program list scrolls. Confirm stays off until a program is
chosen, and its reason, or a failed add, shows beside it. Adding a target and cleaning up the
installer can't be canceled, so their progress page shows no Cancel. A canceled
installer keeps the environment and skips the scan: `Installer canceled. Add
a target in Settings.` The **Name** is saved as the game's title, so its
card shows it, and it names the desktop entry. It follows the title rules
(at most 120 characters, no control characters), and a Name that breaks
them is refused with the reason. The environment name is derived from it:
lowercase, with spaces and punctuation turned into dashes, accents folded,
and apostrophes and trademark symbols dropped, so "Assassin's Creed:
Origins" becomes `assassins-creed-origins`. The derived name shows under
the field; **Edit**
lets you choose a different one, up to 64 characters; cleared, it shows
the derived name as its placeholder. When that name belongs to an existing
environment, **Open existing environment settings** opens it, asking first
only if you've changed anything besides the name. The installer log can
be selected and copied like the panel's log. When the chosen runner isn't
installed, the Summary offers **Download GE-Proton** or **Download
Proton-CachyOS**. It already shows what that Proton build will use, 64-bit,
the prefix it adopts, and the template components Proton leaves out, so
only the runner row changes after the download. Prefix imports can copy a Wine prefix or Proton
compatdata, or register it in place. Details asks **Game** or **Software**,
with Game picked to start, and Review shows the answer as "Game or software:
Game". A game gets the `game` tag; software gets none. **Set up targets** opens Settings' Add
target editor after import. Target setup can be skipped and done later.

Heroic import discovers native and Flatpak configs, and supports manually
added Windows and Native Linux games. Games appear as a poster grid using the
posters Heroic already cached, with a title placeholder where Heroic has
none, so opening the picker makes no network requests. Click posters to
select them, or use **Select all** and **Select none**; arrow keys, Space,
Ctrl+A, and Enter work too. Those buttons and **Import** stay pinned at the
bottom while the title and posters scroll. Already imported and unsupported
games are dimmed with the reason under the title. **Import 1 game** opens an editable
review; importing several opens a batch review with per-game results. A
game's Heroic poster becomes its grid art, shown as a prefilled pick marked
**From Heroic** in the single review, where **Remove** lets SteamGridDB fill
it instead. The review opens at the top and only calls out anti-cheat that
won't be imported, anything that blocks the import, and other games sharing
the prefix when it's used in place. While importing, the status names the
game and its phase, such as checking or copying the prefix with a file count,
with "(2 of 5)" in front during a batch. Imports and clones do not launch
automatically.

Steam import shows the installed Steam games that aren't imported yet as a
poster grid, using Steam's cached posters, with the same selection controls
as Heroic import. With a [Steam Web API key](steam.md#owned-games), games
you own but haven't installed follow, dimmed, after **Getting owned
games...**; they import the same way and show **Not installed** instead of a
size. **Refresh** fetches the owned list again. Without a key, the page says
`Add a Steam Web API key to see uninstalled games.` with **Open Settings**,
which goes to the key. When the list can't be fetched, it says `Couldn't
refresh owned games: REASON` and uses the saved list, or `Couldn't get owned
games: REASON` when there isn't one. Steam's own tools are left out, and a game Steam is
updating is marked **Updating in Steam**. Importing one game asks for its
environment name, which defaults to a slug of the title. The review lists
each game with its source, `game` tag, and Steam's cached art, and the
finish page counts the results like `wineo import steam --all`: `Imported 1
of 2 games.` In a portable folder it refuses: `Steam games can't be imported
into a portable folder.`

**Import from GOG** shows every GOG game you own, as tiles, to install or
to move from Heroic like `wineo import gog` (see [GOG games](gog.md)).
Logged out, it offers only the games Heroic installed and says to log in.
Games already in wineo say `Installed as NAME.` or `Already migrated as
NAME.`, an install that stopped before its environment was saved shows
`Install didn't finish` and can be finished, and games
Heroic installed say `In Heroic`. Heroic's issues, and entries Heroic can't describe, or a
game two Heroic configs put in different folders, show as issues instead of
disappearing. A game both a native and a Flatpak Heroic list in one folder
shows once. Each tile shows the game's poster: its library art when wineo
already has it, otherwise GOG's box art, downloaded once and cached.

Picking a game you own opens the install review: the environment it
creates, the folder (with **Browse...**), the platform when GOG offers
both, the track (**Galaxy** or **Offline installer**) when a Windows game
can install either way, the language (the setting, or one you type; Enter
checks it), a runner and arch for Windows, the version, and the DLC you
own. From offline installers it also shows the language it actually
installs in, the download size, and an estimate of the installed size; on
Galaxy, the support files, the setup steps, and the build's exact size.
When GOG can't say whether it has a Galaxy build, both tracks are offered
and the error shows, so **Offline installer** still works. **Install**
stays off until the review matches what you've typed. Then come download
and install progress, with **Cancel** and
**Force stop**, then the result. A Windows game whose info file names no
program offers a list of the programs it installed, the game's own folder
first. Back from the result returns to the library with the game
selected.

Picking a game Heroic installed opens a review: the environment it attaches to or
creates, the folder, track, version, language, DLC, and for a new Windows
environment the prefix (Heroic's, kept where it is) and a runner choice
with the same copy and download offers as Heroic import. When another
Heroic config also listed the game, a **Heroic** row says which one was
used. **Migrate** moves it, then adds GOG's playtime and art like the CLI,
whose problems are warnings that never undo the move. Back, the leave
prompt, Cancel, and closing the window during work behave like Heroic
import; a cancel after the move keeps it and skips what's left of the
playtime and art. In a portable folder the page says GOG games live in the
host library.

**Import from Epic** (**Choose an Epic game**) shows every Epic game you own
as tiles, like `wineo import epic` (see [Epic games](epic.md)). A tile says
`Not installed`, `Install didn't finish`, `Installed`, or `Downloaded, but
no environment owns it.`; a game wineo can't install says why, like `Needs an account at another launcher` or `No
Windows build`, and can't be picked, nor can one that's installed. Logged
out, the page says to log in to Epic in Settings; without Legendary it shows
the saved list. Picking a game opens **Review Epic install**: the
environment it creates, the **Folder** (with **Browse...**; new games go
under Settings' **Games folder**), **Runner** and **Arch** (from the
`gaming` template, as in the CLI), any DXVK or vkd3d-proton **Downloads**, a
**Gamemode** row when gamemode isn't installed, the version, each DLC, and
the download and installed sizes, with any warnings about
anti-cheat, an ownership token, or a prerequisite installer. **Install**, or
**Finish install** for one that didn't finish, downloads the game and its DLC
with progress (`Downloading 2 of 3: 37%`); **Cancel** then **Force stop**
stop it, and installing again resumes. Without Legendary the page first
offers to download it, as Settings does. Closing the window during an
install asks first. **Back to library** selects the new game.

**Add emulated games** imports games that run in an emulator, like `wineo
import roms` (see [Emulated games](emulators.md)). It lists the emulators
wineo found, then **Other...** for one wineo knows that runs from a file,
like an AppImage, and **Custom** for any other emulator, with its command,
arguments, file types, and an optional system. A Windows program is refused
there as it is in the CLI. Next comes the folder of games, or a single
game's file. For RetroArch, the core page lists the installed cores that
play the files, and is skipped when only one does. When some files could
belong to more than one system, a page asks which. The games then show as a
grid with the same selection controls as Heroic import, already imported
ones dimmed, with **Start in fullscreen** when the emulator has it and the
SteamGridDB art checkbox. The review lists the Source, the system `Tags`,
the emulator, and the fullscreen, desktop, and art choices, and the finish
page counts the results like the CLI. Back from the finish page selects the
game's card when you imported one game. In a portable folder it refuses:
`Emulated games can't be imported into a portable folder.`

New environment has no art step. With a SteamGridDB key and at least one
kind on under **Art to fetch**, Details shows **Fetch art using the top
SteamGridDB match**, on until you turn it off; changing it doesn't count as
an edit. Without a key it says to add one in Settings or choose art after
Create, and with every kind off it says Art to fetch is off. The fetch runs
once the environment is registered, after the target step when the installer
asks for one: **Getting artwork** shows "Fetching artwork..." above the
creation log, and **Skip**, Back, or Esc stop it before anything more is
written. A search that's already under way finishes first, which takes at
most 10 seconds. The desktop entry is refreshed afterward so its icon uses
the new art. Closing the window during the fetch doesn't ask, and stops it.
A failed fetch shows on the finished page with **Retry artwork** and **Skip
artwork**. Retry keeps the environment the flow created: editing it during
the fetch, in its settings or with `wineo set`, doesn't stop the art from
landing, and a Retry never moves to an environment made since. If the
environment was removed and made again under the same name meanwhile, the
page says `` `hades` was replaced. Artwork wasn't stored. `` and offers only
**Skip artwork**, which leaves the new environment's desktop entries alone.
The target step does the same before it writes: `` `hades` was replaced.
The target wasn't added. `` When `library.toml` can't be read, the page says
so and Retry stays. The finished page's **Choose artwork...** opens the new card's
Art page, without launching it.

Import prefix works the same way: the same checkbox and notes on Details,
and the fetch runs once the import is registered, searching for the Name as
typed, with **Skip**. The import refreshes the desktop entry either way. If
the fetch or the entry fails, the page says which, with **Retry artwork**
and **Skip artwork**; Retry fetches again only if the fetch itself failed.
A replaced environment offers only Skip, as in New, and neither button
touches its desktop entries. If the art went in but `library.toml` couldn't
be read for the entries, the page says the desktop entries weren't updated:
Retry tries them again, and Skip leaves them as they are.
The finished page lists what the fetch couldn't find and offers **Choose
artwork...** beside **Set up targets**; local art files go through the Art
page's **Browse...**.

Heroic's single-game import shows clickable poster, icon, hero, and logo
previews. Click a placeholder or preview to browse for a
file; use **Remove** to drop it. File paths are an optional fallback.
Manual files work without a SteamGridDB key or network access. Fetching uses
the global **Art to fetch** switches: after you search and choose a match,
each enabled kind downloads right away and appears in its tile, and the
import stores those images without downloading them again. Local files can
be mixed with fetched art, and the local choice wins for that kind. If
artwork fails after registration, retry or skip it; an environment replaced
meanwhile offers only Skip, and its desktop entries are left alone. A bulk
import skips the desktop entries of a game replaced during its art and says
so in that game's notes.

Windows creation keeps runner, architecture, and prefix overrides under
**Additional wine options**. The architecture list starts with **Use
template or global default**, which clears an override. Picking a template tagged `game` shows a card
under the Template picker, until it's answered once: "Use Proton and Wine
builds from Steam, Heroic, and Lutris too?" with **No** and **Yes**. The
answer is saved and the runner choices refresh in place. Heroic import asks
the same at the top of its details step, and **Yes** uses Heroic's runner
where it is instead of copying it. Runners from other launchers read like
"GE-Proton11-3 (Steam)" in pickers and reviews. The card never shows in a
portable folder. Selecting a template shows a compact summary
of the settings it changes. Native creation hides the Wine-only controls.

The new environment finish page has an unchecked **Launch it when this
page closes** option when a playable target is ready. If checked, leaving for
the library or Settings launches that target once. Closing the application
does not launch it.

The GUI offers contextual runner and component downloads when a flow needs
them. It asks before downloading and shows progress; completed downloads
stay installed if the flow is later canceled. While a create, import, clone,
download, or installer operation is active, closing the window offers
**Keep working** or **Cancel and close**. Cancellation waits for cleanup and
offers **Force stop** while waiting.

## Settings

The panel's **Settings** button opens an environment's page, which replaces
the library until you press **Back**. **Settings** in the sidebar opens the
global page, which stays open until you pick another sidebar section.

Edits collect on the page, and the bar at the bottom counts them.
**Save** writes them the way `wineo set` does, with the same checks, and
keeps the file's comments and formatting. **Revert** throws them away.
Leaving with unsaved edits asks first. While a save runs, the controls are
locked, since installing DXVK or vkd3d-proton can take a moment. The bar
then says what changed, and whether a running game picks it up the next
time it starts.

If the file changes on disk while the page is open, from the CLI or an
editor, the page reloads on its own when you have no edits. With edits, the
bar says so, and **Reload** replaces them with what's on disk.

A config that can't be read shows its error and an **Open config file**
button, and the page reloads once the file is fixed.

### Environment settings

- **Card:** the **Title** the library card, the panel, and the poster-only
  overlay show. Leave it empty to use the desktop entry's name or the
  environment name, which the field shows as its placeholder. It is trimmed,
  at most 120 characters, with no control characters; Save stays off until
  it fits.
- **Game details:** a Wine or Proton game that didn't come from Steam has a
  **Steam number** field, for the number in the address of the game's page
  on Steam. With it, the game gets that Steam game's
  [rating and anti-cheat warning](#game-details), and its details too if it
  has no store of its own. Type the number and press **Check** or Enter:
  wineo asks Steam and shows the game's title with **Use this**. If Steam
  doesn't show a game with that number, it says so and still offers **Use
  this**; a number that belongs to something other than a game isn't
  accepted. If Steam can't be reached, the field says `Steam couldn't be
  asked, so this number wasn't checked.` and offers **Use it anyway**. With
  lookups off the button is **Use this** from the start, and the number is
  saved unchecked. A saved number shows as `For Portal 2 on Steam, set by
  you` with **Clear**. It saves at once, apart from the page's Save and
  Revert. A Mac has the field for CrossOver games, for their details.
- **Runner:** the runner, from the installed ones, the system wine, and
  aliases like `GE-Proton-Latest`. Switching between Wine and Proton is
  refused, since their prefixes aren't compatible. Arch is shown but can't
  change once the prefix exists.
- **Launch:** gamemode, MangoHud, and Wayland follow the global config
  until you flip them. The label says where the value comes from, and
  **Reset** goes back to following it. Gamescope is a plain switch, since
  there's no global gamescope. Turning it off forgets its fields when you
  save, but the page remembers them until you leave, so flipping it back on
  restores them.
- **Dolphin** or **RetroArch:** the game's own settings in its emulator:
  Resolution (Dolphin only), Renderer, Aspect ratio, and VSync. **Default** uses
  the emulator's own. **Extra options** are name and value rows for any other
  setting, by the emulator's own name. A note under the heading says which file
  the names come from, with an example. A setting the emulator can't use, from a
  config edited by hand, says why and can be cleared. A game in another
  emulator shows the section only while it has one to clear. See
  [Settings for one game](emulators.md#settings-for-one-game).
- **Components (Wine only):** DXVK and vkd3d-proton, each None, Latest, or
  an installed build. vkd3d-proton needs DXVK. On Proton they're off, and a
  leftover value gets a **Remove** button.
- **Winetricks (Wine only)** and **Tags:** chips. Type one and press Enter
  or **+**.
- **Environment variables:** name and value rows. `WINEPREFIX` is refused
  in Wine environments, since wineo manages it.
- **Hooks:** **Before launch**, **Once started**, and **After exit**, one
  line each, run with `sh -c`. A hook is saved exactly as typed, and
  clearing a field removes it. A hook written over several lines in the
  config shows as "Set in the config (several lines)." and a save leaves
  it alone. Targets with their own hooks are named here and on their
  card; edit those in the config. See [Hooks](hooks.md).
- **Targets:** a card per target with its exe, arguments, working
  directory, desktop entry and its name, and whether it's the default. Its
  gamemode, MangoHud, Wayland, and gamescope follow the environment until
  you flip them, like above. **Edit here** copies the environment's
  gamescope settings into the target, since a target's gamescope replaces
  the environment's whole table. **Add target** offers the programs
  installed in the prefix, like `wineo setup`, or a typed path. **Browse...**
  opens a file picker for the executable and working directory. **Remove**
  says which desktop entry and art go with the target first. Targets can't
  be renamed, and a removed name can be used again after saving.
- **Advanced:** the prefix path, and the game id and store protonfixes use
  (Proton only). The Heroic id and the kind are shown but can't change.
  It shows only with **Show advanced settings** on (see
  [Global settings](#global-settings)). With the switch off, a Wine
  environment's page ends with a **Show advanced settings** button, which
  turns the switch on, shows the section, and puts the cursor in
  **Prefix**. A native environment's section only has text to read, so it
  hides with no button. A refused write of the switch shows its error under
  the section's heading.

Native environments only show what they can use. A Steam game's page has
only **Tags**, **Title**, **Desktop entry**, and **Hooks**, since Steam
owns everything else. Its **Title** is read-only: it shows the saved fallback, or
**Not set**, and says it's used when Steam doesn't know the game. The card
keeps Steam's own name. Paths typed on the page
have to be absolute or start with `~/`, except inside a portable folder.

Long runner names shorten in the middle to keep dropdowns on one row.
Hover the selected runner to see its full name.

### Global settings

The global page has five tabs under its title: **General**,
**Appearance**, **Controller**, **Stores**, and **Advanced**. It opens on
General, except when another page sends you to a key row, which opens it on
that row's tab with the row in view: **Open Settings** from the Steam
import's missing key opens Stores, and **Settings** on the Art page opens
General at the SteamGridDB key. Switching tabs keeps your
edits, and one Save and Revert footer covers every tab. Each tab remembers
how far it's scrolled while the page is open. In a narrow window the tabs
wrap onto more lines.

**General** holds:

- **Desktop:** **Show a tray icon** (on by default), **Closing the
  window** (**Quit**, the default, or **Keep running in the tray**), **When
  something starts** (**Keep the window open**, the default, or **Hide to
  the tray**), and **When everything stops** (**Bring back a hidden
  window**, the default, or **Always show the window**). The last three
  need the tray icon. See [The tray icon](#the-tray-icon).
- **Coverflow:** **Open coverflow in full screen**, off by default. See
  [Full screen](#full-screen).
- **Launch defaults:** gamemode, MangoHud, and Wayland for every
  environment that doesn't set its own.
- **Art to fetch:** independent Icon, Grid, Hero, and Logo switches for
  `new` and `import`. Turn all four off to disable automatic fetching.
  Below them, the **SteamGridDB key** row holds the art API key. It works
  the same way as the Steam key's row on Stores,
  checked with SteamGridDB and saved like `wineo art key`, outside the Save
  bar. With `WINEO_STEAMGRIDDB_KEY` set, the row says it overrides the
  saved key. See [The SteamGridDB key](art.md#the-steamgriddb-key).
- **Game details:** **Look up game details**, which is your answer to the
  [Library's question](#looking-up-game-details) and takes effect when you
  save. On, wineo looks up descriptions, genres, and ratings for your store
  games, and the note under the switch says what's sent where. Off, it asks
  nothing, stops a lookup that's running, and keeps what it already saved.
  While a lookup runs, its progress shows here too, and so does a line
  when a site asked wineo to slow down or can't be reached, with the time
  it's asked again, or one saying that looking up has stopped until wineo
  restarts. In a portable folder the switch can't be changed, and nothing
  is looked up.
- **RetroArch:** **Quit RetroArch when its game closes** (on by default),
  so a RetroArch game's playtime ends when you close the game. See
  [Quitting with the game](native.md#quitting-with-the-game) for the trade-off.

**Controller** holds **Use a controller in the Library**, on by default,
and the names of the connected controllers, or "No controller found."
Under it, **Show button hints**, on by default, shows the bar of button
hints at the bottom of the Library, and the badges on the game panel's
buttons, while a controller is in use; off, neither
shows. Then **Use a GameCube adapter**, off by default, reads Nintendo's
GameCube adapter; the list then shows its controllers as "GameCube
controller (port 1)", or a line about the adapter when wineo isn't reading
it or it has no controller plugged in (see
[GameCube adapter](#gamecube-adapter)). **Controller type** says what's
printed on your buttons when wineo guesses wrong, **Last button pressed**
shows how wineo reads the one you just pressed, and **Confirm with the bottom
button on Nintendo controllers** swaps A and B there (see
[Nintendo and other layouts](#nintendo-and-other-layouts)). All of these are
locked while the first switch is off. Below them, each controller action has a row showing its button. Click a
row, or press Enter or Space on it, and it says "Press a button..." for 5
seconds; the next controller button takes the action. A button another
action had swaps with it, so every button stays used once. Any key, click,
second click on the row, or switch to another tab stops waiting. **Reset to
defaults** puts every button back, and leaves the type and the swap alone.
The rows save with the Save bar to
`[input.buttons]` in `library.toml` (see [config files](config-files.md)).
See [Controller](#controller).

**Stores** holds the Steam, GOG, and Epic sections.

**Steam**: **Import new Steam games automatically**, off by default, skips the
[banner](#new-steam-games) and imports new installs with the same defaults as
`wineo import steam --all`. It covers what the banner is offering when you turn
it on, and never the games you already have. It's off in a portable folder or
with no Steam, and the row says why.

Below it, the Steam Web API key that lists
[owned Steam games](steam.md#owned-games) shows where it comes from:
"From WINEO_STEAM_KEY", "Saved in the keyring", "Saved in a plain text
file" with its path, or "No key". The key itself is never shown. The row
shows where to get a key: <https://steamcommunity.com/dev/apikey>.
**Set key...** takes the key in a masked field, checks it with Steam, and
saves it to the keyring, or to a plain text file with a warning when
there's no keyring. **Remove key** deletes the saved key. Only the one that
applies shows: **Set key...** with no key, **Remove key** with one saved,
and both while the variable's key could hide a saved one. Both apply right
away, outside the Save bar, and don't count as edits. You can leave the
page while one runs, and its result shows when you come back. With
`WINEO_STEAM_KEY` set, the row says it overrides the saved key.

**GOG**: **Games folder** (with **Browse...**) and **GOG language** (a
locale tag like `fr-FR`) set where and in what language games install; they
save with the Save bar, and a portable folder leaves them alone. Then the
GOG username you're logged in as, or the account number until wineo has
looked the name up. **Log in**, shown while you're logged out, opens GOG's
login page in your browser and shows its address with **Copy link**, then a
masked **Address** field for the address of the page you land on, like
`wineo import gog --login`; what you paste is never shown or logged. **Log
out**, shown while you're logged in, removes the login and that account's
owned-games list. Both run outside the Save bar, and their result shows if
you leave and come back. The section works in a portable folder too.

**Epic**: **Account** shows who's logged in, and **Legendary** which copy
is in use: `downloaded by wineo`, `from [epic] legendary`, or `on PATH`,
with its version, or why none can run. **Log in** opens Epic's login page
in your browser with **Copy link**, then a masked **Code** field for what
the page shows, like `wineo import epic --login`; what you paste is never
shown or logged. Without a usable Legendary, it first asks `Epic needs
Legendary 0.21.1 (3 MB, from its GitHub releases). Download it?` with
**No** and **Yes**, then shows progress and **Cancel**. **Log out** removes
the login. All three keep going if you leave the page, and their result
shows when you come back. In a portable folder, Log out is refused, since
Epic games live in the host library. Epic installs use the GOG section's
**Games folder**.

**Advanced** starts with **Show advanced settings**, off by default. With
it off, the tab shows only the switch and what it covers. With it on, it
holds:

- **New environments:** the runner and arch `wineo new` uses, whether to
  use **Builds from Steam, Heroic, and Lutris**, and where prefixes, runners,
  DXVK, and vkd3d-proton builds go. The builds switch is off until it's
  answered, and is disabled in a portable folder. Empty root fields show
  the default locations for the current XDG or portable setup.
- **Runs:** how long `stop` waits before killing a game, and how big a log
  gets.
- **Environment variables** for every launch.

The switch applies at once, outside the Save bar, and doesn't count as an
edit, so **Revert** and **Reload** leave it alone. It's saved as
`[view] advanced_settings` in `library.toml` (see
[config files](config-files.md)), the way the Library's sort and zoom are,
and closing the window waits for the write. Other open windows pick it up
the next time they start. It also shows or hides the environment page's
**Advanced** section.

It can't be turned off while Advanced has something unsaved: an edit, a
variable row with a problem (it says "Save or revert advanced changes
first."), or a new variable typed but not added ("Add or clear the new
variable first."). It's also disabled while a save runs and behind the
leave prompt. When `library.toml` refuses the write, the switch stays where
you put it until the app closes, and the error shows under it, with
**Open Checkup** when Checkup can repair the file. The next write that
lands clears it.

Every tab ends with the version, like `wineo 1.5.0`, the same line
`wineo --version` prints. A build that isn't a tagged release adds which
commit it is, like `wineo 1.4.1+12.g7e952c93` (12 commits past v1.4.1),
with `.dirty` when it was built with uncommitted changes, so a problem can
be matched to the exact build.

### Appearance

The **Appearance** tab picks the app's colors (plan
0057). Picking a theme repaints the app right
away, so you can try a few before you **Save**; **Revert**, or leaving and
choosing **Discard**, puts back what was saved. Theme edits count in the
same bar as the other tabs' edits, and one **Save** writes them all.

- **Follow the system**, on by default, switches with the desktop's light
  or dark mode. It shows a **Dark theme** list and a **Light theme** list,
  and the app uses whichever matches. Turned off, one **Theme** list holds
  every theme, each marked Dark or Light, and the app keeps it whatever the
  desktop does. Turning it off starts that list on the theme showing, so
  nothing changes on screen.
- The built-in themes are Midnight and Daylight (the defaults), Cellar and
  Cellar Light, High contrast, Dracula, and Catppuccin Macchiato and Latte.
  Each row shows a swatch, the name, and a line about it.
- **Colors** shows the nine colors of the theme showing. Built-in themes
  are read-only; **Copy to a custom theme** makes an editable copy, named
  "<Name> copy", and picks it in place of the original. A custom theme has
  a hex field per color ("Invalid color: use #rrggbb." for a bad one, which
  isn't applied), and **Rename** and **Delete** beside its name. Deleting a
  theme that's in use goes back to Midnight or Daylight. A theme a newer
  wineo made is read-only, but you can still copy it.
- **Improve readability**, off by default, raises the contrast of text
  colors that need it, in any theme. Dracula's muted text and several of
  Catppuccin Latte's colors change; the wineo themes and Macchiato already
  pass. Swatches show the colors you'll get.
- **Accessibility** holds four rows. Like a theme, each applies as you
  pick it and **Save** keeps it.
  - **Interface size**, from 100% (the default) to 200%, scales everything
    together: text, buttons, rows, menus, posters, and the panel. It stacks
    with the desktop's own scale and with the grid's zoom. The window keeps
    its size on screen, so a bigger interface shows fewer columns.
  - **Font** lists the installed sans and serif families, each drawn in
    itself, with **Noto Sans (built in)** first. A family that can't draw
    its own name, like one with no Latin letters, shows its name in the
    built-in font instead, in the list and on the button. Type to search;
    the arrows or Tab move through the list and Enter picks. Bold text uses
    the family's own semibold or bold, or its regular weight if it has
    neither, so it never comes from another font. Monospace text keeps the
    system's font. A family that's been uninstalled falls back to the
    built-in font.
  - **Language**: **Follow the system** (the default), English, English (UK),
    English (Pirate), English (Shakespearean), or English (Engwish) (plans
    0075, 0084, and 0091). Picking one switches the whole app at once, and **Save**
    keeps it. When `WINEO_LANGUAGE` names a language
    wineo has, the row is locked and says the variable overrides it. A
    saved tag this version has no catalog for shows as "<tag> (not in this
    version)" and is kept. See [Languages](languages.md) for how the
    language is chosen and what stays English.
  - **Motion**: **Follow the system** (the default), **Full**, or
    **Reduced**. Follow the system uses the desktop's animation switch and
    picks up a change without a restart. Reduced snaps everything that
    moves (the grid, zoom, the panel's slide, the layout switch, the star)
    and keeps the fades; the busy spinner still turns.

Copies, renames, color edits, and deletes all wait for **Save**, which
writes the theme files first, then `library.toml`, then removes deleted
themes. Custom themes live in
[`themes/`](config-files.md#custom-themes) as plain TOML files you can
share. If a save can't write `library.toml` because it's damaged, the bar
offers **Open Checkup**; one from a newer wineo says to update instead.
The edits that didn't land stay, so you can save again after fixing it. If
`library.toml` or a theme file changes on disk while you have Appearance
edits, the bar says which, and **Reload** takes what's on disk.

## Keyboard

On a Mac, use Cmd where these tables say Ctrl.

| Key | Does |
|---|---|
| Arrow keys | Move between cards or rows; Up and Down cross section headers to the nearest card above or below |
| Ctrl+L | Switch to the next layout: list, grid, coverflow (Library only) |
| Home, End | Go to the first or last game (Library only) |
| PageUp, PageDown | Move a screenful of rows, or of covers in coverflow (Library only) |
| F11 | Full screen, or back to a window |
| Enter | Open the panel, or play when it's open (only for a card that's shown) |
| F | Add the selected card to favorites, or remove it (only for a card that's shown) |
| Space | Mark or unmark the selected card, when no button or field has focus (Library only) |
| Ctrl+A | Mark every game in view, skipping collapsed sections, unless the search or log has focus (Library only) |
| R | Pick a shown game at random, as the dice does (Library only) |
| Shift+F10 or Menu | Open the focused dice's menu (Library only) |
| Esc | Close the log, version picker, results, or Tags list, then clear the marks, then close the panel, then clear the search |
| `/` or Ctrl+F | Search, or open the search field when search is an icon |
| Ctrl+N | Open Add (Library only) |
| Ctrl+= or Ctrl++, Ctrl+- | Make the posters bigger or smaller (Library grid only) |
| Ctrl+0 | Posters back to the usual size (Library grid only) |
| Delete | Remove the selected environment, asking first (on the details) |
| Ctrl+Z | Undo a removal while its bar shows |
| Ctrl+1, Ctrl+2, Ctrl+3, Ctrl+4, Ctrl+5 | Library, Trash, Checkup, Downloads, Snapshots |
| Ctrl+, | Global settings |
| Down (in the search) | Back to the cards |
| Tab, Shift+Tab | Move focus through the toolbar from Add to the layout switch (then the zoom slider and titles button in the grid), then section headers while grouped, then panel actions |
| Left, Right, Space, Enter (on the layout switch) | Left goes to the layout before, the others to the next |
| Enter, Space (on a section header) | Collapse the section, or open it |
| Left, Right (on the zoom slider) | Make the posters smaller or bigger |

The mouse Back button does whatever Esc does on the current page, here and
in every table below. Forward does nothing.

In the Sort menu, the Filters popup, the dice's menu, and the marked games'
Tags list, which take every key while open:

| Key | Does |
|---|---|
| Enter, Space (on Sort or Filters) | Open the menu under its button, on the current choice |
| Arrow keys, Tab, Shift+Tab | Move between rows |
| Enter, Space | Pick a sort, or toggle a check box or tag |
| Enter (in the Tags list's field) | Add the typed tag to every marked game |
| X (in Filters) | Exclude the focused store, platform, progress value, or tag, or turn it off if it's checked or excluded |
| Enter (in a preset's name field) | Save the view as that preset, or rename it |
| R, Delete (on a preset) | Rename it, or delete it after asking |
| Shift+F10, Menu, right-click (on a preset) | Show Rename and Delete under it |
| Esc | Close a preset's name field or question first, then the menu, going back to its button |

In the panel's Progress menu:

| Key | Does |
|---|---|
| Enter, Space (on the Progress button) | Open the menu on the current value |
| Arrow keys, Tab, Shift+Tab | Move between values |
| Enter, Space | Pick the value and save it |
| Esc | Close the menu, leaving the panel open |

In the panel's Actions menu, which opens on its first entry:

| Key | Does |
|---|---|
| Up, Down, Home, End | Move through the entries |
| Enter | Choose the entry |
| Esc | Close the menu, leaving the panel open |

In the action bar's Progress menu:

| Key | Does |
|---|---|
| Enter, Space (on the Progress button) | Open the menu |
| Arrow keys, Tab, Shift+Tab | Move between values |
| Enter, Space | Give every marked game the value |
| Esc | Close the menu, keeping the marks |

A key held down after it picks from or closes a Library menu does nothing
more until you let go, so a held Enter can't start a game and a held Esc
can't clear the marks.

In the notes editor:

| Key | Does |
|---|---|
| Enter | Start a new line |
| Ctrl+Enter | Save |
| Tab, Shift+Tab | Move between the editor and the buttons |
| Esc | Cancel, asking first if the text changed; in that question, keep editing |

Ctrl+Z does nothing while the notes editor is open: the editor has no undo,
and it doesn't restore a removed game either.

In the choice lists on **Add**, New's choice page and program list, the
Heroic and GOG lists, and the version picker:

| Key | Does |
|---|---|
| Up, Down | Move between rows, stopping at the first and last |
| Enter, Space | Choose the row |
| Tab, Shift+Tab | Walk through the rows with the dialog's other controls |
| Ctrl+Enter | Submit the dialog, without choosing the row |

The first row has focus when a list appears, and **Add**'s 1 to 7 and New's
1 to 5 keys still work with a row focused. On New's choice page, the
emulated import's emulator, core, and system pages, and Heroic's Sources
page, Ctrl+Enter opens the focused row, since those pages have nothing else
to submit. On Sources with no row focused, it opens the typed config folder
path, or the only source when there is just one. Coming back
from Details lands on the row you picked. Holding a number key, Esc, or
Ctrl+Enter in Add or an import flow acts once, so it can't run on through
the following pages. The version picker has nothing to submit, so Ctrl+Enter
does nothing there. A runner offer's **No** and **Yes** work like rows: Enter or
Space answers, and Ctrl+Enter submits without answering.

In the SteamGridDB picker:

| Key | Does |
|---|---|
| Arrow keys | Move between thumbnails |
| Enter | Use the selected image |
| Esc | Back to the Art page |

On a settings page:

| Key | Does |
|---|---|
| Ctrl+S | Save |
| Tab, Shift+Tab | Move between the tabs, fields, switches, dropdowns, and buttons, scrolling to each |
| Enter, Space | Flip a switch, press a button, or open a dropdown |
| Left, Right (on the tabs) | Move to the previous or next of General, Appearance, Controller, Stores, and Advanced, and select it |
| Down (on the tabs) | Go into the page, to its first control |
| Up (on the first control) | Go back to the tab |
| Enter, Space (on an environment's Show advanced settings button) | Show Advanced and move to Prefix |
| Esc | Leave the field, then an environment's page, asking first if there are edits |

In an open dropdown:

| Key | Does |
|---|---|
| Up, Down, Home, End | Move through the list; Up and Down open a closed one too, except Up on a tab's first control |
| A letter | Go to the next choice that starts with it |
| Enter, Space | Pick |
| Esc | Close it and change nothing |
| Tab, Shift+Tab | Close it and move on |

**Font** has a search field instead: letters and Space search, and Tab moves
through the list.

In an Add, import, or clone flow:

| Key | Does |
|---|---|
| Ctrl+Enter | Activate the page's primary action |
| 1 to 7 (Add choices) | Choose New, prefix import, Heroic, Steam, GOG, Epic, or emulated games import |
| Arrow keys, Space (Heroic games) | Move between posters and toggle one |
| Ctrl+A, Enter (Heroic games) | Select every eligible game, import the selection |
| Tab, Shift+Tab | Move between controls |
| Esc | Go back, asking before discarding a filled draft |

## Controller

With **Use a controller in the Library** on (the default), a game
controller drives the Library in every layout, the way the keyboard does,
and backs out of whatever Esc closes. Pages, flows, settings, and menus stay
keyboard and mouse. Xbox, PlayStation, and Nintendo controllers work, and
so does Steam's virtual controller, which wineo ignores while a real one is
connected. Buttons are named by the Xbox layout in `library.toml` and shown
by the layout of the controller you used last.

| Button | Does |
|---|---|
| D-pad, left stick | Move, like the arrow keys; holding repeats after 250 ms |
| A | Open the panel, or play when it's open (Enter) |
| B | Back, like Esc |
| Y | Favorite (F) |
| X | Mark (Space) |
| LB, RB | A screenful back or forward (PageUp, PageDown) |
| LT, RT | First or last game (Home, End) |
| View | Next layout (Ctrl+L) |
| Start (Menu) | Full screen (F11) |
| Left stick click | Pick at random (R) |
| Right stick | With the panel open, move onto its buttons |
| Right stick click | The same, or back to the library |

Every button above can be changed in [Global settings](#global-settings);
moving the sticks and D-pad can't.

After you press a button or move the stick, a bar at the bottom of the
Library shows what the buttons do: open or play, back, favorite, mark,
pick at random, a screenful back or forward ("Page"), next layout, and
full screen. Each button is drawn as it looks on your controller, in its
own shape and colors: a GameCube controller's green A, red B, and grey X
and Y, an Xbox controller's colored letters, a PlayStation controller's
colored shapes. A hint whose button your controller doesn't have is left
out. With a game's panel open the bar sits beside the panel and leaves out
Layout and Full screen, and in a narrow window it drops hints from the
right until it fits.

The open panel shows the same buttons on its own: a small badge on Play, on
the star, and on the close button. A badge is there only while the button on
your controller would do that, so a game that can't start has none on Play,
and the bar leaves Play out too. For the panel's other buttons, see
[The panel's buttons](#the-panels-buttons).

Moving or clicking the mouse, or pressing a key, hides the bar and the
badges, and **Show button hints** in [Global settings](#global-settings)
turns both off.

The controller only works while wineo's window has focus and you've used
it, so presses meant for a game don't reach the Library. Starting a game,
running a tool, or hiding the window stops it until the window has focus
again or you press a key or click. With Steam running, Steam's desktop
layout can turn controller presses into keys, which moves twice for each
press; turn that off in Steam's controller settings.

### The panel's buttons

With a game's panel open, push the right stick, or click it, to move onto the
panel. On a GameCube controller, push the C-stick up or down. The first push
lands on Stop if it's there, then on Play or whatever is in its place, then on
the first button that works. From there both sticks and the D-pad move, A
presses the highlighted button, and B goes back to the library with the panel
still open.

- **Stop**, **Force stop**, and **Cancel** change to **Sure?** for 3 seconds,
  and a second press does it. A click or a key doesn't ask. Stopping during an
  after hook opens its question, on Cancel.
- **Log** opens, and the sticks and D-pad scroll it. Scrolling up pauses
  following new lines until you're back at the bottom. **Actions** and
  **Progress** open, and you can pick from them.
- **Update**, **Finish**, **Checkup**, **Settings**, **Art**, notes, and
  **Version** open too, but on those pages only B does anything. So does an
  entry in Actions that asks a question, like Remove.
- **More**, the anti-cheat row's **Details**, and the links come after
  **Progress**. **More** opens the description, where the sticks and D-pad
  scroll and A or B closes it. The others open your browser.
- If the highlighted button goes away, such as Stop when the game quits,
  nothing is highlighted and A does nothing until you push again. A press meant
  for Stop never starts the game. It's the same when wineo selects another game,
  such as a clone that just finished. If the panel closed too, that push moves in
  the library.
- If the mouse wheel scrolled the highlighted button out of view, the first
  press only scrolls back to it.

Closing a page or menu with B or a key goes back to the button that opened it,
and closing it with a click goes back to the library.

Moving the mouse, clicking, pressing a key, choosing another game, or leaving
the window ends it, and so does a shortcut like Ctrl+1 or Ctrl+Z. Enter, Space,
and Tab work from the highlighted button instead. With nothing highlighted,
Enter and Space do nothing, like A, and Tab goes back to the library.

After you start something from the controller, wineo stops reading it until its
window has focus again, so you can't reach Cancel with it right away.

### Nintendo and other layouts

On a Nintendo controller, the button printed A confirms and the one printed
B goes back, wherever they sit. To confirm with the bottom button instead, as
on an Xbox controller, turn on **Confirm with the bottom button on Nintendo
controllers** in [Global settings](#global-settings). A and B then trade
places, along with anything you put on them, and every hint shows the button
you really press. X and Y stay.

wineo tells the kind by who made the controller, and treats one it doesn't
know as an Xbox one. If the buttons it shows aren't the ones on yours, as can
happen with an 8BitDo controller, choose its **Controller type**. That changes
the icons and which button counts as A. To check, press a button and compare it
with **Last button pressed**.

- The type counts for every controller but those on a GameCube adapter. With
  Nintendo chosen, an Xbox or PlayStation controller beside it has its buttons
  read the wrong way round.
- If choosing Nintendo turns the buttons around on a controller that was right
  before, choose Xbox for the right letters.
- Nintendo's GameCube controller for Switch Online, connected without the
  adapter, may have wrong names. Choosing Xbox should at least make its big A
  confirm. This hasn't been tried.

When the controller you used last is unplugged, the hints follow another one
that's still connected.

### GameCube adapter

Linux has no driver for Nintendo's GameCube controller adapter (the Wii U
and Switch one), so a GameCube controller on it isn't a game controller to
the system. Turn on **Use a GameCube adapter** in
[Global settings](#global-settings) and wineo reads the adapter itself.
It's off by default, and while it's off wineo never looks for the adapter.
Third-party adapters in their Wii U mode look the same to wineo and should
work; they aren't tested.

| Button | Does |
|---|---|
| D-pad, control stick | Move |
| A, B, X, Y | The same as on any controller, by the letter printed on them |
| L, R | A screenful back or forward |
| C-stick left, right | First or last game |
| C-stick up, down | With the panel open, move onto its buttons |
| Z | Next layout |
| Start | Full screen |

L and R press halfway down, or at the click on a controller whose triggers
have little travel. No button picks at
random until you give it one: the remap rows work as for any controller,
and show the buttons as L, R, Z, C left, and C right. A button, trigger, or
C-stick direction that is already down when wineo starts reading does
nothing until you let go and press again.

Only one program can read the adapter at a time. wineo holds it only while
its window has focus and you're using a controller there, and lets go
before a game starts, so Dolphin can take it. A game start waits up to a
quarter second for that; tools and Steam games don't wait. While another
program has it, the list in Settings says "GameCube adapter: in use by
another program." and wineo tries again each second while its window has
focus. The line shows what wineo last saw, so it can be out of date while
the window is in the background. With no controller plugged into the
adapter, the list says "GameCube adapter".

If the adapter stops answering while it's still plugged in, as it can
after the computer wakes from sleep, wineo takes it again about a second
later.

"GameCube adapter: no access. See the docs." means your user can't open
the device. The rule that allows it comes with Dolphin's package on most
distributions, with Valve's `steam-devices`, and with `game-devices-udev`.
Without one of those, put this line in
`/etc/udev/rules.d/51-gamecube-adapter.rules`, then unplug the adapter and
plug it back in:

```
SUBSYSTEM=="usb", ENV{DEVTYPE}=="usb_device", ATTRS{idVendor}=="057e", ATTRS{idProduct}=="0337", TAG+="uaccess"
```

With a kernel module for the adapter installed, its controllers are
ordinary game controllers already; wineo leaves the adapter alone and the
switch does nothing. One adapter is read. Rumble, and using the triggers
or C-stick as more than buttons or directions, aren't supported.

## Look

The app follows your desktop's light or dark preference and switches when
it changes.

Settings, Snapshots, Downloads, Checkup, and Trash share grouped surfaces,
compact controls, and consistent headings. Settings keeps Save/Revert and
the edit count in a fixed footer. The [GUI style guide](gui-style.md) records
the palette, spacing, control states, motion, and layout rules for future pages.

## Not yet

- Using pages, flows, settings, and menus with a controller.
- A separate button map per controller, and rumble.
