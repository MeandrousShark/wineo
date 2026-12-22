# Starting, stopping, and running environments. $name is an environment.

start-started = Started { $name }
start-binary-not-found = failed to find the wineo binary
start-steam-already-running = { $name } is already running (started from Steam).
start-steam-requested = Asked Steam to start { $name }.
start-steam-adopted = Started { $name } (Steam had already launched it).
start-already-running = { $name } is already running
start-already-running-options = { $name } is already running, so the options weren't applied. Pass them to `wineo restart` instead
stop-waiting-after-force = Waiting for the after hook, run stop --force again to kill it.
stop-waiting-after = Waiting for the after hook.
stop-before-canceled = The before hook was canceled.
stop-after-killed = The after hook was killed.
stop-after-finished = The after hook finished.
stop-stopped = Stopped { $name }
stop-not-running = { $name } is not running
restart-restarted = Restarted { $name }

## run and exec. $launcher is what starts a program, like wine or Steam.

run-no-wayland = Not a Wayland session, starting { $name } on X11.
run-launcher-failed = failed to start { $launcher }
run-stopping = Stopping { $name }, press Ctrl+C again to force it
# $program is a program's file name.
exec-waiting = Waiting for programs { $program } started. Press Ctrl+C to stop them.
exec-force-hint = Press Ctrl+C again to force them to stop.
# Ctrl+C on an exec in a CrossOver bottle that a run of $name also uses.
exec-crossover-left-open = { $program } may still be open, since { $name } is running in the same bottle.
# The same, when what else is in the bottle isn't a run, such as another exec.
exec-crossover-left-open-shared = { $program } may still be open, since something else is using the same bottle.
exec-crossover-stop-failed = CrossOver's wrapper could not be confirmed stopped

## logs. $path is a file.

logs-no-previous = { $name } has no previous log
logs-none-yet = { $name } has no log yet, only runs started with `wineo start` are logged
logs-unopenable = failed to open { $path }
logs-attached = { $name } is running attached, so its output is in that terminal

## winetricks. $verbs are winetricks verbs joined with commas.

winetricks-installing = Installing { $verbs } with winetricks
winetricks-stopping = Canceling winetricks, press Ctrl+C again to force it
winetricks-killing = Killing everything left in the prefix

## A prefix being made. $dir is a folder.

build-proton-prefix = Creating a Proton prefix for { $name } in { $dir }, this takes a while
build-wine-prefix = Creating a wine prefix for { $name } in { $dir }, this takes a few seconds
build-bottle = Creating a CrossOver bottle for { $name } in { $dir }, this takes about ten seconds

## install and uninstall, through Steam. $title is a game's title.

install-asked = Asked Steam to install { $name }.
uninstall-asked = Asked Steam to uninstall { $name }.
install-done = Installed.
uninstall-done = Uninstalled.
install-steam-canceled = Steam canceled the install.
uninstall-steam-canceled = Steam canceled the uninstall.
install-waiting-dialog = Waiting for Steam's install dialog...
install-queued-for = Install queued for { $title }...
# $done and $total are sizes, like 3.2 GiB.
install-progress-size = Installing { $title }... { $percent }% ({ $done } of { $total })
install-progress-percent = Installing { $title }... { $percent }%
install-progress = Installing { $title }...
uninstall-progress = Uninstalling { $title }...
# $reason is core's English.
install-unreadable = Can't read Steam's files: { $reason }
