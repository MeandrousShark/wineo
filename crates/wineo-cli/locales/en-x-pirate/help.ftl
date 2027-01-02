# Help for each command and argument, named after its path: help-rm for
# `wineo rm`, help-rm--include-prefix for its flag, and -long for a
# long form. A guard test keeps en-US equal to the help clap derives from
# the code. Value names, possible values, and clap's own words stay English.

## wineo
help = Keep yer Wine environments shipshape
help--verbose = Show every last detail lists leave out, like the names aboard
help--portable = Keep config an' prefixes in DIR 'stead of the standard ports

## wineo new
help-new = Build an environment, askin' what it needs unless ye give it a name
help-new--name = What to call the environment. Without one, wineo asks ye for everythin'
help-new--interactive = Ask for everythin' even with a name, startin' from the flags ye gave
help-new--dry-run = Look over what would be built without changin' a thing
help-new--dir = Prefix directory, { $data }/prefixes/<name> unless ye say otherwise, or DIR/prefixes/<name> with --portable
help-new--runner = Runner to build the prefix with, wine unless ye say otherwise
help-new--template = Template to borrow settin's from, like gaming
help-new--arch = Prefix architecture, win64 or win32, take yer pick
help-new--install-exe = Run an installer once the environment be built
help-new--art = Fetch art from SteamGridDB, searchin' for the environment's name
help-new--native = Make the environment native, runnin' Linux programs 'stead of Windows ones
help-new--exe = Program for the standard target, added once the environment be built: a path or a name on PATH for --native, a Unix or Windows path for Wine
help-new--desktop = Rig a desktop entry for the --exe target

## wineo clone
help-clone = Copy an environment an' its prefix under a fresh name
help-clone--source = Environment to make a copy of
help-clone--name = What to call the copy
help-clone--dir = Where the copy goes, the configured prefix root unless ye say otherwise, or DIR/prefixes with --portable

## wineo portable
help-portable = Carry a copy of an environment into a portable folder
help-portable-copy = Copy an environment an' its snapshots into a portable folder
help-portable-copy--name = Environment to copy from the standard ports
help-portable-copy--to = Portable folder to copy it across to

## wineo snapshot
help-snapshot = Tuck away a local snapshot of an environment, or bring one back
help-snapshot-create = Tuck away the prefix an' config under a fresh label
help-snapshot-create--env = Environment to take a snapshot o'
help-snapshot-create--label = Name fer the fresh snapshot
help-snapshot-list = List the snapshots an environment has tucked away
help-snapshot-list--env = Environment whose snapshots ye want listed
help-snapshot-restore = Bring back the tucked-away prefix an' config
help-snapshot-restore--env = Environment to bring back
help-snapshot-restore--label = Snapshot to bring back
help-snapshot-restore--yes = Take the restore ye looked over without a terminal at the helm askin'
help-snapshot-remove = Cast off a snapshot by name
help-snapshot-remove--env = Environment that snapshot sails with
help-snapshot-remove--label = Snapshot to cast off
help-snapshot-recover = Haul back from a restore that was cut short
help-snapshot-recover--env = Environment to haul back

## wineo set
help-set = Swap the settin's of an environment, or the global config
help-set--name = Environment to change, left off with --global
help-set--settings = Settin's ye want changed, like runner=wine or targets.app.exe='C:\app.exe'
help-set--unset = Strike a settin' off
help-set--global = Swap the global config 'stead of an environment

## wineo tag
help-tag = Nail a tag onto environments, or pry one off
help-tag-add = Nail a tag onto environments
help-tag-add--tag = Tag to nail on or cast off
help-tag-add--names = Environments to lay hands on
help-tag-add--json = Print JSON for the machines
help-tag-remove = Pry a tag off environments
help-tag-remove--tag = Tag to nail on or cast off
help-tag-remove--names = Environments to lay hands on
help-tag-remove--json = Print JSON for the machines

## wineo progress
help-progress = Mark or clear how far ye be with environments, like playing or beaten
help-progress-set = Mark how far ye be with environments: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--value = How far ye be: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--names = Environments to lay hands on
help-progress-set--json = Print JSON for the machines
help-progress-clear = Wipe the progress off environments
help-progress-clear--names = Environments to lay hands on
help-progress-clear--json = Print JSON for the machines

## wineo notes
help-notes = Show, change, set, or clear the notes an environment keeps
help-notes-show = Print the notes an environment keeps
help-notes-show--name = Environment whose notes these be
help-notes-show--json = Print JSON for the machines
help-notes-edit = Change an environment's notes in $VISUAL or $EDITOR
help-notes-edit--name = Environment whose notes these be
help-notes-set = Write an environment's notes, over whatever was there
help-notes-set--name = Environment whose notes these be
help-notes-set--text = The notes, or `-` to read 'em from standard input. Empty clears 'em, and text startin' with `-` goes after `--`
help-notes-set--json = Print JSON for the machines
help-notes-clear = Wipe the notes off environments
help-notes-clear--names = Environments to lay hands on
help-notes-clear--json = Print JSON for the machines

## wineo setup
help-setup = Pick, change, an' cast off an environment's targets, or run an installer in it
help-setup--name = Environment to rig up

## wineo config
help-config = Print an environment's config, or the global one
help-config--name = Environment to show, or the global config if ye leave it off
help-config--path = Print where the file lies 'stead of what's in it

## wineo start
help-start = Send an environment sailin' in the background
help-start--name = Environment to set sail
help-start--target = Target to launch 'stead of the standard one
help-start--env = Set an environment variable for this voyage, over what the config says
help-start--args = Extra arguments handed to the target

## wineo install
help-install = Ask Steam to bring a Steam game aboard
help-install--name = Steam game to bring aboard
help-install--follow = Stay lashed on an' show progress till Steam be done

## wineo uninstall
help-uninstall = Ask Steam to put a Steam game ashore
help-uninstall--name = Steam game to put ashore
help-uninstall--follow = Stay lashed on an' show progress till Steam be done

## wineo stop
help-stop = Bring an environment that's under way to anchor
help-stop--name = Environment to drop anchor
help-stop--force = Finish off everythin' in the prefix at once 'stead of askin' programs to close

## wineo restart
help-restart = Drop anchor if the environment be under way, then set sail again
help-restart--name = Environment to set sail again
help-restart--target = Target to launch 'stead of the standard one
help-restart--env = Set an environment variable for this voyage, over what the config says
help-restart--args = Extra arguments handed to the target

## wineo runners
help-runners = List the wine runners aboard
help-runners--all = List the directories that won't serve as runners too, an' why
help-runners-remove = Cast off a runner that's aboard
help-runners-remove--name = Runner to cast off
help-runners-remove--yes = Cast it off without a terminal at the helm askin'
help-runners-download = Haul down a runner: GE-Proton or Proton-CachyOS
help-runners-download--provider = ge-proton or proton-cachyos; leave it off an' wineo guides ye
help-runners-download--list = List the stable releases to be had without haulin' anythin' down
help-runners-download--page = Page o' the release listin'
help-runners-download--version = The upstream release tag, to the letter
help-runners-update = Haul down newer builds of what wineo hauled down
help-runners-update-long =
    Haul down the newest release of each family wineo has a build of: GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton. This one command covers the graphics components too, so there be nothin' to run per kind.

    Name families to refit only those. Older builds stay aboard; the summary names the ones nothin' uses an' how to cast 'em off. With --check, ask GitHub what be newer an' haul down nothin'; --json prints that as JSON. Exits 1 when a family couldn't be checked or hauled down, after the rest ran.
help-runners-update--families = ge-proton, proton-cachyos, dxvk, or vkd3d; leave it off for every one that has a build
help-runners-update--check = Print what be newer an' haul down nothin'
help-runners-update--json = With --check, print it all as JSON
help-runners-switch = Move every environment sailin' with one runner over to another
help-runners-switch--from = Runner the environments sail with now
help-runners-switch--to = Runner to move 'em aboard

## wineo download
help-download = Deprecated, so steer for runners download, dxvk download, or vkd3d download
help-download--provider = ge-proton, proton-cachyos, dxvk, or vkd3d; leave it off an' wineo guides ye
help-download--list = List the stable releases to be had without haulin' anythin' down
help-download--page = Page o' the release listin'
help-download--version = The upstream release tag, to the letter

## wineo import
help-import = Copy or take on a prefix, with Heroic's launch settin's if ye like
help-import-prefix = Copy or take on a Wine or Proton prefix ye already have
help-import-prefix--source = Prefix directory, or the compatdata directory Proton keeps
help-import-prefix--name = What to call the new environment
help-import-prefix--runner = A runner aboard, or a runner-family alias
help-import-prefix--adopt = Leave the prefix where it lies 'stead of copyin' it
help-import-prefix--dir = Where the copy goes, the configured prefix root unless ye say otherwise, or DIR/prefixes with --portable
help-import-prefix--arch = Settle a registry architecture marker that's gone missin'
help-import-prefix--import-as = Whether it be a game or software; without it a scripted haul be software
help-import-prefix--interactive = Look over an' change the choices even when flags give every value needed
help-import-prefix--dry-run = Look over the haul without changin' a thing
help-import-heroic = Haul in a Heroic game that was added by hand
help-import-heroic--config-dir = Read Heroic's config from this here directory
help-import-heroic--list = List Heroic's sideloads to haul in, without askin'
help-import-heroic--game = Heroic's id for the game
help-import-heroic--name = What to call the new environment
help-import-heroic--runner = A runner aboard, or a runner-family alias
help-import-heroic--adopt = Leave Heroic's prefix where it lies
help-import-heroic--dir = Where the copy goes, the configured prefix root unless ye say otherwise, or DIR/prefixes with --portable
help-import-heroic--arch = Settle a registry architecture marker that's gone missin'
help-import-heroic--desktop = Rig a desktop entry, named after the Heroic title
help-import-heroic--interactive = Look over an' change the choices even when flags give every value needed
help-import-heroic--all = Haul in every Heroic sideload that can be, all at once
help-import-heroic--yes = Skip the askin', an' sail on without a terminal at the helm
help-import-heroic--art = Fetch art from SteamGridDB, searchin' for the Heroic title
help-import-heroic--dry-run = Look over the haul without changin' a thing
help-import-steam = Haul in a Steam game, aboard or only owned
help-import-steam--list = List Steam games without askin'
help-import-steam--game = Steam's app id
help-import-steam--name = What to call the new environment
help-import-steam--all = Haul in every Steam game aboard
help-import-steam--owned = Haul in the games ye own but haven't brought aboard too
help-import-steam--yes = Skip askin' before the big haul
help-import-steam--art = Fetch the art that's gone missin' from SteamGridDB by Steam app id
help-import-steam--refresh = Fetch the owned games again 'stead of the list tucked away
help-import-steam--dry-run = Look over the haul without changin' a thing
help-import-steam--key = Tuck away a Steam Web API key, to see the games ye haven't brought aboard
help-import-steam--remove-key = Scuttle the Steam Web API key tucked away
help-import-gog = Sign aboard GOG, list yer games, bring 'em aboard, or move over the ones Heroic installed
help-import-gog--login = Sign aboard GOG in yer browser
help-import-gog--logout = Cast off the GOG login tucked away an' its list of owned games
help-import-gog--list = List the games ye own on GOG
help-import-gog--refresh = With --list, fetch the owned games again 'stead of the list tucked away
help-import-gog--json = With --list, print it all as JSON
help-import-gog--forget = Forget what was tucked away about a game folder no environment owns, or an install that stopped short of buildin' its environment
help-import-gog--game = Bring a game aboard by GOG id, or move it over when Heroic has it
help-import-gog--platform = With --game, the platform to bring it aboard for, Linux when GOG has a Linux installer
help-import-gog--track = With --game, galaxy or installer; Galaxy's builds when GOG has 'em for a Windows game
help-import-gog--branch = With --game, bring it aboard from this Galaxy branch an' follow that branch
help-import-gog--password-stdin = With --branch, read the branch's password off standard input
help-import-gog--build = With --game, bring aboard one o' the builds GOG lists, by id or version name, an' stay on it
help-import-gog--language = With --game, the tongue to bring it aboard in, a locale tag like fr-FR
help-import-gog--runner = With --game, the runner a Windows game's environment be given
help-import-gog--arch = With --game, a Windows game's prefix architecture, win64 or win32, take yer pick
help-import-gog--dir = With --game, the folder to bring it aboard in 'stead of the games folder
help-import-gog--all = Move over every game Heroic installed
help-import-gog--yes = Skip the askin', an' sail on without a terminal at the helm
help-import-gog--dry-run = Look over the bringin' aboard or move without changin' a thing
help-import-epic = Sign aboard Epic, list yer games, an' bring 'em aboard
help-import-epic--login = Sign aboard Epic in yer browser
help-import-epic--logout = Sign off Epic an' cast off the list of owned games
help-import-epic--list = List the games ye own on Epic
help-import-epic--refresh = With --list, fetch the owned games again 'stead of the list tucked away
help-import-epic--json = With --list, print it all as JSON
help-import-epic--game = Bring a game aboard by its Epic id, or finish loadin' one that stopped short
help-import-epic--forget = Forget a game no environment owns, leavin' its files where they lie
help-import-epic--runner = With --game, the runner the game's environment be given
help-import-epic--arch = With --game, the prefix architecture, win64 or win32, take yer pick
help-import-epic--dir = With --game, the folder to bring it aboard in 'stead of the games folder
help-import-epic--yes = Skip the questions, agreein' to haul down Legendary, an' sail on without a terminal at the helm
help-import-epic--dry-run = Say what would happen without haulin' down Legendary or changin' a thing
help-import-roms = Haul in emulated games from a folder of ROMs, or one game's file
help-import-roms--path = A folder full o' games, or one game's file
help-import-roms--emulator = The emulator by its id, like dolphin or retroarch
help-import-roms--exe = With --emulator, run it from this here file, like an AppImage
help-import-roms--custom = A custom emulator's command: a path, or a name found on PATH
help-import-roms--args = With --custom, its arguments in one string, with {"{"}rom{"}"} standin' in for the game
help-import-roms--ext = With --custom, the file types its games come in, like nsp,xci
help-import-roms--core = Which RetroArch core, by id, name, file name, or path
help-import-roms--system = The system for games whose file type won't tell, or a custom emulator's
help-import-roms--list = List the games without haulin' 'em in
help-import-roms--game = Haul in one game, by its title, file name, or path
help-import-roms--all = Haul in every game not hauled in yet
help-import-roms--yes = Skip the askin'
help-import-roms--no-fullscreen = Don't be launchin' the games in full screen
help-import-roms--art = Fetch art from SteamGridDB, takin' the best match for each title
help-import-roms--dry-run = Look over the haul without changin' a thing
help-import-roms--emulators = List the emulators wineo spotted, an' RetroArch's cores
help-import-roms--json = With --list or --emulators, print it all as JSON

## wineo update
help-update = Ask GOG an' Epic for refits to the games wineo keeps
help-update--name = Environment to check or refit
help-update--all = Every GOG an' Epic game, which --check takes unless ye say otherwise
help-update--check = List the refits GOG an' Epic offer an' change nothin'
help-update--reinstall = Rebuild a game from GOG's current files even when naught changed
help-update--track = With --reinstall, the track to set the game on
help-update--repair = Check every file of a Galaxy or Epic game an' patch what be missin' or damaged
help-update--branch = Follow this Galaxy branch from now on, an' refit from it
help-update--password-stdin = With --branch, read the branch's password off standard input
help-update--default-branch = Steer back to the standard Galaxy branch, an' refit from it
help-update--build = Bring aboard one o' the builds --builds lists, by id or version name, an' stay on it
help-update--latest = Stop stayin' on a build, an' refit to the latest of the branch ye follow
help-update--builds = List the builds GOG offers for a Galaxy game an' change nothin'
help-update--refresh = Fetch GOG's game details again 'stead of the copy tucked away
help-update--yes = Skip the askin', an' sail on without a terminal at the helm
help-update--dry-run = Look over the refit without changin' a thing
help-update--json = With --check or --builds, print it all as JSON

## wineo dxvk
help-dxvk = List the DXVK builds aboard
help-dxvk--all = List the directories that won't serve as builds too, an' why
help-dxvk-remove = Cast off a build that's aboard
help-dxvk-remove--name = Build to cast off
help-dxvk-remove--yes = Cast it off without a terminal at the helm askin'
help-dxvk-download = Haul down a build
help-dxvk-download--list = List the stable releases to be had without haulin' anythin' down
help-dxvk-download--page = Page o' the release listin'
help-dxvk-download--version = The upstream release tag, to the letter; the newest stable release unless ye say otherwise
help-dxvk-update = Haul down the newest release when it be newer than what's aboard
help-dxvk-update--check = Print what be newer an' haul down nothin'
help-dxvk-update--json = With --check, print it all as JSON

## wineo vkd3d
help-vkd3d = List the vkd3d-proton builds aboard
help-vkd3d--all = List the directories that won't serve as builds too, an' why
help-vkd3d-remove = Cast off a build that's aboard
help-vkd3d-remove--name = Build to cast off
help-vkd3d-remove--yes = Cast it off without a terminal at the helm askin'
help-vkd3d-download = Haul down a build
help-vkd3d-download--list = List the stable releases to be had without haulin' anythin' down
help-vkd3d-download--page = Page o' the release listin'
help-vkd3d-download--version = The upstream release tag, to the letter; the newest stable release unless ye say otherwise
help-vkd3d-update = Haul down the newest release when it be newer than what's aboard
help-vkd3d-update--check = Print what be newer an' haul down nothin'
help-vkd3d-update--json = With --check, print it all as JSON

## wineo templates
help-templates = List the templates `wineo new` can set out from

## wineo programs
help-programs = List the programs aboard an environment
help-programs--name = Environment to search
help-programs--all = List the executables kept back as flotsam too, like uninstallers

## wineo desktop
help-desktop = List the desktop entries wineo has rigged

## wineo art
help-art = Set or cast off an environment's artwork
help-art-set = Copy a picture into the store as an environment's or a target's art
help-art-set--spot = Environment, or one o' its targets
help-art-set--kind = Which manner o' art
help-art-set--file = Picture to copy over
help-art-list = Show an environment's art an' its targets' overrides
help-art-list--env = Environment whose art ye want shown
help-art-fetch = Fetch art from SteamGridDB for kinds that have nary a piece
help-art-fetch--spot = Environment, or one o' its targets
help-art-fetch--search = Search for TERM 'stead of the environment's name
help-art-fetch--game = Use this SteamGridDB game ID 'stead of searchin'
help-art-fetch--only = Fetch this kind an' no other
help-art-fetch--replace = Swap out the art the kinds already have, hand-placed files too
help-art-fetch--asset = Fetch this SteamGridDB asset ID for the --only kind, swappin' out its art
help-art-key = Tuck away a SteamGridDB API key, or cast it off
help-art-key--remove = Scuttle the key tucked away in the keyring an' the key file
help-art-rm = Cast off one piece of art
help-art-rm--spot = Environment, or one o' its targets
help-art-rm--kind = Which manner o' art

## wineo rm
help-rm = Cast off an environment
help-rm--name = Environment to cast off, or with --leftover the name of a prefix's folder
help-rm--include-prefix = Toss the Wine prefix an' snapshots in the trash too
help-rm--force = Cast it off even when its GOG game be halfway through a refit
help-rm--leftover = Toss a prefix no environment sails with in the trash
help-rm--yes = Toss it without askin' first

## wineo restore
help-restore = Bring a trash entry's data back to its old name an' paths
help-restore--id = The trash entry's ID

## wineo trash
help-trash = List the environments ye cast off that can still be brought back
help-trash-list = List the entries kept an' the jobs left unfinished

## wineo prune
help-prune = Scuttle the trash entries ye pick, forever
help-prune--id = Scuttle one trash entry by ID
help-prune--older-than = Scuttle entries strictly older than a positive count of days, e.g. 30d
help-prune--all = Scuttle every trash entry that could be brought back
help-prune--yes = Scuttle without a terminal at the helm askin'

## wineo status
help-status = Show whether environments be under way
help-status--name = Environment to show, every one under way if ye leave it off
help-status--json = Print JSON for the machines

## wineo details
help-details = Show what a game be about, askin' the stores when naught be stowed
help-details--name = Environment to show off
help-details--refresh = Ask again now 'stead o' usin' the stowed copy
help-details--missing = Get word o' every game missin' its details or its ratin'
help-details--app-id = Give the game its number on Steam, or `auto` to take it back aboard
help-details--yes = Use the number with no questions asked, an' without a terminal at the helm
help-details--json = Print JSON for the machines

## wineo stats
help-stats = Show how long ye've played
help-stats--name = Environment to show, the lay of every environment if ye leave it off
help-stats--tags = Show environments with every tag ye give
help-stats--by-tag = Show playtime an' who's in each tag, grouped by tag
help-stats--json = Print JSON for the machines
help-stats--sessions = Throw in the raw session log, only with NAME an' --json
help-stats--import-heroic = Refit every environment's Heroic playtime an' be off

## wineo list
help-list = List environments an' how they fare
help-list--tags = Show environments with every tag ye give
help-list--progress = Show environments with any o' the progress values ye give, or `none` for those without one
help-list--genres = Show environments with every genre ye give, or `none` for those without one
help-list--sources = Show environments from any o' the stores or platforms ye give, like steam or windows
help-list--installed = Leave ashore the Steam games that ain't installed
help-list--running = Show environments that be runnin' or startin'
help-list--sort = Sort by name, last-played, playtime, added, source, or tags, as ye like
help-list--reverse = Turn the order about
help-list--favorites-first = List yer favorites afore the rest
help-list--json = Print JSON for the machines
help-list--search = Show environments whose title, name, or a tag matches these here words

## wineo validate
help-validate = Inspect configs an' leftover state, an' patch what be safe to patch
help-validate--name = Environment to inspect, 'stead of the whole ship
help-validate--fix = Make every fix without askin'
help-validate--json = Print the troubles as JSON, without askin' a thing

## wineo logs
help-logs = Print what an environment's detached voyages put out
help-logs--name = Environment whose log ye want printed
help-logs--follow = Keep printin' new output as it comes in
help-logs--lines = Print the last N lines an' no more
help-logs--previous = Show the voyage before the latest one

## wineo run
help-run = Run an environment lashed to the terminal
help-run--name = Environment to run, lashed to the terminal
help-run--target = Target to launch 'stead of the standard one
help-run--env = Set an environment variable for this voyage, over what the config says
help-run--args = Extra arguments handed to the target

## wineo exec
help-exec = Run some other program inside an environment
help-exec--name = Environment to run the program aboard
help-exec--env = Set an environment variable, over what the config says
help-exec--program = Windows path, Unix path, or a name wine knows by heart, like winecfg
help-exec--args = Arguments handed to the program

## wineo winetricks
help-winetricks = Run winetricks aboard an environment
help-winetricks--help = Print this here help
help-winetricks--env = Set an environment variable, over what the config says
help-winetricks--rest = The environment, then what to hand winetricks, like `-q dotnet48`. Nothin' after the name opens the winetricks GUI

## wineo completions
help-completions = Print a completion script for yer shell
help-completions--shell = Shell to write the script for

## wineo manpages
help-manpages = Write man pages for wineo an' its commands into a folder
help-manpages--dir = Folder to write the man pages into, made if it ain't there
