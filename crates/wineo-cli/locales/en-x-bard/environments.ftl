# What an environment holds: desktop entries, DXVK and vkd3d-proton builds,
# and the programs installed in it. $name is an environment and $target
# one of its targets.

desktop-stray = astray
desktop-none = Desktop entries there be none. Add one by this spell: wineo set <name> targets.<target>.desktop=true
desktop-strays =
    { $count ->
        [one] { $count } entry belongeth to an environment that existeth no more. Banish with `wineo validate`:
       *[other] { $count } entries belong to an environment that existeth no more. Banish with `wineo validate`:
    }
desktop-added = Added unto { $name } a desktop entry for { $target }
desktop-added-no-icon = Added unto { $name } a desktop entry for { $target }, bearing no icon
desktop-updated = Mended the desktop entry for { $target } in { $name }
desktop-removed = Banished the desktop entry for { $target } in { $name }
desktop-icon-unreadable = Icon art for { $target } in { $name } could not be perused
# $reason is core's English.
desktop-skipped = Desktop entry for { $target } in { $name } there is none: { $reason }

## $component is DXVK or vkd3d-proton, and $build, $from, and $to builds.

component-installed = Brought hither { $component } { $build } into { $name }
component-replaced = Supplanted { $component } { $from } with { $to } in { $name }
component-removed = Banished { $component } { $build } from { $name }

## programs. $shortcut is a shortcut's name and $exe a program's path.

programs-none = Nought lieth installed in { $name }
programs-shortcut-skipped = Passed by the shortcut { $shortcut }: { $reason }
programs-noise =
    { $count ->
        [one] { $count } executable did seem like noise. Pass --all to behold it
       *[other] { $count } executables did seem like noise. Pass --all to behold them
    }
programs-add-hint = Add one by this spell: wineo set { $name } targets.<target>.exe='{ $exe }'

## config and templates. $path is a file and $dir a folder.

config-no-global = Nought of global config lieth at { $path }, so customary values are in use
templates-built-in = built within
templates-add = Add thine own in { $dir }

## Copying a prefix: clone, portable, snapshot, and import. $label is
## links-external or links-snapshot-external, and $note links-kept-in-place
## or links-not-included.

transfer-copied = Copied forth { $count } entries
transfer-links-hidden = { "  " }{ $label } bonds: { $count }, { $note } (-v to set them forth)
transfer-links = { "  " }{ $label } bonds: { $count }, { $note }
transfer-waiting-after = Awaiting the after hook, press Ctrl+C once more to dispatch it.
links-external = outward
links-snapshot-external = snapshot outward
links-kept-in-place = abiding in place
links-not-included = not brought within

## manpages.

manpages-create = forge { $dir }
manpages-write = inscribe man pages unto { $dir }
manpages-wrote = Inscribed { $count } pages unto { $dir }.
