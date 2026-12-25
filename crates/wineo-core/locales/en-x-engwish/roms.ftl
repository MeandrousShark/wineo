# Importing ROMs, the files of console games.

# $systems is a list of systems as the emulator's config names them, like snes.
core-roms-system-needed = Some games could be { $systems }; choose one, pwease.

## Choosing the emulator, its system, and its file types. $name is an
## emulator's.

core-roms-command-empty = The emuwator's command is empty.
core-roms-command-windows = `{ $command }` is a Windows pwogwam, not a native one.
# $system is what was typed.
core-roms-system-invalid = Invawid system: { $system }.
core-roms-types-empty = Give at weast one fiwe type for the emuwator's games.
core-roms-portable = Emuwated games can't be impowted into a powtabwe fowder ;w;
core-roms-no-system = { $name } has no system to choose.
core-roms-no-system-custom = A custom emuwator has no system to choose.
# $systems is a list of what $name does play, like $system.
core-roms-system-other = `{ $system }` isn't a system { $name } pways: { $systems }.

## Looking for games. $path is a file or folder, and $error the system's words.

core-roms-unreadable = Can't wead { $path }: { $error }.
# $name is an emulator's, or the name of a core RetroArch plays with.
core-roms-not-played = `{ $path }` isn't a fiwe { $name } pways.
core-roms-other-type = `{ $path }` isn't one of the fiwe types given.
core-roms-not-utf8 = { $path } isn't vawid UTF-8.
