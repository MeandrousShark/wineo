# What an environment holds: desktop entries, DXVK and vkd3d-proton builds,
# and the programs installed in it. $name is an environment and $target
# one of its targets.

desktop-stray = stway
desktop-none = No desktop entwies. Add one with: wineo set <name> targets.<target>.desktop=true
desktop-strays =
    { $count ->
        [one] { $count } entwy bewong to an enviwonment that no longer exists. Wemove with `wineo validate`:
       *[other] { $count } entwies bewong to an enviwonment that no longer exists. Wemove with `wineo validate`:
    }
desktop-added = Added a desktop entwy for { $target } in { $name }
desktop-added-no-icon = Added a desktop entwy for { $target } in { $name }, with no icon owo
desktop-updated = Updated the desktop entwy for { $target } in { $name }
desktop-removed = Wemoved the desktop entwy for { $target } in { $name }
desktop-icon-unreadable = Oh noes, icon awt for { $target } in { $name } could not be wead
# $reason is core's English.
desktop-skipped = No desktop entwy for { $target } in { $name }: { $reason }

## $component is DXVK or vkd3d-proton, and $build, $from, and $to builds.

component-installed = Yay, instawwed { $component } { $build } into { $name }
component-replaced = Wepwaced { $component } { $from } with { $to } in { $name }
component-removed = Wemoved { $component } { $build } fwom { $name }

## programs. $shortcut is a shortcut's name and $exe a program's path.

programs-none = Nothing is instawwed in { $name }
programs-shortcut-skipped = Skipped the showtcut { $shortcut }: { $reason }
programs-noise =
    { $count ->
        [one] { $count } executabwe wooked wike noise. Pass --all to see them
       *[other] { $count } executabwes wooked wike noise. Pass --all to see them
    }
programs-add-hint = Add one with: wineo set { $name } targets.<target>.exe='{ $exe }'

## config and templates. $path is a file and $dir a folder.

config-no-global = No gwobal config at { $path }, defauwts are in use
templates-built-in = buiwt-in
templates-add = Add your own in { $dir }

## Copying a prefix: clone, portable, snapshot, and import. $label is
## links-external or links-snapshot-external, and $note links-kept-in-place
## or links-not-included.

transfer-copied = Copied { $count } entwies :3
transfer-links-hidden = { "  " }{ $label } links: { $count }, { $note } (-v to wist them)
transfer-links = { "  " }{ $label } links: { $count }, { $note }
transfer-waiting-after = Waiting for the after hook, pwess Ctrl+C again to kill it ^w^
links-external = extewnal
links-snapshot-external = snapshot extewnal
links-kept-in-place = kept in pwace
links-not-included = not incwuded

## manpages.

manpages-create = cweate { $dir }
manpages-write = wite man pages to { $dir }
manpages-wrote = Wote { $count } pages to { $dir }.
