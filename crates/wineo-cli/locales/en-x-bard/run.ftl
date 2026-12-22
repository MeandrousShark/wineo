# Starting, stopping, and running environments. $name is an environment.

start-started = Sent forth { $name }
start-binary-not-found = could not find the wineo binary
start-steam-already-running = { $name } already runneth (sent forth from Steam).
start-steam-requested = Asked Steam to send forth { $name }.
start-steam-adopted = Sent forth { $name } (Steam had already sent it forth).
start-already-running = { $name } already runneth
start-already-running-options = { $name } already runneth, so the options were not applied. Pass them unto `wineo restart` instead
stop-waiting-after-force = Awaiting the after hook, run stop --force once more to dispatch it.
stop-waiting-after = Awaiting the after hook.
stop-before-canceled = The before hook was forborne.
stop-after-killed = The after hook was dispatched.
stop-after-finished = The after hook hath ended.
stop-stopped = Ceased { $name }
stop-not-running = { $name } runneth not
restart-restarted = Sent { $name } forth again

## run and exec. $launcher is what starts a program, like wine or Steam.

run-no-wayland = Not a Wayland session, sending { $name } forth upon X11.
run-launcher-failed = could not start { $launcher }
run-stopping = Ceasing { $name }, press Ctrl+C once more to slay it
# $program is a program's file name.
exec-waiting = Awaiting the programs { $program } started. Press Ctrl+C to cease them.
exec-force-hint = Press Ctrl+C once more to slay them.
# Ctrl+C on an exec in a CrossOver bottle that a run of $name also uses.
exec-crossover-left-open = { $program } may still stand open, since { $name } runneth in the same bottle.
# The same, when what else is in the bottle isn't a run, such as another exec.
exec-crossover-left-open-shared = { $program } may still stand open, since something else useth the same bottle.
exec-crossover-stop-failed = None could confirm that CrossOver's wrapper hath ceased

## logs. $path is a file.

logs-no-previous = { $name } hath no previous log
logs-none-yet = { $name } hath no log yet, only runs sent forth with `wineo start` are logged
logs-unopenable = could not unfold { $path }
logs-attached = { $name } runneth attached, so its output lieth in that terminal

## winetricks. $verbs are winetricks verbs joined with commas.

winetricks-installing = Bringing hither { $verbs } with winetricks
winetricks-stopping = Forbearing winetricks, press Ctrl+C once more to slay it
winetricks-killing = Dispatching all that lingereth in the prefix

## A prefix being made. $dir is a folder.

build-proton-prefix = Forging a Proton prefix for { $name } in { $dir }, this taketh a while
build-wine-prefix = Forging a wine prefix for { $name } in { $dir }, this taketh a few seconds
build-bottle = Forging a CrossOver bottle for { $name } in { $dir }, this taketh about ten seconds

## install and uninstall, through Steam. $title is a game's title.

install-asked = Asked Steam to bring hither { $name }.
uninstall-asked = Asked Steam to take away { $name }.
install-done = Brought hither.
uninstall-done = Taken away.
install-steam-canceled = Steam forbore the install.
uninstall-steam-canceled = Steam forbore the uninstall.
install-waiting-dialog = Awaiting Steam's install dialog...
install-queued-for = Install standeth queued for { $title }...
# $done and $total are sizes, like 3.2 GiB.
install-progress-size = Bringing hither { $title }... { $percent }% ({ $done } of { $total })
install-progress-percent = Bringing hither { $title }... { $percent }%
install-progress = Bringing hither { $title }...
uninstall-progress = Taking away { $title }...
# $reason is core's English.
install-unreadable = Cannot read Steam's files: { $reason }
