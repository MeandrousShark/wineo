# What a command is doing with an environment or a prefix while it keeps
# others out. Each goes into another sentence, after "is busy:" or like
# "because it is being created", so none starts with a capital or has a full
# stop.

core-operation-doing =
    { $operation ->
        [create] it is being created
        [remove] it is being removed
        [winetricks] winetricks is running
        [configure] its prefix is being changed
        [launch] a program is running in it
        [install] an installer is running in it
        [cleanup] what an installer left running is being stopped
        [snapshot] a snapshot operation is running
        [copy] it is being copied to a portable folder
        [trash] its trash entry is being changed
        [migrate] a GOG game is being migrated to it
        [update] its GOG game is being updated
        [hook-before] running its before hook
       *[hook-after] running its after hook
    }
core-operation-using = another wineo command is using it
core-operation-changing = another wineo command is changing it
core-operation-restore-interrupted = an interrupted snapshot restore needs recovery

# A mistake in wineo itself, said on its own: a hook was run without holding
# what keeps other commands out.
core-operation-guard-before = before hook requires its matching operation guard
core-operation-guard-after = after hook requires its matching operation guard
