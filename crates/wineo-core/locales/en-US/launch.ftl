# Starting and stopping an environment, and the hooks, installers, and
# programs run in one. $name is an environment's name and $path a whole path,
# both shown as they are. $code is a program's exit code.

## Starting.

# $name is the variable's.
core-launch-env-managed = { $name } is managed by wineo and can't be overridden
# $error is that the prefix, or the folder it's in, is missing or empty.
core-launch-prefix-setup = { $error }. Run `wineo setup { $name }` to create it there.

## A game's own settings in its emulator.

# $reason is one of the core-runners-emulator-setting or -option messages.
core-launch-setting-ignored = { $key } is ignored: { $reason }.
# $reason is one of the core-runners-emulator-no-place messages.
core-launch-setting-no-place = Target { $target } can't take { $name }'s emulator settings: { $reason }.
core-launch-setting-file = { $name } starts without its emulator settings: { $error }.
core-launch-setting-path = { $name } starts without its emulator settings: RetroArch can't be given { $path }.

## A game Steam starts.

core-launch-steam-env = { $name } is a Steam game, so set environment variables in its Steam launch options.
core-launch-steam-not-installed = Steam lists { $name } as not installed.
core-launch-steam-installing = Steam is still installing { $name }.
core-launch-steam-uninstalling = Steam is uninstalling { $name }.
core-launch-steam-library = Steam's library at { $path } isn't available.
core-launch-steam-scan = failed to scan Steam processes for { $name }
# Mistakes in wineo itself. A reaper is the process Steam runs a game under.
core-launch-steam-needs-watch = Steam runs require a reaper watch
core-launch-steam-needs-stop = Steam runs require a tree stop

## The before and after hooks, commands run around a launch.

core-launch-hook-start = failed to start hook
core-launch-hook-boot-id = could not read hook boot identity
core-launch-hook-identity = could not read hook process identity
core-launch-hook-wait = failed to wait for hook
core-launch-hook-signal = failed to signal the hook process group
core-launch-hook-stop = failed to stop the hook process group
core-launch-hook-unconfirmed = the hook's processes could not be confirmed stopped
# $error is why stopping them failed.
core-launch-hook-unconfirmed-after = the hook's processes could not be confirmed stopped after: { $error }
core-launch-after-hook-failed = the after hook exited with code { $code }.

## The started hook, a command that runs beside the game. "started" is its
## name in the config.

core-launch-started-start = failed to start the started hook
core-launch-started-identity = could not read the started hook's process identity, so it was stopped
core-launch-started-stop = failed to stop the started hook's process group
core-launch-started-wait = failed to wait for the started hook
core-launch-started-failed = the started hook exited with code { $code }.
core-launch-started-unconfirmed = the started hook's processes could not be confirmed stopped
core-launch-started-outlived = the started hook's processes were still running after wineo stopped them
# $group is the process group's number.
core-launch-started-unverified = the started hook of the lost run (process group { $group }) could not be confirmed as wineo's, so it was left alone

## Stopping, and cleaning up what wineo lost track of.

core-launch-stop-failed = failed to stop { $name }
# $doing is one of the core-operation messages.
core-launch-stop-busy = { $name } is busy: { $doing }, so there is no run to stop. Finish or cancel it in its terminal
core-launch-stop-lost = wineo lost track of { $name }'s last run
core-launch-stop-lost-gone = wineo lost track of { $name }'s last run, and what it started had already exited
core-launch-stop-lost-killed = wineo lost track of { $name }'s last run, so it killed anything left behind
core-launch-run-unresolved = wineo could not confirm ownership of { $name }'s last run. Verify its processes have stopped, then remove { $path } to clear this block
core-launch-stop-installer-stopped = wineo could not confirm that { $name }'s last installer had finished, so it stopped anything left behind
core-launch-stop-installer-gone = wineo could not confirm that { $name }'s last installer had finished, and what it started had already exited
core-launch-stop-installer-failed = failed to clean up after { $name }'s last installer. If nothing it started is running any more, delete { $path } to clear this
core-launch-installer-unresolved = wineo could not confirm cleanup after { $name }'s last installer. Check the prefix, then remove { $path } only after confirming nothing it started is still running
# $limit is a number of milliseconds.
core-launch-cleanup-slow = cleanup did not settle within { $limit } ms
core-launch-cleanup-check = cleanup settlement check stopped unexpectedly

## Running an installer.

core-launch-installer-owner = installer process ownership could not be confirmed
# $error is why it couldn't be saved, and $cleanup why stopping it failed.
core-launch-installer-identity = failed to save installer process identity: { $error }; { $cleanup }

## `wineo exec`, which runs one program in a prefix.

core-launch-exec-log = failed to create exec output log
core-launch-exec-wait = failed to wait for exec
core-launch-exec-stop = failed to stop exec process group
core-launch-exec-watch = the exec watch failed
core-launch-exec-status-lost = the program's exit status was lost
core-launch-exec-unconfirmed = the program's processes could not be confirmed stopped
