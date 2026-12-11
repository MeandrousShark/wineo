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
