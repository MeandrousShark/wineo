# The terminal's frame: the prefixes on lines that report a problem, and
# the warnings any command can print before it runs.

## $message is the rest of the line, often core's English.

error-line = blunder: { $message }
warning-line = avast: { $message }

## Old spellings that still work. $old and $new are flag or command names,
## $parent the command they're under, and $new the whole new spelling.

renamed-flag = --{ $old } be an old spellin'; use --{ $new }
renamed-command = { $parent } { $old } be an old spellin'; use { $new }

## Wrappers around a system error that any command can give.

signal-setup-failed = couldn't rig the signal handlin'
note-line = mark ye: { $message }

## Words that join the last two of a list, as in "a, b, and c".

join-and = an'
join-or = or
