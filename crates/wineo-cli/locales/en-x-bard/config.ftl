# Changing and printing settings: set, config.

set-needs-name = name an environment ere the settings, or pass --global
set-nothing-to-change = nought to change, pass KEY=VALUE settings or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = `{ $name }` runneth on { $current } and `{ $changed }` is a { $kind } runner. Their prefix layouts are not compatible, so forge a new environment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` was ne'er set
set-prefix-not-migrated = The prefix was not transplanted. If a newer wine than `{ $runner }` set it up, it may not work
set-applies-next-start = { $name } runneth still; changes apply when next it starteth

## What follows `set --help`, a message a line. The commands are typed as
## they are.

set-help-emulator = An emulator's settings go by the names it giveth them:
set-help-emulator-dolphin = wineo set NAME emulation.options.Dolphin.Core.DSPHLE=False
set-help-emulator-retroarch = wineo set NAME emulation.options.video_smooth=true

## set --global for language and wineo list's defaults. $tag is the tag as
## typed, $key the setting, and $keys the sort keys.

set-and-unset = set { $key } or unset it, but never both
set-list-sort-unknown = { $key } must be one of { $keys }, but "{ $value }" was found
set-list-favorites-first-malformed = { $key } must be true or false, but "{ $value }" was found
set-language-malformed = language must be a locale tag like en-US, but "{ $tag }" was found
set-language-no-catalog = this version of wineo hath no { $tag } catalog, so it followeth the system language instead
