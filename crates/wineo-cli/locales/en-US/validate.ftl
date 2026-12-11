# validate's report. Its problems and fixes are core's English, and its
# --json stays English.

validate-canceled = Canceled. Nothing was fixed.
validate-nothing-fixed = Nothing was fixed.
# $fix is a fix's label and $error why it failed, both core's English.
validate-fix-failed = { $fix } failed: { $error }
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
validate-clean-one = No problems in { $name }.
validate-clean =
    { $count ->
        [one] No problems in { $count } environment.
       *[other] No problems in { $count } environments.
    }
validate-fixed =
    { $count ->
        [one] Fixed { $count } problem.
       *[other] Fixed { $count } problems.
    }
validate-fixed-left = { $done } { $counts } left.

## The review of fixes.

validate-review-note = Numbers skip those fixes, like 1 3 4.
# What Enter does, after "Press Enter to".
validate-review-enter = fix them
