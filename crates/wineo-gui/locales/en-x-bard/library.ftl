# The library's cards, rows, and panel.

## A card's playtime and when it last played. Steam games whose numbers
## can't be read show them as unknown.

card-playtime-never = ne'er played
card-playtime-unknown = none can tell
card-last-played-never = ne'er
card-last-played-unknown = none can tell

## A card's state when it can't be read, or something else holds it.

card-state-error = error
card-state-busy = busy
card-state-linux-only = Only on Linux

## The library page itself. $error is what went wrong, from wineo's core,
## in English.

library-load-failed = Could not summon the library: { $error }
library-empty = Thy library standeth empty
library-add-something = Add what thou wilt

## The panel beside a selected card. $owner is another environment's name.

panel-play = Play on
panel-launch = Send forth
panel-install = Bring hither
panel-stop = Cease
panel-force-stop = Slay it
panel-cancel = Forbear
# In place of Stop, Force stop, or Cancel for a few seconds after a controller
# presses it, for a second press. At most as long as each of them.
panel-sure = Truly?
panel-finish-install = End the install
panel-finish-update = End the mending
panel-launch-target = Target to send forth:
panel-state = State
panel-launcher = Launcher
panel-proton = Proton
panel-install-size = Install size
panel-update = Mend
panel-playtime = Playtime
panel-sessions = Sessions
panel-last-played = Last played
panel-tags = Tags
panel-progress = Progress
panel-version = Version
panel-version-change = Exchange
panel-version-unknown = none can tell
panel-log = Log
panel-settings = Thy settings
panel-art = Art
panel-actions = Actions
panel-clean-up = Tidy up
panel-switch-runner = Carry to { $runner }
runner-switch-moved =
    { $count ->
        [one] Carried { $count } environment to { $to }.
       *[other] Carried { $count } environments to { $to }.
    }
runner-switch-running =
    { $count ->
        [one] { $count } runneth still and was passed by: { $names }
       *[other] { $count } run still and were passed by: { $names }
    }
runner-switch-none = No environment useth { $from }.
runner-switch-refused = { $name } stayeth on { $from }: { $error }
runner-switch-changed = { $name } no longer useth { $from }, so it was passed by.
runner-switch-warned = { $name } is carried to { $to }, but: { $error }
runner-switch-stale = That changed, so nought was carried.
panel-unresolved = an installer hath met a most untidy end
panel-lost-run = wineo hath lost the trail of the last run
panel-install-interrupted = Its install was cut short. End it ere thou playest.
panel-update-interrupted = Its last mending was cut short. End it ere thou playest.
panel-gog-blocked-install = { $owner }'s game folder standeth mid-install. Use End the install on { $owner }.
panel-gog-blocked-update = { $owner }'s game folder standeth mid-mending. Use End the mending on { $owner }.
panel-log-back = Turn back
panel-log-install = Install log
panel-log-output = Game output
panel-hook-kill-title = Dispatch the after hook?
panel-hook-kill = Dispatch it
panel-after-hook-ended = The after hook hath already ended.

## A GOG or Epic game's update status in the panel.

update-up-to-date = Already the newest
update-available = Mending awaiteth
update-on-gog = Mending on GOG
update-cant-compare = Cannot compare
update-pinned = Held fast

## A game's progress, in the panel, the bar, filters, and sections.

progress-none = Unbegun
progress-playing = Upon the stage
progress-on-hold = Intermission
progress-plan-to-play = In the wings
progress-beaten = Conquered
progress-completed = Curtain call
progress-abandoned = Exeunt

## What a store says about a game, in the panel. $store is the store's
## name, and $error is why the browser didn't open.

panel-about = The argument
panel-about-more = Read on
panel-developer = Author
panel-publisher = Publisher
panel-genres = Genres
panel-released = First performed
panel-on-steam-since = On Steam since
panel-links = Links
panel-store-page = { $store } page
panel-pcgamingwiki = PCGamingWiki
panel-link-failed = Could not open the page: { $error }

## A game's rating on ProtonDB and its anti-cheat, in the panel. $title is what
## Steam calls it, or its number there, $names are anti-cheats, like BattlEye,
## and $tier and $recent are ratings. $reports is $count with its digits
## grouped.

panel-number-given = For { $title } on Steam, as thou hast set
panel-anticheat = Anti-cheat
panel-anticheat-broken = Works not on Linux
panel-anticheat-broken-named = Works not on Linux ({ $names })
panel-anticheat-details = Particulars
panel-protondb = ProtonDB
panel-rating-lately = { $tier }, of late { $recent }
panel-rating-reports =
    { $count ->
        [one] { $reports } report
       *[other] { $reports } reports
    }
panel-rating-pending = Too few reports as yet
panel-rating-none = Nary a report
rating-platinum = Platinum
rating-gold = Gold
rating-silver = Silver
rating-bronze = Bronze
rating-borked = Borked

## The question before a game with such an anti-cheat starts.

start-warning-title = { $title } may not play online
start-warning-note = Its anti-cheat works not on Linux, by the word of AreWeAntiCheatYet. Such parts as want it not, like a story mode, may yet run.
start-warning-note-named = Its anti-cheat ({ $names }) works not on Linux, by the word of AreWeAntiCheatYet. Such parts as want it not, like a story mode, may yet run.
start-warning-start = Begin anyway
start-warning-changed = { $title } hath changed, so it was not begun.
start-warning-busy = { $title } is otherwise engaged, so it was not begun.

## Notes in the panel and the view that edits them. $error is what went
## wrong, from wineo's core, in English.

notes-title = Notes
notes-add = Add notes hereto
notes-edit = Amend
notes-reload = Summon anew
notes-save = Inscribe
notes-save-anyway = Inscribe anyway
notes-saving = Inscribing...
notes-cancel = Forbear
notes-keep-editing = Keep amending
notes-discard = Cast away
notes-discard-question = Cast away thy changes to the notes?
notes-gone = Not inscribed: 'tis no longer in the library.
notes-changed-elsewhere = The notes have been changed elsewhere.
notes-save-failed = Could not inscribe the notes: { $error }

## A card's context menu, and what toggling a flag does.

menu-settings = Thy settings
menu-art = Art...
menu-update = Mend
menu-version = Version...
menu-uninstall = Take away
menu-snapshots = Snapshots...
menu-copy-portable = Copy it out to the portable folder...
menu-run-program = Set a program on...
menu-winetricks = Winetricks...
menu-check = Look for problems
menu-clone = Make its twin
menu-remove = Banish...
menu-close = Shut the menu
action-favorite = Add to the beloved
action-unfavorite = Banish from the beloved
action-hide = Cloak
action-unhide = Uncloak

## The bar over the library while games are marked. $count is how many.

bar-selected = { $count } chosen
bar-tags = Tags
bar-progress = Progress
bar-favorite = Beloved
bar-unfavorite = Unbeloved
bar-hide = Cloak
bar-show = Reveal
bar-clear = Clear selection
bar-new-tag = A fresh tag

## The prompt when closing the window with work still running.

close-question = An operation runneth still. Forbear it and shut wineo?
close-finishing = Ending the changes...
close-canceling = Forbearing, and awaiting the tidying...
close-notes-still-saving = Still inscribing notes. "Slay it" shutteth wineo without them.
close-waiting-for-change = Awaiting the change's end...
close-waiting-for-cleanup = Awaiting the tidying...
close-force-stop = Slay it
close-keep-working = Keep toiling
close-cancel-and-close = Forbear and shut

## The Filters popup. $count is how many hidden games there are.

filters-title = Filters
filters-presets = Presets
filters-store = Store
filters-platform = Platform
filters-progress = Progress
filters-genre = Genre
filters-no-genre = Of no genre
filters-tags = Tags
filters-clear = Clear filters
filters-show-hidden = Reveal hidden ({ $count })
filters-exclude-hint = Right-click or press X to bar it out.

## The chips of the filters on, under the toolbar. $name is a store,
## platform, or tag, $filter a chip's own words, and $count how many chips
## don't fit.

chip-not = Without { $name }
chip-has-progress = Hath progress
chip-not-playing = Not upon the stage
chip-not-on-hold = Not in intermission
chip-not-planned = Not in the wings
chip-not-beaten = Not conquered
chip-not-completed = Not at curtain call
chip-not-abandoned = Not exeunt
chip-has-genre = Hath a genre
chip-not-action = Without action
chip-not-adventure = Without adventure
chip-not-rpg = Without role-playing
chip-not-strategy = Without strategy
chip-not-simulation = Without simulation
chip-not-sports = Without sports
chip-not-racing = Without racing
chip-not-casual = Without casual
chip-not-indie = Without indie
chip-not-mmo = Without massively multiplayer
chip-not-shooter = Without shooter
chip-not-platformer = Without platformer
chip-not-puzzle = Without puzzle
chip-not-fighting = Without fighting
chip-not-hack-and-slash = Without hack and slash
chip-not-arcade = Without arcade
chip-not-music = Without music
chip-not-visual-novel = Without visual novel
chip-not-horror = Without horror
chip-not-survival = Without survival
chip-remove = Banish filter: { $filter }
chip-more =
    { $count ->
        [one] { $count } further filter
       *[other] { $count } further filters
    }
chip-clear-all = Clear all filters

## Saved filter presets. $name is a preset's name, and $error what went
## wrong, from wineo's core, in English.

preset-save-as = Inscribe as preset
preset-name = Preset name
preset-name-taken = The name { $name } is already taken.
preset-update = Mend "{ $name }"
preset-rename = Christen anew
preset-delete = Destroy
preset-keep = Keep it so
preset-delete-question = Destroy "{ $name }"?
preset-open-checkup = Unfold Checkup
preset-save-failed = Could not inscribe "{ $name }": { $error }
preset-rename-failed = Could not christen "{ $name }" anew: { $error }
preset-delete-failed = Could not destroy "{ $name }": { $error }

## Group by's choices, and the sections they make. Tags, stores, and
## platforms name their own sections.

group-none = Nought
group-recent = Lately played
group-tag = Tag
group-source = Source
group-state = State
group-progress = Progress
section-all = All
section-recent = Lately played
section-no-tag = No tag
section-no-source = No source
section-running = Running
section-other = Other
section-not-installed = Not installed
section-hidden = Hidden

## A card that can't load because of the trash.

card-trash-blocked = Blocked by an unreadable trash entry; unfold Checkup to set it right.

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

empty-all-hidden = Everything here lieth hidden
empty-all-hidden-count =
    { $count ->
        [one] { $count } lieth hidden. Reveal it to uncloak it.
       *[other] { $count } lie hidden. Reveal them to uncloak any.
    }
empty-show-hidden = Reveal hidden
empty-no-matches = Nought matcheth thy filters
empty-no-matches-hint = Seek anew, or clear thy filters.
empty-matches-hidden =
    { $count ->
        [one] { $count } match lieth hidden
       *[other] { $count } matches lie hidden
    }
banner-trash-blocks-all = An unreadable trash entry blocketh every environment.
banner-trash-blocks-one = An unreadable trash entry blocketh { $name }.
banner-trash-blocks-some = Unreadable trash entries do block some environments.
banner-open-checkup = Unfold Checkup
banner-library-newer = { $problem }. The beloved and cloaking are off until then.
banner-library-broken = { $problem }. The beloved and cloaking are off until it is set right.

## Notices over the library. $title is what the library calls a game,
## $titles the games that failed, $count how many did, of $total, and
## $error or $reason what went wrong, from wineo's core, in English.

notice-progress-failed = Could not change the progress of { $title }: { $error }
bulk-progress-failed-some = Could not change the progress of { $count } of { $total } ({ $titles }): { $reason }
bulk-tag-failed = Could not tag { $title }: { $reason }
bulk-untag-failed = Could not untag { $title }: { $reason }
bulk-favorite-failed = Could not make { $title } beloved: { $reason }
bulk-unfavorite-failed = Could not make { $title } unbeloved: { $reason }
bulk-hide-failed = Could not cloak { $title }: { $reason }
bulk-show-failed = Could not reveal { $title }: { $reason }
bulk-tag-failed-some = Could not tag { $count } of { $total } ({ $titles }): { $reason }
bulk-untag-failed-some = Could not untag { $count } of { $total } ({ $titles }): { $reason }
bulk-favorite-failed-some = Could not make { $count } of { $total } beloved ({ $titles }): { $reason }
bulk-unfavorite-failed-some = Could not make { $count } of { $total } unbeloved ({ $titles }): { $reason }
bulk-hide-failed-some = Could not cloak { $count } of { $total } ({ $titles }): { $reason }
bulk-show-failed-some = Could not reveal { $count } of { $total } ({ $titles }): { $reason }

## The games a notice names: two, three, or three and how many more.

failed-titles-two = { $first }, { $second }
failed-titles-three = { $first }, { $second }, { $third }
failed-titles-more = { $first }, { $second }, { $third }, and { $count } more beside

## Steam games found that wineo hasn't dealt with. $title is a game's name.

steam-new-game = 1 new Steam game hath been sighted: { $title }
steam-new-games = { $count } new Steam games have been sighted
steam-import = Welcome in
steam-dismiss = Dismiss
steam-import-failed = Could not welcome in new Steam games: { $error }
steam-dismiss-failed = Could not dismiss the Steam games: { $error }
steam-record-failed = Could not mend the Steam game record: { $error }

## Looking up game details, in a strip over the library. $tried is how many
## games were tried so far, of $count, and $error is why the answer wasn't
## saved.

lookup-question = Shall wineo seek out descriptions, genres, and ratings for thy games? This sendeth their store ids to Steam, GOG, and ProtonDB, and fetcheth a list of anti-cheat troubles from GitHub.
lookup-yes = Seek them out
lookup-no = Nay, I thank thee
lookup-progress =
    { $count ->
        [one] { $tried } of { $count } game sought
       *[other] { $tried } of { $count } games sought
    }
lookup-hide = Draw the curtain
lookup-answer-failed = Could not inscribe thine answer, so nought is sought: { $error }

## Why an action on an environment waits. $name is an environment's or a
## build's name.

reason-roll-back-restore = Wind back the restore first.
reason-changing-files = Busy: files are a-changing.
reason-stop-first = Cease it first
reason-stop-first-clean-up = Cease it first. Use Tidy up in the panel.
reason-tool-running = Busy: a tool runneth in this prefix.
reason-starting-or-stopping = Busy: sending forth or ceasing this prefix.
busy-removing = Busy: banishing { $name }
busy-restoring = Busy: calling back { $name }
busy-recovering = Busy: redeeming { $name }
busy-pruning-trash = Busy: destroying trash entries
busy-deleting = Busy: destroying { $name }
busy-downloading = Busy: fetching { $name }
busy-checking-builds = Busy: looking for newer builds
busy-fixing = Busy: setting { $name } right
busy-fixing-problems = Busy: setting problems right
