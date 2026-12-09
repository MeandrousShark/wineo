# Words every Add flow shares: the Add choices, the buttons on each flow's
# pages, the log's controls, and the question about other launchers'
# builds. Each flow's own words are in its own file.

## The Add dialog's first page. Each choice has a name and a line on what
## it does; the number is the key that picks it.

flows-add-title = Add to yer library
flows-add-new = 1 - New environment
flows-add-new-detail = An installer, an executable already aboard, or an empty environment
flows-add-prefix = 2 - Import prefix
flows-add-prefix-detail = Copy or register a Wine prefix or Proton compatdata ye already have
flows-add-heroic = 3 - Import from Heroic
flows-add-heroic-detail = Windows an' native Linux games ye added by hand
flows-add-steam = 4 - Import from Steam
flows-add-steam-detail = Steam games ye've installed an' own
flows-add-gog = 5 - Import from GOG
flows-add-gog-detail = Install the games ye own, or bring Heroic's aboard
flows-add-epic = 6 - Import from Epic
flows-add-epic-detail = Install the Epic games ye own
flows-add-emulated = 7 - Add emulated games
flows-add-emulated-detail = A hold o' games fer Dolphin, RetroArch, or another emulator

## Buttons and fields the flows share.

flows-back = Back out
flows-back-to-library = Back to yer library
flows-cancel = Belay that
flows-force-stop = Cut the line
flows-keep-editing = Keep editin'
flows-discard = Toss it
flows-browse = Rummage...
flows-skip = Skip it
flows-skip-for-now = Leave it fer now
flows-confirm = Aye, that one
flows-open-settings = Head to Settings
flows-choose-artwork = Pick yer artwork...
flows-retry-artwork = Have another go at the artwork
flows-skip-artwork = Skip the artwork
flows-create-desktop-entry = Nail up a desktop entry
flows-name = Name
flows-environment-name = Environment name
flows-executable-path = Path to the executable

## A log's controls under it.

flows-log-copy = Copy it
flows-log-copied = Copied it
flows-log-jump-to-end = Jump to the end

## The one-time question about runners other launchers installed.

flows-external-runners = Use Proton an' Wine builds from Steam, Heroic, an' Lutris too?
flows-external-runners-no = Nay
flows-external-runners-yes = Aye

## The Remove dialog, which moves an environment to the trash. $name is
## the environment's name, $error what went wrong, from wineo's core, in
## English.

remove-title = Make { $name } walk the plank?
remove-explain =
    Its config, art, an' playtime go to the trash.
    Ye can bring 'em back from Trash.
remove-include-prefix = Toss the prefix an' snapshots in the trash too
remove-measuring = sizin' it up...
remove-size-unavailable = Couldn't size it up: { $error }
remove-moving = Haulin' it to the trash...
remove-waiting-for-wine = Waitin' fer wine to shove off
remove-removing = Sendin' it down the plank...
remove-confirm = Walk the plank
remove-unfinished =
    Sendin' { $name } down the plank didn't finish. Fish it back out o' Trash.
    { $error }

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder and $operation are core's own words for what holds
## the environment, in English, and $name is an environment's name.

panel-busy-holder = The environment be busy: { $holder }
panel-busy-with = The environment be busy with { $operation }
panel-busy-before-hook = The environment be busy runnin' its before hook
panel-busy-after-hook = The environment be busy runnin' its after hook
panel-no-wayland = There be no Wayland session to sail on
panel-asked-steam-install = Asked Steam to bring { $name } aboard.
panel-asked-steam-uninstall = Asked Steam to put { $name } ashore.
