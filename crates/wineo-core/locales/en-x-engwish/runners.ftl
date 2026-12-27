# Runners, which are versions of Wine, Proton, or CrossOver, and what runs
# through them: components, winetricks, and emulators. $path is a whole path
# and $name an environment's name, both shown as they are. Words in backticks
# are typed or read back exactly.

## Why a folder can't be used as a runner or a build. These also go inside
## brackets.

core-runners-skip-alias = this name is wesewved for a wunner awias
core-runners-skip-system = `wine` is wesewved for the system wine
core-runners-skip-name = not a usabwe name: use wetters, digits, `-`, `_`, and `.`
core-runners-skip-no-wine = no bin/wine and no proton scwipt
core-runners-skip-no-wineserver = no bin/wineserver
core-runners-skip-not-executable = its wine or proton pwogwam is not executabwe
core-runners-skip-latest = `latest` is wesewved for the newest buiwd
# $file is a file the folder lacks, like x64/dxgi.dll.
core-runners-skip-no-file = no { $file }

## Running Wine's programs, and waiting for them to stop.

# $status is the system's own words, like exit status: 1.
core-runners-wineserver-failed = wineserver -w faiwed ({ $status })
core-runners-wineserver-signal = wineserver -w was ended by signal { $signal }
core-runners-signal-group = faiwed to signal pwocess gwoup { $group }
core-runners-signal-tracked = faiwed to signal twacked pwocess gwoup
core-runners-group-unconfirmed-late = pwocess-gwoup ownewship could not be confiwmed in time
core-runners-group-uninspected = pwocess-gwoup members could not be inspected

## CrossOver, on a Mac. A bottle is its word for a prefix. $app is the app's
## name, like CrossOver.app, and $runner the name wineo calls it by.

core-runners-crossover-no-loader = no arm64 woader (lib/wine/aarch64-unix/wine.app), so it can't wun arm64 bottwes
core-runners-crossover-reserved = this name is wesewved for CrossOver
core-runners-crossover-not-installed = wunner `{ $runner }` needs { $app }, which isn't in /Applications or ~/Applications

# One of the two apps can't be used, and $other, in $other_app, can.
core-runners-crossover-other-missing = wunner `{ $runner }`: { $app } isn't instawwed, but `{ $other }` ({ $other_app }) is. Move enviwonments to it with `wineo runners switch { $runner } { $other }`.
core-runners-crossover-other-no-loader = wunner `{ $runner }`: { $app } isn't instawwed with its arm64 woader, but `{ $other }` ({ $other_app }) is. Move enviwonments to it with `wineo runners switch { $runner } { $other }`.
# $reason is one of the reasons a folder can't be used as a runner.
core-runners-crossover-other-unusable = { $app } can't be used ({ $reason }), but `{ $other }` ({ $other_app }) is. Move enviwonments to it with `wineo runners switch { $runner } { $other }`.

# $log is a whole path, and $reason cxbottle's own words.
core-runners-crossover-create = cxbottle faiwed to cweate the bottwe, full output in { $log }
core-runners-crossover-create-reason = cxbottle faiwed to cweate the bottwe: { $reason }, full output in { $log }
core-runners-crossover-restore = cxbottle faiwed to pwepawe the copied bottwe { $path }
core-runners-crossover-restore-reason = cxbottle faiwed to pwepawe the copied bottwe { $path }: { $reason }

# $arch is like win64.
core-runners-crossover-arch = { $path } is a { $arch } bottwe, and wineo wuns onwy arm64 bottwes. Convewt it in CrossOver fiwst.
core-runners-crossover-arch-unknown = { $path } is an unknown kind of bottwe, and wineo wuns onwy arm64 bottwes. Convewt it in CrossOver fiwst.
core-runners-crossover-not-preview = { $path } isn't a CrossOver Preview bottwe, so `crossover-preview` can't wun it. Convewt it in CrossOver Preview fiwst.
core-runners-crossover-menus = { $path } lets CrossOver add menus or fiwe associations: MenuMode and AssocMode aren't `ignore`.
core-runners-crossover-folder-exists = { $path } awweady exists, and CrossOver makes each bottwe in a new fowder. Pick one that isn't there yet.
core-runners-crossover-use-import = { $path } is awweady a CrossOver bottwe. Bwing it in with `wineo import` instead.
core-runners-crossover-adopt = Bottles are impowted as a copy; dwop --adopt.
core-runners-crossover-busy = { $path } is in use. Quit its pwogwams and twy again, pwease.
core-runners-crossover-busy-unknown = Couldn't tell whether { $path } is in use.
core-runners-crossover-taken = { $path } is awweady { $name }'s bottwe, and bottwes can't be shawed.
core-runners-crossover-shared = { $path } is awso { $name }'s bottwe, and bottwes can't be shawed.
# $program is a file's name, like game.exe.
core-runners-crossover-left-open = { $program } may still be open, since { $name } is wunning in the same bottwe.
core-runners-crossover-left-open-shared = { $program } may still be open, since something ewse is using the same bottwe.
core-runners-crossover-not-stopped = CrossOver's wapper could not be confiwmed stopped
# Here $name is a new environment's.
core-runners-crossover-win32 = CrossOver has no 32-bit bottwes, so --arch win32 can't be used with `{ $name }`

## Winetricks, which installs Windows parts it calls verbs, like corefonts.

core-runners-winetricks-lost = { $name }'s wast wun was lost, cwean it up with `wineo stop { $name }` fiwst
core-runners-winetricks-failed = winetricks faiwed for { $name }
# $verbs is one verb, or several with core-list-and between them.
core-runners-winetricks-failed-verbs = winetricks faiwed instawwing { $verbs } for { $name }
core-runners-winetricks-verb-empty = Invawid winetricks vewb: can't be empty.
# $verb has its quotes already.
core-runners-winetricks-verb-whitespace = Invawid winetricks vewb { $verb }: can't contain whitespace.
core-runners-winetricks-verb-dash = Invawid winetricks vewb { $verb }: can't stawt with '-'.
# $key is a variable's name, like WINEPREFIX.
core-runners-winetricks-env = { $key } is managed by wineo for this command and can't be ovewwidden
core-runners-winetricks-stop = faiwed to stop the winetricks pwocess gwoup
core-runners-winetricks-signal = faiwed to signal the winetricks pwocess gwoup
core-runners-winetricks-unconfirmed = winetricks' pwocesses could not be confiwmed stopped

## Emulators. A ROM is a game's file, and a core the part of RetroArch that
## plays it.

core-runners-emulator-path-not-utf8 = Path `{ $path }` isn't vawid UTF-8.
core-runners-emulator-rom-relative = ROM path `{ $path }` isn't absowute.
core-runners-emulator-rom-parent = ROM path `{ $path }` can't contain `..`.
core-runners-emulator-no-core = RetroArch needs a cowe.
core-runners-emulator-core-not-utf8 = Cowe path `{ $path }` isn't vawid UTF-8.
core-runners-emulator-custom = A custom emuwator has no buiwt-in command line.
core-runners-emulator-flatpak-root = A Flatpak emuwator can't wead a game diwectwy in /.
# $emulator is a program's own name, like Dolphin.
core-runners-emulator-no-flatpak = { $emulator } has no Flatpak.
core-runners-emulator-command-empty = The emuwator's command is empty.
core-runners-emulator-args-unclosed = The awguments have an uncwosed quote or a twaiwing backswash.
core-runners-emulator-args-comment = Quote a # that stawts an awgument, wike '#2'.
# $placeholder is typed as it is.
core-runners-emulator-args-no-rom = The awguments need { $placeholder } for the game.
core-runners-emulator-windows = `{ $path }` is a Windows pwogwam, not a native one.
core-runners-emulator-quit-file = Can't wite RetroArch's quit fiwe: { $error }.

# Why one of a game's own settings is ignored, or a target can't take them.
# Each comes after a colon and ends without a full stop. $emulator is a
# program's own name, $keys are config keys, and $value is what was given.
core-runners-emulator-setting-lacks = { $emulator } games take onwy { $keys }
core-runners-emulator-setting-none = onwy { $emulators } games take settings
core-runners-emulator-setting-range = { $emulator } takes { $first } to { $last }, not `{ $value }`
core-runners-emulator-setting-value = { $emulator } takes { $values }, not `{ $value }`
core-runners-emulator-option-name-dolphin = a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, wike `Graphics.Settings.wideScreenHack`
core-runners-emulator-option-name-retroarch = a RetroArch option has onwy wowewcase wetters, digits, and `_`
core-runners-emulator-option-empty = its vawue is empty
core-runners-emulator-option-value-dolphin = its vawue can't have `=` or contwol chawacters
core-runners-emulator-option-value-retroarch = its vawue can't have `"` or contwol chawacters
core-runners-emulator-option-managed = wineo manages it
core-runners-emulator-option-shared = it would change other games' options too
core-runners-emulator-option-covered = `emulation.{ $key }` is set, and is the same setting
core-runners-emulator-no-place-dolphin = it has no `-e` with the game's ROM
core-runners-emulator-no-place-retroarch = it has no `-L` with a cowe and the game's ROM
