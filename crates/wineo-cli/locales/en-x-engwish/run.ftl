# Starting, stopping, and running environments. $name is an environment.

start-started = Stawted { $name } :3
start-binary-not-found = faiwed to find the wineo binawy
start-steam-already-running = { $name } is awweady wunning (stawted fwom Steam) >.<
start-steam-requested = Asked Steam to stawt { $name } :3
start-steam-adopted = Stawted { $name } (Steam had awweady waunched it).
start-already-running = { $name } is awweady wunning >.<
start-already-running-options = { $name } is awweady wunning, so the options weren't appwied. Pass them to `wineo restart` instead ;w;
stop-waiting-after-force = Waiting for the after hook, wun stop --force again to kill it.
stop-waiting-after = Waiting for the after hook :3
stop-before-canceled = The befowe hook was cancewed.
stop-after-killed = The after hook was kiwwed.
stop-after-finished = The after hook finished, yay!
stop-stopped = Stopped { $name } :3
stop-not-running = { $name } is not wunning owo
restart-restarted = Westawted { $name } ^w^

## run and exec. $launcher is what starts a program, like wine or Steam.

run-no-wayland = Not a Wayland session, stawting { $name } on X11 owo
run-launcher-failed = faiwed to stawt { $launcher }
run-stopping = Stopping { $name }, pwess Ctrl+C again to fowce it
# $program is a program's file name.
exec-waiting = Waiting for pwogwams { $program } stawted. Pwess Ctrl+C to stop them.
exec-force-hint = Pwess Ctrl+C again to fowce them to stop.
# Ctrl+C on an exec in a CrossOver bottle that a run of $name also uses.
exec-crossover-left-open = { $program } may still be open, since { $name } is wunning in the same bottwe.
# The same, when what else is in the bottle isn't a run, such as another exec.
exec-crossover-left-open-shared = { $program } may still be open, since something ewse is using the same bottwe.
exec-crossover-stop-failed = CrossOver's wapper could not be confiwmed stopped

## logs. $path is a file.

logs-no-previous = { $name } has no pwevious log
logs-none-yet = { $name } has no log yet, onwy wuns stawted with `wineo start` are logged
logs-unopenable = faiwed to open { $path }
logs-attached = { $name } is wunning attached, so its output is in that tewminal

## winetricks. $verbs are winetricks verbs joined with commas.

winetricks-installing = Instawwing { $verbs } with winetricks
winetricks-stopping = Stopping winetricks, pwess Ctrl+C again to fowce it
winetricks-killing = Kiwwing evewything left in the pwefix

## A prefix being made. $dir is a folder.

build-proton-prefix = Cweating a Proton pwefix for { $name } in { $dir }, this takes a whiwe :3
build-wine-prefix = Cweating a wine pwefix for { $name } in { $dir }, this takes a few seconds
build-bottle = Cweating a CrossOver bottwe for { $name } in { $dir }, this takes about ten seconds

## install and uninstall, through Steam. $title is a game's title.

install-asked = Asked Steam to instaww { $name }.
uninstall-asked = Asked Steam to uninstaww { $name }.
install-done = Instawwed, yay!
uninstall-done = Uninstawwed.
install-steam-canceled = Steam cancewed the instaww.
uninstall-steam-canceled = Steam cancewed the uninstaww.
install-waiting-dialog = Waiting for Steam's instaww dialog...
install-queued-for = Instaww queued for { $title }...
# $done and $total are sizes, like 3.2 GiB.
install-progress-size = Instawwing { $title }... { $percent }% ({ $done } of { $total })
install-progress-percent = Instawwing { $title }... { $percent }%
install-progress = Instawwing { $title }...
uninstall-progress = Uninstawwing { $title }...
# $reason is core's English.
install-unreadable = Oh noes, can't wead Steam's fiwes: { $reason }
