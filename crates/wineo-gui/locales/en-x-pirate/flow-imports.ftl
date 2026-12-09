# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Clone environment
flow-clone-back = Back out
flow-clone-review = Inspect
flow-clone-clone = Clone it
flow-clone-cancel = Belay that
flow-clone-force-stop = Force a halt
flow-clone-browse = Rummage...
flow-clone-back-to-library = Back to the library
flow-clone-keep-editing = Keep tinkerin'
flow-clone-discard = Scuttle
flow-clone-discard-title = Scuttle this clone?
flow-clone-discard-note = Yer clone name an' destination will be lost to the deep.
flow-clone-picker-title = Choose a prefix destination, matey
flow-clone-source = Source: { $source }
flow-clone-name-label = Name o' the new environment
flow-clone-name-placeholder = Name
flow-clone-destination-label = Optional prefix destination, arr
flow-clone-destination-placeholder = Default: configured prefix root/name
flow-clone-name-needed = Pick a name fer the clone, matey.
flow-clone-preparing = Preparin' the review...
flow-clone-waiting = Waitin' fer the source to settle down...
flow-clone-cloning = Cloning the environment, arr...
flow-clone-canceling = Belayin'...
flow-clone-force-stopping = Force stoppin'...
flow-clone-canceled-waiting = Clone belayed while waitin' fer the source to settle down.
flow-clone-copied =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
flow-clone-cloned = Cloned { $source } as { $name }, arr.
flow-clone-review-heading = Clonin' { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-copy-to = Copy to: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (naught)
flow-clone-external-files = External game files stay where they be. Keep the source an' external launchers idle durin' the copy.
flow-clone-native-files = Native clones copy the registration an' art, an' share the same game files.
flow-clone-art-copied = Artwork will be copied, arr.
flow-clone-art-none = No artwork be registered.
flow-clone-resets = Playtime starts at zero. Desktop entries be disabled an' the Heroic id be cleared.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = External target stays where it be: { $target }
flow-clone-literal-path = Literal source path needs a look: { $path }
flow-clone-hide-dependencies =
    { $count ->
        [one] Stow away { $count } external dependency
       *[other] Stow away { $count } external dependencies
    }
flow-clone-show-dependencies =
    { $count ->
        [one] Show me { $count } external dependency
       *[other] Show me all { $count } external dependencies
    }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Grab all
flow-import-grid-select-none = Grab none
flow-import-grid-import =
    { $count ->
        [one] Haul in { $count } game
       *[other] Haul in { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Preparin' art... { $done } o' { $total }
