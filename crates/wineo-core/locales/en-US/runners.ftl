# Runners, which are versions of Wine, Proton, or CrossOver, and what runs
# through them: components, winetricks, and emulators. $path is a whole path
# and $name an environment's name, both shown as they are. Words in backticks
# are typed or read back exactly.

## Why a folder can't be used as a runner or a build. These also go inside
## brackets.

core-runners-skip-alias = this name is reserved for a runner alias
core-runners-skip-system = `wine` is reserved for the system wine
core-runners-skip-name = not a usable name: use letters, digits, `-`, `_`, and `.`
core-runners-skip-no-wine = no bin/wine and no proton script
core-runners-skip-no-wineserver = no bin/wineserver
core-runners-skip-not-executable = its wine or proton program is not executable
core-runners-skip-latest = `latest` is reserved for the newest build
# $file is a file the folder lacks, like x64/dxgi.dll.
core-runners-skip-no-file = no { $file }

## Running Wine's programs, and waiting for them to stop.

# $status is the system's own words, like exit status: 1.
core-runners-wineserver-failed = wineserver -w failed ({ $status })
core-runners-wineserver-signal = wineserver -w was ended by signal { $signal }
core-runners-signal-group = failed to signal process group { $group }
core-runners-signal-tracked = failed to signal tracked process group
core-runners-group-unconfirmed-late = process-group ownership could not be confirmed in time
core-runners-group-uninspected = process-group members could not be inspected

## CrossOver, on a Mac. A bottle is its word for a prefix. $app is the app's
## name, like CrossOver.app, and $runner the name wineo calls it by.

core-runners-crossover-no-loader = no arm64 loader (lib/wine/aarch64-unix/wine.app), so it can't run arm64 bottles
core-runners-crossover-reserved = this name is reserved for CrossOver
core-runners-crossover-not-installed = runner `{ $runner }` needs { $app }, which isn't in /Applications or ~/Applications

# One of the two apps can't be used, and $other, in $other_app, can.
core-runners-crossover-other-missing = runner `{ $runner }`: { $app } isn't installed, but `{ $other }` ({ $other_app }) is. Move environments to it with `wineo runners switch { $runner } { $other }`.
core-runners-crossover-other-no-loader = runner `{ $runner }`: { $app } isn't installed with its arm64 loader, but `{ $other }` ({ $other_app }) is. Move environments to it with `wineo runners switch { $runner } { $other }`.
# $reason is one of the reasons a folder can't be used as a runner.
core-runners-crossover-other-unusable = { $app } can't be used ({ $reason }), but `{ $other }` ({ $other_app }) is. Move environments to it with `wineo runners switch { $runner } { $other }`.

# $log is a whole path, and $reason cxbottle's own words.
core-runners-crossover-create = cxbottle failed to create the bottle, full output in { $log }
core-runners-crossover-create-reason = cxbottle failed to create the bottle: { $reason }, full output in { $log }
core-runners-crossover-restore = cxbottle failed to prepare the copied bottle { $path }
core-runners-crossover-restore-reason = cxbottle failed to prepare the copied bottle { $path }: { $reason }

# $arch is like win64.
core-runners-crossover-arch = { $path } is a { $arch } bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.
core-runners-crossover-arch-unknown = { $path } is an unknown kind of bottle, and wineo runs only arm64 bottles. Convert it in CrossOver first.
core-runners-crossover-not-preview = { $path } isn't a CrossOver Preview bottle, so `crossover-preview` can't run it. Convert it in CrossOver Preview first.
core-runners-crossover-menus = { $path } lets CrossOver add menus or file associations: MenuMode and AssocMode aren't `ignore`.
core-runners-crossover-folder-exists = { $path } already exists, and CrossOver makes each bottle in a new folder. Pick one that isn't there yet.
core-runners-crossover-use-import = { $path } is already a CrossOver bottle. Bring it in with `wineo import` instead.
core-runners-crossover-adopt = Bottles are imported as a copy; drop --adopt.
core-runners-crossover-busy = { $path } is in use. Quit its programs and try again.
core-runners-crossover-busy-unknown = Couldn't tell whether { $path } is in use.
core-runners-crossover-taken = { $path } is already { $name }'s bottle, and bottles can't be shared.
core-runners-crossover-shared = { $path } is also { $name }'s bottle, and bottles can't be shared.
# $program is a file's name, like game.exe.
core-runners-crossover-left-open = { $program } may still be open, since { $name } is running in the same bottle.
core-runners-crossover-left-open-shared = { $program } may still be open, since something else is using the same bottle.
core-runners-crossover-not-stopped = CrossOver's wrapper could not be confirmed stopped
# Here $name is a new environment's.
core-runners-crossover-win32 = CrossOver has no 32-bit bottles, so --arch win32 can't be used with `{ $name }`

## Winetricks, which installs Windows parts it calls verbs, like corefonts.

core-runners-winetricks-lost = { $name }'s last run was lost, clean it up with `wineo stop { $name }` first
core-runners-winetricks-failed = winetricks failed for { $name }
# $verbs is one verb, or several with core-list-and between them.
core-runners-winetricks-failed-verbs = winetricks failed installing { $verbs } for { $name }
core-runners-winetricks-verb-empty = Invalid winetricks verb: can't be empty.
# $verb has its quotes already.
core-runners-winetricks-verb-whitespace = Invalid winetricks verb { $verb }: can't contain whitespace.
core-runners-winetricks-verb-dash = Invalid winetricks verb { $verb }: can't start with '-'.
# $key is a variable's name, like WINEPREFIX.
core-runners-winetricks-env = { $key } is managed by wineo for this command and can't be overridden
core-runners-winetricks-stop = failed to stop the winetricks process group
core-runners-winetricks-signal = failed to signal the winetricks process group
core-runners-winetricks-unconfirmed = winetricks' processes could not be confirmed stopped

## Emulators. A ROM is a game's file, and a core the part of RetroArch that
## plays it.

core-runners-emulator-path-not-utf8 = Path `{ $path }` isn't valid UTF-8.
core-runners-emulator-rom-relative = ROM path `{ $path }` isn't absolute.
core-runners-emulator-rom-parent = ROM path `{ $path }` can't contain `..`.
core-runners-emulator-no-core = RetroArch needs a core.
core-runners-emulator-core-not-utf8 = Core path `{ $path }` isn't valid UTF-8.
core-runners-emulator-custom = A custom emulator has no built-in command line.
core-runners-emulator-flatpak-root = A Flatpak emulator can't read a game directly in /.
# $emulator is a program's own name, like Dolphin.
core-runners-emulator-no-flatpak = { $emulator } has no Flatpak.
core-runners-emulator-command-empty = The emulator's command is empty.
core-runners-emulator-args-unclosed = The arguments have an unclosed quote or a trailing backslash.
core-runners-emulator-args-comment = Quote a # that starts an argument, like '#2'.
# $placeholder is typed as it is.
core-runners-emulator-args-no-rom = The arguments need { $placeholder } for the game.
core-runners-emulator-windows = `{ $path }` is a Windows program, not a native one.
core-runners-emulator-quit-file = Can't write RetroArch's quit file: { $error }.

# Why one of a game's own settings is ignored, or a target can't take them.
# Each comes after a colon and ends without a full stop. $emulator is a
# program's own name, $keys are config keys, and $value is what was given.
core-runners-emulator-setting-lacks = { $emulator } games take only { $keys }
core-runners-emulator-setting-none = only { $emulators } games take settings
core-runners-emulator-setting-range = { $emulator } takes { $first } to { $last }, not `{ $value }`
core-runners-emulator-setting-value = { $emulator } takes { $values }, not `{ $value }`
core-runners-emulator-option-name-dolphin = a Dolphin option is `Dolphin` or `Graphics`, a section, and a key, like `Graphics.Settings.wideScreenHack`
core-runners-emulator-option-name-retroarch = a RetroArch option has only lowercase letters, digits, and `_`
core-runners-emulator-option-empty = its value is empty
core-runners-emulator-option-value-dolphin = its value can't have `=` or control characters
core-runners-emulator-option-value-retroarch = its value can't have `"` or control characters
core-runners-emulator-option-managed = wineo manages it
core-runners-emulator-option-shared = it would change other games' options too
core-runners-emulator-option-covered = `emulation.{ $key }` is set, and is the same setting
core-runners-emulator-no-place-dolphin = it has no `-e` with the game's ROM
core-runners-emulator-no-place-retroarch = it has no `-L` with a core and the game's ROM
