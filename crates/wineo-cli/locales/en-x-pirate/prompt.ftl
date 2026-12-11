# The guided flows' own words: key hints, menus, and yes or no. $answer is
# what someone typed.

## Key hints, shown under a menu or before a flow's first question.

prompt-keys-first = Esc or Ctrl+C to abandon ship.
prompt-keys-back = Esc to turn back, Ctrl+C to abandon ship.
prompt-keys = Ctrl+C to abandon ship.
# Under a review. $action is what Enter does, like "add it", and $keys one
# of the key hints above.
prompt-review-keys = Hit Enter to { $action }, or pick a number. { $keys }
prompt-review-keys-many = Hit Enter to { $action }, or pick some numbers. { $keys }

## Menus.

# The label a menu's answer is typed after.
prompt-choice = Yer pick
prompt-not-a-choice = `{ $answer }` ain't one o' the choices
prompt-not-numbers = `{ $answer }` ain't one o' the choices. Pick numbers like 1 3 or 2-4
# $count is how many numbered entries the menu has.
prompt-numbers-between = Pick numbers 'twixt 1 and { $count }

## Yes or no. The keys are the letters shown after a question, like [Y/n],
## the default's in capitals. A question takes them, the words in
## crates/wineo-l10n's shared catalog, and English's y, yes, n, and no.

answer-yes-key = a
answer-no-key = n
prompt-yes-or-no = Sing out aye or nay

## Secrets, like a password.

prompt-no-echo = Can't hush the echo here, so nothin' was read.
