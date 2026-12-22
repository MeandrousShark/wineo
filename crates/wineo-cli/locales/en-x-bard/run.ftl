# Starting, stopping, and running environments. $name is an environment.

start-started = Sent forth { $name }
start-binary-not-found = Could not come upon the wineo binary
start-steam-already-running = { $name } already runneth (sent forth from Steam).
start-steam-requested = Bade Steam send forth { $name }.
start-steam-adopted = Sent forth { $name } (Steam had already sent it forth).
start-already-running = { $name } already runneth
start-already-running-options = { $name } already runneth, so the options were not laid on. Pass them unto `wineo restart` instead
stop-waiting-after-force = Awaiting the after hook, run stop --force once more to dispatch it.
stop-waiting-after = Awaiting the after hook.
stop-before-canceled = The before hook was forborne.
stop-after-killed = The after hook was dispatched.
stop-after-finished = The after hook hath finished.
stop-stopped = Ceased { $name }
stop-not-running = { $name } runneth not
restart-restarted = Begun anew { $name }

## run and exec. $launcher is what starts a program, like wine or Steam.

run-no-wayland = Not a Wayland session, sending { $name } forth upon X11.
run-launcher-failed = Could not send forth { $launcher }
run-stopping = Ceasing { $name }, press Ctrl+C once more to slay it
# $program is a program's file name.
exec-waiting = Awaiting programs { $program } sent forth. Press Ctrl+C to cease them.
exec-force-hint = Press Ctrl+C once more to slay them.
# Ctrl+C on an exec in a CrossOver bottle that a run of $name also uses.
exec-crossover-left-open = { $program } may still be unfolded, since { $name } runneth in the same bottle.
# The same, when what else is in the bottle isn't a run, such as another exec.
exec-crossover-left-open-shared = { $program } may still be unfolded, since something else doth use the same bottle.
exec-crossover-stop-failed = CrossOver's wrapper could not be confirmed to have ceased

## logs. $path is a file.

logs-no-previous = { $name } hath no former log
logs-none-yet = { $name } hath no log yet, only runs sent forth with `wineo start` are logged
logs-unopenable = Could not unfold { $path }
logs-attached = { $name } runneth attached, so its output lieth in that terminal

## winetricks. $verbs are winetricks verbs joined with commas.

winetricks-installing = Bringing hither { $verbs } by means of winetricks
winetricks-stopping = Forbearing winetricks, press Ctrl+C once more to slay it
winetricks-killing = Dispatching all that lingereth in the prefix

## A prefix being made. $dir is a folder.

build-proton-prefix = Forging a Proton prefix for { $name } in { $dir }, this taketh a while
build-wine-prefix = Forging a wine prefix for { $name } in { $dir }, this taketh a few seconds
build-bottle = Forging a CrossOver bottle for { $name } in { $dir }, this taketh some ten seconds

## install and uninstall, through Steam. $title is a game's title.

install-asked = Bade Steam bring hither { $name }.
uninstall-asked = Bade Steam bear { $name } hence.
install-done = Brought hither.
uninstall-done = Borne hence.
install-steam-canceled = Steam forbore the bringing hither.
uninstall-steam-canceled = Steam forbore the bearing hence.
install-waiting-dialog = Awaiting Steam's bringing hither dialog...
install-queued-for = Queued to bring hither { $title }...
# $done and $total are sizes, like 3.2 GiB.
install-progress-size = Bringing hither { $title }... { $percent }% ({ $done } of { $total })
install-progress-percent = Bringing hither { $title }... { $percent }%
install-progress = Bringing hither { $title }...
uninstall-progress = Bearing { $title } hence...
# $reason is core's English.
install-unreadable = Could not peruse Steam's files: { $reason }
