# Why a game's saved arguments can't be split up. Each one is shown inside
# another sentence.

core-heroic-args-nul = launcher arguments contain a NUL character
core-heroic-args-quote = launcher arguments end inside a quoted string
core-heroic-args-escape = launcher arguments end inside an escape sequence
# ANSI-C is a way to write special characters as $'...'.
core-heroic-args-control = non-BMP ANSI-C control escapes are unsupported; enter the argument literally
core-heroic-args-escaped-nul = ANSI-C escape creates a NUL character, which cannot be passed as an argument
core-heroic-args-surrogate = ANSI-C escape creates an unpaired Unicode surrogate; enter valid Unicode text instead
