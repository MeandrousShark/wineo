# The guided wineo new: its questions, cards, and review. $name is the
# environment, $dir a folder, and $error core's English.

wizard-none = nought

## What kind of environment.

wizard-kind-question = What manner of environment?
wizard-kind-wine = Windows program, borne by Wine or Proton
wizard-kind-native = Linux-born program
wizard-kind-crossover = Windows program, borne by CrossOver
wizard-kind-native-mac = Mac-born program
# What Enter does, after "Press Enter to".
wizard-kind-enter = choose 1

## Templates. $template is a template's name.

wizard-template-question = Begin from a pattern?
wizard-template-none = Nought, choose each setting
wizard-template-label = Pattern
# $note is a template's name and core's English for why it can't be used.
wizard-template-broken = Cannot use { $note }
# $sets is the list of what the template sets, from the wizard-sets messages.
wizard-template-row-proton = { $name } ({ $sets }; without DXVK or vkd3d-proton, Proton hath its own)
wizard-template-row-crossover = { $name } ({ $sets }; without what CrossOver cannot use)

## What a template sets, joined with commas. $tool is gamemode, mangohud,
## wayland, or gamescope.

wizard-sets-newest-proton = Proton when brought hither
# $runner is a runner's name.
wizard-sets-runner = runner called { $runner }
wizard-sets-on = { $tool } yea
wizard-sets-off = { $tool } nay
wizard-sets-before-hook = ere hook
wizard-sets-after-hook = ensuing hook
wizard-sets-both-hooks = ere and ensuing hooks
wizard-sets-started-hook = begun hook
wizard-sets-before-started-hooks = ere and begun hooks
wizard-sets-started-after-hooks = begun and ensuing hooks
wizard-sets-all-hooks = ere, begun, and ensuing hooks
wizard-sets-gameid = gameid called { $gameid }
wizard-sets-store = store called { $store }
wizard-sets-env =
    { $count ->
        [one] { $count } variable of the environment
       *[other] { $count } variables of the environment
    }
wizard-sets-nothing = sets nought

## The name and the prefix.

wizard-name-native = Used in such commands as `wineo start <name>`.
wizard-name-wine = Used in such commands as `wineo start <name>` and as the prefix folder name.
wizard-name-label = Name of the install
wizard-name-exists = { $name } already existeth.
wizard-name-set-up = Make ready { $name } instead
wizard-name-another = Elect another name
wizard-location-label = Prefix whereabouts
wizard-location-not-empty = Not void, and not a wine prefix.
# $path is what was typed.
wizard-location-unusable = { $path } cannot be used: { $error }
wizard-location-existing = Employing the prefix already there.

## The runner and architecture. $runner is a runner's name, and $arch win32
## or win64.

# $component is DXVK or vkd3d-proton, and $build a build's name.
wizard-download-exact = { $component } build `{ $build }` is not brought hither. Fetch that exact version?
wizard-download-latest = No matching { $component } build is brought hither. Fetch the latest release?
wizard-runner-unusable = That runner cannot be used: { $error }
wizard-settings-title = Thy settings of { $name }:
wizard-runner-not-usable = { $runner }, not fit
wizard-arch-proton = win64, as every Proton prefix must be
wizard-arch-adopted = { $arch }, as the prefix already there is
wizard-settings-accept = Take these
wizard-settings-runner = Exchange the runner
wizard-settings-arch = Exchange the arch
wizard-settings-download = Fetch a runner or graphics tool
wizard-arch-question = Which architecture shalt thou have?
wizard-arch-label = Architecture
wizard-proton-win64 = Proton prefixes are ever win64.
wizard-holds-wine-prefix = { $dir } holdeth a wine prefix, which { $runner } cannot use.
wizard-holds-proton-prefix = { $dir } holdeth a Proton prefix, which { $runner } cannot use.
wizard-prefix-is = The prefix already there is { $arch }.
wizard-template-unusable = Cannot use the { $template } pattern: { $error }.
# $runner is the system wine's description.
wizard-runner-system = { $runner }, the wine of this machine
wizard-runner-question = Which runner shalt thou have?
wizard-runner-unusable-in = Not fit, in { $dir }:
wizard-runner-label = Steed

## How the environment gets its program.

wizard-how-question = How doth { $name } come by its program?
wizard-how-installer = Run an installer, a .exe or .msi kept hereabouts
wizard-how-existing = Use a program that already dwelleth there, brought hither or drawn out
wizard-how-nothing = Nought for now
wizard-how-installer-label = Setup
wizard-how-exe-label = Program
wizard-enter-path = Give a path
wizard-unix-path-only = Use a Unix path, the prefix doth not exist yet.
wizard-path-missing = `{ $path }` doth not exist

## Art.

wizard-art-question = Fetch some art from SteamGridDB?
wizard-art-label = Artwork
wizard-art-yes = yea
wizard-art-no = nay
wizard-art-search = Seek for
wizard-art-enter-term = Give a term to seek.

## The review. The field labels are lined up in a column.

wizard-review-title = Ready to forge { $name }:
wizard-field-location = location
wizard-field-runner = runner
wizard-field-arch = arch
wizard-field-template = template
wizard-field-program = program
wizard-field-art = art
wizard-field-kind = kind
wizard-review-location-existing = { $dir }, employing the prefix already there
wizard-review-location-new = { $dir }, made anew
wizard-review-installer = Set the installer { $path } on
wizard-review-existing = employ { $exe }
wizard-review-nothing = nought for now
wizard-review-native = homebred
# $term is the search.
wizard-review-art = fetch from SteamGridDB, seeking "{ $term }"
wizard-review-umu = The first umu run fetcheth the Steam Linux Runtime, which taketh a while.
wizard-create-it = Forge it?

## Creating it.

wizard-not-created = { $name } was not forged. Mend that, then run `wineo new` again.
wizard-created = Forged { $name }.
wizard-created-adopted = Forged { $name }, employing the prefix already at { $dir }.
wizard-building-proton = Forging a Proton prefix in { $dir }, which taketh a while
wizard-building-wine = Forging a wine prefix in { $dir }, which taketh a few seconds
wizard-building-bottle = Forging a CrossOver bottle in { $dir }, which taketh about ten seconds
