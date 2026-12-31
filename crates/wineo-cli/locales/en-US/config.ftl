# Changing and printing settings: set, config.

set-needs-name = name an environment before the settings, or pass --global
set-nothing-to-change = nothing to change, pass KEY=VALUE settings or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = `{ $name }` runs on { $current } and `{ $changed }` is a { $kind } runner. Their prefix layouts are not compatible, so make a new environment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` was not set
set-prefix-not-migrated = The prefix was not migrated. If it was set up by a newer wine than `{ $runner }`, it may not work
set-applies-next-start = { $name } is running, changes apply the next time it starts

## What follows `set --help`, a message a line. The commands are typed as
## they are.

set-help-emulator = Emulator settings use the emulator's own names:
set-help-emulator-dolphin = wineo set NAME emulation.options.Dolphin.Core.DSPHLE=False
set-help-emulator-retroarch = wineo set NAME emulation.options.video_smooth=true

## set --global for language and wineo list's defaults. $tag is the tag as
## typed, $key the setting, and $keys the sort keys.

set-and-unset = set { $key } or unset it, not both
set-list-sort-unknown = expected one of { $keys } for { $key }, found "{ $value }"
set-list-favorites-first-malformed = expected true or false for { $key }, found "{ $value }"
set-language-malformed = expected a locale tag like en-US for language, found "{ $tag }"
set-language-no-catalog = this version of wineo has no { $tag } catalog, so it follows the system language instead
