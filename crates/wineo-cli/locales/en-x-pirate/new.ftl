# new: creating an environment, its installer, and its dry run. $name is
# the environment, $dir and $path folders, and $exe a program's path.

new-needs-name = wineo new needs a terminal at the helm without -n. Use: wineo new -n <name> [-t <template>] [--native] [--exe <path> [-d]] [--install-exe <path>]
new-canceled = Belayed. Nothin' was built.
new-canceled-kept = Belayed. Kept { $name }, carry on with `wineo setup { $name }`.
new-add-target = Add a target thus: wineo set { $name } targets.<target>.exe=<path>
new-add-target-setup = Add a target thus: wineo setup { $name }
new-art-not-fetched = Art weren't fetched. Run `wineo art fetch { $name }` to fetch it aboard.
# $runner is a runner's name.
new-components-omitted = { $runner } carries its own DXVK and vkd3d-proton, so the template's be left ashore
new-crossover-omitted = { $runner } can't sail with the template's DXVK, vkd3d-proton, winetricks, or launch wrappers, so they be left ashore
new-proton-prefix = Buildin' a Proton prefix in { $dir }. The first umu run also hauls down the Steam Linux Runtime, which takes a good while
new-wine-prefix = Buildin' a wine prefix in { $dir }, this takes a few seconds
new-bottle = Buildin' a CrossOver bottle in { $dir }, this takes about ten seconds
new-exe-not-found = Built environment { $name }, but { $exe } was nowhere to be found. Add a target thus: wineo setup { $name }
new-exe-missing = { $exe } be nowhere to be found.
new-created = Built environment { $name }
new-created-target = Built environment { $name } with target { $name }
new-created-adopted = Built environment { $name } usin' the prefix already at { $path }
new-created-target-adopted = Built environment { $name } with target { $name }, usin' the prefix already at { $path }
new-created-native = Built native environment { $name }
new-created-native-target = Built native environment { $name } with target { $name }

## The installer. $code is its exit code; $error is core's English.

new-installer-exited-code = The installer came ashore with code { $code }.
new-installer-code-unknown = Couldn't collect the installer's exit code
new-installer-cleanup-unresolved = The installer be done, but the swabbin' up ain't settled.
new-installer-canceled = Installer belayed.
new-installer-unconfirmed = couldn't be sure the installer's processes dropped anchor: { $error }
new-installer-itself-finished = The installer itself be done
new-installer-exited-with = The installer came ashore with code { $code }
new-installer-stopping = Belayin' the installer, press Ctrl+C again to force it
new-installer-killing = Finishin' off everythin' the installer left runnin'

## new --dry-run. $target is a target's name and $arch win32 or win64.

new-dry = Would build environment { $name }
new-dry-native = Would build native environment { $name }
new-dry-target = { "  " }target: { $target } -> { $exe }
new-dry-target-unchecked = { "  " }target: { $target } -> { $exe } (checked once the prefix be built)
new-dry-desktop = { "  " }desktop entry: { $target }
new-dry-prefix-adopted = { "  " }prefix: { $path } (one already there, taken aboard)
new-dry-prefix-new = { "  " }prefix: { $path } (fresh built)
# $selection is the runner asked for, and $runner the one it resolves to.
new-dry-runner-resolved = { "  " }runner: { $selection } -> { $runner }
new-dry-template = { "  " }template: { $template }, { $arch }
new-dry-arch = { "  " }arch: { $arch }
# $components are builds, like dxvk 2.4.
new-dry-components = { "  " }components: { $components }
new-dry-installer = { "  " }installer: { $path }
new-dry-done = Dry run, nothin' was built.

## setup, outside its questions.

setup-needs-terminal = wineo setup needs a terminal at the helm. Without one, use `wineo programs { $name }` and `wineo set { $name } targets.<target>.exe=<path>`
setup-canceled = Belayed. Changes not yet saved went overboard.
setup-kept-clean-up = Kept { $name }. Swab up first with `wineo stop { $name }`.
setup-kept-stop = Kept { $name }. Drop anchor first with `wineo stop { $name }`.
setup-kept-continue = Kept { $name }. Carry on with `wineo setup { $name }`.
setup-installer-exited = The installer came ashore. Waitin' on anythin' it started to finish
