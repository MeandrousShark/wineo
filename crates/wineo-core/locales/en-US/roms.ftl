# Importing ROMs, the files of console games.

# $systems is a list of systems as the emulator's config names them, like snes.
core-roms-system-needed = Some games could be { $systems }; choose one.

## Choosing the emulator, its system, and its file types. $name is an
## emulator's.

core-roms-command-empty = The emulator's command is empty.
core-roms-command-windows = `{ $command }` is a Windows program, not a native one.
# $system is what was typed.
core-roms-system-invalid = Invalid system: { $system }.
core-roms-types-empty = Give at least one file type for the emulator's games.
core-roms-portable = Emulated games can't be imported into a portable folder.
core-roms-no-system = { $name } has no system to choose.
core-roms-no-system-custom = A custom emulator has no system to choose.
# $systems is a list of what $name does play, like $system.
core-roms-system-other = `{ $system }` isn't a system { $name } plays: { $systems }.

## Looking for games. $path is a file or folder, and $error the system's words.

core-roms-unreadable = Can't read { $path }: { $error }.
# $name is an emulator's, or the name of a core RetroArch plays with.
core-roms-not-played = `{ $path }` isn't a file { $name } plays.
core-roms-other-type = `{ $path }` isn't one of the file types given.
core-roms-not-utf8 = { $path } isn't valid UTF-8.
