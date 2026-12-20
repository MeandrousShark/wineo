# The guided wineo new: its questions, cards, and review. $name is the
# environment, $dir a folder, and $error core's English.

wizard-none = none

## What kind of environment.

wizard-kind-question = What kind of environment?
wizard-kind-wine = Windows program (Wine or Proton)
wizard-kind-native = Native Linux program
wizard-kind-crossover = Windows program (CrossOver)
wizard-kind-native-mac = Native Mac program
# What Enter does, after "Press Enter to".
wizard-kind-enter = pick 1

## Templates. $template is a template's name.

wizard-template-question = Start from a template?
wizard-template-none = None, choose each setting
wizard-template-label = Template
# $note is a template's name and core's English for why it can't be used.
wizard-template-broken = Can't use { $note }
# $sets is the list of what the template sets, from the wizard-sets messages.
wizard-template-row-proton = { $name } ({ $sets }; no DXVK or vkd3d-proton, Proton has its own)
wizard-template-row-crossover = { $name } ({ $sets }; without what CrossOver can't use)

## What a template sets, joined with commas. $tool is gamemode, mangohud,
## wayland, or gamescope.

wizard-sets-newest-proton = Proton when installed
# $runner is a runner's name.
wizard-sets-runner = runner { $runner }
wizard-sets-on = { $tool } on
wizard-sets-off = { $tool } off
wizard-sets-before-hook = before hook
wizard-sets-after-hook = after hook
wizard-sets-both-hooks = before and after hooks
wizard-sets-started-hook = started hook
wizard-sets-before-started-hooks = before and started hooks
wizard-sets-started-after-hooks = started and after hooks
wizard-sets-all-hooks = before, started, and after hooks
wizard-sets-gameid = gameid { $gameid }
wizard-sets-store = store { $store }
wizard-sets-env =
    { $count ->
        [one] { $count } environment variable
       *[other] { $count } environment variables
    }
wizard-sets-nothing = sets nothing

## The name and the prefix.

wizard-name-native = Used in commands like `wineo start <name>`.
wizard-name-wine = Used in commands like `wineo start <name>` and as the prefix folder name.
wizard-name-label = Install name
wizard-name-exists = { $name } already exists.
wizard-name-set-up = Set up { $name } instead
wizard-name-another = Pick another name
wizard-location-label = Prefix location
wizard-location-not-empty = Not empty, and not a wine prefix.
# $path is what was typed.
wizard-location-unusable = { $path } can't be used: { $error }
wizard-location-existing = Using the existing prefix there.

## The runner and architecture. $runner is a runner's name, and $arch win32
## or win64.

# $component is DXVK or vkd3d-proton, and $build a build's name.
wizard-download-exact = { $component } build `{ $build }` is not installed. Download that exact version?
wizard-download-latest = No matching { $component } build is installed. Download the latest release?
wizard-runner-unusable = That runner can't be used: { $error }
wizard-settings-title = Settings for { $name }:
wizard-runner-not-usable = { $runner }, not usable
wizard-arch-proton = win64, as every Proton prefix is
wizard-arch-adopted = { $arch }, as the existing prefix is
wizard-settings-accept = Use these
wizard-settings-runner = Change the runner
wizard-settings-arch = Change the arch
wizard-settings-download = Download a runner or graphics tool
wizard-arch-question = Which architecture?
wizard-arch-label = Arch
wizard-proton-win64 = Proton prefixes are always win64.
wizard-holds-wine-prefix = { $dir } holds a wine prefix, which { $runner } can't use.
wizard-holds-proton-prefix = { $dir } holds a Proton prefix, which { $runner } can't use.
wizard-prefix-is = The existing prefix is { $arch }.
wizard-template-unusable = Can't use the { $template } template: { $error }.
# $runner is the system wine's description.
wizard-runner-system = { $runner }, the system wine
wizard-runner-question = Which runner?
wizard-runner-unusable-in = Not usable, in { $dir }:
wizard-runner-label = Runner

## How the environment gets its program.

wizard-how-question = How does { $name } get its program?
wizard-how-installer = Run an installer, a local .exe or .msi
wizard-how-existing = Use a program that is already there, installed or extracted
wizard-how-nothing = Nothing for now
wizard-how-installer-label = Installer
wizard-how-exe-label = Executable
wizard-enter-path = Enter a path
wizard-unix-path-only = Use a Unix path, the prefix doesn't exist yet.
wizard-path-missing = `{ $path }` does not exist

## Art.

wizard-art-question = Fetch art from SteamGridDB?
wizard-art-label = Art
wizard-art-yes = Yes
wizard-art-no = No
wizard-art-search = Search for
wizard-art-enter-term = Enter a search term.

## The review. The field labels are lined up in a column.

wizard-review-title = Ready to create { $name }:
wizard-field-location = location
wizard-field-runner = runner
wizard-field-arch = arch
wizard-field-template = template
wizard-field-program = program
wizard-field-art = art
wizard-field-kind = kind
wizard-review-location-existing = { $dir }, using the prefix already there
wizard-review-location-new = { $dir }, made new
wizard-review-installer = run the installer { $path }
wizard-review-existing = use { $exe }
wizard-review-nothing = none for now
wizard-review-native = native
# $term is the search.
wizard-review-art = fetch from SteamGridDB, searching "{ $term }"
wizard-review-umu = The first umu run downloads the Steam Linux Runtime, which takes a while.
wizard-create-it = Create it?

## Creating it.

wizard-not-created = { $name } wasn't created. Fix that, then run `wineo new` again.
wizard-created = Created { $name }.
wizard-created-adopted = Created { $name }, using the prefix already at { $dir }.
wizard-building-proton = Creating a Proton prefix in { $dir }, which takes a while
wizard-building-wine = Creating a wine prefix in { $dir }, which takes a few seconds
wizard-building-bottle = Creating a CrossOver bottle in { $dir }, which takes about ten seconds
