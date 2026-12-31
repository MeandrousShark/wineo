# Messages every front end shares, shown through wineo-l10n's helpers.

## Sizes in binary units. $size is a number already rounded to at most one
## decimal place.

size-bytes = { $size } B
size-kib = { $size } KiB
size-mib = { $size } MiB
size-gib = { $size } GiB
size-tib = { $size } TiB
size-pib = { $size } PiB

## Play time in hours and minutes.

duration-under-minute = < 1 m
duration-minutes = { $minutes } m
duration-hours = { $hours } h
duration-hours-minutes = { $hours } h { $minutes } m

## How long ago something happened, rounded down.

ago-seconds = { $count } s past
ago-minutes = { $count } min past
ago-hours = { $count } h past
ago-days =
    { $count ->
        [one] { $count } day past
       *[other] { $count } days past
    }

## The day something last happened. $month is its number, 1 to 12, and
## $day the day of the month.

day-today = this day
day-yesterday = yesterday eve
day-date =
    { $month ->
        [1] Jan { $day }
        [2] Feb { $day }
        [3] Mar { $day }
        [4] Apr { $day }
        [5] May { $day }
        [6] Jun { $day }
        [7] Jul { $day }
        [8] Aug { $day }
        [9] Sep { $day }
        [10] Oct { $day }
        [11] Nov { $day }
       *[12] Dec { $day }
    }

## A day in full. $month and $day are as above, and $year is like 2020.

day-date-year =
    { $month ->
        [1] Jan { $day }, { $year }
        [2] Feb { $day }, { $year }
        [3] Mar { $day }, { $year }
        [4] Apr { $day }, { $year }
        [5] May { $day }, { $year }
        [6] Jun { $day }, { $year }
        [7] Jul { $day }, { $year }
        [8] Aug { $day }, { $year }
        [9] Sep { $day }, { $year }
        [10] Oct { $day }, { $year }
        [11] Nov { $day }, { $year }
       *[12] Dec { $day }, { $year }
    }

## The words a yes-or-no question accepts.

answer-yes = yea
answer-no = nay
