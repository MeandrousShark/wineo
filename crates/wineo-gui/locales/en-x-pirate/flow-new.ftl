# The New environment flow. $name is an environment's name, $title what
# the library calls it, $path a file or folder, $runner a runner's name,
# $provider a download provider's name, and $error what went wrong, from
# wineo's core, in English.


## Page titles.

new-title = New environment
new-title-windows-installer = New environment - by way o' a Windows installer
new-title-windows-existing = New environment - a Windows install already aboard
new-title-windows-empty = New environment - an empty Windows hold
new-title-native-existing = New environment - a Native Linux install already aboard
new-title-native-existing-mac = New environment - a Native Mac install already aboard
new-title-native-empty = New environment - an empty Native Linux hold
new-title-native-empty-mac = New environment - an empty Native Mac hold
new-title-downloading = Haulin' down what it needs
new-title-fetching = Fetchin' the artwork
new-title-creating = Buildin' the environment
new-title-target = Pick a target
new-title-finished = The environment's built

## The choice page: a section for each kind, a row for each starting point.

new-kind-windows = Windows
new-kind-native = Native Linux
new-kind-native-mac = Native Mac
new-start-installer = Fire up an installer
new-start-installer-detail = Rig a prefix, then run its setup.
new-start-existing = Already aboard
new-start-windows-existing-detail = A program already on yer disk.
new-start-native-existing-detail = A Linux program already on yer disk.
new-start-native-existing-detail-mac = A Mac program already on yer disk.
new-start-empty = Empty hold
new-start-windows-empty-detail = A prefix to fill up later on.
new-start-native-empty-detail = Log it now, add a target later.
new-source-empty = Empty, logged in the books

## Details.

new-environment = Environment be { $name }
new-environment-none = Environment: (nothin' yet)
new-edit = Change it
new-open-existing = Head to that environment's Settin's
new-installer-path = Path to the installer
new-template = Template
new-template-none = Nothin'
new-template-sets = This template be settin':
new-wine-options = More wine riggin'
new-wine-options-hide = More wine riggin' (stow below)
new-runner-override = Runner override
new-use-default = Use the template's or the global default
new-global-default = Global default be { $runner } ({ $arch })
new-arch-override = Architecture override
new-prefix-override = Prefix folder override
new-prefix-default-path = Use the usual path
new-prefix-default = Usual berth: { $path }
new-pick-prefix = Pick the prefix folder
new-pick-program = Pick the program
new-create = Build it

## What a template sets, one line each. $value is the setting as the
## template writes it, $list several of them, by their own names, and
## $feature a feature's own name, with $on yes or no.

new-sets-runner-override = Runner be { $runner } (yer own pick)
new-sets-runner = Runner be { $runner }
new-sets-runner-proton = Runner be the newest Proton aboard, or the global default
new-sets-arch = Architecture be { $arch }
new-sets-graphics = Graphics: { $list } (Proton sails with its own)
new-sets-feature = { $feature }: { $on ->
        [yes] aye
       *[no] nay
    }
new-sets-hooks-before = Hooks run afore
new-sets-hooks-after = Hooks run after
new-sets-hooks-both = Hooks run afore an' after
new-sets-hooks-started = Hooks run once she's afloat
new-sets-hooks-before-started = Hooks run afore an' once she's afloat
new-sets-hooks-started-after = Hooks run once she's afloat an' after
new-sets-hooks-all = Hooks run afore, once she's afloat, an' after
new-sets-game-id = Game ID be { $value }
new-sets-store = Store be { $value }
new-sets-winetricks = Winetricks aboard: { $list }
new-sets-tags = Tags nailed on: { $list }
new-sets-env = Environment variables set: { $list }

## The Summary under Details, and the strip beside Create.

new-summary = Summary
new-checking = Havin' a look...
new-notes = Notes
new-group-application = Application
new-group-source = Source
new-group-runtime = Runtime
new-field-environment = Environment
new-field-type = Type
new-field-starting-point = Where ye start
new-field-program = Program
new-field-runner = Runner
new-field-runner-missing = { $runner } (not aboard)
new-field-architecture = Architecture
new-field-prefix = Prefix
new-adopted = This fittin' prefix already here will be logged right where it lies.
new-adopted-short = This logs the prefix already here where it lies.
new-omitted = This Proton runner carries its own DXVK an' vkd3d-proton, so the template's component picks be left ashore.
new-omitted-short = Proton's own DXVK an' vkd3d-proton stand in fer the template's.
new-dropped = { $runner } can't use the template's { $list }, so they be left ashore.
new-dropped-short = Left ashore fer { $runner }: { $list }.

## Why Create is off.

new-enter-name = Give it a name
new-choose-installer = Pick an installer
new-choose-program = Pick a program
new-choose-executable = Pick an executable or installer
new-native-installer = A Native environment can't be runnin' a Windows installer
new-name-no-letters = The name be needin' letters or digits.
new-name-too-long = That name be too long.
new-name-taken = There be an environment named { $name } already. Open its Settin's from the library.
new-not-exe-or-msi = Pick an .exe or .msi installer
new-installer-not-found = Couldn't find the installer { $path }
new-prefix-occupied = { $path } be taken an' ain't a fittin' prefix
new-runner-not-installed = Runner { $runner } ain't aboard
new-component-not-installed = { $provider } ain't aboard
new-no-provider = There be no download provider fer { $component }

## A missing runner or component, with its downloads. $build is a build's
## own name.

new-runner-unavailable = Runner { $runner } ain't to be found. Pick a provider to haul down its latest release:
new-runner-missing = { $runner } ain't aboard.
new-component-missing-latest = { $provider }'s latest release ain't aboard. Haul it down afore buildin' this environment?
new-component-missing-build = { $provider } build { $build } ain't aboard. Haul it down afore buildin' this environment?
new-download-ge-proton = Haul down GE-Proton
new-download-cachyos = Haul down Proton-CachyOS
new-download-dxvk = Haul down DXVK
new-download-vkd3d = Haul down vkd3d

## Working. $tag is a release's tag and $verification how it was checked,
## from wineo's core, in English.

new-canceling = Turnin' back an' waitin' fer the swabbin'...
new-creating = Buildin' the environment...
new-finding-release = Lookin' fer a { $provider } release...
new-downloading-release = Haulin' down { $tag } ({ $verification })
new-adding-target = Lashin' on the target...
new-cleaning-up = Swabbin' up after the installer...
new-registered = Environment logged in the books
new-native-registered = Native environment logged in the books
new-components-omitted = Template components Proton carries were left ashore
new-settings-omitted = Left ashore the template riggin' { $runner } can't use
new-component-changes =
    { $count ->
        [one] Made { $count } component change
       *[other] Made { $count } component changes
    }
new-desktop-changes =
    { $count ->
        [one] Made { $count } desktop change
       *[other] Made { $count } desktop changes
    }
new-target-checked = Default target looked over
new-running-installer = Gettin' the installer goin'...

## Choosing a target after an installer.

new-target-explain = Pick the program to run. The installer itself ain't a target.

## Finished, with notes on how it went.

new-in-library = { $title } be in yer library.
new-not-registered = The buildin' didn't log an environment.
new-clean-up = Swab up after the installer
new-launch-on-close = Launch it once this page shuts
new-back-to-details = Back out to the details
new-discard-draft = Toss this new environment draft?
new-cleaned-up = Swabbed up after the installer
new-cleanup-unresolved = The installer's swabbin' still ain't settled
new-missing-runner = No runner was found fer it
new-installer-not-started = The installer couldn't set sail: { $error }
new-installed = Installed, smooth sailin'
new-installer-code = The installer hit rough waters (code { $code })
new-installer-unknown = The installer finished, but who knows how it fared
new-installer-canceled = Installer called off. Add a target in Settin's.
new-installer-still-running = Programs the installer fired up may still be chuggin' along: { $error }
new-installer-failed = The installer ran aground: { $error }
new-program-scan-failed = Scannin' fer programs ran aground: { $error }
new-exe-not-found = Couldn't find the executable. Add a target in Settin's.
