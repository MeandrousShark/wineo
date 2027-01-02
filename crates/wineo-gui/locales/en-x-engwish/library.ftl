# The library's cards, rows, and panel.

## A card's playtime and when it last played. Steam games whose numbers
## can't be read show them as unknown.

card-playtime-never = never pwayed
card-playtime-unknown = dunno
card-last-played-never = never
card-last-played-unknown = dunno

## A card's state when it can't be read, or something else holds it.

card-state-error = ewwor
card-state-busy = busy
card-state-linux-only = Linux onwy

## The library page itself. $error is what went wrong, from wineo's core,
## in English.

library-load-failed = Oh noes, faiwed to woad wibwawy: { $error }
library-empty = Your wibwawy is empty :3
library-add-something = Add something

## The panel beside a selected card. $owner is another environment's name.

panel-play = Pway
panel-launch = Waunch
panel-install = Instaww
panel-stop = Stop
panel-force-stop = Fowce stop
panel-cancel = Nevewmind
# In place of Stop, Force stop, or Cancel for a few seconds after a controller
# presses it, for a second press. At most as long as each of them.
panel-sure = Suwe?
panel-finish-install = Finish instaww
panel-finish-update = Finish update
panel-launch-target = Waunch tawget:
panel-state = State
panel-launcher = Wauncher
panel-proton = Proton
panel-install-size = Instaww size
panel-update = Update
panel-playtime = Pwaytime
panel-sessions = Sessions
panel-last-played = Wast pwayed
panel-tags = Tags
panel-progress = Pwogwess
panel-version = Vewsion
panel-version-change = Change
panel-version-unknown = Dunno
panel-log = Log
panel-settings = Settings
panel-art = Awt
panel-actions = Actions
panel-clean-up = Cwean up
panel-switch-runner = Move to { $runner }
runner-switch-moved =
    { $count ->
        [one] Moved { $count } enviwonment to { $to }.
       *[other] Moved { $count } enviwonments to { $to }.
    }
runner-switch-running =
    { $count ->
        [one] { $count } is wunning and was skipped: { $names }
       *[other] { $count } are wunning and were skipped: { $names }
    }
runner-switch-none = No enviwonments use { $from }.
runner-switch-refused = { $name } stays on { $from }: { $error }
runner-switch-changed = { $name } no longer uses { $from }, so it was skipped owo
runner-switch-warned = { $name } moved to { $to }, but: { $error }
runner-switch-stale = That changed, so nothing moved owo
panel-unresolved = an instawwer did not finish cweanwy
panel-lost-run = wineo lost twack of the wast wun
panel-install-interrupted = Its instaww was intewwupted. Finish it befowe pwaying, pwease ;w;
panel-update-interrupted = Its wast update was intewwupted. Finish it befowe pwaying ;w;
panel-gog-blocked-install = { $owner }'s game fowder is mid-instaww. Use Finish instaww on { $owner }.
panel-gog-blocked-update = { $owner }'s game fowder is mid-update. Use Finish update on { $owner }.
panel-log-back = Back
panel-log-install = Instaww log
panel-log-output = Game output
panel-hook-kill-title = Kill the after hook?
panel-hook-kill = Kill
panel-after-hook-ended = The after hook awweady ended owo

## A GOG or Epic game's update status in the panel.

update-up-to-date = Up to date
update-available = Update avaiwabwe
update-on-gog = Update on GOG
update-cant-compare = Can't compawe
update-pinned = Pinned

## A game's progress, in the panel, the bar, filters, and sections.

progress-none = No pwogwess
progress-playing = Pwaying
progress-on-hold = On howd
progress-plan-to-play = Pwan to pway
progress-beaten = Beaten
progress-completed = Compweted
progress-abandoned = Abandoned

## What a store says about a game, in the panel. $store is the store's
## name, and $error is why the browser didn't open.

panel-about = About
panel-about-more = Mowe
panel-developer = Devewopew
panel-publisher = Pubwishew
panel-genres = Genwes
panel-released = Weweased
panel-on-steam-since = On Steam since
panel-links = Winks
panel-store-page = { $store } page
panel-pcgamingwiki = PCGamingWiki
panel-link-failed = Couldn't open the page: { $error } ;w;

## A game's rating on ProtonDB and its anti-cheat, in the panel. $title is what
## Steam calls it, or its number there, $names are anti-cheats, like BattlEye,
## and $tier and $recent are ratings. $reports is $count with its digits
## grouped.

panel-number-given = Fow { $title } on Steam, set by you
panel-anticheat = Anti-cheat
panel-anticheat-broken = Doesn't wowk on Linux
panel-anticheat-broken-named = Doesn't wowk on Linux ({ $names })
panel-anticheat-details = Detaiws
panel-protondb = ProtonDB
panel-rating-lately = { $tier }, watewy { $recent }
panel-rating-reports =
    { $count ->
        [one] { $reports } wepowt
       *[other] { $reports } wepowts
    }
panel-rating-pending = Not enough wepowts yet
panel-rating-none = No wepowts
rating-platinum = Pwatinum
rating-gold = Gowd
rating-silver = Siwvew
rating-bronze = Bwonze
rating-borked = Bowked

## The question before a game with such an anti-cheat starts.

start-warning-title = { $title } may not wowk onwine
start-warning-note = Its anti-cheat doesn't wowk on Linux, accowding to AreWeAntiCheatYet. Pawts without it, wike a stowy mode, may stiww wun.
start-warning-note-named = Its anti-cheat ({ $names }) doesn't wowk on Linux, accowding to AreWeAntiCheatYet. Pawts without it, wike a stowy mode, may stiww wun.
start-warning-start = Stawt anyway
start-warning-changed = { $title } changed, so it wasn't stawted.
start-warning-busy = { $title } is busy, so it wasn't stawted.

## Notes in the panel and the view that edits them. $error is what went
## wrong, from wineo's core, in English.

notes-title = Notes
notes-add = Add notes
notes-edit = Edit
notes-reload = Wewoad
notes-save = Keep safe
notes-save-anyway = Keep safe anyway
notes-saving = Keeping safe...
notes-cancel = Nevewmind
notes-keep-editing = Keep editing
notes-discard = Toss it
notes-discard-question = Toss changes to notes?
notes-gone = Not saved: it's no longer in the wibwawy.
notes-changed-elsewhere = The notes were changed ewsewhewe.
notes-save-failed = Couldn't keep the notes safe: { $error }

## A card's context menu, and what toggling a flag does.

menu-settings = Settings
menu-art = Awt...
menu-update = Update
menu-version = Vewsion...
menu-uninstall = Uninstaww
menu-snapshots = Snapshots...
menu-copy-portable = Copy to powtabwe fowder...
menu-run-program = Wun pwogwam...
menu-winetricks = Winetricks...
menu-check = Peek for pwobwems
menu-clone = Make a twin
menu-remove = Wemove...
menu-close = Cwose menu
action-favorite = Add to favs
action-unfavorite = Wemove fwom favs
action-hide = Hide
action-unhide = Unhide

## The bar over the library while games are marked. $count is how many.

bar-selected = { $count } sewected
bar-tags = Tags
bar-progress = Pwogwess
bar-favorite = Fav
bar-unfavorite = Unfav
bar-hide = Hide
bar-show = Show
bar-clear = Cwear sewection
bar-new-tag = New tag

## The prompt when closing the window with work still running.

close-question = An opewation is still wunning. Stop it and cwose wineo? >w<
close-finishing = Finishing changes...
close-canceling = Stopping and waiting for cweanup...
close-notes-still-saving = Still saving notes. Fowce stop cwoses without them.
close-waiting-for-change = Waiting for the change to finish...
close-waiting-for-cleanup = Waiting for cweanup...
close-force-stop = Fowce stop
close-keep-working = Keep wowking
close-cancel-and-close = Stop and cwose

## The Filters popup. $count is how many hidden games there are.

filters-title = Fiwters
filters-presets = Pwesets
filters-store = Stowe
filters-platform = Pwatfowm
filters-progress = Pwogwess
filters-genre = Genwe
filters-no-genre = No genwe
filters-tags = Tags
filters-clear = Cwear fiwters
filters-show-hidden = Show hidden ({ $count })
filters-exclude-hint = Right-cwick or pwess X to excwude.

## The chips of the filters on, under the toolbar. $name is a store,
## platform, or tag, $filter a chip's own words, and $count how many chips
## don't fit.

chip-not = Not { $name }
chip-has-progress = Has pwogwess
chip-not-playing = Not pwaying
chip-not-on-hold = Not on howd
chip-not-planned = Not pwanned
chip-not-beaten = Not beaten
chip-not-completed = Not compweted
chip-not-abandoned = Not abandoned
chip-has-genre = Has a genwe
chip-not-action = Not action
chip-not-adventure = Not adventuwe
chip-not-rpg = Not wowe-pwaying
chip-not-strategy = Not stwategy
chip-not-simulation = Not simuwation
chip-not-sports = Not spowts
chip-not-racing = Not wacing
chip-not-casual = Not casuaw
chip-not-indie = Not indie
chip-not-mmo = Not massivewy muwtipwayew
chip-not-shooter = Not a shootew
chip-not-platformer = Not a pwatfowmew
chip-not-puzzle = Not puzzwe
chip-not-fighting = Not fighting
chip-not-hack-and-slash = Not hack and swash
chip-not-arcade = Not awcade
chip-not-music = Not music
chip-not-visual-novel = Not a visuaw novew
chip-not-horror = Not howwow
chip-not-survival = Not suwvivaw
chip-remove = Wemove fiwter: { $filter }
chip-more =
    { $count ->
        [one] { $count } mowe fiwter
       *[other] { $count } mowe fiwters
    }
chip-clear-all = Cwear all fiwters

## Saved filter presets. $name is a preset's name, and $error what went
## wrong, from wineo's core, in English.

preset-save-as = Keep the pweset safe
preset-name = Pweset name
preset-name-taken = The name { $name } is taken ;w;
preset-update = Update "{ $name }"
preset-rename = Wename
preset-delete = Dewete
preset-keep = Keep it
preset-delete-question = Dewete "{ $name }"?
preset-open-checkup = Open Checkup
preset-save-failed = Couldn't keep "{ $name }" safe: { $error }
preset-rename-failed = Couldn't wename "{ $name }": { $error }
preset-delete-failed = Couldn't dewete "{ $name }": { $error }

## Group by's choices, and the sections they make. Tags, stores, and
## platforms name their own sections.

group-none = None
group-recent = Wecentwy pwayed
group-tag = Tag
group-source = Souwce
group-state = State
group-progress = Pwogwess
section-all = All
section-recent = Wecentwy pwayed
section-no-tag = No tag
section-no-source = No souwce
section-running = Wunning
section-other = Other
section-not-installed = Not instawwed
section-hidden = Hidden

## A card that can't load because of the trash.

card-trash-blocked = Bwocked by an unweadabwe twash entwy; open Checkup to fix it.

## The list view's column headers, and the coverflow's section counts.

list-title = Title
list-state = State
list-playtime = Pwaytime
list-last-played = Wast pwayed
list-source = Souwce
list-tags = Tags
coverflow-games =
    { $count ->
        [one] { $count } game
       *[other] { $count } games
    }

## The library's empty states and the warning strips over it. $problem is
## what's wrong with library.toml, from wineo's core, in English.

empty-all-hidden = Evewything here is hidden
empty-all-hidden-count =
    { $count ->
        [one] { $count } hidden. Show it to unhide it, pwease.
       *[other] { $count } hidden. Show them to unhide any, pwease.
    }
empty-show-hidden = Show hidden
empty-no-matches = Nothing matches your fiwters
empty-no-matches-hint = Twy another seawch or cwear your fiwters.
empty-matches-hidden =
    { $count ->
        [one] { $count } match is hidden
       *[other] { $count } matches are hidden
    }
banner-trash-blocks-all = An unweadabwe twash entwy bwocks evewy enviwonment.
banner-trash-blocks-one = An unweadabwe twash entwy bwocks { $name }.
banner-trash-blocks-some = Unweadabwe twash entwies bwock some enviwonments.
banner-open-checkup = Open Checkup
banner-library-newer = { $problem }. Favs and hiding are off until then.
banner-library-broken = { $problem }. Favs and hiding are off until it's fixed.

## Notices over the library. $title is what the library calls a game,
## $titles the games that failed, $count how many did, of $total, and
## $error or $reason what went wrong, from wineo's core, in English.

notice-progress-failed = Couldn't change the pwogwess of { $title }: { $error }
bulk-progress-failed-some = Couldn't change the pwogwess of { $count } of { $total } ({ $titles }): { $reason }
bulk-tag-failed = Couldn't tag { $title }: { $reason }
bulk-untag-failed = Couldn't untag { $title }: { $reason }
bulk-favorite-failed = Couldn't fav { $title }: { $reason }
bulk-unfavorite-failed = Couldn't unfav { $title }: { $reason }
bulk-hide-failed = Couldn't hide { $title }: { $reason }
bulk-show-failed = Couldn't show { $title }: { $reason }
bulk-tag-failed-some = Couldn't tag { $count } of { $total } ({ $titles }): { $reason }
bulk-untag-failed-some = Couldn't untag { $count } of { $total } ({ $titles }): { $reason }
bulk-favorite-failed-some = Couldn't fav { $count } of { $total } ({ $titles }): { $reason }
bulk-unfavorite-failed-some = Couldn't unfav { $count } of { $total } ({ $titles }): { $reason }
bulk-hide-failed-some = Couldn't hide { $count } of { $total } ({ $titles }): { $reason }
bulk-show-failed-some = Couldn't show { $count } of { $total } ({ $titles }): { $reason }

## The games a notice names: two, three, or three and how many more.

failed-titles-two = { $first }, { $second }
failed-titles-three = { $first }, { $second }, { $third }
failed-titles-more = { $first }, { $second }, { $third }, and { $count } mowe

## Steam games found that wineo hasn't dealt with. $title is a game's name.

steam-new-game = 1 new Steam game: { $title }
steam-new-games = { $count } new Steam games owo
steam-import = Impowt
steam-dismiss = Dismiss
steam-import-failed = Oh noes, couldn't impowt new Steam games: { $error }
steam-dismiss-failed = Couldn't dismiss the Steam games: { $error }
steam-record-failed = Couldn't update the Steam game wecowd: { $error }

## Looking up game details, in a strip over the library. $tried is how many
## games were tried so far, of $count, and $error is why the answer wasn't
## saved.

lookup-question = Wook up descwiptions, genwes, and watings for your games? This sends their stowe ids to Steam, GOG, and ProtonDB, and gets a wist of anti-cheat pwobwems fwom GitHub.
lookup-yes = Wook them up
lookup-no = No thank chu
lookup-progress =
    { $count ->
        [one] { $tried } of { $count } game so faw
       *[other] { $tried } of { $count } games so faw
    }
lookup-hide = Hide pwease
lookup-answer-failed = Couldn't save your answer, so nothing is wooked up: { $error }

## Why an action on an environment waits. $name is an environment's or a
## build's name.

reason-roll-back-restore = Roll back westowe fiwst.
reason-changing-files = Busy: changing fiwes.
reason-stop-first = Stop it fiwst
reason-stop-first-clean-up = Stop it fiwst. Use Cwean up in the panel.
reason-tool-running = Busy: a tool is wunning in this pwefix.
reason-starting-or-stopping = Busy: stawting or stopping this pwefix.
busy-removing = Busy: wemoving { $name }
busy-restoring = Busy: bwinging back { $name }
busy-recovering = Busy: wecovewing { $name }
busy-pruning-trash = Busy: deweting twash entwies
busy-deleting = Busy: deweting { $name }
busy-downloading = Busy: downwoading { $name }
busy-checking-builds = Busy: peeking for newer buiwds
busy-fixing = Busy: fixing { $name }
busy-fixing-problems = Busy: fixing pwobwems
