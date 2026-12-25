# What a background start says when the process that would watch over the run
# can't begin. $path is a whole path, and $error and $status are the system's
# or a library's own words.

core-supervisor-prepare = failed to prepare the run: { $error }
core-supervisor-run = failed to run { $path }
core-supervisor-wait = failed to wait for the supervisor
core-supervisor-no-report = the supervisor exited without reporting back ({ $status })
core-supervisor-spec-read = failed to read the run spec
core-supervisor-spec-invalid = invalid run spec
