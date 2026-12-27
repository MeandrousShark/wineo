# Starting programs, and telling whose they are. The system's own words for
# what went wrong come after most of these.

# $program is a command or a program's path, like wineserver -w.
core-process-run = failed to run { $program }
core-process-wait = failed to wait for { $program }
# $program is a program, or the name of the environment it's in.
core-process-start = failed to start { $program }
# $pid is the process's number.
core-process-signal = failed to signal process { $pid }

## A process is stopped only when what was recorded about it shows it's still
## the one wineo started.

core-process-no-identity = no complete process identity was recorded
core-process-unconfirmed = process-group ownership could not be confirmed
core-process-unreadable = process details couldn't be read
# kern.bootsessionuuid is the Mac's own name for the value.
core-process-no-boot-id = kern.bootsessionuuid is empty
