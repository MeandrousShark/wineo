# Starting, stopping, and running environments. $name is an environment.

start-started = { $name } has set sail
start-binary-not-found = couldn't find the wineo binary
start-steam-already-running = { $name } be already under way (Steam launched her).
start-steam-requested = Asked Steam to launch { $name }.
start-steam-adopted = { $name } has set sail (Steam had already launched her).
start-already-running = { $name } be already under way
start-already-running-options = { $name } be already under way, so the options weren't applied. Pass 'em to `wineo restart` instead
stop-waiting-after-force = Waitin' on the after hook, run stop --force again to finish it off.
stop-waiting-after = Waitin' on the after hook.
stop-before-canceled = The before hook was belayed.
stop-after-killed = The after hook was finished off.
stop-after-finished = The after hook be done.
stop-stopped = { $name } dropped anchor
stop-not-running = { $name } ain't under way
restart-restarted = { $name } has set sail again

## run and exec. $launcher is what starts a program, like wine or Steam.

run-no-wayland = No Wayland session in these waters, launchin' { $name } on X11.
run-launcher-failed = couldn't get { $launcher } goin'
run-stopping = Bringin' { $name } to anchor, press Ctrl+C again to force it
# $program is a program's file name.
exec-waiting = Waitin' on programs { $program } started. Press Ctrl+C to stop 'em.
exec-force-hint = Press Ctrl+C again to force 'em to stop.
# Ctrl+C on an exec in a CrossOver bottle that a run of $name also uses.
exec-crossover-left-open = { $program } may still be afloat, since { $name } be sailin' in the same bottle.
# The same, when what else is in the bottle isn't a run, such as another exec.
exec-crossover-left-open-shared = { $program } may still be afloat, since somethin' else be usin' the same bottle.
exec-crossover-stop-failed = CrossOver's wrapper couldn't be confirmed sunk

## logs. $path is a file.

logs-no-previous = { $name } keeps no earlier log
logs-none-yet = { $name } has no log yet, only voyages started with `wineo start` be logged
logs-unopenable = couldn't open { $path }
logs-attached = { $name } be lashed to another terminal, so its output be over there

## winetricks. $verbs are winetricks verbs joined with commas.

winetricks-installing = Bringin' { $verbs } aboard with winetricks
winetricks-stopping = Belayin' winetricks, press Ctrl+C again to force it
winetricks-killing = Finishin' off everythin' left in the prefix

## A prefix being made. $dir is a folder.

build-proton-prefix = Buildin' a Proton prefix for { $name } in { $dir }, this takes a good while
build-wine-prefix = Buildin' a wine prefix for { $name } in { $dir }, this takes a few seconds
build-bottle = Buildin' a CrossOver bottle for { $name } in { $dir }, this takes about ten seconds

## install and uninstall, through Steam. $title is a game's title.

install-asked = Asked Steam to bring { $name } aboard.
uninstall-asked = Asked Steam to put { $name } ashore.
install-done = Brought aboard.
uninstall-done = Put ashore.
install-steam-canceled = Steam belayed the install.
uninstall-steam-canceled = Steam belayed the uninstall.
install-waiting-dialog = Waitin' on Steam's install dialog...
install-queued-for = { $title } be queued to come aboard...
# $done and $total are sizes, like 3.2 GiB.
install-progress-size = Bringin' { $title } aboard... { $percent }% ({ $done } o' { $total })
install-progress-percent = Bringin' { $title } aboard... { $percent }%
install-progress = Bringin' { $title } aboard...
uninstall-progress = Puttin' { $title } ashore...
# $reason is core's English.
install-unreadable = Can't make out Steam's files: { $reason }
