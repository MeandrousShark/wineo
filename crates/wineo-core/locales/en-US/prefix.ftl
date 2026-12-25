# Making and changing an environment's prefix, the folder Wine keeps its
# Windows in. $path is a whole path, and $name an environment's name.

## Kinds of prefix, inside core-error-prefix-layout. The last two follow "holds
## a Proton prefix, but runner X needs a".

core-prefix-layout-wine = Wine prefix
core-prefix-layout-proton = Proton prefix
core-prefix-layout-bottle = CrossOver bottle
core-prefix-layout-either = Wine or Proton prefix
core-prefix-layout-wine-one = Wine one
core-prefix-layout-proton-one = Proton one

## Building one. "wineboot" and "wine reg add" are programs.

# $program is cxbottle or wineboot.
core-prefix-run = failed to run { $program }
core-prefix-stop = failed to stop the prefix process group
# $error is why stopping them failed.
core-prefix-unconfirmed-after = the prefix processes could not be confirmed stopped after: { $error }
core-prefix-wait = failed to wait for wineboot
core-prefix-canceled-unknown = the canceled prefix process group could not be inspected
core-prefix-reg-add = failed to run wine reg add

## DXVK's and vkd3d's files in it.

core-prefix-dll-move = failed to move { $path } aside
core-prefix-dll-copy = failed to copy { $path } into the prefix

## A new environment.

core-prefix-new-template-twice = a template and template name cannot both be supplied
core-prefix-new-runner-changed = runner changed since review; review the creation choices again
core-prefix-new-prefix-changed = prefix changed since review; review the creation choices again
core-prefix-new-config-changed = { $name }'s config changed while its target was being added
