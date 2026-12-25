# Changing and printing settings: set, config.

set-needs-name = Pwease name an enviwonment befowe the settings, or pass --global
set-nothing-to-change = Nothing to change, pwease pass KEY=VALUE settings or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = Oh noes, `{ $name }` wuns on { $current } and `{ $changed }` is a { $kind } wunner. Their pwefix wayouts are not compatibwe, so make a new enviwonment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` was not set owo
set-prefix-not-migrated = The pwefix was not migwated. If it was set up by a newer wine than `{ $runner }`, it may not wowk
set-applies-next-start = { $name } is wunning, changes appwy the next time it stawts :3

## set --global language. $tag is the tag as typed.

set-language-set-and-unset = Pwease set language or unset it, not both
set-language-malformed = expected a wocawe tag wike en-US for language, found "{ $tag }"
set-language-no-catalog = This vewsion of wineo has no { $tag } catalog, so it fowwows the system wanguage instead
