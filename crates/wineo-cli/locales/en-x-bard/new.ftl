# new: creating an environment, its installer, and its dry run. $name is
# the environment, $dir and $path folders, and $exe a program's path.

new-needs-name = wineo new doth need a terminal without -n. Employ: wineo new -n <name> [-t <template>] [--native] [--exe <path> [-d]] [--install-exe <path>]
new-canceled = Forborne. Nought was forged.
new-canceled-kept = Forborne. Kept { $name }, proceed with `wineo setup { $name }`.
new-add-target = Add a target by this spell: wineo set { $name } targets.<target>.exe=<path>
new-add-target-setup = Add a target by this spell: wineo setup { $name }
new-art-not-fetched = Art hath not been fetched. Run `wineo art fetch { $name }` that it may be fetched.
# $runner is a runner's name.
new-components-omitted = { $runner } bundleth its own DXVK and vkd3d-proton, so the template's are set aside
new-crossover-omitted = { $runner } may not use the template's DXVK, vkd3d-proton, winetricks, or launch wrappers, so they be set aside
new-proton-prefix = Forging a Proton prefix in { $dir }. The first umu run also fetcheth the Steam Linux Runtime, which taketh a while
new-wine-prefix = Forging a wine prefix in { $dir }, this taketh a few seconds
new-bottle = Forging a CrossOver bottle in { $dir }, this taketh some ten seconds
new-exe-not-found = Forged environment { $name }, but { $exe } was not to be found. Add a target by this spell: wineo setup { $name }
new-exe-missing = { $exe } is nowhere to be found.
new-created = Forged environment { $name }
new-created-target = Forged environment { $name }, bearing target { $name }
new-created-adopted = Forged environment { $name }, using the prefix that already dwelleth at { $path }
new-created-target-adopted = Forged environment { $name }, bearing target { $name }, using the prefix that already dwelleth at { $path }
new-created-native = Forged native environment { $name }
new-created-native-target = Forged native environment { $name }, bearing target { $name }

## The installer. $code is its exit code; $error is core's English.

new-installer-exited-code = The installer made its exeunt with code { $code }.
new-installer-code-unknown = The installer's exit code could not be gathered up
new-installer-cleanup-unresolved = The installer hath finished, but the tidying up is unresolved.
new-installer-canceled = Installer forborne.
new-installer-unconfirmed = could not confirm the installer's processes did cease: { $error }
new-installer-itself-finished = The installer itself hath finished
new-installer-exited-with = The installer made its exeunt with code { $code }
new-installer-stopping = Forbearing the installer, press Ctrl+C once more to slay it
new-installer-killing = Dispatching everything the installer left running

## new --dry-run. $target is a target's name and $arch win32 or win64.

new-dry = Would forge environment { $name }
new-dry-native = Would forge native environment { $name }
new-dry-target = { "  " }target: { $target } -> { $exe }
new-dry-target-unchecked = { "  " }target: { $target } -> { $exe } (looked into once the prefix existeth)
new-dry-desktop = { "  " }desktop entry: { $target }
new-dry-prefix-adopted = { "  " }prefix: { $path } (prefix already dwelling, taken up)
new-dry-prefix-new = { "  " }prefix: { $path } (newly forged)
# $selection is the runner asked for, and $runner the one it resolves to.
new-dry-runner-resolved = { "  " }runner: { $selection } -> { $runner }
new-dry-template = { "  " }template: { $template }, { $arch }
new-dry-arch = { "  " }arch: { $arch }
# $components are builds, like dxvk 2.4.
new-dry-components = { "  " }components: { $components }
new-dry-installer = { "  " }installer: { $path }
new-dry-done = Dry run, nought was forged.

## setup, outside its questions.

setup-needs-terminal = wineo setup doth need a terminal. Without one, employ `wineo programs { $name }` and `wineo set { $name } targets.<target>.exe=<path>`
setup-canceled = Forborne. Unsaved changes were cast away.
setup-kept-clean-up = Kept { $name }. Tidy up first with `wineo stop { $name }`.
setup-kept-stop = Kept { $name }. Cease it first with `wineo stop { $name }`.
setup-kept-continue = Kept { $name }. Proceed with `wineo setup { $name }`.
setup-installer-exited = The installer made its exeunt. Awaiting anything it started to finish
