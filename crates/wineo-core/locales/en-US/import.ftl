# Importing a Wine prefix or a runner, and copying either. $path, $source, and
# $destination are whole paths, and $name an environment's name, all shown as
# they are.

core-import-canceled = import cancelled

## Looking at a prefix. system.reg, drive_c, and pfx are names of files and
## folders in it.

core-import-source-unresolved = failed to resolve import source { $path }
core-import-source-not-folder = import source is not a directory: { $path }
core-import-holds-others = { $path } holds other prefixes; choose the game's own prefix
core-import-arch-unknown = { $path } has no #arch marker; pass --arch win32 or --arch win64
# $problem says what's wrong with the marker.
core-import-arch-invalid = invalid architecture marker in { $path }: { $problem }
core-import-proton-win32 = Proton prefixes must be win64: { $path }
core-import-no-registry = prefix { $path } is missing readable system.reg
core-import-registry-unreadable = failed to read { $path }/system.reg
core-import-no-drive = prefix { $path } is missing drive_c
core-import-not-bottle = { $path } is not a CrossOver bottle
core-import-layout-both = { $path } contains both a Wine prefix and pfx/; select a runner/layout
core-import-layout-none = { $path } is not a Wine prefix or Proton compatdata directory
core-import-layout-proton = selected Proton runner requires { $path }/pfx
core-import-layout-wine = selected Wine runner requires a direct prefix, not { $path }/pfx
core-import-layout-mismatch =
    { $kind ->
        [wine] prefix layout does not match selected wine runner
        [proton] prefix layout does not match selected proton runner
       *[other] prefix layout does not match selected { $kind } runner
    }

## Checking an import before anything is written.

core-import-name-invalid = invalid environment name `{ $name }`
core-import-adopt-with-dir = --adopt cannot be combined with --dir
core-import-destination-exists = import destination already exists: { $path }
core-import-overlap = import source { $source } overlaps destination { $destination }
# $errors is a list of the environments whose configs can't be read.
core-import-configs-unreadable = could not inspect existing environments: { $errors }
core-import-changed-since-check =
    { $kind ->
        [bottle] the bottle changed since it was checked (is something still running in it?)
       *[prefix] the prefix changed since it was checked (is something still running in it?)
    }
core-import-changed-in-review = { $path } changed while it was being reviewed; try again
core-import-changed-in-copy = { $path } changed while it was being copied; try again

## Copying a prefix or a runner. The system's words often follow.

core-import-staged-incomplete = staged import is missing system.reg or drive_c
core-import-special-file = unsupported special file in prefix: { $path }
core-import-no-file-name = path has no file name: { $path }
core-import-fingerprint = failed to read { $path } for fingerprinting
core-import-copy = failed to copy { $path }
core-import-copy-link = failed to copy link { $path }
core-import-read-link = failed to read link { $path }
core-import-hardlink = failed to preserve hardlink { $path }
core-import-mode = failed to preserve mode on { $path }
core-import-times = failed to preserve timestamps on { $path }
core-import-reflink = failed to reflink { $source } to { $destination }
core-import-reflink-unsupported = filesystem does not support reflinks from { $source } to { $destination }
# $error is why a copied bottle couldn't be made ready, and $removing the
# system's words.
core-import-copy-left = { $error }; the copy at { $path } couldn't be removed ({ $removing }), so remove it before trying again

## A prefix that's in place without an environment. $prefix is where it is,
## $config the environment's file, and $error why it couldn't be written.
## $retry says what to do about it: import the prefix again with $flags, which
## is what to type, or remove it first.

core-import-unregistered-lock =
    { $retry ->
        [adopt] prefix { $prefix } is ready but registration could not lock { $config }: { $error }; retry this import with { $flags }
       *[remove] prefix { $prefix } is ready but registration could not lock { $config }: { $error }; remove { $prefix } and retry the import
    }
core-import-unregistered-config =
    { $retry ->
        [adopt] prefix { $prefix } is ready, but config { $config } appeared after publication; retry this import with { $flags }
       *[remove] prefix { $prefix } is ready, but config { $config } appeared after publication; remove { $prefix } and retry the import
    }
# $error may be several lines, so what to do is on its own.
core-import-unregistered-build =
    { $retry ->
        [adopt]
            prefix { $prefix } is ready, but registration failed: { $error }
            Then retry this import with { $flags }.
       *[remove]
            prefix { $prefix } is ready, but registration failed: { $error }
            Then remove { $prefix } and retry the import.
    }
core-import-unregistered =
    { $retry ->
        [adopt] prefix { $prefix } is ready but registration failed: { $error }; retry this import with { $flags }
       *[remove] prefix { $prefix } is ready but registration failed: { $error }; remove { $prefix } and retry the import
    }
core-import-unfinished = prefix { $prefix } and config { $config } are ready, but registration could not finish: { $error }
core-import-not-reloaded = prefix { $prefix } and config { $config } are ready, but the config could not be reloaded: { $error }

## Writing the new environment's config.

core-import-target-name = invalid target name `{ $name }`
core-import-config-exists = config already exists: { $path }
core-import-config-no-parent = config has no parent: { $path }
core-import-config-stage = failed to create a config staging file in { $path }
core-import-config-register = failed to register { $path }

## Copying a runner. $name is the runner's.

core-import-runner-invalid = { $path } is not a valid Wine or Proton runner tree
core-import-runner-name = invalid runner name `{ $name }`
core-import-runner-alias = runner name `{ $name }` is reserved for a latest alias
core-import-runner-changed = the reviewed runner changed; inspect it again before copying
core-import-runner-changed-in-copy = runner { $path } changed while it was being copied; try again
core-import-runner-exists = runner destination already exists: { $path }
core-import-runner-appeared = runner destination appeared during publication: { $path }
core-import-runner-receipt = runner source has a non-regular reserved receipt: { $path }
core-import-runner-replace = failed to replace { $path }
core-import-runner-missing = failed to inspect { $path }: no such file or directory
core-import-runner-links = link chain is too deep: { $path }
