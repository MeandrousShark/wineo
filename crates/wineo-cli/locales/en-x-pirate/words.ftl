# Words for values wineo's core reports, as the terminal shows them. Core
# keeps its own English words for its text and JSON.

## What an environment is doing.

state-running = running
state-starting = starting
state-steam-running = running (started from Steam)
state-exited = exited
state-failed = failed
state-stopped = stopped
state-inactive = inactive
state-unresolved = unresolved

## What a game without a store runs on, when it isn't a named emulator.

platform-native = Native
platform-windows = Windows
platform-emulated = Emulated

## A Steam game's install. $percent is how far an install is, 0 to 100.

install-installed = installed
install-updating = updating
install-not-installed = not installed
install-installing = installing
install-installing-percent = installing { $percent }%
install-queued = install queued
install-uninstalling = uninstalling
install-unavailable = unavailable
install-unknown = unknown

## What holds an environment, in a list's state column.

operation-create = buildin'
operation-remove = castin' off
operation-winetricks = winetricks
operation-configure = riggin'
operation-launch = launchin'
operation-install = bringin' aboard
operation-cleanup = swabbin' up
operation-snapshot = snapshot
operation-copy = copyin'
operation-trash = trash
operation-migrate = movin' over
operation-update = refittin'
operation-hook-before = firin' its before hook
operation-hook-after = firin' its after hook

## Why an environment is busy, after a label.

busy-create = she be bein' built
busy-remove = she be bein' cast off
busy-winetricks = winetricks be at work
busy-configure = her prefix be bein' changed
busy-launch = a program be at work in her
busy-install = an installer be at work in her
busy-cleanup = what an installer left runnin' be bein' stopped
busy-snapshot = a snapshot be underway
busy-copy = she be bein' copied to a portable folder
busy-trash = her trash entry be bein' changed
busy-migrate = a GOG game be bein' moved over to her
busy-update = her GOG game be bein' refitted
