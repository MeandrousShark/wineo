# Help for each command and argument, named after its path: help-rm for
# `wineo rm`, help-rm--include-prefix for its flag, and -long for a
# long form. A guard test keeps en-US equal to the help clap derives from
# the code. Value names, possible values, and clap's own words stay English.

## wineo
help = Manage Wine environments
help--verbose = Show full detail that lists normally leave out, like installed names
help--portable = Keep config and prefixes in DIR instead of the standard locations

## wineo new
help-new = Create an environment, asking for what it needs unless given a name
help-new--name = Name of the environment. Without one, wineo asks for everything
help-new--interactive = Ask for everything even with a name, starting from the flags given
help-new--dry-run = Review what would be created without changing anything
help-new--dir = Prefix directory, defaults to { $data }/prefixes/<name>, or DIR/prefixes/<name> with --portable
help-new--runner = Runner to create the prefix with, defaults to wine
help-new--template = Template to take settings from, like gaming
help-new--arch = Prefix architecture, win64 or win32
help-new--install-exe = Run an installer after creating the environment
help-new--art = Fetch art from SteamGridDB, searching the environment's name
help-new--native = Make the environment native, running Linux programs instead of Windows ones
help-new--exe = Program for the default target, added once the environment exists: a path or a name on PATH for --native, a Unix or Windows path for Wine
help-new--desktop = Make a desktop entry for the --exe target

## wineo clone
help-clone = Copy an environment and its prefix under a new name
help-clone--source = Environment to copy
help-clone--name = Name for the copied environment
help-clone--dir = Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable

## wineo portable
help-portable = Copy an environment into a portable folder
help-portable-copy = Copy an environment and its snapshots into a portable folder
help-portable-copy--name = Environment to copy from the standard locations
help-portable-copy--to = Portable folder to copy into

## wineo snapshot
help-snapshot = Save or restore a local environment snapshot
help-snapshot-create = Save the prefix and config under a new label
help-snapshot-create--env = Environment to snapshot
help-snapshot-create--label = Name for the new snapshot
help-snapshot-list = List an environment's snapshots
help-snapshot-list--env = Environment whose snapshots to list
help-snapshot-restore = Restore the saved prefix and config
help-snapshot-restore--env = Environment to restore
help-snapshot-restore--label = Snapshot to restore
help-snapshot-restore--yes = Accept the reviewed restore without a terminal prompt
help-snapshot-remove = Remove a named snapshot
help-snapshot-remove--env = Environment the snapshot belongs to
help-snapshot-remove--label = Snapshot to remove
help-snapshot-recover = Roll back an interrupted restore
help-snapshot-recover--env = Environment to roll back

## wineo set
help-set = Change settings of an environment, or the global config
help-set--name = Environment to change, left out with --global
help-set--settings = Settings to change, like runner=wine or targets.app.exe='C:\app.exe'
help-set--unset = Remove a setting
help-set--global = Change the global config instead of an environment

## wineo tag
help-tag = Add a tag to environments or remove one
help-tag-add = Add a tag to environments
help-tag-add--tag = Tag to add or remove
help-tag-add--names = Environments to change
help-tag-add--json = Print machine-readable JSON
help-tag-remove = Remove a tag from environments
help-tag-remove--tag = Tag to add or remove
help-tag-remove--names = Environments to change
help-tag-remove--json = Print machine-readable JSON

## wineo progress
help-progress = Set or clear where you are with environments, like playing or beaten
help-progress-set = Set where you are with environments: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--value = Where you are: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--names = Environments to change
help-progress-set--json = Print machine-readable JSON
help-progress-clear = Remove environments' progress
help-progress-clear--names = Environments to change
help-progress-clear--json = Print machine-readable JSON

## wineo notes
help-notes = Show, edit, set, or clear an environment's notes
help-notes-show = Print an environment's notes
help-notes-show--name = Environment whose notes these are
help-notes-show--json = Print machine-readable JSON
help-notes-edit = Edit an environment's notes in $VISUAL or $EDITOR
help-notes-edit--name = Environment whose notes these are
help-notes-set = Save an environment's notes, replacing what's there
help-notes-set--name = Environment whose notes these are
help-notes-set--text = The notes, or `-` to read them from standard input. Empty clears them, and text starting with `-` goes after `--`
help-notes-set--json = Print machine-readable JSON
help-notes-clear = Remove environments' notes
help-notes-clear--names = Environments to change
help-notes-clear--json = Print machine-readable JSON

## wineo setup
help-setup = Pick, edit, and remove an environment's targets, or run an installer in it
help-setup--name = Environment to set up

## wineo config
help-config = Print an environment's config, or the global config
help-config--name = Environment to show, or the global config if left out
help-config--path = Print the file's path instead of its contents

## wineo start
help-start = Start an environment in the background
help-start--name = Environment to start
help-start--target = Target to launch instead of the default
help-start--env = Set an environment variable for this run, overriding the config
help-start--args = Extra arguments passed to the target

## wineo install
help-install = Ask Steam to install a Steam game
help-install--name = Steam game to install
help-install--follow = Stay attached and show progress until Steam is done

## wineo uninstall
help-uninstall = Ask Steam to uninstall a Steam game
help-uninstall--name = Steam game to uninstall
help-uninstall--follow = Stay attached and show progress until Steam is done

## wineo stop
help-stop = Stop a running environment
help-stop--name = Environment to stop
help-stop--force = Kill everything in the prefix right away instead of asking programs to close

## wineo restart
help-restart = Stop an environment if it's running, then start it again
help-restart--name = Environment to restart
help-restart--target = Target to launch instead of the default
help-restart--env = Set an environment variable for this run, overriding the config
help-restart--args = Extra arguments passed to the target

## wineo runners
help-runners = List installed wine runners
help-runners--all = Also list directories that aren't usable as runners, and why
help-runners-remove = Remove an installed runner
help-runners-remove--name = Runner to remove
help-runners-remove--yes = Confirm removal without a terminal
help-runners-download = Download a runner: GE-Proton or Proton-CachyOS
help-runners-download--provider = ge-proton or proton-cachyos; omit for guided selection
help-runners-download--list = List available stable releases without downloading
help-runners-download--page = Release listing page
help-runners-download--version = Exact upstream release tag
help-runners-update = Download newer builds of what wineo downloaded
help-runners-update-long =
    Download the newest release of each family wineo has a build of: GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton. This one command covers the graphics components too, so there is nothing to run per kind.

    Name families to update only those. Older builds stay; the summary names the ones nothing uses and how to remove them. With --check, ask GitHub what is newer and download nothing; --json prints that as JSON. Exits 1 when a family couldn't be checked or downloaded, after the rest ran.
help-runners-update--families = ge-proton, proton-cachyos, dxvk, or vkd3d; omit for every one that has a build
help-runners-update--check = Print what is newer and download nothing
help-runners-update--json = With --check, print JSON
help-runners-switch = Move every environment that uses one runner to another
help-runners-switch--from = Runner the environments use now
help-runners-switch--to = Runner to move them to

## wineo download
help-download = Deprecated: use runners download, dxvk download, or vkd3d download
help-download--provider = ge-proton, proton-cachyos, dxvk, or vkd3d; omit for guided selection
help-download--list = List available stable releases without downloading
help-download--page = Release listing page
help-download--version = Exact upstream release tag

## wineo import
help-import = Copy or adopt a prefix, with optional Heroic launch settings
help-import-prefix = Copy or adopt an existing Wine or Proton prefix
help-import-prefix--source = Prefix directory, or a Proton compatdata directory
help-import-prefix--name = Name for the new environment
help-import-prefix--runner = Installed runner or runner-family alias
help-import-prefix--adopt = Keep the prefix at its original location instead of copying it
help-import-prefix--dir = Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable
help-import-prefix--arch = Resolve a missing registry architecture marker
help-import-prefix--import-as = Whether it's a game or software; without it a scripted import is software
help-import-prefix--interactive = Review and edit choices even when flags supply all required values
help-import-prefix--dry-run = Review the import without changing anything
help-import-heroic = Import a manually added Heroic game
help-import-heroic--config-dir = Read Heroic's config from this directory
help-import-heroic--list = List Heroic sideload candidates without prompting
help-import-heroic--game = Heroic game id
help-import-heroic--name = Name for the new environment
help-import-heroic--runner = Installed runner or runner-family alias
help-import-heroic--adopt = Keep the Heroic prefix at its original location
help-import-heroic--dir = Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable
help-import-heroic--arch = Resolve a missing registry architecture marker
help-import-heroic--desktop = Create a desktop entry, named after the Heroic title
help-import-heroic--interactive = Review and edit choices even when flags supply all required values
help-import-heroic--all = Import every importable Heroic sideload at once
help-import-heroic--yes = Skip the confirmation and allow running without a terminal
help-import-heroic--art = Fetch art from SteamGridDB, searching the Heroic title
help-import-heroic--dry-run = Review the import without changing anything
help-import-steam = Import a Steam game, installed or owned
help-import-steam--list = List Steam games without prompting
help-import-steam--game = Steam app id
help-import-steam--name = Name for the new environment
help-import-steam--all = Import every installed Steam game
help-import-steam--owned = Also import the games you own but haven't installed
help-import-steam--yes = Skip the bulk confirmation
help-import-steam--art = Fetch missing art from SteamGridDB by Steam app id
help-import-steam--refresh = Fetch the owned games again instead of using the saved list
help-import-steam--dry-run = Review the import without changing anything
help-import-steam--key = Save a Steam Web API key, to see the games you haven't installed
help-import-steam--remove-key = Delete the saved Steam Web API key
help-import-gog = Log in to GOG, list your games, install them, or migrate the ones Heroic installed
help-import-gog--login = Log in to GOG in your browser
help-import-gog--logout = Remove the saved GOG login and its owned-games list
help-import-gog--list = List the games you own on GOG
help-import-gog--refresh = With --list, fetch the owned games again instead of using the saved list
help-import-gog--json = With --list, print JSON
help-import-gog--forget = Forget the saved state of a game folder that no environment owns, or of an install that stopped before its environment was created
help-import-gog--game = Install a game by GOG id, or migrate it when Heroic has it
help-import-gog--platform = With --game, the platform to install for, Linux when GOG has a Linux installer
help-import-gog--track = With --game, galaxy or installer, Galaxy's builds when GOG has one for a Windows game
help-import-gog--branch = With --game, install from this Galaxy branch and follow it
help-import-gog--password-stdin = With --branch, read the branch's password from standard input
help-import-gog--build = With --game, install one of the builds GOG lists, by id or version name, and stay on it
help-import-gog--language = With --game, the language to install in, a locale tag like fr-FR
help-import-gog--runner = With --game, the runner a Windows game's environment gets
help-import-gog--arch = With --game, a Windows game's prefix architecture, win64 or win32
help-import-gog--dir = With --game, the folder to install into instead of the games folder
help-import-gog--all = Migrate every game Heroic installed
help-import-gog--yes = Skip the confirmation and allow running without a terminal
help-import-gog--dry-run = Review the install or migration without changing anything
help-import-epic = Log in to Epic, list your games, and install them
help-import-epic--login = Log in to Epic in your browser
help-import-epic--logout = Log out of Epic and remove the owned-games list
help-import-epic--list = List the games you own on Epic
help-import-epic--refresh = With --list, fetch the owned games again instead of using the saved list
help-import-epic--json = With --list, print JSON
help-import-epic--game = Install a game by its Epic id, or finish an install that didn't finish
help-import-epic--forget = Forget a game no environment owns, leaving its files
help-import-epic--runner = With --game, the runner the game's environment gets
help-import-epic--arch = With --game, the prefix architecture, win64 or win32
help-import-epic--dir = With --game, the folder to install into instead of the games folder
help-import-epic--yes = Skip the questions, agreeing to download Legendary, and allow running without a terminal
help-import-epic--dry-run = Say what would happen without downloading Legendary or changing anything
help-import-roms = Import emulated games from a folder of ROMs, or one game's file
help-import-roms--path = A folder of games, or one game's file
help-import-roms--emulator = The emulator, by id, like dolphin or retroarch
help-import-roms--exe = With --emulator, run it from this file, like an AppImage
help-import-roms--custom = A custom emulator's command, a path or a name on PATH
help-import-roms--args = With --custom, its arguments in one string, with {"{"}rom{"}"} for the game
help-import-roms--ext = With --custom, its games' file types, like nsp,xci
help-import-roms--core = RetroArch's core, by id, name, file name, or path
help-import-roms--system = The system for games whose file type doesn't tell, or a custom emulator's
help-import-roms--list = List the games without importing
help-import-roms--game = Import one game, by its title, file name, or path
help-import-roms--all = Import every game not imported yet
help-import-roms--yes = Skip the confirmation
help-import-roms--no-fullscreen = Don't start the games in fullscreen
help-import-roms--art = Fetch art from SteamGridDB, using the top match for each title
help-import-roms--dry-run = Review the import without changing anything
help-import-roms--emulators = List the emulators wineo found, and RetroArch's cores
help-import-roms--json = With --list or --emulators, print JSON

## wineo update
help-update = Check GOG and Epic for updates to the games wineo manages
help-update--name = Environment to check or update
help-update--all = Every GOG and Epic game, which is the default for --check
help-update--check = List the updates GOG and Epic offer and change nothing
help-update--reinstall = Rebuild a game from GOG's current files even when nothing changed
help-update--track = With --reinstall, the track to put the game on
help-update--repair = Check every file of a Galaxy or Epic game and fix what is missing or damaged
help-update--branch = Follow this Galaxy branch from now on, and update from it
help-update--password-stdin = With --branch, read the branch's password from standard input
help-update--default-branch = Return to the default Galaxy branch, and update from it
help-update--build = Install one of the builds --builds lists, by id or version name, and stay on it
help-update--latest = Stop staying on a build, and update to the latest of the branch followed
help-update--builds = List the builds GOG offers for a Galaxy game and change nothing
help-update--refresh = Fetch GOG's game details again instead of using the saved copy
help-update--yes = Skip the confirmation and allow running without a terminal
help-update--dry-run = Review the update without changing anything
help-update--json = With --check or --builds, print JSON

## wineo dxvk
help-dxvk = List installed DXVK builds
help-dxvk--all = Also list directories that aren't usable builds, and why
help-dxvk-remove = Remove an installed build
help-dxvk-remove--name = Build to remove
help-dxvk-remove--yes = Confirm removal without a terminal
help-dxvk-download = Download a build
help-dxvk-download--list = List available stable releases without downloading
help-dxvk-download--page = Release listing page
help-dxvk-download--version = Exact upstream release tag; the newest stable release by default
help-dxvk-update = Download the newest release when it is newer than what is installed
help-dxvk-update--check = Print what is newer and download nothing
help-dxvk-update--json = With --check, print JSON

## wineo vkd3d
help-vkd3d = List installed vkd3d-proton builds
help-vkd3d--all = Also list directories that aren't usable builds, and why
help-vkd3d-remove = Remove an installed build
help-vkd3d-remove--name = Build to remove
help-vkd3d-remove--yes = Confirm removal without a terminal
help-vkd3d-download = Download a build
help-vkd3d-download--list = List available stable releases without downloading
help-vkd3d-download--page = Release listing page
help-vkd3d-download--version = Exact upstream release tag; the newest stable release by default
help-vkd3d-update = Download the newest release when it is newer than what is installed
help-vkd3d-update--check = Print what is newer and download nothing
help-vkd3d-update--json = With --check, print JSON

## wineo templates
help-templates = List the templates `wineo new` can start from

## wineo programs
help-programs = List the programs installed in an environment
help-programs--name = Environment to look in
help-programs--all = Also list the executables held back as noise, like uninstallers

## wineo desktop
help-desktop = List the desktop entries wineo has written

## wineo art
help-art = Set or remove an environment's artwork
help-art-set = Copy an image into the store as an environment's or a target's art
help-art-set--spot = Environment, or one of its targets
help-art-set--kind = Kind of art
help-art-set--file = Image file to copy
help-art-list = Show an environment's art and its targets' overrides
help-art-list--env = Environment whose art to show
help-art-fetch = Fetch art from SteamGridDB for kinds that have none
help-art-fetch--spot = Environment, or one of its targets
help-art-fetch--search = Search for TERM instead of the environment's name
help-art-fetch--game = Use this SteamGridDB game ID instead of searching
help-art-fetch--only = Fetch only this kind
help-art-fetch--replace = Replace art the kinds already have, manual files included
help-art-fetch--asset = Fetch this SteamGridDB asset ID for the --only kind, replacing its art
help-art-key = Save a SteamGridDB API key, or remove it
help-art-key--remove = Delete the saved key from the keyring and the key file
help-art-rm = Remove one piece of art
help-art-rm--spot = Environment, or one of its targets
help-art-rm--kind = Kind of art

## wineo rm
help-rm = Remove an environment
help-rm--name = Environment to remove, or with --leftover a prefix's folder name
help-rm--include-prefix = Also move the Wine prefix and snapshots to trash
help-rm--force = Remove it even when its GOG game is mid-update
help-rm--leftover = Move a prefix no environment uses to trash
help-rm--yes = Move it without asking for confirmation

## wineo restore
help-restore = Return a trash entry's data to its original name and paths
help-restore--id = Trash entry ID

## wineo trash
help-trash = List recoverable environment removals
help-trash-list = List retained entries and unfinished operations

## wineo prune
help-prune = Permanently delete selected trash entries
help-prune--id = Delete one trash entry by ID
help-prune--older-than = Delete entries strictly older than a positive number of days, e.g. 30d
help-prune--all = Delete every restorable trash entry
help-prune--yes = Confirm deletion without a terminal

## wineo status
help-status = Show whether environments are running
help-status--name = Environment to show, every running environment if left out
help-status--json = Print machine-readable JSON

## wineo details
help-details = Show what a game is about, looking it up online when nothing is saved
help-details--name = Environment to show
help-details--refresh = Ask again now instead of using the saved copy
help-details--missing = Look up every game with details or a rating missing
help-details--app-id = Give the game its number on Steam, or `auto` to take it back
help-details--yes = Use the number without a question, and without a terminal
help-details--json = Print machine-readable JSON

## wineo stats
help-stats = Show playtime
help-stats--name = Environment to show, every environment's overview if left out
help-stats--tags = Show environments with every given tag
help-stats--by-tag = Show playtime and membership grouped by tag
help-stats--json = Print machine-readable JSON
help-stats--sessions = Include the raw session log, only with NAME and --json
help-stats--import-heroic = Update every environment's Heroic playtime and exit

## wineo list
help-list = List environments and their state
help-list--tags = Show environments with every given tag
help-list--progress = Show environments with any of the given progress values, or `none` for those without one
help-list--genres = Show environments with every given genre, or `none` for those without one
help-list--sources = Show environments from any of the given stores or platforms, like steam or windows
help-list--installed = Leave out Steam games that aren't installed
help-list--running = Show environments that are running or starting
help-list--sort = Sort by name, last-played, playtime, added, source, or tags
help-list--reverse = Turn the order around
help-list--favorites-first = List favorites before the rest
help-list--json = Print machine-readable JSON
help-list--search = Show environments whose title, name, or a tag matches these words

## wineo validate
help-validate = Check configs and leftover state, and fix what is safe to fix
help-validate--name = Environment to check, instead of everything
help-validate--fix = Apply every fix without asking
help-validate--json = Print the problems as JSON, without asking anything

## wineo logs
help-logs = Print the output of an environment's detached runs
help-logs--name = Environment whose log to print
help-logs--follow = Keep printing new output as it's written
help-logs--lines = Print only the last N lines
help-logs--previous = Show the run before the latest one

## wineo run
help-run = Run an environment attached to the terminal
help-run--name = Environment to run
help-run--target = Target to launch instead of the default
help-run--env = Set an environment variable for this run, overriding the config
help-run--args = Extra arguments passed to the target

## wineo exec
help-exec = Run another program inside an environment
help-exec--name = Environment to run the program in
help-exec--env = Set an environment variable, overriding the config
help-exec--program = Windows path, Unix path, or a name wine knows like winecfg
help-exec--args = Arguments passed to the program

## wineo winetricks
help-winetricks = Run winetricks in an environment
help-winetricks--help = Print this help
help-winetricks--env = Set an environment variable, overriding the config
help-winetricks--rest = The environment, then what to pass winetricks, like `-q dotnet48`. Nothing after the name opens the winetricks GUI

## wineo completions
help-completions = Print a shell completion script
help-completions--shell = Shell to generate the script for

## wineo manpages
help-manpages = Write man pages for wineo and its commands into a folder
help-manpages--dir = Folder to write the man pages into, created if missing
