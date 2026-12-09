# Words every Add flow shares: the Add choices, the buttons on each flow's
# pages, the log's controls, and the question about other launchers'
# builds. Each flow's own words are in its own file.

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

## A log's controls under it.

flows-log-copy = Copy
flows-log-copied = Copied
flows-log-jump-to-end = Jump to end

## The one-time question about runners other launchers installed.

flows-external-runners = Use Proton and Wine builds from Steam, Heroic, and Lutris too?
flows-external-runners-no = No
flows-external-runners-yes = Yes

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

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder and $operation are core's own words for what holds
## the environment, in English, and $name is an environment's name.

panel-busy-holder = Environment is busy: { $holder }
panel-busy-with = Environment is busy with { $operation }
panel-busy-before-hook = Environment is busy running its before hook
panel-busy-after-hook = Environment is busy running its after hook
panel-no-wayland = No Wayland session is available
panel-asked-steam-install = Asked Steam to install { $name }.
panel-asked-steam-uninstall = Asked Steam to uninstall { $name }.
