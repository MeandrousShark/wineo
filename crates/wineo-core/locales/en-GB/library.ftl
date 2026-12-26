# Only what differs from en-US. The rest is read from there.

core-library-value-favorite = favourite
core-library-repair-none = No library entries were recognised.
core-library-repair-one = Recovered the one recognised entry.
core-library-repair-all =
    { $count ->
        [one] Recovered all { $entries } recognised entries.
       *[other] Recovered all { $entries } recognised entries.
    }
core-library-repair-some =
    { $count ->
        [one] Recovered { $full } of { $entries } recognised entry fully.
       *[other]
            { $full_count ->
                [one] Recovered { $full } of { $entries } recognised entries fully.
               *[other] Recovered { $full } of { $entries } recognised entries fully.
            }
    }
core-library-repair-some-partly =
    { $count ->
        [one] Recovered { $full } of { $entries } recognised entry fully and { $partly } partly.
       *[other]
            { $full_count ->
                [one]
                    { $partly_count ->
                        [one] Recovered { $full } of { $entries } recognised entries fully and { $partly } partly.
                       *[other] Recovered { $full } of { $entries } recognised entries fully and { $partly } partly.
                    }
               *[other]
                    { $partly_count ->
                        [one] Recovered { $full } of { $entries } recognised entries fully and { $partly } partly.
                       *[other] Recovered { $full } of { $entries } recognised entries fully and { $partly } partly.
                    }
            }
    }
