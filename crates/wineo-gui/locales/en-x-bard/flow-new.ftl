# The New environment flow. $name is an environment's name, $title what
# the library calls it, $path a file or folder, $runner a runner's name,
# $provider a download provider's name, and $error what went wrong, from
# wineo's core, in English.

## Page titles.

new-title = New environment
new-title-windows-installer = New environment - Windows installer
new-title-windows-existing = New environment - Windows install already there
new-title-windows-empty = New environment - Empty Windows
new-title-native-existing = New environment - Native Linux install already there
new-title-native-existing-mac = New environment - Native Mac install already there
new-title-native-empty = New environment - Empty Native Linux
new-title-native-empty-mac = New environment - Empty Native Mac
new-title-downloading = Fetching the prerequisite
new-title-fetching = Gathering artwork
new-title-creating = Forging environment
new-title-target = Elect a target
new-title-finished = Environment forged

## The choice page: a section for each kind, a row for each starting point.

new-kind-windows = Windows
new-kind-native = Native Linux
new-kind-native-mac = Native Mac
new-start-installer = Set an installer on
new-start-installer-detail = Set up a prefix, then run its setup within.
new-start-existing = Install already there
new-start-windows-existing-detail = A program that doth already dwell upon thy disk.
new-start-native-existing-detail = A Linux program that doth already dwell upon thy disk.
new-start-native-existing-detail-mac = A Mac program that doth already dwell upon thy disk.
new-start-empty = Empty
new-start-windows-empty-detail = A prefix to fill hereafter.
new-start-native-empty-detail = Register it, and add a target hereafter.
new-source-empty = Empty registration

## Details.

new-environment = Environment: { $name }
new-environment-none = Environment: (nought yet)
new-edit = Amend
new-open-existing = Unfold thy settings for the environment already there
new-installer-path = Installer path
new-template = Template
new-template-none = Nought
new-template-sets = This template setteth:
new-wine-options = Further wine options
new-wine-options-hide = Further wine options (cloak)
new-runner-override = Runner override
new-use-default = Employ the template's or the global default
new-global-default = Global default: { $runner } ({ $arch })
new-arch-override = Architecture override
new-prefix-override = Prefix folder override
new-prefix-default-path = Employ the customary path
new-prefix-default = Customary: { $path }
new-pick-prefix = Elect prefix folder
new-pick-program = Elect program
new-create = Forge

## What a template sets, one line each. $value is the setting as the
## template writes it, $list several of them, by their own names, and
## $feature a feature's own name, with $on yes or no.

new-sets-runner-override = Runner: { $runner } (thy override)
new-sets-runner = Runner: { $runner }
new-sets-runner-proton = Runner: newest installed Proton, or the global default
new-sets-arch = Architecture: { $arch }
new-sets-graphics = Graphics: { $list } (Proton useth its bundled versions)
new-sets-feature = { $feature }: { $on ->
        [yes] yea
       *[no] nay
    }
new-sets-hooks-before = Hooks: before
new-sets-hooks-after = Hooks: after
new-sets-hooks-both = Hooks: before, after
new-sets-hooks-started = Hooks: started
new-sets-hooks-before-started = Hooks: before, started
new-sets-hooks-started-after = Hooks: started, after
new-sets-hooks-all = Hooks: before, started, after
new-sets-game-id = Game ID: { $value }
new-sets-store = Store: { $value }
new-sets-winetricks = Winetricks: { $list }
new-sets-tags = Tags: { $list }
new-sets-env = Environment variables: { $list }

## The Summary under Details, and the strip beside Create.

new-summary = Summary
new-checking = Looking...
new-notes = Notes
new-group-application = Application
new-group-source = Source
new-group-runtime = Runtime
new-field-environment = Environment
new-field-type = Type
new-field-starting-point = Starting point
new-field-program = Program
new-field-runner = Runner
new-field-runner-missing = { $runner } (not brought hither)
new-field-architecture = Architecture
new-field-prefix = Prefix
new-adopted = This compatible prefix, already there, shall be registered in place.
new-adopted-short = This shall register in place the prefix already there.
new-omitted = This Proton runner bundleth DXVK and vkd3d-proton, so the template's component picks shall be left out.
new-omitted-short = Proton's own DXVK and vkd3d-proton do replace the template's.
new-dropped = { $runner } cannot use the template's { $list }, so they are left out.
new-dropped-short = For { $runner }, left out: { $list }.

## Why Create is off.

new-enter-name = Give a name
new-choose-installer = Thou must choose an installer
new-choose-program = Thou must choose a program
new-choose-executable = Thou must choose an executable or installer
new-native-installer = No native environment can run a Windows installer
new-name-no-letters = Name needeth letters or digits.
new-name-too-long = Name is over-long.
new-name-taken = An environment named { $name } already existeth. Unfold thy settings for it from the library.
new-not-exe-or-msi = Thou must choose an .exe or .msi installer
new-installer-not-found = Installer { $path } was nowhere found
new-prefix-occupied = { $path } is occupied, and is no compatible prefix
new-runner-not-installed = Runner { $runner } is not brought hither
new-component-not-installed = { $provider } is not brought hither
new-no-provider = No download provider for { $component } is to be had

## A missing runner or component, with its downloads. $build is a build's
## own name.

new-runner-unavailable = Runner { $runner } is not to be had. Choose a provider to fetch its newest release:
new-runner-missing = { $runner } is not brought hither.
new-component-missing-latest = The newest { $provider } release is absent. Fetch it ere forging this environment?
new-component-missing-build = { $provider }'s exact build { $build } is absent. Fetch it ere forging this environment?
new-download-ge-proton = Fetch GE-Proton
new-download-cachyos = Fetch Proton-CachyOS
new-download-dxvk = Fetch DXVK
new-download-vkd3d = Fetch vkd3d

## Working. $tag is a release's tag and $verification how it was checked,
## from wineo's core, in English.

new-canceling = Forbearing, and awaiting the tidying...
new-creating = Forging environment...
new-finding-release = Seeking { $provider } release...
new-downloading-release = Fetching { $tag } ({ $verification })
new-adding-target = Now adding the target...
new-cleaning-up = Tidying up the installer...
new-registered = The environment is registered
new-native-registered = The native environment is registered
new-components-omitted = Template components bundled by Proton were left out
new-settings-omitted = Left out such template settings as { $runner } cannot use
new-component-changes =
    { $count ->
        [one] Wrought { $count } component change
       *[other] Wrought { $count } component changes
    }
new-desktop-changes =
    { $count ->
        [one] Wrought { $count } desktop change
       *[other] Wrought { $count } desktop changes
    }
new-target-checked = Customary target looked over
new-running-installer = Now running the installer...

## Choosing a target after an installer.

new-target-explain = Choose the program to run. The installer itself is no target.

## Finished, with notes on how it went.

new-in-library = { $title } is in thy library.
new-not-registered = Forging did not register an environment.
new-clean-up = Tidy up installer
new-launch-on-close = Send it forth when this page shutteth
new-back-to-details = Turn back to details
new-discard-draft = Cast away this fresh environment draft?
new-cleaned-up = Installer tidied up
new-cleanup-unresolved = The installer's tidying is still unresolved
new-missing-runner = The resolved runner is absent
new-installer-not-started = Installer could not begin: { $error }
new-installed = Brought hither with success
new-installer-code = Installer hath reported an error (code { $code })
new-installer-unknown = Installer hath ended, but none can tell its result
new-installer-canceled = Installer forborne. Add a target in thy settings.
new-installer-still-running = Programs the installer started may yet be running: { $error }
new-installer-failed = Installer hath failed: { $error }
new-program-scan-failed = Scan for programs: { $error }
new-exe-not-found = The executable was nowhere found. Add a target in thy settings.
