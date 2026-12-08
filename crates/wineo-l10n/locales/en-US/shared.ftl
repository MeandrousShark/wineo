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

ago-seconds = { $count } s ago
ago-minutes = { $count } min ago
ago-hours = { $count } h ago
ago-days =
    { $count ->
        [one] { $count } day ago
       *[other] { $count } days ago
    }

## The day something last happened. $day is the day of the month.

day-today = today
day-yesterday = yesterday
day-date = { $month } { $day }
month-jan = Jan
month-feb = Feb
month-mar = Mar
month-apr = Apr
month-may = May
month-jun = Jun
month-jul = Jul
month-aug = Aug
month-sep = Sep
month-oct = Oct
month-nov = Nov
month-dec = Dec

## The words a yes-or-no question accepts.

answer-yes = yes
answer-no = no
