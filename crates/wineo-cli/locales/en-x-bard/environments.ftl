# What an environment holds: desktop entries, DXVK and vkd3d-proton builds,
# and the programs installed in it. $name is an environment and $target
# one of its targets.

desktop-stray = astray
desktop-none = There are no desktop entries. Add one with: wineo set <name> targets.<target>.desktop=true
desktop-strays =
    { $count ->
        [one] { $count } entry belongeth to an environment that existeth no more. Banish with `wineo validate`:
       *[other] { $count } entries belong to an environment that existeth no more. Banish with `wineo validate`:
    }
desktop-added = A desktop entry is added for { $target } in { $name }
desktop-added-no-icon = A desktop entry is added for { $target } in { $name }, with no icon
desktop-updated = Mended the desktop entry for { $target } in { $name }
desktop-removed = Banished the desktop entry for { $target } in { $name }
desktop-icon-unreadable = None could read the icon art for { $target } in { $name }
# $reason is core's English.
desktop-skipped = There is no desktop entry for { $target } in { $name }: { $reason }

## $component is DXVK or vkd3d-proton, and $build, $from, and $to builds.

component-installed = Brought hither { $component } { $build } into { $name }
component-replaced = Exchanged { $component } { $from } for { $to } in { $name }
component-removed = Banished { $component } { $build } from { $name }

## programs. $shortcut is a shortcut's name and $exe a program's path.

programs-none = Nought is installed in { $name }
programs-shortcut-skipped = Passed by the shortcut { $shortcut }: { $reason }
programs-noise =
    { $count ->
        [one] { $count } executable did seem like noise. Pass --all to behold it
       *[other] { $count } executables did seem like noise. Pass --all to behold them
    }
programs-add-hint = Add one unto it with: wineo set { $name } targets.<target>.exe='{ $exe }'

## config and templates. $path is a file and $dir a folder.

config-no-global = There is no global config at { $path }, so defaults are in use
templates-built-in = built-in
templates-add = Add thine own in { $dir }

## Copying a prefix: clone, portable, snapshot, and import. $label is
## links-external or links-snapshot-external, and $note links-kept-in-place
## or links-not-included.

transfer-copied = Copied out { $count } entries
transfer-links-hidden = { "  " }{ $label } links: { $count }, { $note } (-v to call their roll)
transfer-links = { "  " }{ $label } links: { $count }, { $note }
transfer-waiting-after = Awaiting the after hook, press Ctrl+C once more to dispatch it.
links-external = external
links-snapshot-external = snapshot external
links-kept-in-place = kept where they lie
links-not-included = not included

## manpages.

manpages-create = forge { $dir }
manpages-write = write man pages unto { $dir }
manpages-wrote = Wrote { $count } pages unto { $dir }.
