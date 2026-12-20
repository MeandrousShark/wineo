# new: creating an environment, its installer, and its dry run. $name is
# the environment, $dir and $path folders, and $exe a program's path.

new-needs-name = wineo new needs a terminal without -n. Use: wineo new -n <name> [-t <template>] [--native] [--exe <path> [-d]] [--install-exe <path>]
new-canceled = Canceled. Nothing was created.
new-canceled-kept = Canceled. Kept { $name }, continue with `wineo setup { $name }`.
new-add-target = Add a target with: wineo set { $name } targets.<target>.exe=<path>
new-add-target-setup = Add a target with: wineo setup { $name }
new-art-not-fetched = Art not fetched. Run `wineo art fetch { $name }` to fetch it.
# $runner is a runner's name.
new-components-omitted = { $runner } bundles its own DXVK and vkd3d-proton, so the template's are left out
new-crossover-omitted = { $runner } can't use the template's DXVK, vkd3d-proton, winetricks, or launch wrappers, so they're left out
new-proton-prefix = Creating a Proton prefix in { $dir }. The first umu run also downloads the Steam Linux Runtime, which takes a while
new-wine-prefix = Creating a wine prefix in { $dir }, this takes a few seconds
new-bottle = Creating a CrossOver bottle in { $dir }, this takes about ten seconds
new-exe-not-found = Created environment { $name }, but { $exe } was not found. Add a target with: wineo setup { $name }
new-exe-missing = { $exe } was not found.
new-created = Created environment { $name }
new-created-target = Created environment { $name } with target { $name }
new-created-adopted = Created environment { $name } using the existing prefix at { $path }
new-created-target-adopted = Created environment { $name } with target { $name }, using the existing prefix at { $path }
new-created-native = Created native environment { $name }
new-created-native-target = Created native environment { $name } with target { $name }

## The installer. $code is its exit code; $error is core's English.

new-installer-exited-code = The installer exited with code { $code }.
new-installer-code-unknown = The installer's exit code could not be collected
new-installer-cleanup-unresolved = The installer finished, but cleanup is unresolved.
new-installer-canceled = Installer canceled.
new-installer-unconfirmed = couldn't confirm the installer's processes stopped: { $error }
new-installer-itself-finished = The installer itself finished
new-installer-exited-with = The installer exited with code { $code }
new-installer-stopping = Canceling the installer, press Ctrl+C again to force it
new-installer-killing = Killing everything the installer left running

## new --dry-run. $target is a target's name and $arch win32 or win64.

new-dry = Would create environment { $name }
new-dry-native = Would create native environment { $name }
new-dry-target = { "  " }target: { $target } -> { $exe }
new-dry-target-unchecked = { "  " }target: { $target } -> { $exe } (checked once the prefix exists)
new-dry-desktop = { "  " }desktop entry: { $target }
new-dry-prefix-adopted = { "  " }prefix: { $path } (existing prefix, adopted)
new-dry-prefix-new = { "  " }prefix: { $path } (new)
# $selection is the runner asked for, and $runner the one it resolves to.
new-dry-runner-resolved = { "  " }runner: { $selection } -> { $runner }
new-dry-template = { "  " }template: { $template }, { $arch }
new-dry-arch = { "  " }arch: { $arch }
# $components are builds, like dxvk 2.4.
new-dry-components = { "  " }components: { $components }
new-dry-installer = { "  " }installer: { $path }
new-dry-done = Dry run, nothing was created.

## setup, outside its questions.

setup-needs-terminal = wineo setup needs a terminal. Without one, use `wineo programs { $name }` and `wineo set { $name } targets.<target>.exe=<path>`
setup-canceled = Canceled. Unsaved changes were dropped.
setup-kept-clean-up = Kept { $name }. Clean up first with `wineo stop { $name }`.
setup-kept-stop = Kept { $name }. Stop it first with `wineo stop { $name }`.
setup-kept-continue = Kept { $name }. Continue with `wineo setup { $name }`.
setup-installer-exited = The installer exited. Waiting for anything it started to finish
