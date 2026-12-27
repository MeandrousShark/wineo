# Starting programs, and telling whose they are. The system's own words for
# what went wrong come after most of these.

# $program is a command or a program's path, like wineserver -w.
core-process-run = faiwed to wun { $program }
core-process-wait = faiwed to wait for { $program }
# $program is a program, or the name of the environment it's in.
core-process-start = faiwed to stawt { $program }
# $pid is the process's number.
core-process-signal = faiwed to signal pwocess { $pid }

## A process is stopped only when what was recorded about it shows it's still
## the one wineo started.

core-process-no-identity = no compwete pwocess identity was wecowded
core-process-unconfirmed = pwocess-gwoup ownewship could not be confiwmed
core-process-unreadable = pwocess details couldn't be wead
# kern.bootsessionuuid is the Mac's own name for the value.
core-process-no-boot-id = kern.bootsessionuuid is empty
