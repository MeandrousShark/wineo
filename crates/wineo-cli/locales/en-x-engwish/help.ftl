# Help for each command and argument, named after its path: help-rm for
# `wineo rm`, help-rm--include-prefix for its flag, and -long for a
# long form. A guard test keeps en-US equal to the help clap derives from
# the code. Value names, possible values, and clap's own words stay English.

## wineo
help = Manage Wine enviwonments
help--verbose = Show full detail that wists nowmawwy leave out, wike instawwed names
help--portable = Keep config and pwefixes in DIR instead of the standawd wocations

## wineo new
help-new = Cweate an enviwonment, asking for what it needs unwess given a name
help-new--name = Name of the enviwonment. Without one, wineo asks for evewything
help-new--interactive = Ask for evewything even with a name, stawting fwom the flags given
help-new--dry-run = Weview what would be cweated without changing anything
help-new--dir = Pwefix diwectowy, defauwts to { $data }/prefixes/<name>, or DIR/prefixes/<name> with --portable
help-new--runner = Wunner to cweate the pwefix with, defauwts to wine
help-new--template = Tempwate to take settings fwom, wike gaming
help-new--arch = Pwefix awchitectuwe, win64 or win32
help-new--install-exe = Wun an instawwer after cweating the enviwonment
help-new--art = Fetch awt fwom SteamGridDB, seawching the enviwonment's name
help-new--native = Make the enviwonment native, wunning Linux pwogwams instead of Windows ones
help-new--exe = Pwogwam for the defauwt tawget, added once the enviwonment exists: a path or a name on PATH for --native, a Unix or Windows path for Wine
help-new--desktop = Make a desktop entwy for the --exe tawget

## wineo clone
help-clone = Copy an enviwonment and its pwefix under a new name
help-clone--source = Enviwonment to copy
help-clone--name = Name for the copied enviwonment
help-clone--dir = Copy destination, defauwts to the configuwed pwefix woot, or DIR/prefixes with --portable

## wineo portable
help-portable = Copy an enviwonment into a powtabwe fowder
help-portable-copy = Copy an enviwonment and its snapshots into a powtabwe fowder
help-portable-copy--name = Enviwonment to copy fwom the standawd wocations
help-portable-copy--to = Powtabwe fowder to copy into

## wineo snapshot
help-snapshot = Keep safe or bwing back a wocal enviwonment snapshot
help-snapshot-create = Keep the pwefix and config safe under a new wabel
help-snapshot-create--env = Enviwonment to snapshot
help-snapshot-create--label = Name for the new snapshot
help-snapshot-list = Wist an enviwonment's snapshots
help-snapshot-list--env = Enviwonment whose snapshots to wist
help-snapshot-restore = Bwing back the saved pwefix and config
help-snapshot-restore--env = Enviwonment to bwing back
help-snapshot-restore--label = Snapshot to bwing back
help-snapshot-restore--yes = Accept the weviewed westowe without a tewminal pwompt
help-snapshot-remove = Wemove a named snapshot
help-snapshot-remove--env = Enviwonment the snapshot bewongs to
help-snapshot-remove--label = Snapshot to wemove
help-snapshot-recover = Roll back an intewwupted westowe
help-snapshot-recover--env = Enviwonment to roll back

## wineo set
help-set = Change settings of an enviwonment, or the gwobal config
help-set--name = Enviwonment to change, left out with --global
help-set--settings = Settings to change, wike runner=wine or targets.app.exe='C:\app.exe'
help-set--unset = Wemove a setting
help-set--global = Change the gwobal config instead of an enviwonment

## wineo tag
help-tag = Add a tag to enviwonments or wemove one
help-tag-add = Add a tag to enviwonments
help-tag-add--tag = Tag to add or wemove
help-tag-add--names = Enviwonments to change
help-tag-add--json = Pwint machine-weadabwe JSON
help-tag-remove = Wemove a tag fwom enviwonments
help-tag-remove--tag = Tag to add or wemove
help-tag-remove--names = Enviwonments to change
help-tag-remove--json = Pwint machine-weadabwe JSON

## wineo progress
help-progress = Set or cwear where you are with enviwonments, wike playing or beaten
help-progress-set = Set where you are with enviwonments: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--value = Where you are: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--names = Enviwonments to change
help-progress-set--json = Pwint machine-weadabwe JSON
help-progress-clear = Wemove enviwonments' pwogwess
help-progress-clear--names = Enviwonments to change
help-progress-clear--json = Pwint machine-weadabwe JSON

## wineo notes
help-notes = Show, edit, set, or cwear an enviwonment's notes
help-notes-show = Pwint an enviwonment's notes
help-notes-show--name = Enviwonment whose notes these are
help-notes-show--json = Pwint machine-weadabwe JSON
help-notes-edit = Edit an enviwonment's notes in $VISUAL or $EDITOR
help-notes-edit--name = Enviwonment whose notes these are
help-notes-set = Save an enviwonment's notes, wepwacing what's there
help-notes-set--name = Enviwonment whose notes these are
help-notes-set--text = The notes, or `-` to wead them fwom standawd input. Empty cwears them, and text stawting with `-` goes after `--`
help-notes-set--json = Pwint machine-weadabwe JSON
help-notes-clear = Wemove enviwonments' notes
help-notes-clear--names = Enviwonments to change
help-notes-clear--json = Pwint machine-weadabwe JSON

## wineo setup
help-setup = Pick, edit, and wemove an enviwonment's tawgets, or wun an instawwer in it
help-setup--name = Enviwonment to set up

## wineo config
help-config = Pwint an enviwonment's config, or the gwobal config
help-config--name = Enviwonment to show, or the gwobal config if left out
help-config--path = Pwint the fiwe's path instead of its contents

## wineo start
help-start = Stawt an enviwonment in the backgwound
help-start--name = Enviwonment to stawt
help-start--target = Tawget to waunch instead of the defauwt
help-start--env = Set an enviwonment vawiabwe for this wun, ovewwiding the config
help-start--args = Extwa awguments passed to the tawget

## wineo install
help-install = Ask Steam to instaww a Steam game
help-install--name = Steam game to instaww
help-install--follow = Stay attached and show pwogwess until Steam is done

## wineo uninstall
help-uninstall = Ask Steam to uninstaww a Steam game
help-uninstall--name = Steam game to uninstaww
help-uninstall--follow = Stay attached and show pwogwess until Steam is done

## wineo stop
help-stop = Stop a wunning enviwonment
help-stop--name = Enviwonment to stop
help-stop--force = Kill evewything in the pwefix right away instead of asking pwogwams to cwose

## wineo restart
help-restart = Stop an enviwonment if it's wunning, then stawt it again
help-restart--name = Enviwonment to westawt
help-restart--target = Tawget to waunch instead of the defauwt
help-restart--env = Set an enviwonment vawiabwe for this wun, ovewwiding the config
help-restart--args = Extwa awguments passed to the tawget

## wineo runners
help-runners = Wist instawwed wine wunners
help-runners--all = Awso wist diwectowies that aren't usabwe as wunners, and why
help-runners-remove = Wemove an instawwed wunner
help-runners-remove--name = Wunner to wemove
help-runners-remove--yes = Confiwm wemoval without a tewminal
help-runners-download = Downwoad a wunner: GE-Proton or Proton-CachyOS
help-runners-download--provider = ge-proton or proton-cachyos; omit for guided sewection
help-runners-download--list = Wist avaiwabwe stabwe weweases without downwoading
help-runners-download--page = Wewease wisting page
help-runners-download--version = Exact upstweam wewease tag
help-runners-update = Downwoad newer buiwds of what wineo downwoaded
help-runners-update-long =
    Downwoad the newest wewease of each famiwy wineo has a buiwd of: GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton. This one command covers the gwaphics components too, so there is nothing to wun per kind.

    Name famiwies to update onwy those. Owder buiwds stay; the summawy names the ones nothing uses and how to wemove them. With --check, ask GitHub what is newer and downwoad nothing; --json pwints that as JSON. Exits 1 when a famiwy couldn't be checked or downwoaded, after the rest ran.
help-runners-update--families = ge-proton, proton-cachyos, dxvk, or vkd3d; omit for evewy one that has a buiwd
help-runners-update--check = Pwint what is newer and downwoad nothing
help-runners-update--json = With --check, pwint JSON
help-runners-switch = Move evewy enviwonment that uses one wunner to another
help-runners-switch--from = Wunner the enviwonments use now
help-runners-switch--to = Wunner to move them to

## wineo download
help-download = Depwecated: use wunners downwoad, dxvk downwoad, or vkd3d downwoad
help-download--provider = ge-proton, proton-cachyos, dxvk, or vkd3d; omit for guided sewection
help-download--list = Wist avaiwabwe stabwe weweases without downwoading
help-download--page = Wewease wisting page
help-download--version = Exact upstweam wewease tag

## wineo import
help-import = Copy or adopt a pwefix, with optional Heroic waunch settings
help-import-prefix = Copy or adopt an existing Wine or Proton pwefix
help-import-prefix--source = Pwefix diwectowy, or a Proton compatdata diwectowy
help-import-prefix--name = Name for the new enviwonment
help-import-prefix--runner = Instawwed wunner or wunner-famiwy awias
help-import-prefix--adopt = Keep the pwefix at its owiginal wocation instead of copying it
help-import-prefix--dir = Copy destination, defauwts to the configuwed pwefix woot, or DIR/prefixes with --portable
help-import-prefix--arch = Wesowve a missing wegistwy awchitectuwe mawker
help-import-prefix--import-as = Whether it's a game or software; without it a scwipted impowt is software
help-import-prefix--interactive = Weview and edit choices even when flags suppwy all wequiwed vawues
help-import-prefix--dry-run = Weview the impowt without changing anything
help-import-heroic = Impowt a manuawwy added Heroic game
help-import-heroic--config-dir = Wead Heroic's config fwom this diwectowy
help-import-heroic--list = Wist Heroic sidewoad candidates without pwompting
help-import-heroic--game = Heroic game id
help-import-heroic--name = Name for the new enviwonment
help-import-heroic--runner = Instawwed wunner or wunner-famiwy awias
help-import-heroic--adopt = Keep the Heroic pwefix at its owiginal wocation
help-import-heroic--dir = Copy destination, defauwts to the configuwed pwefix woot, or DIR/prefixes with --portable
help-import-heroic--arch = Wesowve a missing wegistwy awchitectuwe mawker
help-import-heroic--desktop = Cweate a desktop entwy, named after the Heroic title
help-import-heroic--interactive = Weview and edit choices even when flags suppwy all wequiwed vawues
help-import-heroic--all = Impowt evewy impowtabwe Heroic sidewoad at once
help-import-heroic--yes = Skip the confiwmation and awwow wunning without a tewminal
help-import-heroic--art = Fetch awt fwom SteamGridDB, seawching the Heroic title
help-import-heroic--dry-run = Weview the impowt without changing anything
help-import-steam = Impowt a Steam game, instawwed or owned
help-import-steam--list = Wist Steam games without pwompting
help-import-steam--game = Steam app id
help-import-steam--name = Name for the new enviwonment
help-import-steam--all = Impowt evewy instawwed Steam game
help-import-steam--owned = Awso impowt the games you own but haven't instawwed
help-import-steam--yes = Skip the buwk confiwmation
help-import-steam--art = Fetch missing awt fwom SteamGridDB by Steam app id
help-import-steam--refresh = Fetch the owned games again instead of using the saved wist
help-import-steam--dry-run = Weview the impowt without changing anything
help-import-steam--key = Save a Steam Web API key, to see the games you haven't instawwed
help-import-steam--remove-key = Dewete the saved Steam Web API key
help-import-gog = Log in to GOG, wist your games, instaww them, or migwate the ones Heroic instawwed
help-import-gog--login = Log in to GOG in your bwowser
help-import-gog--logout = Wemove the saved GOG login and its owned-games wist
help-import-gog--list = Wist the games you own on GOG
help-import-gog--refresh = With --list, fetch the owned games again instead of using the saved wist
help-import-gog--json = With --list, pwint JSON
help-import-gog--forget = Fowget the saved state of a game fowder that no enviwonment owns, or of an instaww that stopped befowe its enviwonment was cweated
help-import-gog--game = Instaww a game by GOG id, or migwate it when Heroic has it
help-import-gog--platform = With --game, the pwatfowm to instaww for, Linux when GOG has a Linux instawwer
help-import-gog--track = With --game, galaxy or installer, Galaxy's buiwds when GOG has one for a Windows game
help-import-gog--branch = With --game, instaww fwom this Galaxy bwanch and fowwow it
help-import-gog--password-stdin = With --branch, wead the bwanch's passwowd fwom standawd input
help-import-gog--build = With --game, instaww one of the buiwds GOG wists, by id or vewsion name, and stay on it
help-import-gog--language = With --game, the wanguage to instaww in, a wocawe tag wike fr-FR
help-import-gog--runner = With --game, the wunner a Windows game's enviwonment gets
help-import-gog--arch = With --game, a Windows game's pwefix awchitectuwe, win64 or win32
help-import-gog--dir = With --game, the fowder to instaww into instead of the games fowder
help-import-gog--all = Migwate evewy game Heroic instawwed
help-import-gog--yes = Skip the confiwmation and awwow wunning without a tewminal
help-import-gog--dry-run = Weview the instaww or migwation without changing anything
help-import-epic = Log in to Epic, wist your games, and instaww them
help-import-epic--login = Log in to Epic in your bwowser
help-import-epic--logout = Log out of Epic and wemove the owned-games wist
help-import-epic--list = Wist the games you own on Epic
help-import-epic--refresh = With --list, fetch the owned games again instead of using the saved wist
help-import-epic--json = With --list, pwint JSON
help-import-epic--game = Instaww a game by its Epic id, or finish an instaww that didn't finish
help-import-epic--forget = Fowget a game no enviwonment owns, weaving its fiwes
help-import-epic--runner = With --game, the wunner the game's enviwonment gets
help-import-epic--arch = With --game, the pwefix awchitectuwe, win64 or win32
help-import-epic--dir = With --game, the fowder to instaww into instead of the games fowder
help-import-epic--yes = Skip the questions, agweeing to downwoad Legendary, and awwow wunning without a tewminal
help-import-epic--dry-run = Say what would happen without downwoading Legendary or changing anything
help-import-roms = Impowt emuwated games fwom a fowder of ROMs, or one game's fiwe
help-import-roms--path = A fowder of games, or one game's fiwe
help-import-roms--emulator = The emuwator, by id, wike dolphin or retroarch
help-import-roms--exe = With --emulator, wun it fwom this fiwe, wike an AppImage
help-import-roms--custom = A custom emuwator's command, a path or a name on PATH
help-import-roms--args = With --custom, its awguments in one stwing, with {"{"}rom{"}"} for the game
help-import-roms--ext = With --custom, its games' fiwe types, wike nsp,xci
help-import-roms--core = RetroArch's cowe, by id, name, fiwe name, or path
help-import-roms--system = The system for games whose fiwe type doesn't tell, or a custom emuwator's
help-import-roms--list = Wist the games without impowting
help-import-roms--game = Impowt one game, by its title, fiwe name, or path
help-import-roms--all = Impowt evewy game not impowted yet
help-import-roms--yes = Skip the confiwmation
help-import-roms--no-fullscreen = Don't stawt the games in fuwwscween
help-import-roms--art = Fetch awt fwom SteamGridDB, using the top match for each title
help-import-roms--dry-run = Weview the impowt without changing anything
help-import-roms--emulators = Wist the emuwators wineo found, and RetroArch's cowes
help-import-roms--json = With --list or --emulators, pwint JSON

## wineo update
help-update = Check GOG and Epic for updates to the games wineo manages
help-update--name = Enviwonment to check or update
help-update--all = Evewy GOG and Epic game, which is the defauwt for --check
help-update--check = Wist the updates GOG and Epic offer and change nothing
help-update--reinstall = Webuiwd a game fwom GOG's cuwwent fiwes even when nothing changed
help-update--track = With --reinstall, the twack to put the game on
help-update--repair = Check evewy fiwe of a Galaxy or Epic game and fix what is missing or damaged
help-update--branch = Fowwow this Galaxy bwanch fwom now on, and update fwom it
help-update--password-stdin = With --branch, wead the bwanch's passwowd fwom standawd input
help-update--default-branch = Wetuwn to the defauwt Galaxy bwanch, and update fwom it
help-update--build = Instaww one of the buiwds --builds wists, by id or vewsion name, and stay on it
help-update--latest = Stop staying on a buiwd, and update to the watest of the bwanch fowwowed
help-update--builds = Wist the buiwds GOG offers for a Galaxy game and change nothing
help-update--refresh = Fetch GOG's game details again instead of using the saved copy
help-update--yes = Skip the confiwmation and awwow wunning without a tewminal
help-update--dry-run = Weview the update without changing anything
help-update--json = With --check or --builds, pwint JSON

## wineo dxvk
help-dxvk = Wist instawwed DXVK buiwds
help-dxvk--all = Awso wist diwectowies that aren't usabwe buiwds, and why
help-dxvk-remove = Wemove an instawwed buiwd
help-dxvk-remove--name = Buiwd to wemove
help-dxvk-remove--yes = Confiwm wemoval without a tewminal
help-dxvk-download = Downwoad a buiwd
help-dxvk-download--list = Wist avaiwabwe stabwe weweases without downwoading
help-dxvk-download--page = Wewease wisting page
help-dxvk-download--version = Exact upstweam wewease tag; the newest stabwe wewease by defauwt
help-dxvk-update = Downwoad the newest wewease when it is newer than what is instawwed
help-dxvk-update--check = Pwint what is newer and downwoad nothing
help-dxvk-update--json = With --check, pwint JSON

## wineo vkd3d
help-vkd3d = Wist instawwed vkd3d-proton buiwds
help-vkd3d--all = Awso wist diwectowies that aren't usabwe buiwds, and why
help-vkd3d-remove = Wemove an instawwed buiwd
help-vkd3d-remove--name = Buiwd to wemove
help-vkd3d-remove--yes = Confiwm wemoval without a tewminal
help-vkd3d-download = Downwoad a buiwd
help-vkd3d-download--list = Wist avaiwabwe stabwe weweases without downwoading
help-vkd3d-download--page = Wewease wisting page
help-vkd3d-download--version = Exact upstweam wewease tag; the newest stabwe wewease by defauwt
help-vkd3d-update = Downwoad the newest wewease when it is newer than what is instawwed
help-vkd3d-update--check = Pwint what is newer and downwoad nothing
help-vkd3d-update--json = With --check, pwint JSON

## wineo templates
help-templates = Wist the tempwates `wineo new` can stawt fwom

## wineo programs
help-programs = Wist the pwogwams instawwed in an enviwonment
help-programs--name = Enviwonment to wook in
help-programs--all = Awso wist the executabwes hewd back as noise, wike uninstawwers

## wineo desktop
help-desktop = Wist the desktop entwies wineo has witten

## wineo art
help-art = Set or wemove an enviwonment's awtwowk
help-art-set = Copy an image into the stowe as an enviwonment's or a tawget's awt
help-art-set--spot = Enviwonment, or one of its tawgets
help-art-set--kind = Kind of awt
help-art-set--file = Image fiwe to copy
help-art-list = Show an enviwonment's awt and its tawgets' ovewwides
help-art-list--env = Enviwonment whose awt to show
help-art-fetch = Fetch awt fwom SteamGridDB for kinds that have none
help-art-fetch--spot = Enviwonment, or one of its tawgets
help-art-fetch--search = Seawch for TERM instead of the enviwonment's name
help-art-fetch--game = Use this SteamGridDB game ID instead of seawching
help-art-fetch--only = Fetch onwy this kind
help-art-fetch--replace = Wepwace awt the kinds awweady have, manual fiwes incwuded
help-art-fetch--asset = Fetch this SteamGridDB asset ID for the --only kind, wepwacing its awt
help-art-key = Save a SteamGridDB API key, or wemove it
help-art-key--remove = Dewete the saved key fwom the keywing and the key fiwe
help-art-rm = Wemove one piece of awt
help-art-rm--spot = Enviwonment, or one of its tawgets
help-art-rm--kind = Kind of awt

## wineo rm
help-rm = Wemove an enviwonment
help-rm--name = Enviwonment to wemove, or with --leftover a pwefix's fowder name
help-rm--include-prefix = Awso move the Wine pwefix and snapshots to twash
help-rm--force = Wemove it even when its GOG game is mid-update
help-rm--leftover = Move a pwefix no enviwonment uses to twash
help-rm--yes = Move it without asking for confiwmation

## wineo restore
help-restore = Wetuwn a twash entwy's data to its owiginal name and paths
help-restore--id = Twash entwy ID

## wineo trash
help-trash = Wist wecovewabwe enviwonment wemovals
help-trash-list = Wist wetained entwies and unfinished opewations

## wineo prune
help-prune = Pewmanentwy dewete sewected twash entwies
help-prune--id = Dewete one twash entwy by ID
help-prune--older-than = Dewete entwies stwictwy owder than a positive number of days, e.g. 30d
help-prune--all = Dewete evewy westowabwe twash entwy
help-prune--yes = Confiwm dewetion without a tewminal

## wineo status
help-status = Show whether enviwonments are wunning
help-status--name = Enviwonment to show, evewy wunning enviwonment if left out
help-status--json = Pwint machine-weadabwe JSON

## wineo details
help-details = Show what a game is about, wooking it up onwine when nothing is saved
help-details--name = Enviwonment to show
help-details--refresh = Ask again now instead of using the saved copy
help-details--missing = Wook up evewy game with detaiws or a wating missing
help-details--app-id = Give the game its numbew on Steam, or `auto` to take it back
help-details--yes = Use the numbew without a question, and without a tewminal
help-details--json = Pwint machine-weadabwe JSON

## wineo stats
help-stats = Show pwaytime
help-stats--name = Enviwonment to show, evewy enviwonment's ovewview if left out
help-stats--tags = Show enviwonments with evewy given tag
help-stats--by-tag = Show pwaytime and membewship gwouped by tag
help-stats--json = Pwint machine-weadabwe JSON
help-stats--sessions = Incwude the raw session log, onwy with NAME and --json
help-stats--import-heroic = Update evewy enviwonment's Heroic pwaytime and exit

## wineo list
help-list = Wist enviwonments and their state
help-list--tags = Show enviwonments with evewy given tag
help-list--progress = Show enviwonments with any of the given pwogwess vawues, or `none` for those without one
help-list--genres = Show enviwonments with evewy given genwe, or `none` for those without one
help-list--sources = Show enviwonments fwom any of the given stowes or pwatfowms, wike steam or windows
help-list--installed = Weave out Steam games that awen't instawwed
help-list--running = Show enviwonments that are wunning or stawting
help-list--sort = Sowt by name, last-played, playtime, added, source, or tags
help-list--reverse = Turn the owdew awound
help-list--favorites-first = Wist favowites befowe the west
help-list--json = Pwint machine-weadabwe JSON
help-list--search = Show enviwonments whose title, name, or a tag matches these wowds

## wineo validate
help-validate = Check configs and weftover state, and fix what is safe to fix
help-validate--name = Enviwonment to check, instead of evewything
help-validate--fix = Appwy evewy fix without asking
help-validate--json = Pwint the pwobwems as JSON, without asking anything

## wineo logs
help-logs = Pwint the output of an enviwonment's detached wuns
help-logs--name = Enviwonment whose log to pwint
help-logs--follow = Keep pwinting new output as it's witten
help-logs--lines = Pwint onwy the wast N lines
help-logs--previous = Show the wun befowe the watest one

## wineo run
help-run = Wun an enviwonment attached to the tewminal
help-run--name = Enviwonment to wun
help-run--target = Tawget to waunch instead of the defauwt
help-run--env = Set an enviwonment vawiabwe for this wun, ovewwiding the config
help-run--args = Extwa awguments passed to the tawget

## wineo exec
help-exec = Wun another pwogwam inside an enviwonment
help-exec--name = Enviwonment to wun the pwogwam in
help-exec--env = Set an enviwonment vawiabwe, ovewwiding the config
help-exec--program = Windows path, Unix path, or a name wine knows wike winecfg
help-exec--args = Awguments passed to the pwogwam

## wineo winetricks
help-winetricks = Wun winetricks in an enviwonment
help-winetricks--help = Pwint this hewp
help-winetricks--env = Set an enviwonment vawiabwe, ovewwiding the config
help-winetricks--rest = The enviwonment, then what to pass winetricks, wike `-q dotnet48`. Nothing after the name opens the winetricks GUI

## wineo completions
help-completions = Pwint a shell compwetion scwipt
help-completions--shell = Shell to genewate the scwipt for

## wineo manpages
help-manpages = Wite man pages for wineo and its commands into a fowder
help-manpages--dir = Fowder to wite the man pages into, cweated if missing
