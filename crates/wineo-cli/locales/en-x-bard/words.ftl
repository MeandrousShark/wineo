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

operation-create = forge
operation-remove = banish
operation-winetricks = winetricks
operation-configure = configure
operation-launch = send forth
operation-install = bring hither
operation-cleanup = tidying
operation-snapshot = snapshot
operation-copy = copy it out
operation-trash = trash
operation-migrate = transplant
operation-update = mend
operation-hook-before = running its before hook
operation-hook-after = running its after hook

## Why an environment is busy, after a label.

busy-create = it is being forged
busy-remove = it is being banished
busy-winetricks = winetricks runneth
busy-configure = its prefix is a-changing
busy-launch = a program runneth in it
busy-install = an installer runneth in it
busy-cleanup = what an installer left running is being made to cease
busy-snapshot = a snapshot operation runneth
busy-copy = it is being copied out to a portable folder
busy-trash = its trash entry is a-changing
busy-migrate = a GOG game is being transplanted to it
busy-update = its GOG game is being mended
