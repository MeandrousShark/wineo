# What a command is doing with an environment or a prefix while it keeps
# others out. Each goes into another sentence, after "is busy:" or like
# "because it is being created", so none starts with a capital or has a full
# stop.

core-operation-doing =
    { $operation ->
        [create] it is being cweated
        [remove] it is being wemoved
        [winetricks] winetricks is wunning
        [configure] its pwefix is being changed
        [launch] a pwogwam is wunning in it
        [install] an instawwer is wunning in it
        [cleanup] what an instawwer left wunning is being stopped
        [snapshot] a snapshot opewation is wunning
        [copy] it is being copied to a powtabwe fowder
        [trash] its twash entwy is being changed
        [migrate] a GOG game is being migwated to it
        [update] its GOG game is being updated
        [hook-before] wunning its befowe hook
       *[hook-after] wunning its after hook
    }
core-operation-using = another wineo command is using it
core-operation-changing = another wineo command is changing it
core-operation-restore-interrupted = an intewwupted snapshot westowe needs wecovewy

# A mistake in wineo itself, said on its own: a hook was run without holding
# what keeps other commands out.
core-operation-guard-before = befowe hook wequiwes its matching opewation guawd
core-operation-guard-after = after hook wequiwes its matching opewation guawd
