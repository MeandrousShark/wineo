# The guided flows' own words: key hints, menus, and yes or no. $answer is
# what someone typed.

## Key hints, shown under a menu or before a flow's first question.

prompt-keys-first = Esc or Ctrl+C to nevewmind.
prompt-keys-back = Esc to go back, Ctrl+C to nevewmind.
prompt-keys = Ctrl+C to nevewmind.
# Under a review. $action is what Enter does, like "add it", and $keys one
# of the key hints above.
prompt-review-keys = Pwess Enter to { $action }, or pick a number. { $keys }
prompt-review-keys-many = Pwess Enter to { $action }, or pick numbers. { $keys }

## Menus.

# The label a menu's answer is typed after.
prompt-choice = Choice
prompt-not-a-choice = Oh noes, `{ $answer }` is not one of the choices
prompt-not-numbers = `{ $answer }` is not one of the choices. Pick numbers wike 1 3 or 2-4
# $count is how many numbered entries the menu has.
prompt-numbers-between = Pwease pick numbers between 1 and { $count }

## Yes or no. The keys are the letters shown after a question, like [Y/n],
## the default's in capitals. A question takes them, the words in
## crates/wineo-l10n's shared catalog, and English's y, yes, n, and no.

answer-yes-key = y
answer-no-key = n
prompt-yes-or-no = Pwease answer y or n

## Secrets, like a password.

prompt-no-echo = Can't tuwn off echo here, so nothing was wead.
