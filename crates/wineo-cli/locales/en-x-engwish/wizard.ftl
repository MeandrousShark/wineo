# The guided wineo new: its questions, cards, and review. $name is the
# environment, $dir a folder, and $error core's English.

wizard-none = none

## What kind of environment.

wizard-kind-question = What kind of enviwonment?
wizard-kind-wine = Windows pwogwam (Wine or Proton)
wizard-kind-native = Native Linux pwogwam
wizard-kind-crossover = Windows pwogwam (CrossOver)
wizard-kind-native-mac = Native Mac pwogwam
# What Enter does, after "Press Enter to".
wizard-kind-enter = pick 1

## Templates. $template is a template's name.

wizard-template-question = Stawt fwom a tempwate?
wizard-template-none = None, choose each setting
wizard-template-label = Tempwate
# $note is a template's name and core's English for why it can't be used.
wizard-template-broken = Can't use { $note }
# $sets is the list of what the template sets, from the wizard-sets messages.
wizard-template-row-proton = { $name } ({ $sets }; no DXVK or vkd3d-proton, Proton has its own)
wizard-template-row-crossover = { $name } ({ $sets }; without what CrossOver can't use)

## What a template sets, joined with commas. $tool is gamemode, mangohud,
## wayland, or gamescope.

wizard-sets-newest-proton = Proton when instawwed
# $runner is a runner's name.
wizard-sets-runner = wunner { $runner }
wizard-sets-on = { $tool } on
wizard-sets-off = { $tool } off
wizard-sets-before-hook = befowe hook
wizard-sets-after-hook = after hook
wizard-sets-both-hooks = befowe and after hooks
wizard-sets-started-hook = stawted hook
wizard-sets-before-started-hooks = befowe and stawted hooks
wizard-sets-started-after-hooks = stawted and after hooks
wizard-sets-all-hooks = befowe, stawted, and after hooks
wizard-sets-gameid = gameid { $gameid }
wizard-sets-store = stowe { $store }
wizard-sets-env =
    { $count ->
        [one] { $count } enviwonment vawiabwe
       *[other] { $count } enviwonment vawiabwes
    }
wizard-sets-nothing = sets nothing

## The name and the prefix.

wizard-name-native = Used in commands wike `wineo start <name>`.
wizard-name-wine = Used in commands wike `wineo start <name>` and as the pwefix fowder name.
wizard-name-label = Instaww name
wizard-name-exists = { $name } awweady exists >.<
wizard-name-set-up = Set up { $name } instead
wizard-name-another = Pick another name
wizard-location-label = Pwefix wocation
wizard-location-not-empty = Not empty, and not a wine pwefix >.<
# $path is what was typed.
wizard-location-unusable = { $path } can't be used: { $error }
wizard-location-existing = Using the existing pwefix there.

## The runner and architecture. $runner is a runner's name, and $arch win32
## or win64.

# $component is DXVK or vkd3d-proton, and $build a build's name.
wizard-download-exact = { $component } buiwd `{ $build }` is not instawwed. Downwoad that exact vewsion?
wizard-download-latest = No matching { $component } buiwd is instawwed. Downwoad the watest wewease?
wizard-runner-unusable = That wunner can't be used: { $error }
wizard-settings-title = Settings for { $name }:
wizard-runner-not-usable = { $runner }, not usabwe
wizard-arch-proton = win64, as evewy Proton pwefix is
wizard-arch-adopted = { $arch }, as the existing pwefix is
wizard-settings-accept = Use these
wizard-settings-runner = Change the wunner
wizard-settings-arch = Change the awch
wizard-settings-download = Downwoad a wunner or gwaphics tool
wizard-arch-question = Which awchitectuwe?
wizard-arch-label = Awch
wizard-proton-win64 = Proton pwefixes are awways win64 owo
wizard-holds-wine-prefix = { $dir } howds a wine pwefix, which { $runner } can't use.
wizard-holds-proton-prefix = { $dir } howds a Proton pwefix, which { $runner } can't use.
wizard-prefix-is = The existing pwefix is { $arch }.
wizard-template-unusable = Can't use the { $template } tempwate: { $error }.
# $runner is the system wine's description.
wizard-runner-system = { $runner }, the system wine
wizard-runner-question = Which wunner?
wizard-runner-unusable-in = Not usabwe, in { $dir }:
wizard-runner-label = Wunner

## How the environment gets its program.

wizard-how-question = How does { $name } get its pwogwam?
wizard-how-installer = Wun an instawwer, a wocal .exe or .msi
wizard-how-existing = Use a pwogwam that is awweady there, instawwed or extwacted
wizard-how-nothing = Nothing for now
wizard-how-installer-label = Instawwer
wizard-how-exe-label = Executabwe
wizard-enter-path = Enter a path
wizard-unix-path-only = Use a Unix path, the pwefix doesn't exist yet.
wizard-path-missing = `{ $path }` does not exist ;w;

## Art.

wizard-art-question = Fetch awt fwom SteamGridDB?
wizard-art-label = Awt
wizard-art-yes = Yes
wizard-art-no = No
wizard-art-search = Seawch for
wizard-art-enter-term = Pwease enter a seawch tewm.

## The review. The field labels are lined up in a column.

wizard-review-title = Weady to cweate { $name }:
wizard-field-location = wocation
wizard-field-runner = wunner
wizard-field-arch = awch
wizard-field-template = tempwate
wizard-field-program = pwogwam
wizard-field-art = awt
wizard-field-kind = kind
wizard-review-location-existing = { $dir }, using the pwefix awweady there
wizard-review-location-new = { $dir }, made new
wizard-review-installer = wun the instawwer { $path }
wizard-review-existing = use { $exe }
wizard-review-nothing = none for now
wizard-review-native = native
# $term is the search.
wizard-review-art = fetch fwom SteamGridDB, seawching "{ $term }"
wizard-review-umu = The fiwst umu wun downwoads the Steam Linux Runtime, which takes a whiwe owo
wizard-create-it = Cweate it?

## Creating it.

wizard-not-created = Oh noes, { $name } wasn't cweated. Fix that, then wun `wineo new` again.
wizard-created = Yay, cweated { $name }.
wizard-created-adopted = Cweated { $name }, using the pwefix awweady at { $dir } :3
wizard-building-proton = Cweating a Proton pwefix in { $dir }, which takes a whiwe
wizard-building-wine = Cweating a wine pwefix in { $dir }, which takes a few seconds :3
wizard-building-bottle = Cweating a CrossOver bottwe in { $dir }, which takes about ten seconds
