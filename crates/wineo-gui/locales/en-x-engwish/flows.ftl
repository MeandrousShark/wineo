# Words the Add flows share: the Add choices, the buttons and lines on
# several flows' pages, the question about other launchers' builds, the
# Remove dialog, and the panel's words around core's errors. Each flow's
# own words are in its own file.

## The Add dialog's first page. Each choice has a name and a line on what
## it does; the number is the key that picks it.

flows-add-title = Add to your wibwawy
flows-add-new = 1 - New enviwonment
flows-add-new-detail = An instawwer, an existing executabwe, or an empty enviwonment
flows-add-prefix = 2 - Impowt pwefix
flows-add-prefix-detail = Copy or wegister an existing Wine pwefix or Proton compatdata
flows-add-heroic = 3 - Impowt fwom Heroic
flows-add-heroic-detail = Manuawwy added Windows and native Linux games
flows-add-steam = 4 - Impowt fwom Steam
flows-add-steam-detail = Instawwed and owned Steam games
flows-add-gog = 5 - Impowt fwom GOG
flows-add-gog-detail = Instaww the games you own, or move Heroic's
flows-add-epic = 6 - Impowt fwom Epic
flows-add-epic-detail = Instaww the Epic games you own
flows-add-emulated = 7 - Add emuwated games
flows-add-emulated-detail = A fowder of games for Dolphin, RetroArch, or another emuwator

## Buttons and fields the flows share.

flows-back = Back
flows-back-to-library = Back to wibwawy
flows-cancel = Nevewmind
flows-force-stop = Fowce stop
flows-keep-editing = Keep editing
flows-discard = Toss it
flows-browse = Go peek...
flows-skip = Skip
flows-skip-for-now = Skip for now
flows-confirm = Confiwm
flows-open-settings = Open settings
flows-choose-artwork = Choose awtwowk...
flows-retry-artwork = Twy awtwowk again
flows-skip-artwork = Skip awtwowk
flows-create-desktop-entry = Cweate desktop entwy
flows-name = Name
flows-environment-name = Enviwonment name
flows-executable-path = Executabwe path

## The one-time question about runners other launchers installed. Its
## answers are flows-no and flows-yes.

flows-external-runners = Use Proton and Wine buiwds fwom Steam, Heroic, and Lutris too?

## The Remove dialog, which moves an environment to the trash. $name is
## the environment's name, $error what went wrong, from wineo's core, in
## English.

remove-title = Wemove { $name }?
remove-explain =
    Its config, awt, and pwaytime go to the twash.
    You can bwing them back fwom Twash.
remove-include-prefix = Awso twash the pwefix and snapshots
remove-measuring = measuwing...
remove-size-unavailable = Size unavaiwabwe: { $error }
remove-moving = Moving to the twash...
remove-waiting-for-wine = Waiting for wine to exit
remove-removing = Wemoving...
remove-confirm = Wemove
remove-unfinished =
    Wemoving { $name } didn't finish. Wecover it fwom Twash.
    { $error }

## The question before a prefix no environment uses goes to the trash, from
## the Checkup page. $name is a folder's name in leftover-title and what the
## trash will call it in leftover-name, $when is like "3 days ago", $labels
## are snapshots' names, and $path is a folder. leftover-move is a button.

leftover-title = Move { $name } to the twash?
leftover-measuring = Measuwing it...
leftover-size = Size: { $size }
leftover-changed = Wast changed by Windows: { $when }
leftover-items = In it that isn't Windows' own:
leftover-items-none = In it that isn't Windows' own: didn't find anything
leftover-items-more = And { $count } mowe
leftover-name = Name in the twash: { $name }
leftover-snapshots = Snapshots that go awong: { $labels } in { $path }
leftover-snapshots-stay = Snapshots that stay: { $path }
leftover-unchecked = wineo can't check whether other pwogwams, other wineo fowders, or your hooks and scwipts use it.
leftover-move = Move to twash
leftover-checking = Peeking at it again...
leftover-reading = Weading it befowe it moves. A wawge pwefix takes a whiwe.
leftover-moving = Moving it to the twash...
# $error is what core says stopped it.
leftover-stopped =
    { $error }
    It's in the Wibwawy now. Wemove it there, with its pwefix, to move it to the twash.

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder is core's own words for what holds the environment,
## and $name is an environment's name.

panel-busy-holder = Enviwonment is busy: { $holder }
panel-busy-with-create = Enviwonment is busy with cweate
panel-busy-with-remove = Enviwonment is busy with wemove
panel-busy-with-winetricks = Enviwonment is busy with winetricks
panel-busy-with-configure = Enviwonment is busy with configuwe
panel-busy-with-launch = Enviwonment is busy with waunch
panel-busy-with-install = Enviwonment is busy with instaww
panel-busy-with-cleanup = Enviwonment is busy with cweanup
panel-busy-with-snapshot = Enviwonment is busy with snapshot
panel-busy-with-copy = Enviwonment is busy with copy
panel-busy-with-trash = Enviwonment is busy with twash
panel-busy-with-migrate = Enviwonment is busy with migwate
panel-busy-with-update = Enviwonment is busy with update
panel-busy-before-hook = Enviwonment is busy wunning its befowe hook
panel-busy-after-hook = Enviwonment is busy wunning its after hook
panel-no-wayland = No Wayland session is avaiwabwe
panel-asked-steam-install = Asked Steam to instaww { $name }.
panel-asked-steam-uninstall = Asked Steam to uninstaww { $name }.

## Lines and buttons several flows share. $name is a runner's,
## build's, or prerequisite's name, $path a folder, $count how many,
## and $error, $reason what went wrong, from wineo's core, in English.

flows-force-stop-requested = Fowce stop wequested...
flows-download-ge-proton = Downwoad watest GE-Proton
flows-heroic-has-runner = Heroic has wunner { $name } at { $path }
flows-copy-heroic-runner = Copy Heroic wunner
flows-choose-proton = Choose a compatibwe Proton wunner
flows-choose-wine = Choose a compatibwe Wine wunner
flows-heroic-copy-blocked = Heroic wunner cannot be copied: { $reason }
flows-download-build = Downwoad { $name } buiwd
flows-targets-changed = Tawgets changed on disk. Open Settings and weview them owo
flows-desktop-entry-error = Desktop entwy: { $error }
flows-building-prefix = Buiwding pwefix in { $path }
flows-no = No
flows-yes = Yes
flows-hide-dependencies =
    { $count ->
        [one] Hide { $count } extewnal dependency
       *[other] Hide { $count } extewnal dependencies
    }
flows-show-dependencies =
    { $count ->
        [one] Show { $count } extewnal dependency
       *[other] Show all { $count } extewnal dependencies
    }
flows-copied =
    { $count ->
        [one] Copied { $count } fiwe...
       *[other] Copied { $count } fiwes...
    }
flows-copy-to = Copy to: { $path }
flows-preparing-review = Pwepawing weview...
flows-destination-placeholder = Defauwt: configuwed pwefix root/name
flows-fetching-art = Fetching awtwowk...
flows-skipping-art = Skipping awtwowk...
flows-art-skipped = Awtwowk skipped
flows-canceling-installer = Stopping instawwer...
flows-force-stopping-installer = Fowce stopping instawwer...
flows-installer-warning = Instawwer wawning: { $error }
flows-prerequisite-installed = Instawwed { $name }. It stays instawwed if this impowt is cancewed :3
