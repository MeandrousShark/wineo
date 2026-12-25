# validate's report. Its problems and fixes are core's English, and its
# --json stays English.

validate-canceled = Cancewed. Nothing was fixed.
validate-nothing-fixed = Nothing was fixed.
# $fix is a fix's label and $error why it failed, both core's English.
validate-fix-failed = { $fix } faiwed: { $error }
# $heading is a file or an environment.
validate-group-ok = { $heading }  ok
# A problem's level, padded to seven columns.
validate-level-error = ewwor
validate-level-warning = wawning
validate-errors =
    { $errors ->
        [one] { $errors } ewwor
       *[other] { $errors } ewwors
    }
validate-warnings =
    { $warnings ->
        [one] { $warnings } wawning
       *[other] { $warnings } wawnings
    }
validate-errors-and-warnings =
    { $errors ->
        [one] { $errors } ewwor
       *[other] { $errors } ewwors
    }, { $warnings ->
        [one] { $warnings } wawning
       *[other] { $warnings } wawnings
    }
# $counts is validate-errors, validate-warnings, or both.
validate-summary = { $counts }.
validate-clean-one = No pwobwems in { $name } :3
validate-clean =
    { $count ->
        [one] No pwobwems in { $count } enviwonment.
       *[other] No pwobwems in { $count } enviwonments.
    }
validate-fixed =
    { $count ->
        [one] Yay, fixed { $count } pwobwem.
       *[other] Yay, fixed { $count } pwobwems.
    }
validate-fixed-left = { $done } { $counts } left.

## The review of fixes.

validate-review-note = Numbers skip those fixes, wike 1 3 4.
# What Enter does, after "Press Enter to".
validate-review-enter = fix them
