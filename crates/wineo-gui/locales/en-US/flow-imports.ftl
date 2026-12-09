# The flows that bring something in: importing a prefix, cloning,
# Steam, Heroic, emulated games, and artwork.

## Cloning an environment. $source and $name are environments, $path a folder, $runner a runner's name, $layout how its prefix is laid out, $targets a list of programs, $change a change core made, and $target and $path files.

flow-clone-title = Clone environment
flow-clone-back = Back
flow-clone-review = Review
flow-clone-clone = Clone
flow-clone-cancel = Cancel
flow-clone-force-stop = Force stop
flow-clone-browse = Browse...
flow-clone-back-to-library = Back to library
flow-clone-keep-editing = Keep editing
flow-clone-discard = Discard
flow-clone-discard-title = Discard this clone?
flow-clone-discard-note = Your clone name and destination will be lost.
flow-clone-picker-title = Choose a prefix destination
flow-clone-source = Source: { $source }
flow-clone-name-label = New environment name
flow-clone-name-placeholder = Name
flow-clone-destination-label = Optional prefix destination
flow-clone-destination-placeholder = Default: configured prefix root/name
flow-clone-name-needed = Choose a name for the clone.
flow-clone-preparing = Preparing review...
flow-clone-waiting = Waiting for the source to become idle...
flow-clone-cloning = Cloning environment...
flow-clone-canceling = Canceling...
flow-clone-force-stopping = Force stopping...
flow-clone-canceled-waiting = Clone canceled while waiting for the source to become idle.
flow-clone-copied =
    { $count ->
        [one] Copied { $count } file...
       *[other] Copied { $count } files...
    }
flow-clone-cloned = Cloned { $source } as { $name }.
flow-clone-review-heading = Clone { $source } as { $name }
flow-clone-prefix = Prefix: { $path }
flow-clone-copy-to = Copy to: { $path }
flow-clone-runner = Runner: { $runner } | layout: { $layout }
flow-clone-targets = Targets: { $targets }
flow-clone-no-targets = (none)
flow-clone-external-files = External game files stay in place. Keep the source and external launchers idle during the copy.
flow-clone-native-files = Native clones copy the registration and art, and share the same game files.
flow-clone-art-copied = Artwork will be copied.
flow-clone-art-none = No artwork is registered.
flow-clone-resets = Playtime starts at zero. Desktop entries are disabled and the Heroic id is cleared.
flow-clone-changed = Changed: { $change }
flow-clone-external-target = External target stays in place: { $target }
flow-clone-literal-path = Literal source path needs review: { $path }
flow-clone-hide-dependencies =
    { $count ->
        [one] Hide { $count } external dependency
       *[other] Hide { $count } external dependencies
    }
flow-clone-show-dependencies =
    { $count ->
        [one] Show { $count } external dependency
       *[other] Show all { $count } external dependencies
    }

## The poster grids Heroic, Steam, and GOG share. $count is how many games are picked.

flow-import-grid-select-all = Select all
flow-import-grid-select-none = Select none
flow-import-grid-import =
    { $count ->
        [one] Import { $count } game
       *[other] Import { $count } games
    }

## Preparing the grids' posters. $done and $total say how far along it is.

flow-posters-preparing = Preparing art... { $done } of { $total }
