# Help for each command and argument, named after its path: help-rm for
# `wineo rm`, help-rm--include-prefix for its flag, and -long for a
# long form. A guard test keeps en-US equal to the help clap derives from
# the code. Value names, possible values, and clap's own words stay English.

## wineo
help = Tend Wine environments
help--verbose = Reveal the full detail that lists are wont to leave out, like installed names
help--portable = Keep config and prefixes in DIR, and not in the standard places

## wineo new
help-new = Forge an environment, asking for what it needeth unless given a name
help-new--name = Name of the environment. Without one, wineo asketh for everything
help-new--interactive = Ask for everything, even with a name, beginning from the flags thou gavest
help-new--dry-run = Peruse what would be forged without changing aught
help-new--dir = Prefix directory, defaulteth to { $data }/prefixes/<name>, or DIR/prefixes/<name> with --portable
help-new--runner = Runner to forge the prefix with, defaulteth to wine
help-new--template = Template from which to take thy settings, like gaming
help-new--arch = Prefix architecture, be it win64 or win32
help-new--install-exe = Run an installer after forging the environment
help-new--art = Fetch art from SteamGridDB, seeking the environment's name
help-new--native = Make the environment native, to run Linux programs rather than Windows ones
help-new--exe = Program for the customary target, added once the environment existeth: a path or a name on PATH for --native, a Unix or Windows path for Wine
help-new--desktop = Forge a desktop entry for the --exe target

## wineo clone
help-clone = Make a twin of an environment and its prefix under a new name
help-clone--source = Environment to make a twin of
help-clone--name = Name for the twin environment
help-clone--dir = Destination for the twin, defaulteth to the configured prefix root, or DIR/prefixes with --portable

## wineo portable
help-portable = Copy out an environment into a portable folder
help-portable-copy = Copy out an environment and its snapshots into a portable folder
help-portable-copy--name = Environment to copy out from the standard places
help-portable-copy--to = Portable folder wherein to copy it

## wineo snapshot
help-snapshot = Inscribe or call back a local environment snapshot
help-snapshot-create = Inscribe the prefix and config under a fresh label
help-snapshot-create--env = Environment to take a snapshot of
help-snapshot-create--label = Name for the fresh snapshot
help-snapshot-list = Call the roll of an environment's snapshots
help-snapshot-list--env = Environment whose snapshots to call the roll of
help-snapshot-restore = Call back the inscribed prefix and config
help-snapshot-restore--env = Environment to call back
help-snapshot-restore--label = Snapshot to call back
help-snapshot-restore--yes = Accept the perused restore without a terminal prompt
help-snapshot-remove = Banish a snapshot of a given name
help-snapshot-remove--env = Environment to which the snapshot belongeth
help-snapshot-remove--label = Snapshot to banish
help-snapshot-recover = Wind back an interrupted restore
help-snapshot-recover--env = Environment to wind back

## wineo set
help-set = Alter the settings of an environment, or the global config
help-set--name = Environment to alter, left off with --global
help-set--settings = Thy settings to alter, like runner=wine or targets.app.exe='C:\app.exe'
help-set--unset = Banish a setting
help-set--global = Alter the global config rather than an environment

## wineo tag
help-tag = Add a tag unto environments or banish one
help-tag-add = Add a tag unto environments
help-tag-add--tag = Tag to add or banish
help-tag-add--names = Environments to alter
help-tag-add--json = Write out machine-readable JSON
help-tag-remove = Banish a tag from environments
help-tag-remove--tag = Tag to add or banish
help-tag-remove--names = Environments to alter
help-tag-remove--json = Write out machine-readable JSON

## wineo progress
help-progress = Set or wipe where thou art with environments, like playing or beaten
help-progress-set = Set where thou art with environments: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--value = Where thou art: playing, on-hold, plan-to-play, beaten, completed, or abandoned
help-progress-set--names = Environments to alter
help-progress-set--json = Write out machine-readable JSON
help-progress-clear = Banish environments' progress
help-progress-clear--names = Environments to alter
help-progress-clear--json = Write out machine-readable JSON

## wineo notes
help-notes = Reveal, amend, set, or wipe an environment's notes
help-notes-show = Write out an environment's notes
help-notes-show--name = Environment whose notes these be
help-notes-show--json = Write out machine-readable JSON
help-notes-edit = Amend an environment's notes in $VISUAL or $EDITOR
help-notes-edit--name = Environment whose notes these be
help-notes-set = Inscribe an environment's notes, replacing what is there
help-notes-set--name = Environment whose notes these be
help-notes-set--text = The notes, or `-` to read them from standard input. Empty text doth clear them, and text starting with `-` goeth after `--`
help-notes-set--json = Write out machine-readable JSON
help-notes-clear = Banish environments' notes
help-notes-clear--names = Environments to alter
help-notes-clear--json = Write out machine-readable JSON

## wineo setup
help-setup = Choose, amend, and banish an environment's targets, or run an installer in it
help-setup--name = Environment to make ready

## wineo config
help-config = Write out an environment's config, or the global config
help-config--name = Environment to reveal, or the global config if left off
help-config--path = Write out the file's path rather than its contents

## wineo start
help-start = Send forth an environment in the background
help-start--name = Environment to send forth
help-start--target = Target to send forth rather than the customary one
help-start--env = Set an environment variable for this run, overruling the config
help-start--args = Extra arguments passed unto the target

## wineo install
help-install = Ask Steam to bring hither a Steam game
help-install--name = Steam game to bring hither
help-install--follow = Stay attached and reveal progress until Steam is done

## wineo uninstall
help-uninstall = Ask Steam to take away a Steam game
help-uninstall--name = Steam game to take away
help-uninstall--follow = Stay attached and reveal progress until Steam is done

## wineo stop
help-stop = Cease a running environment
help-stop--name = Environment to cease
help-stop--force = Dispatch everything in the prefix at once, not asking programs to shut

## wineo restart
help-restart = Cease an environment if it runneth, then send it forth again
help-restart--name = Environment to send forth again
help-restart--target = Target to send forth rather than the customary one
help-restart--env = Set an environment variable for this run, overruling the config
help-restart--args = Extra arguments passed unto the target

## wineo runners
help-runners = Call the roll of installed wine runners
help-runners--all = Also call the roll of directories that are not usable as runners, and why
help-runners-remove = Banish an installed runner
help-runners-remove--name = Runner to banish
help-runners-remove--yes = Confirm banishment without a terminal
help-runners-download = Fetch a runner: GE-Proton or Proton-CachyOS
help-runners-download--provider = ge-proton or proton-cachyos; leave it off for guided selection
help-runners-download--list = Call the roll of available stable releases without fetching
help-runners-download--page = Page of the release listing
help-runners-download--version = The upstream release tag, exactly as writ
help-runners-update = Fetch newer builds of what wineo fetched
help-runners-update-long =
    Fetch the newest release of each family wineo hath a build of: GE-Proton, Proton-CachyOS, DXVK, and vkd3d-proton. This one command covereth the graphics components too, so there is nought to run per kind.

    Name families to mend, and only those. Older builds stay; the summary nameth the ones that nought useth and how to banish them. With --check, ask GitHub what is newer and fetch nought; with --json, write that out as JSON. Exiteth 1 when a family could not be looked at or fetched, after the rest ran.
help-runners-update--families = ge-proton, proton-cachyos, dxvk, or vkd3d; leave it off for every one that hath a build
help-runners-update--check = Write out what is newer and fetch nought
help-runners-update--json = With --check, write out JSON
help-runners-switch = Carry every environment that useth one runner unto another
help-runners-switch--from = Runner that the environments do use now
help-runners-switch--to = Runner to carry them unto

## wineo download
help-download = Outmoded: use runners download, dxvk download, or vkd3d download
help-download--provider = ge-proton, proton-cachyos, dxvk, or vkd3d; leave it off for guided selection
help-download--list = Call the roll of available stable releases without fetching
help-download--page = Page of the release listing
help-download--version = The upstream release tag, exactly as writ

## wineo import
help-import = Copy out or adopt a prefix, with Heroic's launch settings if thou wilt
help-import-prefix = Copy out or adopt a Wine or Proton prefix already there
help-import-prefix--source = Directory of a prefix, or a Proton compatdata directory
help-import-prefix--name = Name for the fresh environment
help-import-prefix--runner = An installed runner, or a runner-family alias
help-import-prefix--adopt = Keep the prefix at its original place, and copy it not
help-import-prefix--dir = Destination for the copy, defaulteth to the configured prefix root, or DIR/prefixes with --portable
help-import-prefix--arch = Settle the architecture marker that the registry lacketh
help-import-prefix--import-as = Whether it be a game or software; without it, a scripted import is software
help-import-prefix--interactive = Peruse and amend choices even when flags supply all required values
help-import-prefix--dry-run = Peruse the import without changing aught
help-import-heroic = Welcome in a manually added Heroic game
help-import-heroic--config-dir = From this directory, read Heroic's config
help-import-heroic--list = Call the roll of Heroic sideload candidates without prompting
help-import-heroic--game = Id of the Heroic game
help-import-heroic--name = Name for the fresh environment
help-import-heroic--runner = An installed runner, or a runner-family alias
help-import-heroic--adopt = Keep the Heroic prefix at its original place
help-import-heroic--dir = Destination for the copy, defaulteth to the configured prefix root, or DIR/prefixes with --portable
help-import-heroic--arch = Settle the architecture marker that the registry lacketh
help-import-heroic--desktop = Forge a desktop entry, named after the Heroic title
help-import-heroic--interactive = Peruse and amend choices even when flags supply all required values
help-import-heroic--all = Welcome in every importable Heroic sideload at once
help-import-heroic--yes = Pass by the confirmation, and allow running without a terminal
help-import-heroic--art = Fetch art from SteamGridDB, seeking the Heroic title
help-import-heroic--dry-run = Peruse the import without changing aught
help-import-steam = Welcome in a Steam game, installed or owned
help-import-steam--list = Call the roll of Steam games without prompting
help-import-steam--game = Id of the Steam app
help-import-steam--name = Name for the fresh environment
help-import-steam--all = Welcome in every installed Steam game
help-import-steam--owned = Also welcome in the games thou ownest but hast not installed
help-import-steam--yes = Pass by the bulk confirmation
help-import-steam--art = Fetch absent art from SteamGridDB, seeking it by Steam app id
help-import-steam--refresh = Fetch the owned games anew, rather than using the inscribed list
help-import-steam--dry-run = Peruse the import without changing aught
help-import-steam--key = Inscribe a Steam Web API key, to see the games thou hast not installed
help-import-steam--remove-key = Destroy the inscribed Steam Web API key
help-import-gog = Present thyself to GOG, call the roll of thy games, bring them hither, or transplant the ones Heroic installed
help-import-gog--login = Present thyself to GOG in thy browser
help-import-gog--logout = Banish the inscribed GOG login and its owned-games list
help-import-gog--list = Call the roll of the games thou ownest on GOG
help-import-gog--refresh = With --list, fetch the owned games anew, rather than using the inscribed list
help-import-gog--json = With --list, write out JSON
help-import-gog--forget = Forget the inscribed state of a game folder that no environment owneth, or of an install that ceased before its environment was forged
help-import-gog--game = Bring hither a game by GOG id, or transplant it when Heroic hath it
help-import-gog--platform = With --game, the platform to bring hither for, Linux when GOG hath a Linux installer
help-import-gog--track = With --game, galaxy or installer, Galaxy's builds when GOG hath one for a Windows game
help-import-gog--branch = With --game, bring hither from this Galaxy branch and follow it
help-import-gog--password-stdin = With --branch, read the password of the branch from standard input
help-import-gog--build = With --game, bring hither one of the builds GOG listeth, by id or version name, and stay upon it
help-import-gog--language = With --game, the language to bring it hither in, a locale tag like fr-FR
help-import-gog--runner = With --game, the runner that a Windows game's environment getteth
help-import-gog--arch = With --game, a Windows game's prefix architecture, be it win64 or win32
help-import-gog--dir = With --game, the folder to bring hither into, rather than the games folder
help-import-gog--all = Transplant every game that Heroic hath installed
help-import-gog--yes = Pass by the confirmation, and allow running without a terminal
help-import-gog--dry-run = Peruse the install or migration without changing aught
help-import-epic = Present thyself to Epic, call the roll of thy games, and bring them hither
help-import-epic--login = Present thyself to Epic in thy browser
help-import-epic--logout = Take thy leave of Epic, and banish the owned-games list
help-import-epic--list = Call the roll of the games thou ownest on Epic
help-import-epic--refresh = With --list, fetch the owned games anew, rather than using the inscribed list
help-import-epic--json = With --list, write out JSON
help-import-epic--game = Bring hither a game by its Epic id, or end an install that did not end
help-import-epic--forget = Forget a game no environment owneth, leaving its files
help-import-epic--runner = With --game, the runner that the game's environment getteth
help-import-epic--arch = With --game, the prefix architecture, be it win64 or win32
help-import-epic--dir = With --game, the folder to bring hither into, rather than the games folder
help-import-epic--yes = Pass by the questions, agreeing to fetch Legendary, and allow running without a terminal
help-import-epic--dry-run = Say what would happen without fetching Legendary or changing aught
help-import-roms = Welcome in emulated games from a folder of ROMs, or one game's file
help-import-roms--path = A folder of games, or the file of one game
help-import-roms--emulator = The emulator by its id, like dolphin or retroarch
help-import-roms--exe = With --emulator, run it from this file, such as an AppImage
help-import-roms--custom = The command of a custom emulator, a path or a name on PATH
help-import-roms--args = With --custom, its arguments in one string, with {"{"}rom{"}"} standing for the game
help-import-roms--ext = With --custom, the file types of its games, like nsp,xci
help-import-roms--core = Core of RetroArch, by id, name, file name, or path
help-import-roms--system = The system for games whose file type telleth not, or a custom emulator's
help-import-roms--list = Call the roll of the games without welcoming them in
help-import-roms--game = Welcome in one game, by its title, file name, or path
help-import-roms--all = Welcome in every game not yet welcomed in
help-import-roms--yes = Pass by the confirmation
help-import-roms--no-fullscreen = Send not the games forth in fullscreen
help-import-roms--art = Fetch art from SteamGridDB, using the foremost match for each title
help-import-roms--dry-run = Peruse the import without changing aught
help-import-roms--emulators = Call the roll of the emulators wineo found, and RetroArch's cores
help-import-roms--json = With --list or --emulators, write out JSON

## wineo update
help-update = Look in GOG and Epic for mendings to the games wineo manageth
help-update--name = Environment to look at or mend
help-update--all = Every GOG and Epic game, which is customary for --check
help-update--check = Call the roll of the mendings GOG and Epic offer, and alter nought
help-update--reinstall = Forge a game anew from GOG's current files, even when nought hath changed
help-update--track = With --reinstall, the track to put the game upon
help-update--repair = Look at every file of a Galaxy or Epic game, and set right what is absent or marred
help-update--branch = Follow this Galaxy branch from now on, and mend from it
help-update--password-stdin = With --branch, read the password of the branch from standard input
help-update--default-branch = Return to the customary Galaxy branch, and mend from it
help-update--build = Bring hither one of the builds named by --builds, by id or version name, and stay upon it
help-update--latest = Cease staying upon a build, and mend to the newest of the branch followed
help-update--builds = Call the roll of the builds GOG offereth for a Galaxy game, and alter nought
help-update--refresh = Fetch GOG's game details anew, rather than using the inscribed copy
help-update--yes = Pass by the confirmation, and allow running without a terminal
help-update--dry-run = Peruse the mending without altering aught
help-update--json = With --check or --builds, write out JSON

## wineo dxvk
help-dxvk = Call the roll of installed DXVK builds
help-dxvk--all = Also call the roll of directories that are not usable builds, and why
help-dxvk-remove = Banish an installed build
help-dxvk-remove--name = Build to banish
help-dxvk-remove--yes = Confirm banishment without a terminal
help-dxvk-download = Fetch a build
help-dxvk-download--list = Call the roll of available stable releases without fetching
help-dxvk-download--page = Page of the release listing
help-dxvk-download--version = The upstream release tag, exactly as writ; the newest stable release, as is customary
help-dxvk-update = Fetch the newest release when it is newer than what is installed
help-dxvk-update--check = Write out what is newer and fetch nought
help-dxvk-update--json = With --check, write out JSON

## wineo vkd3d
help-vkd3d = Call the roll of installed vkd3d-proton builds
help-vkd3d--all = Also call the roll of directories that are not usable builds, and why
help-vkd3d-remove = Banish an installed build
help-vkd3d-remove--name = Build to banish
help-vkd3d-remove--yes = Confirm banishment without a terminal
help-vkd3d-download = Fetch a build
help-vkd3d-download--list = Call the roll of available stable releases without fetching
help-vkd3d-download--page = Page of the release listing
help-vkd3d-download--version = The upstream release tag, exactly as writ; the newest stable release, as is customary
help-vkd3d-update = Fetch the newest release when it is newer than what is installed
help-vkd3d-update--check = Write out what is newer and fetch nought
help-vkd3d-update--json = With --check, write out JSON

## wineo templates
help-templates = Call the roll of the templates `wineo new` can start from

## wineo programs
help-programs = Call the roll of the programs installed in an environment
help-programs--name = Environment wherein to look
help-programs--all = Also call the roll of the executables held back as noise, like uninstallers

## wineo desktop
help-desktop = Call the roll of the desktop entries wineo hath written

## wineo art
help-art = Set or banish an environment's artwork
help-art-set = Copy an image unto the store as an environment's or a target's art
help-art-set--spot = Environment, or else one of its targets
help-art-set--kind = Manner of art
help-art-set--file = Image file to copy out
help-art-list = Reveal an environment's art and its targets' overrides
help-art-list--env = Environment whose art to reveal
help-art-fetch = Fetch art from SteamGridDB for kinds that hold none
help-art-fetch--spot = Environment, or else one of its targets
help-art-fetch--search = Seek TERM instead of the environment's name
help-art-fetch--game = Use this SteamGridDB game ID rather than seeking
help-art-fetch--only = Fetch only this sort
help-art-fetch--replace = Replace the art the kinds already hold, manual files included
help-art-fetch--asset = Fetch this SteamGridDB asset ID for the --only sort, replacing its art
help-art-key = Inscribe a SteamGridDB API key, or banish it
help-art-key--remove = Destroy the inscribed key from the keyring and the key file
help-art-rm = Banish one piece of art
help-art-rm--spot = Environment, or else one of its targets
help-art-rm--kind = Manner of art

## wineo rm
help-rm = Banish an environment
help-rm--name = Environment to banish, or with --leftover the name of a prefix's folder
help-rm--include-prefix = Also move the Wine prefix and snapshots unto the trash
help-rm--force = Banish it even when its GOG game is mid-mending
help-rm--leftover = Send a prefix that no environment useth unto the trash
help-rm--yes = Send it without asking for thy leave

## wineo restore
help-restore = Call back a trash entry's data unto its original name and paths
help-restore--id = ID of the trash entry

## wineo trash
help-trash = Call the roll of recoverable environment banishments
help-trash-list = Call the roll of retained entries and unfinished operations

## wineo prune
help-prune = Permanently destroy selected trash entries
help-prune--id = Destroy one trash entry by ID
help-prune--older-than = Destroy entries strictly older than a positive number of days, e.g. 30d
help-prune--all = Destroy every restorable trash entry
help-prune--yes = Confirm destruction without a terminal

## wineo status
help-status = Reveal whether environments are running
help-status--name = Environment to reveal, every running environment if left off
help-status--json = Write out machine-readable JSON

## wineo details
help-details = Reveal what a game is about, seeking it online when nought is saved
help-details--name = Environment to reveal
help-details--refresh = Ask anew this instant, and heed not the saved copy
help-details--missing = Seek tidings of every game that lacketh details or a rating
help-details--app-id = Bestow on the game its number on Steam, or `auto` to take it back
help-details--yes = Use the number unasked, and without a terminal
help-details--json = Write out machine-readable JSON

## wineo stats
help-stats = Reveal playtime
help-stats--name = Environment to reveal, every environment's overview if left off
help-stats--tags = Reveal environments with every given tag
help-stats--by-tag = Reveal playtime and membership grouped by tag
help-stats--json = Write out machine-readable JSON
help-stats--sessions = Include the raw log of sessions, only with NAME and --json
help-stats--import-heroic = Mend every environment's Heroic playtime and exit

## wineo list
help-list = Call the roll of environments and their state
help-list--tags = Reveal environments with every given tag
help-list--progress = Reveal environments with any of the given progress values, or `none` for those lacking one
help-list--genres = Reveal environments with every given genre, or `none` for those lacking one
help-list--sources = Reveal environments from any of the given stores or platforms, like steam or windows
help-list--installed = Omit the Steam games that are not installed
help-list--running = Reveal environments that run, or are about to
help-list--sort = Order them by name, last-played, playtime, added, source, or tags
help-list--reverse = Turn the order about
help-list--favorites-first = List thy favorites ere the rest
help-list--json = Write out machine-readable JSON
help-list--search = Reveal environments whose title, name, or a tag matcheth these words

## wineo validate
help-validate = Look at configs and leftover state, and set right what is safe to set right
help-validate--name = Environment to look at, rather than everything
help-validate--fix = Apply every fix, asking nought
help-validate--json = Write out the problems as JSON, without asking aught

## wineo logs
help-logs = Write out the output of an environment's detached runs
help-logs--name = Environment whose log to write out
help-logs--follow = Keep writing out new output as it is writ
help-logs--lines = Write out only the last N lines
help-logs--previous = Reveal the run before the newest one

## wineo run
help-run = Run an environment attached unto the terminal
help-run--name = Environment to set running
help-run--target = Target to send forth rather than the customary one
help-run--env = Set an environment variable for this run, overruling the config
help-run--args = Extra arguments passed unto the target

## wineo exec
help-exec = Run another program within an environment
help-exec--name = Environment in which to run the program
help-exec--env = Set an environment variable, overruling the config
help-exec--program = Windows path, Unix path, or a name wine knoweth, like winecfg
help-exec--args = Arguments passed unto the program

## wineo winetricks
help-winetricks = Run winetricks within an environment
help-winetricks--help = Write out this help
help-winetricks--env = Set an environment variable, overruling the config
help-winetricks--rest = The environment, then what to pass unto winetricks, like `-q dotnet48`. Nought after the name openeth the winetricks GUI

## wineo completions
help-completions = Write out a shell completion script
help-completions--shell = Shell for which to forge the script

## wineo manpages
help-manpages = Write out man pages for wineo and its commands into a folder
help-manpages--dir = Folder wherein to write the man pages, forged if absent
