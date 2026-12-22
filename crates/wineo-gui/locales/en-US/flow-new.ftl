# The New environment flow. $name is an environment's name, $title what
# the library calls it, $path a file or folder, $runner a runner's name,
# $provider a download provider's name, and $error what went wrong, from
# wineo's core, in English.

## Page titles.

new-title = New environment
new-title-windows-installer = New environment - Windows installer
new-title-windows-existing = New environment - Windows existing install
new-title-windows-empty = New environment - Empty Windows
new-title-native-existing = New environment - Native Linux existing install
new-title-native-existing-mac = New environment - Native Mac existing install
new-title-native-empty = New environment - Empty Native Linux
new-title-native-empty-mac = New environment - Empty Native Mac
new-title-downloading = Downloading prerequisite
new-title-fetching = Getting artwork
new-title-creating = Creating environment
new-title-target = Choose a target
new-title-finished = Environment created

## The choice page: a section for each kind, a row for each starting point.

new-kind-windows = Windows
new-kind-native = Native Linux
new-kind-native-mac = Native Mac
new-start-installer = Run an installer
new-start-installer-detail = Set up a prefix, then run its setup.
new-start-existing = Existing install
new-start-windows-existing-detail = A program already on disk.
new-start-native-existing-detail = A Linux program already on disk.
new-start-native-existing-detail-mac = A Mac program already on disk.
new-start-empty = Empty
new-start-windows-empty-detail = A prefix to fill later.
new-start-native-empty-detail = Register it, add a target later.
new-source-empty = Empty registration

## Details.

new-environment = Environment: { $name }
new-environment-none = Environment: (none yet)
new-edit = Edit
new-open-existing = Open existing environment settings
new-installer-path = Installer path
new-template = Template
new-template-none = None
new-template-sets = This template sets:
new-wine-options = Additional wine options
new-wine-options-hide = Additional wine options (hide)
new-runner-override = Runner override
new-use-default = Use template or global default
new-global-default = Global default: { $runner } ({ $arch })
new-arch-override = Architecture override
new-prefix-override = Prefix folder override
new-prefix-default-path = Use default path
new-prefix-default = Default: { $path }
new-pick-prefix = Select prefix folder
new-pick-program = Choose program
new-create = Create

## What a template sets, one line each. $value is the setting as the
## template writes it, $list several of them, by their own names, and
## $feature a feature's own name, with $on yes or no.

new-sets-runner-override = Runner: { $runner } (your override)
new-sets-runner = Runner: { $runner }
new-sets-runner-proton = Runner: newest installed Proton, or the global default
new-sets-arch = Architecture: { $arch }
new-sets-graphics = Graphics: { $list } (Proton uses its bundled versions)
new-sets-feature = { $feature }: { $on ->
        [yes] on
       *[no] off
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
new-checking = Checking...
new-notes = Notes
new-group-application = Application
new-group-source = Source
new-group-runtime = Runtime
new-field-environment = Environment
new-field-type = Type
new-field-starting-point = Starting point
new-field-program = Program
new-field-runner = Runner
new-field-runner-missing = { $runner } (not installed)
new-field-architecture = Architecture
new-field-prefix = Prefix
new-adopted = This compatible existing prefix will be registered in place.
new-adopted-short = This will register the existing prefix in place.
new-omitted = This Proton runner bundles DXVK and vkd3d-proton, so the template's component picks will be omitted.
new-omitted-short = Proton's own DXVK and vkd3d-proton replace the template's.
new-dropped = { $runner } can't use the template's { $list }, so they're left out.
new-dropped-short = Left out for { $runner }: { $list }.

## Why Create is off.

new-enter-name = Enter a name
new-choose-installer = Choose an installer
new-choose-program = Choose a program
new-choose-executable = Choose an executable or installer
new-native-installer = Native environments cannot run a Windows installer
new-name-no-letters = Name needs letters or digits.
new-name-too-long = Name is too long.
new-name-taken = An environment named { $name } already exists. Open its Settings from the library.
new-not-exe-or-msi = Choose an .exe or .msi installer
new-installer-not-found = Installer { $path } was not found
new-prefix-occupied = { $path } is occupied and is not a compatible prefix
new-runner-not-installed = Runner { $runner } isn't installed
new-component-not-installed = { $provider } isn't installed
new-no-provider = No download provider for { $component }

## A missing runner or component, with its downloads. $build is a build's
## own name.

new-runner-unavailable = Runner { $runner } is unavailable. Choose a provider to download its latest release:
new-runner-missing = { $runner } isn't installed.
new-component-missing-latest = Missing { $provider } latest release. Download it before creating this environment?
new-component-missing-build = Missing { $provider } exact build { $build }. Download it before creating this environment?
new-download-ge-proton = Download GE-Proton
new-download-cachyos = Download Proton-CachyOS
new-download-dxvk = Download DXVK
new-download-vkd3d = Download vkd3d

## Working. $tag is a release's tag and $verification how it was checked,
## from wineo's core, in English.

new-canceling = Canceling and waiting for cleanup...
new-creating = Creating environment...
new-finding-release = Finding { $provider } release...
new-downloading-release = Downloading { $tag } ({ $verification })
new-adding-target = Adding target...
new-cleaning-up = Cleaning up installer...
new-registered = Environment registered
new-native-registered = Native environment registered
new-components-omitted = Template components bundled by Proton were omitted
new-settings-omitted = Left out template settings { $runner } can't use
new-component-changes =
    { $count ->
        [one] Applied { $count } component change
       *[other] Applied { $count } component changes
    }
new-desktop-changes =
    { $count ->
        [one] Applied { $count } desktop change
       *[other] Applied { $count } desktop changes
    }
new-target-checked = Default target checked
new-running-installer = Running installer...

## Choosing a target after an installer.

new-target-explain = Choose the program to run. The installer itself is not a target.

## Finished, with notes on how it went.

new-in-library = { $title } is in your library.
new-not-registered = Creation did not register an environment.
new-clean-up = Clean up installer
new-launch-on-close = Launch it when this page closes
new-back-to-details = Back to details
new-discard-draft = Discard this new environment draft?
new-cleaned-up = Installer cleaned up
new-cleanup-unresolved = Installer cleanup is still unresolved
new-missing-runner = Missing resolved runner
new-installer-not-started = Installer could not start: { $error }
new-installed = Installed successfully
new-installer-code = Installer reported an error (code { $code })
new-installer-unknown = Installer finished, but its result is unknown
new-installer-canceled = Installer canceled. Add a target in Settings.
new-installer-still-running = Programs the installer started may still be running: { $error }
new-installer-failed = Installer failed: { $error }
new-program-scan-failed = Program scan: { $error }
new-exe-not-found = The executable was not found. Add a target in Settings.
