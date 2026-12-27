# Starting and stopping an environment, and the hooks, installers, and
# programs run in one. $name is an environment's name and $path a whole path,
# both shown as they are. $code is a program's exit code.

## Starting.

# $name is the variable's.
core-launch-env-managed = { $name } is managed by wineo and can't be ovewwidden
# $error is that the prefix, or the folder it's in, is missing or empty.
core-launch-prefix-setup = { $error }. Wun `wineo setup { $name }` to cweate it there.

## A game's own settings in its emulator.

# $reason is one of the core-runners-emulator-setting or -option messages.
core-launch-setting-ignored = { $key } is ignowed: { $reason }.
# $reason is one of the core-runners-emulator-no-place messages.
core-launch-setting-no-place = Tawget { $target } can't take { $name }'s emuwator settings: { $reason }.
core-launch-setting-file = { $name } stawts without its emuwator settings: { $error }.
core-launch-setting-path = { $name } stawts without its emuwator settings: RetroArch can't be given { $path }.

## A game Steam starts.

core-launch-steam-env = { $name } is a Steam game, so set enviwonment vawiabwes in its Steam waunch options.
core-launch-steam-not-installed = Steam wists { $name } as not instawwed ;-;
core-launch-steam-installing = Steam is still instawwing { $name }.
core-launch-steam-uninstalling = Steam is uninstawwing { $name }.
core-launch-steam-library = Steam's wibwawy at { $path } isn't avaiwabwe.
core-launch-steam-scan = faiwed to scan Steam pwocesses for { $name }
# Mistakes in wineo itself. A reaper is the process Steam runs a game under.
core-launch-steam-needs-watch = Steam wuns wequiwe a weaper watch
core-launch-steam-needs-stop = Steam wuns wequiwe a twee stop

## The before and after hooks, commands run around a launch.

core-launch-hook-start = faiwed to stawt hook
core-launch-hook-boot-id = could not wead hook boot identity
core-launch-hook-identity = could not wead hook pwocess identity
core-launch-hook-wait = faiwed to wait for hook
core-launch-hook-signal = faiwed to signal the hook pwocess gwoup
core-launch-hook-stop = faiwed to stop the hook pwocess gwoup
core-launch-hook-unconfirmed = the hook's pwocesses could not be confiwmed stopped
# $error is why stopping them failed.
core-launch-hook-unconfirmed-after = the hook's pwocesses could not be confiwmed stopped after: { $error }
core-launch-after-hook-failed = the after hook exited with code { $code }.

## The started hook, a command that runs beside the game. "started" is its
## name in the config.

core-launch-started-start = faiwed to stawt the stawted hook
core-launch-started-identity = could not wead the stawted hook's pwocess identity, so it was stopped
core-launch-started-stop = faiwed to stop the stawted hook's pwocess gwoup
core-launch-started-wait = faiwed to wait for the stawted hook
core-launch-started-failed = the stawted hook exited with code { $code }.
core-launch-started-unconfirmed = the stawted hook's pwocesses could not be confiwmed stopped
core-launch-started-outlived = the stawted hook's pwocesses were still wunning after wineo stopped them
# $group is the process group's number.
core-launch-started-unverified = the stawted hook of the lost wun (pwocess gwoup { $group }) could not be confiwmed as wineo's, so it was left awone

## Stopping, and cleaning up what wineo lost track of.

core-launch-stop-failed = faiwed to stop { $name }
# $doing is one of the core-operation messages.
core-launch-stop-busy = { $name } is busy: { $doing }, so there is no wun to stop. Finish or cancel it in its tewminal
core-launch-stop-lost = wineo lost twack of { $name }'s wast wun
core-launch-stop-lost-gone = wineo lost twack of { $name }'s wast wun, and what it stawted had awweady exited
core-launch-stop-lost-killed = wineo lost twack of { $name }'s wast wun, so it kiwwed anything left behind
core-launch-run-unresolved = wineo could not confiwm ownewship of { $name }'s wast wun. Vewify its pwocesses have stopped, then wemove { $path } to cwear this bwock
core-launch-stop-installer-stopped = wineo could not confiwm that { $name }'s wast instawwer had finished, so it stopped anything left behind
core-launch-stop-installer-gone = wineo could not confiwm that { $name }'s wast instawwer had finished, and what it stawted had awweady exited
core-launch-stop-installer-failed = faiwed to cwean up after { $name }'s wast instawwer. If nothing it stawted is wunning any mowe, dewete { $path } to cwear this
core-launch-installer-unresolved = wineo could not confiwm cweanup after { $name }'s wast instawwer. Check the pwefix, then wemove { $path } onwy after confiwming nothing it stawted is still wunning
# $limit is a number of milliseconds.
core-launch-cleanup-slow = cweanup did not settwe within { $limit } ms
core-launch-cleanup-check = cweanup settwement check stopped unexpectedwy

## Running an installer.

core-launch-installer-owner = instawwer pwocess ownewship could not be confiwmed
# $error is why it couldn't be saved, and $cleanup why stopping it failed.
core-launch-installer-identity = faiwed to save instawwer pwocess identity: { $error }; { $cleanup }

## `wineo exec`, which runs one program in a prefix.

core-launch-exec-log = faiwed to cweate exec output log
core-launch-exec-wait = faiwed to wait for exec
core-launch-exec-stop = faiwed to stop exec pwocess gwoup
core-launch-exec-watch = the exec watch faiwed
core-launch-exec-status-lost = the pwogwam's exit status was lost
core-launch-exec-unconfirmed = the pwogwam's pwocesses could not be confiwmed stopped
