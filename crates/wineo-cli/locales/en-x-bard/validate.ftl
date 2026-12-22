# validate's report. Its problems and fixes are core's English, and its
# --json stays English.

validate-canceled = Forborne. Nought was set right.
validate-nothing-fixed = Nought was set right.
# $fix is a fix's label and $error why it failed, both core's English.
validate-fix-failed = { $fix } hath failed: { $error }
# $heading is a file or an environment.
validate-group-ok = { $heading }  ok
# A problem's level, padded to seven columns.
validate-level-error = error
validate-level-warning = warning
validate-errors =
    { $errors ->
        [one] { $errors } error
       *[other] { $errors } errors
    }
validate-warnings =
    { $warnings ->
        [one] { $warnings } warning
       *[other] { $warnings } warnings
    }
validate-errors-and-warnings =
    { $errors ->
        [one] { $errors } error
       *[other] { $errors } errors
    }, { $warnings ->
        [one] { $warnings } warning
       *[other] { $warnings } warnings
    }
# $counts is validate-errors, validate-warnings, or both.
validate-summary = { $counts }.
validate-clean-one = Nought amiss in { $name }.
validate-clean =
    { $count ->
        [one] Nought amiss in { $count } environment.
       *[other] Nought amiss in { $count } environments.
    }
validate-fixed =
    { $count ->
        [one] Set right { $count } problem.
       *[other] Set right { $count } problems.
    }
validate-fixed-left = { $done } { $counts } remain.

## The review of fixes.

validate-review-note = Numbers pass by those fixes, like 1 3 4.
# What Enter does, after "Press Enter to".
validate-review-enter = set them right
