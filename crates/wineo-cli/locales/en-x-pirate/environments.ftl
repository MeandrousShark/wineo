# What an environment holds: desktop entries, DXVK and vkd3d-proton builds,
# and the programs installed in it. $name is an environment and $target
# one of its targets.

desktop-stray = adrift
desktop-none = No desktop entries aboard. Add one with: wineo set <name> targets.<target>.desktop=true
desktop-strays =
    { $count ->
        [one] { $count } entry belongs to an environment that's gone to Davy Jones. Cast it off with `wineo validate`:
       *[other] { $count } entries belong to an environment that's gone to Davy Jones. Cast 'em off with `wineo validate`:
    }
desktop-added = Rigged a desktop entry for { $target } in { $name }
desktop-added-no-icon = Rigged a desktop entry for { $target } in { $name }, with nary an icon
desktop-updated = Refitted the desktop entry for { $target } in { $name }
desktop-removed = Cast off the desktop entry for { $target } in { $name }
desktop-icon-unreadable = Couldn't make out the icon art for { $target } in { $name }
# $reason is core's English.
desktop-skipped = Nary a desktop entry for { $target } in { $name }: { $reason }

## $component is DXVK or vkd3d-proton, and $build, $from, and $to builds.

component-installed = Brought { $component } { $build } aboard { $name }
component-replaced = Swapped { $component } { $from } for { $to } in { $name }
component-removed = Cast off { $component } { $build } from { $name }

## programs. $shortcut is a shortcut's name and $exe a program's path.

programs-none = Nothin' be installed in { $name }
programs-shortcut-skipped = Passed over the shortcut { $shortcut }: { $reason }
programs-noise =
    { $count ->
        [one] { $count } executable looked like flotsam. Pass --all to see it
       *[other] { $count } executables looked like flotsam. Pass --all to see 'em
    }
programs-add-hint = Add one thus: wineo set { $name } targets.<target>.exe='{ $exe }'

## config and templates. $path is a file and $dir a folder.

config-no-global = No global config at { $path }, the standard settin's be in use
templates-built-in = came with the ship
templates-add = Add yer own in { $dir }

## Copying a prefix: clone, portable, snapshot, and import. $label is
## links-external or links-snapshot-external, and $note links-kept-in-place
## or links-not-included.

transfer-copied = Copied { $count } entries so far
transfer-links-hidden = { "  " }{ $label } links: { $count }, { $note } (-v to see 'em)
transfer-links = { "  " }{ $label } links counted: { $count }, { $note }
transfer-waiting-after = Waitin' on the after hook, press Ctrl+C again to finish it off.
links-external = outside
links-snapshot-external = snapshot outside
links-kept-in-place = left where they lie
links-not-included = left behind

## manpages.

manpages-create = couldn't make { $dir }
manpages-write = couldn't write man pages to { $dir }
manpages-wrote = Wrote { $count } pages to { $dir }, all shipshape.
