# Words the Add flows share: the Add choices, the buttons and lines on
# several flows' pages, the question about other launchers' builds, the
# Remove dialog, and the panel's words around core's errors. Each flow's
# own words are in its own file.

## The Add dialog's first page. Each choice has a name and a line on what
## it does; the number is the key that picks it.

flows-add-title = Add to your library
flows-add-new = 1 - New environment
flows-add-new-detail = An installer, an existing executable, or an empty environment
flows-add-prefix = 2 - Import prefix
flows-add-prefix-detail = Copy or register an existing Wine prefix or Proton compatdata
flows-add-heroic = 3 - Import from Heroic
flows-add-heroic-detail = Manually added Windows and native Linux games
flows-add-steam = 4 - Import from Steam
flows-add-steam-detail = Installed and owned Steam games
flows-add-gog = 5 - Import from GOG
flows-add-gog-detail = Install the games you own, or move Heroic's
flows-add-epic = 6 - Import from Epic
flows-add-epic-detail = Install the Epic games you own
flows-add-emulated = 7 - Add emulated games
flows-add-emulated-detail = A folder of games for Dolphin, RetroArch, or another emulator

## Buttons and fields the flows share.

flows-back = Back
flows-back-to-library = Back to library
flows-cancel = Cancel
flows-force-stop = Force stop
flows-keep-editing = Keep editing
flows-discard = Discard
flows-browse = Browse...
flows-skip = Skip
flows-skip-for-now = Skip for now
flows-confirm = Confirm
flows-open-settings = Open settings
flows-choose-artwork = Choose artwork...
flows-retry-artwork = Retry artwork
flows-skip-artwork = Skip artwork
flows-create-desktop-entry = Create desktop entry
flows-name = Name
flows-environment-name = Environment name
flows-executable-path = Executable path

## The one-time question about runners other launchers installed. Its
## answers are flows-no and flows-yes.

flows-external-runners = Use Proton and Wine builds from Steam, Heroic, and Lutris too?

## The Remove dialog, which moves an environment to the trash. $name is
## the environment's name, $error what went wrong, from wineo's core, in
## English.

remove-title = Remove { $name }?
remove-explain =
    Its config, art, and playtime go to the trash.
    You can restore them from Trash.
remove-include-prefix = Also trash the prefix and snapshots
remove-measuring = measuring...
remove-size-unavailable = Size unavailable: { $error }
remove-moving = Moving to the trash...
remove-waiting-for-wine = Waiting for wine to exit
remove-removing = Removing...
remove-confirm = Remove
remove-unfinished =
    Removing { $name } didn't finish. Recover it from Trash.
    { $error }

## The question before a prefix no environment uses goes to the trash, from
## the Checkup page. $name is a folder's name in leftover-title and what the
## trash will call it in leftover-name, $when is like "3 days ago", $labels
## are snapshots' names, and $path is a folder. leftover-move is a button.

leftover-title = Move { $name } to the trash?
leftover-measuring = Measuring it...
leftover-size = Size: { $size }
leftover-changed = Last changed by Windows: { $when }
leftover-items = In it that isn't Windows' own:
leftover-items-none = In it that isn't Windows' own: didn't find anything
leftover-items-more = And { $count } more
leftover-name = Name in the trash: { $name }
leftover-snapshots = Snapshots that go along: { $labels } in { $path }
leftover-snapshots-stay = Snapshots that stay: { $path }
leftover-unchecked = wineo can't check whether other programs, other wineo folders, or your hooks and scripts use it.
leftover-move = Move to trash
leftover-checking = Checking it again...
leftover-reading = Reading it before it moves. A large prefix takes a while.
leftover-moving = Moving it to the trash...
# $error is what core says stopped it.
leftover-stopped =
    { $error }
    It's in the Library now. Remove it there, with its prefix, to move it to the trash.

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder is core's own words for what holds the environment,
## and $name is an environment's name.

panel-busy-holder = Environment is busy: { $holder }
panel-busy-with-create = Environment is busy with create
panel-busy-with-remove = Environment is busy with remove
panel-busy-with-winetricks = Environment is busy with winetricks
panel-busy-with-configure = Environment is busy with configure
panel-busy-with-launch = Environment is busy with launch
panel-busy-with-install = Environment is busy with install
panel-busy-with-cleanup = Environment is busy with cleanup
panel-busy-with-snapshot = Environment is busy with snapshot
panel-busy-with-copy = Environment is busy with copy
panel-busy-with-trash = Environment is busy with trash
panel-busy-with-migrate = Environment is busy with migrate
panel-busy-with-update = Environment is busy with update
panel-busy-before-hook = Environment is busy running its before hook
panel-busy-after-hook = Environment is busy running its after hook
panel-no-wayland = No Wayland session is available
panel-asked-steam-install = Asked Steam to install { $name }.
panel-asked-steam-uninstall = Asked Steam to uninstall { $name }.

## Lines and buttons several flows share. $name is a runner's,
## build's, or prerequisite's name, $path a folder, $count how many,
## and $error, $reason what went wrong, from wineo's core, in English.

flows-force-stop-requested = Force stop requested...
flows-download-ge-proton = Download latest GE-Proton
flows-heroic-has-runner = Heroic has runner { $name } at { $path }
flows-copy-heroic-runner = Copy Heroic runner
flows-choose-proton = Choose a compatible Proton runner
flows-choose-wine = Choose a compatible Wine runner
flows-heroic-copy-blocked = Heroic runner cannot be copied: { $reason }
flows-download-build = Download { $name } build
flows-targets-changed = Targets changed on disk. Open Settings and review them.
flows-desktop-entry-error = Desktop entry: { $error }
flows-building-prefix = Building prefix in { $path }
flows-no = No
flows-yes = Yes
flows-hide-dependencies =
    { $count ->
        [one] Hide { $count } external dependency
       *[other] Hide { $count } external dependencies
    }
flows-show-dependencies =
    { $count ->
        [one] Show { $count } external dependency
       *[other] Show all { $count } external dependencies
    }
flows-copied =
    { $count ->
        [one] Copied { $count } file...
       *[other] Copied { $count } files...
    }
flows-copy-to = Copy to: { $path }
flows-preparing-review = Preparing review...
flows-destination-placeholder = Default: configured prefix root/name
flows-fetching-art = Fetching artwork...
flows-skipping-art = Skipping artwork...
flows-art-skipped = Artwork skipped
flows-canceling-installer = Canceling installer...
flows-force-stopping-installer = Force stopping installer...
flows-installer-warning = Installer warning: { $error }
flows-prerequisite-installed = Installed { $name }. It stays installed if this import is canceled.
