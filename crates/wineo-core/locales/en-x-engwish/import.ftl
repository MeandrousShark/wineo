# Importing a Wine prefix or a runner, and copying either. $path, $source, and
# $destination are whole paths, and $name an environment's name, all shown as
# they are.

core-import-canceled = impowt cancewed

## Looking at a prefix. system.reg, drive_c, and pfx are names of files and
## folders in it.

core-import-source-unresolved = faiwed to wesowve impowt souwce { $path }
core-import-source-not-folder = impowt souwce is not a diwectowy: { $path }
core-import-holds-others = { $path } howds other pwefixes; choose the game's own pwefix
core-import-arch-unknown = { $path } has no #arch mawker; pwease pass --arch win32 or --arch win64
# $problem says what's wrong with the marker.
core-import-arch-invalid = invawid awchitectuwe mawker in { $path }: { $problem }
core-import-proton-win32 = Proton pwefixes must be win64: { $path }
core-import-no-registry = pwefix { $path } is missing weadabwe system.reg
core-import-registry-unreadable = faiwed to wead { $path }/system.reg
core-import-no-drive = pwefix { $path } is missing drive_c
core-import-not-bottle = { $path } is not a CrossOver bottwe
core-import-layout-both = { $path } contains both a Wine pwefix and pfx/; sewect a runner/layout
core-import-layout-none = { $path } is not a Wine pwefix or Proton compatdata diwectowy
core-import-layout-proton = sewected Proton wunner wequiwes { $path }/pfx
core-import-layout-wine = sewected Wine wunner wequiwes a diwect pwefix, not { $path }/pfx
core-import-layout-mismatch =
    { $kind ->
        [wine] pwefix wayout does not match sewected wine wunner
        [proton] pwefix wayout does not match sewected proton wunner
       *[other] pwefix wayout does not match sewected { $kind } wunner
    }

## Checking an import before anything is written.

core-import-name-invalid = invawid enviwonment name `{ $name }`
core-import-adopt-with-dir = --adopt cannot be combined with --dir
core-import-destination-exists = impowt destination awweady exists: { $path }
core-import-overlap = impowt souwce { $source } ovewwaps destination { $destination }
# $errors is a list of the environments whose configs can't be read.
core-import-configs-unreadable = could not inspect existing enviwonments: { $errors }
core-import-changed-since-check =
    { $kind ->
        [bottle] the bottwe changed since it was checked (is something still wunning in it?)
       *[prefix] the pwefix changed since it was checked (is something still wunning in it?)
    }
core-import-changed-in-review = { $path } changed whiwe it was being weviewed; twy again, pwease
core-import-changed-in-copy = { $path } changed whiwe it was being copied; twy again, pwease

## Copying a prefix or a runner. The system's words often follow.

core-import-staged-incomplete = staged impowt is missing system.reg or drive_c
core-import-special-file = unsuppowted special fiwe in pwefix: { $path }
core-import-no-file-name = path has no fiwe name: { $path }
core-import-fingerprint = faiwed to wead { $path } for fingewpwinting
core-import-copy = faiwed to copy { $path }
core-import-copy-link = faiwed to copy link { $path }
core-import-read-link = faiwed to wead link { $path }
core-import-hardlink = faiwed to pwesewve hardlink { $path }
core-import-mode = faiwed to pwesewve mode on { $path }
core-import-times = faiwed to pwesewve timestamps on { $path }
core-import-reflink = faiwed to reflink { $source } to { $destination }
core-import-reflink-unsupported = fiwesystem does not suppowt reflinks fwom { $source } to { $destination }
# $error is why a copied bottle couldn't be made ready, and $removing the
# system's words.
core-import-copy-left = { $error }; the copy at { $path } couldn't be wemoved ({ $removing }), so wemove it befowe twying again

## A prefix that's in place without an environment. $prefix is where it is,
## $config the environment's file, and $error why it couldn't be written.
## $retry says what to do about it: import the prefix again with $flags, which
## is what to type, or remove it first.

core-import-unregistered-lock =
    { $retry ->
        [adopt] pwefix { $prefix } is weady but wegistwation could not wock { $config }: { $error }; twy this impowt again with { $flags }
       *[remove] pwefix { $prefix } is weady but wegistwation could not wock { $config }: { $error }; wemove { $prefix } and twy the impowt again
    }
core-import-unregistered-config =
    { $retry ->
        [adopt] pwefix { $prefix } is weady, but config { $config } appeawed after pubwication; twy this impowt again with { $flags }
       *[remove] pwefix { $prefix } is weady, but config { $config } appeawed after pubwication; wemove { $prefix } and twy the impowt again
    }
# $error may be several lines, so what to do is on its own.
core-import-unregistered-build =
    { $retry ->
        [adopt]
            pwefix { $prefix } is weady, but wegistwation faiwed: { $error }
            Then twy this impowt again with { $flags }.
       *[remove]
            pwefix { $prefix } is weady, but wegistwation faiwed: { $error }
            Then wemove { $prefix } and twy the impowt again.
    }
core-import-unregistered =
    { $retry ->
        [adopt] pwefix { $prefix } is weady but wegistwation faiwed: { $error }; twy this impowt again with { $flags }
       *[remove] pwefix { $prefix } is weady but wegistwation faiwed: { $error }; wemove { $prefix } and twy the impowt again
    }
core-import-unfinished = pwefix { $prefix } and config { $config } are weady, but wegistwation could not finish: { $error }
core-import-not-reloaded = pwefix { $prefix } and config { $config } are weady, but the config could not be wewoaded: { $error }

## Writing the new environment's config.

core-import-target-name = invawid tawget name `{ $name }`
core-import-config-exists = config awweady exists: { $path }
core-import-config-no-parent = config has no pawent: { $path }
core-import-config-stage = faiwed to cweate a config staging fiwe in { $path }
core-import-config-register = faiwed to wegister { $path }

## Copying a runner. $name is the runner's.

core-import-runner-invalid = { $path } is not a vawid Wine or Proton wunner twee
core-import-runner-name = invawid wunner name `{ $name }`
core-import-runner-alias = wunner name `{ $name }` is wesewved for a watest awias
core-import-runner-changed = the weviewed wunner changed; inspect it again befowe copying
core-import-runner-changed-in-copy = wunner { $path } changed whiwe it was being copied; twy again, pwease
core-import-runner-exists = wunner destination awweady exists: { $path }
core-import-runner-appeared = wunner destination appeawed duwing pubwication: { $path }
core-import-runner-receipt = wunner souwce has a non-weguwar wesewved weceipt: { $path }
core-import-runner-replace = faiwed to wepwace { $path }
core-import-runner-missing = faiwed to inspect { $path }: no such fiwe or diwectowy
core-import-runner-links = link chain is too deep: { $path }
