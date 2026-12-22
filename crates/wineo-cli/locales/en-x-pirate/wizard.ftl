# The guided wineo new: its questions, cards, and review. $name is the
# environment, $dir a folder, and $error core's English.

wizard-none = nary a one

## What kind of environment.

wizard-kind-question = What manner o' environment?
wizard-kind-wine = Windows program, through Wine or Proton
wizard-kind-native = Native Linux program, no Wine needed
wizard-kind-crossover = Windows program, through CrossOver
wizard-kind-native-mac = Native Mac program, no CrossOver needed
# What Enter does, after "Press Enter to".
wizard-kind-enter = take 1

## Templates. $template is a template's name.

wizard-template-question = Start from a template, or not?
wizard-template-none = None, I'll pick each settin' meself
wizard-template-label = Which template
# $note is a template's name and core's English for why it can't be used.
wizard-template-broken = Can't make use o' { $note }
# $sets is the list of what the template sets, from the wizard-sets messages.
wizard-template-row-proton = { $name } ({ $sets }; no DXVK or vkd3d-proton, Proton brings its own)
wizard-template-row-crossover = { $name } ({ $sets }; without what CrossOver can't carry)

## What a template sets, joined with commas. $tool is gamemode, mangohud,
## wayland, or gamescope.

wizard-sets-newest-proton = Proton once it's aboard
# $runner is a runner's name.
wizard-sets-runner = runner be { $runner }
wizard-sets-on = { $tool } aye
wizard-sets-off = { $tool } nay
wizard-sets-before-hook = a hook afore the game starts
wizard-sets-after-hook = a hook after the game stops
wizard-sets-both-hooks = hooks afore an' after the game
wizard-sets-started-hook = a hook once the game's afloat
wizard-sets-before-started-hooks = hooks afore an' while the game's afloat
wizard-sets-started-after-hooks = hooks while the game's afloat an' after
wizard-sets-all-hooks = hooks afore, while the game's afloat, an' after
wizard-sets-gameid = gameid be { $gameid }
wizard-sets-store = store be { $store }
wizard-sets-env =
    { $count ->
        [one] { $count } environment variable aboard
       *[other] { $count } environment variables aboard
    }
wizard-sets-nothing = sets nothin' at all

## The name and the prefix.

wizard-name-native = Ye'll use it in commands like `wineo start <name>`.
wizard-name-wine = Ye'll use it in commands like `wineo start <name>`, and it names the prefix folder.
wizard-name-label = Name it
wizard-name-exists = { $name } be here already.
wizard-name-set-up = Set up { $name } in its stead
wizard-name-another = Pick some other name
wizard-location-label = Where the prefix goes
wizard-location-not-empty = Not empty, and no wine prefix neither.
# $path is what was typed.
wizard-location-unusable = { $path } won't serve: { $error }
wizard-location-existing = Usin' the prefix already there.

## The runner and architecture. $runner is a runner's name, and $arch win32
## or win64.

# $component is DXVK or vkd3d-proton, and $build a build's name.
wizard-download-exact = { $component } build `{ $build }` ain't aboard. Haul down that very version?
wizard-download-latest = No { $component } build that fits be aboard. Haul down the latest release?
wizard-runner-unusable = That runner won't serve: { $error }
wizard-settings-title = Settin's for { $name }:
wizard-runner-not-usable = { $runner }, which won't serve
wizard-arch-proton = win64, as every Proton prefix be
wizard-arch-adopted = { $arch }, as the prefix already there be
wizard-settings-accept = Sail with these
wizard-settings-runner = Swap the runner
wizard-settings-arch = Swap the arch
wizard-settings-download = Haul down a runner or graphics tool
wizard-arch-question = Which architecture, then?
wizard-arch-label = Which arch
wizard-proton-win64 = Proton prefixes be win64, always.
wizard-holds-wine-prefix = { $dir } holds a wine prefix, which { $runner } can't make use of.
wizard-holds-proton-prefix = { $dir } holds a Proton prefix, which { $runner } can't make use of.
wizard-prefix-is = The prefix already there be { $arch }.
wizard-template-unusable = Can't make use o' the { $template } template: { $error }.
# $runner is the system wine's description.
wizard-runner-system = { $runner }, the system's own wine
wizard-runner-question = Which runner, then?
wizard-runner-unusable-in = Won't serve, in { $dir }:
wizard-runner-label = Which runner

## How the environment gets its program.

wizard-how-question = How does { $name } come by its program?
wizard-how-installer = Run an installer, some local .exe or .msi
wizard-how-existing = Use a program already there, installed or unpacked
wizard-how-nothing = Naught fer now
wizard-how-installer-label = Yer installer
wizard-how-exe-label = Yer executable
wizard-enter-path = Give a path
wizard-unix-path-only = Give a Unix path, the prefix ain't built yet.
wizard-path-missing = `{ $path }` be nowhere to be found

## Art.

wizard-art-question = Fetch some art from SteamGridDB?
wizard-art-label = Fetch art
wizard-art-yes = Aye
wizard-art-no = Nay
wizard-art-search = Hunt fer
wizard-art-enter-term = Give somethin' to search for.

## The review. The field labels are lined up in a column.

wizard-review-title = Ready to build { $name }:
wizard-field-location = location
wizard-field-runner = runner
wizard-field-arch = arch
wizard-field-template = template
wizard-field-program = program
wizard-field-art = art
wizard-field-kind = kind
wizard-review-location-existing = { $dir }, makin' use o' the prefix already there
wizard-review-location-new = { $dir }, built fresh
wizard-review-installer = run yer installer { $path }
wizard-review-existing = make use o' { $exe }
wizard-review-nothing = nary a one for now
wizard-review-native = native Linux
# $term is the search.
wizard-review-art = fetch from SteamGridDB, huntin' fer "{ $term }"
wizard-review-umu = The first umu run hauls down the Steam Linux Runtime, which takes a good while.
wizard-create-it = Build it?

## Creating it.

wizard-not-created = { $name } weren't built. Mend that, then run `wineo new` again.
wizard-created = Built { $name }.
wizard-created-adopted = Built { $name }, usin' the prefix already at { $dir }.
wizard-building-proton = Buildin' a Proton prefix in { $dir }, which takes a good while
wizard-building-wine = Buildin' a wine prefix in { $dir }, which takes a few seconds
wizard-building-bottle = Buildin' a CrossOver bottle in { $dir }, which takes about ten seconds
