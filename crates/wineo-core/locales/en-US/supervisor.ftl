# What a background start says when the process that would watch over the run
# can't begin. $path is a whole path, and $error and $status are the system's
# or a library's own words.

core-supervisor-prepare = failed to prepare the run: { $error }
core-supervisor-run = failed to run { $path }
core-supervisor-wait = failed to wait for the supervisor
core-supervisor-no-report = the supervisor exited without reporting back ({ $status })
core-supervisor-spec-read = failed to read the run spec
core-supervisor-spec-invalid = invalid run spec

## Watching over a run, in the foreground too.
core-supervisor-signals = failed to set up signal handling
core-supervisor-inspect = failed to inspect the launched process
core-supervisor-bad-pid = invalid child process id
core-supervisor-lost-track = lost track of the program
core-supervisor-no-identity = no complete process identity was recorded
core-supervisor-owner-unknown = process-group ownership could not be confirmed
core-supervisor-owner-unknown-gave-up = process-group ownership could not be confirmed, so the stop gave up
core-supervisor-kill-unconfirmed = wineserver -k could not be confirmed stopped
core-supervisor-close-unconfirmed = wineboot --end-session could not be confirmed stopped
core-supervisor-hook-no-boot-id = the run has no boot id to check the hook against
core-supervisor-hook-unrecorded = the started hook was stopped, since the run state could not record it: { $error }
core-supervisor-log-open = failed to open { $path }
core-supervisor-folder-updating = { $path } is being updated
core-supervisor-launcher = failed to start { $launcher }
core-supervisor-after-skipped = the after hook was skipped: { $error }
core-supervisor-hook-output = failed to clone hook output

## Asking Steam to start a game. "Steam" is the client.
core-supervisor-steam-invalid = invalid Steam request
core-supervisor-steam-isolate = failed to isolate Steam request
core-supervisor-steam-read = failed to read Steam request
core-supervisor-steam-report = failed to report Steam request
core-supervisor-steam-locate = failed to locate wineo
core-supervisor-steam-dispatch = failed to dispatch Steam request
core-supervisor-steam-send = failed to send Steam request
core-supervisor-steam-handoff = failed to read Steam handoff
core-supervisor-steam-failed = failed to start Steam: { $error }
core-supervisor-steam-no-report = failed to start Steam: the request exited without reporting back
core-supervisor-steam-inspect = failed to inspect Steam processes
core-supervisor-steam-write = failed to write { $path }
core-supervisor-steam-not-started = Steam didn't start { $name }.
core-supervisor-steam-watch = failed to watch Steam process
core-supervisor-steam-stop = failed to stop Steam's game processes
core-supervisor-steam-ambiguous = More than one Steam process matches { $name }.
