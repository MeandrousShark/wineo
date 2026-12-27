# The New environment flow. $name is an environment's name, $title what
# the library calls it, $path a file or folder, $runner a runner's name,
# $provider a download provider's name, and $error what went wrong, from
# wineo's core, in English.

## Page titles.

new-title = New enviwonment
new-title-windows-installer = New enviwonment - Windows instawwer
new-title-windows-existing = New enviwonment - Windows existing instaww
new-title-windows-empty = New enviwonment - Empty Windows
new-title-native-existing = New enviwonment - Native Linux existing instaww
new-title-native-existing-mac = New enviwonment - Native Mac existing instaww
new-title-native-empty = New enviwonment - Empty Native Linux
new-title-native-empty-mac = New enviwonment - Empty Native Mac
new-title-downloading = Downwoading pwewequisite
new-title-fetching = Getting awtwowk
new-title-creating = Cweating enviwonment
new-title-target = Choose a tawget
new-title-finished = Enviwonment cweated

## The choice page: a section for each kind, a row for each starting point.

new-kind-windows = Windows
new-kind-native = Native Linux
new-kind-native-mac = Native Mac
new-start-installer = Wun an instawwer
new-start-installer-detail = Set up a pwefix, then wun its setup.
new-start-existing = Existing instaww
new-start-windows-existing-detail = A pwogwam awweady on disk.
new-start-native-existing-detail = A Linux pwogwam awweady on disk.
new-start-native-existing-detail-mac = A Mac pwogwam awweady on disk.
new-start-empty = Empty
new-start-windows-empty-detail = A pwefix to fill later.
new-start-native-empty-detail = Wegister it, add a tawget later.
new-source-empty = Empty wegistwation

## Details.

new-environment = Enviwonment: { $name }
new-environment-none = Enviwonment: (none yet)
new-edit = Edit
new-open-existing = Open existing enviwonment settings
new-installer-path = Instawwer path
new-template = Tempwate
new-template-none = None
new-template-sets = This tempwate sets:
new-wine-options = Additional wine options
new-wine-options-hide = Additional wine options (hide)
new-runner-override = Wunner ovewwide
new-use-default = Use tempwate or gwobal defauwt
new-global-default = Gwobal defauwt: { $runner } ({ $arch })
new-arch-override = Awchitectuwe ovewwide
new-prefix-override = Pwefix fowder ovewwide
new-prefix-default-path = Use defauwt path
new-prefix-default = Defauwt: { $path }
new-pick-prefix = Sewect pwefix fowder
new-pick-program = Choose pwogwam
new-create = Cweate

## What a template sets, one line each. $value is the setting as the
## template writes it, $list several of them, by their own names, and
## $feature a feature's own name, with $on yes or no.

new-sets-runner-override = Wunner: { $runner } (your ovewwide)
new-sets-runner = Wunner: { $runner }
new-sets-runner-proton = Wunner: newest instawwed Proton, or the gwobal defauwt
new-sets-arch = Awchitectuwe: { $arch }
new-sets-graphics = Gwaphics: { $list } (Proton uses its bundwed vewsions)
new-sets-feature = { $feature }: { $on ->
        [yes] on
       *[no] off
    }
new-sets-hooks-before = Hooks: befowe
new-sets-hooks-after = Hooks: after
new-sets-hooks-both = Hooks: befowe, after
new-sets-hooks-started = Hooks: stawted
new-sets-hooks-before-started = Hooks: befowe, stawted
new-sets-hooks-started-after = Hooks: stawted, after
new-sets-hooks-all = Hooks: befowe, stawted, after
new-sets-game-id = Game ID: { $value }
new-sets-store = Stowe: { $value }
new-sets-winetricks = Winetricks: { $list }
new-sets-tags = Tags: { $list }
new-sets-env = Enviwonment vawiabwes: { $list }

## The Summary under Details, and the strip beside Create.

new-summary = Summawy
new-checking = Peeking...
new-notes = Notes
new-group-application = Appwication
new-group-source = Souwce
new-group-runtime = Wuntime
new-field-environment = Enviwonment
new-field-type = Type
new-field-starting-point = Stawting point
new-field-program = Pwogwam
new-field-runner = Wunner
new-field-runner-missing = { $runner } (not instawwed)
new-field-architecture = Awchitectuwe
new-field-prefix = Pwefix
new-adopted = This compatibwe existing pwefix will be wegistewed in pwace.
new-adopted-short = This will wegister the existing pwefix in pwace.
new-omitted = This Proton wunner bundwes DXVK and vkd3d-proton, so the tempwate's component picks will be omitted.
new-omitted-short = Proton's own DXVK and vkd3d-proton wepwace the tempwate's.
new-dropped = { $runner } can't use the tempwate's { $list }, so they're left out.
new-dropped-short = Left out for { $runner }: { $list }.

## Why Create is off.

new-enter-name = Enter a name
new-choose-installer = Choose an instawwer
new-choose-program = Choose a pwogwam
new-choose-executable = Choose an executabwe or instawwer
new-native-installer = Native enviwonments cannot wun a Windows instawwer
new-name-no-letters = Name needs wetters or digits.
new-name-too-long = Name is too long.
new-name-taken = An enviwonment named { $name } awweady exists. Open its Settings fwom the wibwawy >.<
new-not-exe-or-msi = Choose an .exe or .msi instawwer >.<
new-installer-not-found = Instawwer { $path } was not found
new-prefix-occupied = { $path } is occupied and is not a compatibwe pwefix
new-runner-not-installed = Wunner { $runner } isn't instawwed ;w;
new-component-not-installed = { $provider } isn't instawwed ;w;
new-no-provider = No downwoad pwovider for { $component }

## A missing runner or component, with its downloads. $build is a build's
## own name.

new-runner-unavailable = Wunner { $runner } is unavaiwabwe. Choose a pwovider to downwoad its watest wewease:
new-runner-missing = { $runner } isn't instawwed ;-;
new-component-missing-latest = Missing { $provider } watest wewease. Downwoad it befowe cweating this enviwonment?
new-component-missing-build = Missing { $provider } exact buiwd { $build }. Downwoad it befowe cweating this enviwonment?
new-download-ge-proton = Downwoad GE-Proton
new-download-cachyos = Downwoad Proton-CachyOS
new-download-dxvk = Downwoad DXVK
new-download-vkd3d = Downwoad vkd3d

## Working. $tag is a release's tag and $verification how it was checked,
## from wineo's core, in English.

new-canceling = Stopping and waiting for cweanup...
new-creating = Cweating enviwonment...
new-finding-release = Finding { $provider } wewease...
new-downloading-release = Downwoading { $tag } ({ $verification })
new-adding-target = Adding tawget...
new-cleaning-up = Cweaning up instawwer...
new-registered = Enviwonment wegistewed
new-native-registered = Native enviwonment wegistewed
new-components-omitted = Tempwate components bundwed by Proton were omitted owo
new-settings-omitted = Left out tempwate settings { $runner } can't use
new-component-changes =
    { $count ->
        [one] Appwied { $count } component change
       *[other] Appwied { $count } component changes
    }
new-desktop-changes =
    { $count ->
        [one] Appwied { $count } desktop change
       *[other] Appwied { $count } desktop changes
    }
new-target-checked = Defauwt tawget checked
new-running-installer = Wunning instawwer...

## Choosing a target after an installer.

new-target-explain = Choose the pwogwam to wun, pwease. The instawwer itsewf is not a tawget.

## Finished, with notes on how it went.

new-in-library = { $title } is in your wibwawy :3
new-not-registered = Cweation did not wegister an enviwonment >w<
new-clean-up = Cwean up instawwer
new-launch-on-close = Waunch it when this page cwoses
new-back-to-details = Back to details
new-discard-draft = Toss this new enviwonment dwaft?
new-cleaned-up = Instawwer cweaned up
new-cleanup-unresolved = Instawwer cweanup is still unwesowved
new-missing-runner = Missing wesowved wunner
new-installer-not-started = Oh noes, instawwer could not stawt: { $error }
new-installed = Instawwed successfuwwy ^w^
new-installer-code = Instawwer wepowted an ewwor (code { $code })
new-installer-unknown = Instawwer finished, but its wesuwt isn't known
new-installer-canceled = Instawwer cancewed. Add a tawget in Settings.
new-installer-still-running = Pwogwams the instawwer stawted may still be wunning: { $error }
new-installer-failed = Instawwer faiwed: { $error }
new-program-scan-failed = Pwogwam scan: { $error }
new-exe-not-found = The executabwe was not found. Add a tawget in Settings.
