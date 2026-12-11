# validate's report. Its problems and fixes are core's English, and its
# --json stays English.

validate-canceled = Belayed. Nothin' was fixed.
validate-nothing-fixed = Nothin' got mended.
# $fix is a fix's label and $error why it failed, both core's English.
validate-fix-failed = { $fix } ran aground: { $error }
# $heading is a file or an environment.
validate-group-ok = { $heading }  shipshape
# A problem's level, padded to seven columns.
validate-level-error = blunder
validate-level-warning = avast
validate-errors =
    { $errors ->
        [one] { $errors } blunder
       *[other] { $errors } blunders
    }
validate-warnings =
    { $warnings ->
        [one] { $warnings } storm warnin'
       *[other] { $warnings } storm warnin's
    }
validate-errors-and-warnings =
    { $errors ->
        [one] { $errors } blunder
       *[other] { $errors } blunders
    }, { $warnings ->
        [one] { $warnings } storm warnin'
       *[other] { $warnings } storm warnin's
    }
# $counts is validate-errors, validate-warnings, or both.
validate-summary = { $counts }.
validate-clean-one = Not a problem aboard { $name }.
validate-clean =
    { $count ->
        [one] Not a problem aboard { $count } environment.
       *[other] Not a problem aboard { $count } environments.
    }
validate-fixed =
    { $count ->
        [one] Patched up { $count } problem.
       *[other] Patched up { $count } problems.
    }
validate-fixed-left = { $done } { $counts } still aboard.

## The review of fixes.

validate-review-note = Numbers pass over those fixes, like 1 3 4.
# What Enter does, after "Press Enter to".
validate-review-enter = mend 'em all
