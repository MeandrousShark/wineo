# new: creating an environment, its installer, and its dry run. $name is
# the environment, $dir and $path folders, and $exe a program's path.

new-needs-name = wineo new needs a tewminal without -n. Use: wineo new -n <name> [-t <template>] [--native] [--exe <path> [-d]] [--install-exe <path>]
new-canceled = Cancewed. Nothing was cweated.
new-canceled-kept = Cancewed. Kept { $name }, onwawd with `wineo setup { $name }`.
new-add-target = Add a tawget with: wineo set { $name } targets.<target>.exe=<path>
new-add-target-setup = Add a tawget with: wineo setup { $name }
new-art-not-fetched = Awt not fetched. Wun `wineo art fetch { $name }` to fetch it owo
# $runner is a runner's name.
new-components-omitted = { $runner } bundwes its own DXVK and vkd3d-proton, so the tempwate's are left out
# $runner is a runner's name.
new-crossover-omitted = { $runner } can't use the tempwate's DXVK, vkd3d-proton, winetricks, or waunch wappers, so they're left out
new-proton-prefix = Cweating a Proton pwefix in { $dir }. The fiwst umu wun awso downwoads the Steam Linux Wuntime, which takes a whiwe ^w^
new-wine-prefix = Cweating a wine pwefix in { $dir }, this takes a few seconds ^w^
new-bottle = Cweating a CrossOver bottwe in { $dir }, this takes about ten seconds
new-exe-not-found = Cweated enviwonment { $name }, but { $exe } was not found. Add a tawget with: wineo setup { $name }
new-exe-missing = Oh noes, { $exe } was not found >w<
new-created = Cweated enviwonment { $name }
new-created-target = Cweated enviwonment { $name } with tawget { $name }
new-created-adopted = Cweated enviwonment { $name } using the existing pwefix at { $path }
new-created-target-adopted = Cweated enviwonment { $name } with tawget { $name }, using the existing pwefix at { $path }
new-created-native = Cweated native enviwonment { $name }
new-created-native-target = Cweated native enviwonment { $name } with tawget { $name }

## The installer. $code is its exit code; $error is core's English.

new-installer-exited-code = The instawwer exited with code { $code }.
new-installer-code-unknown = The instawwer's exit code could not be cowwected
new-installer-cleanup-unresolved = The instawwer finished, but cweanup is unwesowved.
new-installer-canceled = Instawwer cancewed.
new-installer-unconfirmed = couldn't confiwm the instawwer's pwocesses stopped: { $error }
new-installer-itself-finished = The instawwer itsewf finished
new-installer-exited-with = The instawwer exited with code { $code }
new-installer-stopping = Stopping the instawwer, pwess Ctrl+C again to fowce it ^w^
new-installer-killing = Kiwwing evewything the instawwer left wunning

## new --dry-run. $target is a target's name and $arch win32 or win64.

new-dry = Would cweate enviwonment { $name }
new-dry-native = Would cweate native enviwonment { $name }
new-dry-target = { "  " }tawget: { $target } -> { $exe }
new-dry-target-unchecked = { "  " }tawget: { $target } -> { $exe } (peeked once the pwefix exists)
new-dry-desktop = { "  " }desktop entwy: { $target }
new-dry-prefix-adopted = { "  " }pwefix: { $path } (existing pwefix, adopted)
new-dry-prefix-new = { "  " }pwefix: { $path } (new)
# $selection is the runner asked for, and $runner the one it resolves to.
new-dry-runner-resolved = { "  " }wunner: { $selection } -> { $runner }
new-dry-template = { "  " }tempwate: { $template }, { $arch }
new-dry-arch = { "  " }awch: { $arch }
# $components are builds, like dxvk 2.4.
new-dry-components = { "  " }components: { $components }
new-dry-installer = { "  " }instawwer: { $path }
new-dry-done = Dwy wun, nothing was cweated :3

## setup, outside its questions.

setup-needs-terminal = wineo setup needs a tewminal. Without one, use `wineo programs { $name }` and `wineo set { $name } targets.<target>.exe=<path>`
setup-canceled = Cancewed. Unsaved changes were dwopped.
setup-kept-clean-up = Kept { $name }. Cwean up fiwst with `wineo stop { $name }`.
setup-kept-stop = Kept { $name }. Stop it fiwst with `wineo stop { $name }`.
setup-kept-continue = Kept { $name }. Onwawd with `wineo setup { $name }`.
setup-installer-exited = The instawwer exited. Waiting for anything it stawted to finish ^w^
