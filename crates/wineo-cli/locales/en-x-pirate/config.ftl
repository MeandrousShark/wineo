# Changing and printing settings: set, config.

set-needs-name = name an environment afore the settin's, or pass --global
set-nothing-to-change = naught to change, pass KEY=VALUE settin's or --unset KEY
# $current and $changed are runner names, $kind a runner kind.
set-runner-kind-mismatch = `{ $name }` sails on { $current } and `{ $changed }` be a { $kind } runner. Their prefix layouts don't fit together, so build a new environment with `wineo new --runner { $changed }` instead
set-not-set = `{ $key }` weren't set
set-prefix-not-migrated = The prefix weren't moved over. If a newer wine than `{ $runner }` set it up, it may not work
set-applies-next-start = { $name } be under way, changes take hold the next time it starts

## What follows `set --help`, a message a line. The commands are typed as
## they are.

set-help-emulator = Emulator settin's go by the emulator's own names:
set-help-emulator-dolphin = wineo set NAME emulation.options.Dolphin.Core.DSPHLE=False
set-help-emulator-retroarch = wineo set NAME emulation.options.video_smooth=true

## set --global for language and wineo list's defaults. $tag is the tag as
## typed, $key the setting, and $keys the sort keys.

set-and-unset = set { $key } or unset it, not both at once
set-list-sort-unknown = wanted one o' { $keys } for { $key }, found "{ $value }"
set-list-favorites-first-malformed = wanted true or false for { $key }, found "{ $value }"
set-language-malformed = wanted a locale tag like en-US for language, found "{ $tag }"
set-language-no-catalog = this wineo has no { $tag } catalog aboard, so it follows the system language instead
