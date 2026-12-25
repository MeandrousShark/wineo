# What a background start says when the process that would watch over the run
# can't begin. $path is a whole path, and $error and $status are the system's
# or a library's own words.

core-supervisor-prepare = faiwed to pwepawe the wun: { $error }
core-supervisor-wait = faiwed to wait for the supewvisor
core-supervisor-no-report = the supewvisor exited without wepowting back ({ $status })
core-supervisor-spec-read = faiwed to wead the wun spec
core-supervisor-spec-invalid = invawid wun spec

## Watching over a run, in the foreground too.
core-supervisor-signals = faiwed to set up signal handwing
core-supervisor-inspect = faiwed to inspect the waunched pwocess
core-supervisor-bad-pid = invawid chiwd pwocess id
core-supervisor-lost-track = lost twack of the pwogwam
core-supervisor-owner-unknown-gave-up = pwocess-gwoup ownewship could not be confiwmed, so the stop gave up
core-supervisor-kill-unconfirmed = wineserver -k could not be confiwmed stopped
core-supervisor-close-unconfirmed = wineboot --end-session could not be confiwmed stopped
core-supervisor-hook-no-boot-id = the wun has no boot id to peek the hook against
core-supervisor-hook-unrecorded = the stawted hook was stopped, since the wun state could not wecowd it: { $error }
core-supervisor-folder-updating = { $path } is being updated
core-supervisor-after-skipped = the after hook was skipped: { $error }
core-supervisor-hook-output = faiwed to make a twin of hook output

## Asking Steam to start a game. "Steam" is the client.
core-supervisor-steam-invalid = invawid Steam wequest
core-supervisor-steam-isolate = faiwed to isowate Steam wequest
core-supervisor-steam-read = faiwed to wead Steam wequest
core-supervisor-steam-report = faiwed to wepowt Steam wequest
core-supervisor-steam-locate = faiwed to wocate wineo
core-supervisor-steam-dispatch = faiwed to dispatch Steam wequest
core-supervisor-steam-send = faiwed to send Steam wequest
core-supervisor-steam-handoff = faiwed to wead Steam handoff
core-supervisor-steam-failed = faiwed to stawt Steam: { $error }
core-supervisor-steam-no-report = faiwed to stawt Steam: the wequest exited without wepowting back
core-supervisor-steam-inspect = faiwed to inspect Steam pwocesses
core-supervisor-steam-not-started = Steam didn't stawt { $name } >w<
core-supervisor-steam-watch = faiwed to watch Steam pwocess
core-supervisor-steam-stop = faiwed to stop Steam's game pwocesses
core-supervisor-steam-ambiguous = Mowe than one Steam pwocess matches { $name }.
