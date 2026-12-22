# The guided flows' own words: key hints, menus, and yes or no. $answer is
# what someone typed.

## Key hints, shown under a menu or before a flow's first question.

prompt-keys-first = Esc or Ctrl+C to forbear.
prompt-keys-back = Esc to turn back, Ctrl+C to forbear.
prompt-keys = Ctrl+C to forbear.
# Under a review. $action is what Enter does, like "add it", and $keys one
# of the key hints above.
prompt-review-keys = Strike Enter to { $action }, or choose a number. { $keys }
prompt-review-keys-many = Strike Enter to { $action }, or choose numbers. { $keys }

## Menus.

# The label a menu's answer is typed after.
prompt-choice = Thy answer
prompt-not-a-choice = `{ $answer }` is not a choice on offer
prompt-not-numbers = `{ $answer }` is not a choice on offer. Choose numbers like 1 3 or 2-4
# $count is how many numbered entries the menu has.
prompt-numbers-between = Choose numbers 'twixt 1 and { $count }

## Yes or no. The keys are the letters shown after a question, like [Y/n],
## the default's in capitals. A question takes them, the words in
## crates/wineo-l10n's shared catalog, and English's y, yes, n, and no.

answer-yes-key = y
answer-no-key = n
prompt-yes-or-no = Reply y for yea or n for nay

## Secrets, like a password.

prompt-no-echo = Could not hush the echo here, so nought was read.
