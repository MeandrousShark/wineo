# The New environment flow. $name is an environment's name, $title what
# the library calls it, $path a file or folder, $runner a runner's name,
# $provider a download provider's name, and $error what went wrong, from
# wineo's core, in English.

## Page titles.

new-title = New environment
new-title-windows-installer = New environment - by way of a Windows installer
new-title-windows-existing = New environment - Windows install already standing
new-title-windows-empty = New environment - a void Windows
new-title-native-existing = New environment - Native Linux install already standing
new-title-native-empty = New environment - a void Native Linux
new-title-downloading = Fetching the prerequisite
new-title-fetching = Procuring artwork
new-title-creating = Forging environment
new-title-target = Choose thou a target
new-title-finished = Environment forged

## The choice page: a section for each kind, a row for each starting point.

new-kind-windows = Windows
new-kind-native = Native Linux
new-start-installer = Set an installer on
new-start-installer-detail = Set up a prefix, then set on its setup.
new-start-existing = A standing install
new-start-windows-existing-detail = A program that doth already dwell upon thy disk.
new-start-native-existing-detail = A Linux program that doth already dwell upon thy disk.
new-start-empty = Void
new-start-windows-empty-detail = A prefix to fill ere long.
new-start-native-empty-detail = Enroll it, and add a target ere long.
new-source-empty = Void enrollment

## Details.

new-environment = Environment called { $name }
new-environment-none = Environment: (nought yet)
new-edit = Amend
new-open-existing = Unfold thy settings for an existing environment
new-installer-path = Path of the installer
new-template = Template
new-template-none = Nought
new-template-sets = This template setteth:
new-wine-options = Further wine options
new-wine-options-hide = Further wine options (cloak)
new-runner-override = Runner override
new-use-default = Use template or global customary
new-global-default = Global customary: { $runner } ({ $arch })
new-arch-override = Architecture override
new-prefix-override = Prefix folder override
new-prefix-default-path = Use customary path
new-prefix-default = Customary: { $path }
new-pick-prefix = Elect the prefix folder
new-pick-program = Elect program
new-create = Forge

## What a template sets, one line each. $value is the setting as the
## template writes it, $list several of them, by their own names, and
## $feature a feature's own name, with $on yes or no.

new-sets-runner-override = Runner of { $runner } (thy overruling)
new-sets-runner = Runner of { $runner }
new-sets-runner-proton = Runner of newest installed Proton, or the global customary
new-sets-arch = Architecture of { $arch }
new-sets-graphics = Graphics: { $list } (Proton useth its bundled versions)
new-sets-feature = { $feature }: { $on ->
        [yes] yea
       *[no] nay
    }
new-sets-hooks-before = Hooks: ere
new-sets-hooks-after = Hooks: thereafter
new-sets-hooks-both = Hooks: ere, thereafter
new-sets-hooks-started = Hooks: begun
new-sets-hooks-before-started = Hooks: ere, begun
new-sets-hooks-started-after = Hooks: begun, thereafter
new-sets-hooks-all = Hooks: ere, begun, thereafter
new-sets-game-id = Game ID of { $value }
new-sets-store = Store of { $value }
new-sets-winetricks = Winetricks of { $list }
new-sets-tags = Tags of { $list }
new-sets-env = Variables of the environment: { $list }

## The Summary under Details, and the strip beside Create.

new-summary = Summary
new-checking = Looking...
new-notes = Notes
new-group-application = Application
new-group-source = Source
new-group-runtime = Runtime
new-field-environment = Environment
new-field-type = Type
new-field-starting-point = Point of departure
new-field-program = Program
new-field-runner = Runner
new-field-runner-missing = { $runner } (not brought hither)
new-field-architecture = Architecture
new-field-prefix = Prefix
new-adopted = This compatible standing prefix shall be enrolled in place.
new-adopted-short = This shall enroll the standing prefix in place.
new-omitted = This Proton runner bundleth DXVK and vkd3d-proton, so the template's component picks shall be left out.
new-omitted-short = Proton's own DXVK and vkd3d-proton do replace the template's.
new-dropped = { $runner } may not use the template's { $list }, so they are left out.
new-dropped-short = Set aside for { $runner }: { $list }.

## Why Create is off.

new-enter-name = Set down a name
new-choose-installer = Choose thou an installer
new-choose-program = Choose thou a program
new-choose-executable = Choose thou an executable or installer
new-native-installer = Native environments may not run a Windows installer
new-name-no-letters = Name needeth letters or digits.
new-name-too-long = Name standeth too long.
new-name-taken = An environment named { $name } already existeth. Unfold thy settings for it from the library.
new-not-exe-or-msi = Choose thou an .exe or .msi installer
new-installer-not-found = Installer { $path } hath not been found
new-prefix-occupied = { $path } standeth occupied and is not a compatible prefix
new-runner-not-installed = Runner { $runner } is not brought hither
new-component-not-installed = { $provider } is not brought hither
new-no-provider = No fetching provider for { $component }

## A missing runner or component, with its downloads. $build is a build's
## own name.

new-runner-unavailable = Runner { $runner } standeth beyond reach. Choose thou a provider to fetch its latest release:
new-runner-missing = { $runner } is not brought hither.
new-component-missing-latest = Lacking { $provider } latest release. Fetch it ere forging this environment?
new-component-missing-build = Lacking { $provider } exact build { $build }. Fetch it ere forging this environment?
new-download-ge-proton = Fetch GE-Proton
new-download-cachyos = Fetch Proton-CachyOS
new-download-dxvk = Fetch DXVK
new-download-vkd3d = Fetch vkd3d

## Working. $tag is a release's tag and $verification how it was checked,
## from wineo's core, in English.

new-canceling = Forbearing and awaiting cleanup...
new-creating = Forging environment...
new-finding-release = Seeking { $provider } release...
new-downloading-release = Fetching { $tag } ({ $verification })
new-adding-target = Adding unto the target...
new-cleaning-up = Tidying up the installer...
new-registered = Environment enrolled
new-native-registered = Native environment enrolled
new-components-omitted = Template components bundled by Proton were left out
new-settings-omitted = Set aside template settings { $runner } may not use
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
new-target-checked = Customary target checked
new-running-installer = Installer runneth...

## Choosing a target after an installer.

new-target-explain = Choose thou the program to run. The installer itself is not a target.

## Finished, with notes on how it went.

new-in-library = { $title } is in thy library.
new-not-registered = Forging did not enroll an environment.
new-clean-up = Tidy up installer
new-launch-on-close = Send it forth when this page shuts
new-back-to-details = Turn back to details
new-discard-draft = Cast away this fresh environment draft?
new-cleaned-up = Installer tidied up
new-cleanup-unresolved = Installer tidying is still unresolved
new-missing-runner = Lacking the resolved runner
new-installer-not-started = Installer hath not begun: { $error }
new-installed = Brought hither most fairly
new-installer-code = Installer hath reported an error (code { $code })
new-installer-unknown = Installer hath finished, but none can tell its result.
new-installer-canceled = Installer forborne. Add a target in thy settings.
new-installer-still-running = Programs the installer began may still run: { $error }
new-installer-failed = Installer hath failed: { $error }
new-program-scan-failed = Scan for programs hath failed: { $error }
new-exe-not-found = The executable hath not been found. Add a target in thy settings.
