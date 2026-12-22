# Changing and printing settings: set, config.

set-needs-name = name an environment ere the settings, or pass --global
set-nothing-to-change = nought to change, pass KEY=VALUE settings or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = `{ $name }` runneth on { $current } and `{ $changed }` is a { $kind } runner. Their prefix layouts are not compatible, so forge a new environment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` was ne'er set
set-prefix-not-migrated = The prefix was not transplanted. If a newer wine than `{ $runner }` set it up, it may not work
set-applies-next-start = { $name } runneth still; changes apply when next it starteth

## set --global language. $tag is the tag as typed.

set-language-set-and-unset = set language or unset it, but never both
set-language-malformed = language must be a locale tag like en-US, but "{ $tag }" was found
set-language-no-catalog = this version of wineo hath no { $tag } catalog, so it followeth the system language instead
