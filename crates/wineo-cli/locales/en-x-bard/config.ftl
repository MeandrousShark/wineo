# Changing and printing settings: set, config.

set-needs-name = name an environment ere thy settings, or pass --global
set-nothing-to-change = nought to change, pass KEY=VALUE thy settings or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = `{ $name }` runneth on { $current } and `{ $changed }` is a { $kind } runner. Their prefix layouts are not alike, so forge a new environment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` hath not been set
set-prefix-not-migrated = The prefix hath not been carried across. If a newer wine than `{ $runner }` set it up, it may not work
set-applies-next-start = { $name } runneth still, changes apply the next time it starteth

## set --global language. $tag is the tag as typed.

set-language-set-and-unset = Thou canst set language or unset it, but not both
set-language-malformed = a locale tag like en-US was sought for language, found "{ $tag }"
set-language-no-catalog = this version of wineo hath no { $tag } catalog, so it followeth the system language instead
