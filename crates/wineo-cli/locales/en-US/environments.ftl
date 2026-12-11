# What an environment holds: desktop entries, DXVK and vkd3d-proton builds,
# and the programs installed in it. $name is an environment and $target
# one of its targets.

desktop-stray = stray
desktop-none = No desktop entries. Add one with: wineo set <name> targets.<target>.desktop=true
desktop-strays =
    { $count ->
        [one] { $count } entry belong to an environment that no longer exists. Remove with `wineo validate`:
       *[other] { $count } entries belong to an environment that no longer exists. Remove with `wineo validate`:
    }
desktop-added = Added a desktop entry for { $target } in { $name }
desktop-added-no-icon = Added a desktop entry for { $target } in { $name }, with no icon
desktop-updated = Updated the desktop entry for { $target } in { $name }
desktop-removed = Removed the desktop entry for { $target } in { $name }
desktop-icon-unreadable = Icon art for { $target } in { $name } could not be read
# $reason is core's English.
desktop-skipped = No desktop entry for { $target } in { $name }: { $reason }

## $component is DXVK or vkd3d-proton, and $build, $from, and $to builds.

component-installed = Installed { $component } { $build } into { $name }
component-replaced = Replaced { $component } { $from } with { $to } in { $name }
component-removed = Removed { $component } { $build } from { $name }

## programs. $shortcut is a shortcut's name and $exe a program's path.

programs-none = Nothing is installed in { $name }
programs-shortcut-skipped = Skipped the shortcut { $shortcut }: { $reason }
programs-noise =
    { $count ->
        [one] { $count } executable looked like noise. Pass --all to see them
       *[other] { $count } executables looked like noise. Pass --all to see them
    }
programs-add-hint = Add one with: wineo set { $name } targets.<target>.exe='{ $exe }'
