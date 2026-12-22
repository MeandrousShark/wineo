# validate's report. Its problems and fixes are core's English, and its
# --json stays English.

validate-canceled = Forborne. Nought was mended.
validate-nothing-fixed = Nought was mended.
# $fix is a fix's label and $error why it failed, both core's English.
validate-fix-failed = { $fix } hath failed: { $error }
# $heading is a file or an environment.
validate-group-ok = { $heading }  sound
# A problem's level, padded to seven columns.
validate-level-error = fault
validate-level-warning = beware
validate-errors =
    { $errors ->
        [one] { $errors } fault
       *[other] { $errors } faults
    }
validate-warnings =
    { $warnings ->
        [one] { $warnings } forewarning
       *[other] { $warnings } forewarnings
    }
validate-errors-and-warnings =
    { $errors ->
        [one] { $errors } fault
       *[other] { $errors } faults
    }, { $warnings ->
        [one] { $warnings } forewarning
       *[other] { $warnings } forewarnings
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
        [one] Mended { $count } trouble.
       *[other] Mended { $count } troubles.
    }
validate-fixed-left = { $done } { $counts } remain.

## The review of fixes.

validate-review-note = Numbers pass by those mendings, say 1 3 4.
# What Enter does, after "Press Enter to".
validate-review-enter = mend them
