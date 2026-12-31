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

operation-create = create
operation-remove = remove
operation-winetricks = winetricks
operation-configure = configure
operation-launch = launch
operation-install = install
operation-cleanup = cleanup
operation-snapshot = snapshot
operation-copy = copy
operation-trash = trash
operation-migrate = migrate
operation-update = update
operation-hook-before = running its before hook
operation-hook-after = running its after hook

## Why an environment is busy, after a label.

busy-create = it is being created
busy-remove = it is being removed
busy-winetricks = winetricks is running
busy-configure = its prefix is being changed
busy-launch = a program is running in it
busy-install = an installer is running in it
busy-cleanup = what an installer left running is being stopped
busy-snapshot = a snapshot operation is running
busy-copy = it is being copied to a portable folder
busy-trash = its trash entry is being changed
busy-migrate = a GOG game is being migrated to it
busy-update = its GOG game is being updated
