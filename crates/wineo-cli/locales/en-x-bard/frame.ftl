# The terminal's frame: the prefixes on lines that report a problem, and
# the warnings any command can print before it runs.

## $message is the rest of the line, often core's English.

error-line = Alack: { $message }
warning-line = Beware: { $message }

## Old spellings that still work. $old and $new are flag or command names,
## $parent the command they're under, and $new the whole new spelling.

renamed-flag = --{ $old } is out of favor; employ --{ $new }
renamed-command = { $parent } { $old } is out of favor; employ { $new }

## Wrappers around a system error that any command can give.

signal-setup-failed = Could not make ready the signal handling
note-line = Mark well: { $message }

## Words that join the last two of a list, as in "a, b, and c".

join-and = and eke
join-or = or
