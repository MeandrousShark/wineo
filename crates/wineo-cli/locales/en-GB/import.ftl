# Only what differs from en-US. The rest is read from there.

import-canceled = Import cancelled
import-canceled-period = Import cancelled.
import-heroic-canceled-kept = Cancelled. Kept { $name }, continue with `wineo setup { $name }`.
import-heroic-runner-kept = This runner copy is retained if the prefix import is cancelled.
import-heroic-canceled-count =
    { $count ->
        [one] { $count } game cancelled.
       *[other] { $count } games cancelled.
    }
import-heroic-importing-canceled = { " " }cancelled
