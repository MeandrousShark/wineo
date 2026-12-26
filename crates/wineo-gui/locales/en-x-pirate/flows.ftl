# Words the Add flows share: the Add choices, the buttons and lines on
# several flows' pages, the question about other launchers' builds, the
# Remove dialog, and the panel's words around core's errors. Each flow's
# own words are in its own file.

## The Add dialog's first page. Each choice has a name and a line on what
## it does; the number is the key that picks it.

flows-add-title = Add to yer library
flows-add-new = 1 - New environment
flows-add-new-detail = An installer, an executable already aboard, or an empty environment
flows-add-prefix = 2 - Haul in a prefix
flows-add-prefix-detail = Copy or register a Wine prefix or Proton compatdata ye already have
flows-add-heroic = 3 - Haul in from Heroic
flows-add-heroic-detail = Windows an' native Linux games ye added by hand
flows-add-steam = 4 - Haul in from Steam
flows-add-steam-detail = Steam games ye've installed an' own
flows-add-gog = 5 - Haul in from GOG
flows-add-gog-detail = Install the games ye own, or bring Heroic's aboard
flows-add-epic = 6 - Haul in from Epic
flows-add-epic-detail = Install the Epic games ye own
flows-add-emulated = 7 - Add emulated games
flows-add-emulated-detail = A hold o' games fer Dolphin, RetroArch, or another emulator

## Buttons and fields the flows share.

flows-back = Back out
flows-back-to-library = Back to yer library
flows-cancel = Belay that
flows-force-stop = Cut the line
flows-keep-editing = Keep tinkerin'
flows-discard = Toss it
flows-browse = Rummage...
flows-skip = Pass it by
flows-skip-for-now = Leave it fer now
flows-confirm = Aye, that one
flows-open-settings = Head to Settin's
flows-choose-artwork = Pick yer artwork...
flows-retry-artwork = Have another go at the artwork
flows-skip-artwork = Pass the artwork by
flows-create-desktop-entry = Nail up a desktop entry
flows-name = Name
flows-environment-name = Environment name
flows-executable-path = Path to the executable

## The one-time question about runners other launchers installed. Its
## answers are flows-no and flows-yes.

flows-external-runners = Use Proton an' Wine builds from Steam, Heroic, an' Lutris too?

## The Remove dialog, which moves an environment to the trash. $name is
## the environment's name, $error what went wrong, from wineo's core, in
## English.

remove-title = Cast off { $name }?
remove-explain =
    Its config, art, an' playtime go to the trash.
    Ye can bring 'em back from Trash.
remove-include-prefix = Toss the prefix an' snapshots in the trash too
remove-measuring = sizin' it up...
remove-size-unavailable = Couldn't size it up: { $error }
remove-moving = Haulin' it to the trash...
remove-waiting-for-wine = Waitin' fer wine to shove off
remove-removing = Castin' off...
remove-confirm = Cast off
remove-unfinished =
    Castin' off { $name } didn't finish. Fish it back out o' Trash.
    { $error }

## The question before a prefix no environment uses goes to the trash, from
## the Checkup page. $name is a folder's name in leftover-title and what the
## trash will call it in leftover-name, $when is like "3 days ago", $labels
## are snapshots' names, and $path is a folder. leftover-move is a button.

leftover-title = Haul { $name } to the trash?
leftover-measuring = Sizin' it up...
leftover-size = Heft: { $size }
leftover-changed = Last meddled with by Windows: { $when }
leftover-items = Aboard an' not Windows' own:
leftover-items-none = Aboard an' not Windows' own: didn't spy anythin'
leftover-items-more = An' { $count } more
leftover-name = Its name in the trash: { $name }
leftover-snapshots = Snapshots that sail along: { $labels } in { $path }
leftover-snapshots-stay = Snapshots that stay ashore: { $path }
leftover-unchecked = wineo can't check whether other programs, other wineo folders, or yer hooks an' scripts use it.
leftover-move = Haul to trash
leftover-checking = Lookin' it over again...
leftover-reading = Readin' it afore it sails. A hefty prefix takes a while.
leftover-moving = Haulin' it to the trash...
# $error is what core says stopped it.
leftover-stopped =
    { $error }
    It be in the Library now. Remove it there, prefix an' all, to haul it to the trash.

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder is core's own words for what holds the environment,
## and $name is an environment's name.

panel-busy-holder = The environment be busy: { $holder }
panel-busy-with-create = The environment be busy with create
panel-busy-with-remove = The environment be busy with remove
panel-busy-with-winetricks = The environment be busy with winetricks
panel-busy-with-configure = The environment be busy with configure
panel-busy-with-launch = The environment be busy with launch
panel-busy-with-install = The environment be busy with install
panel-busy-with-cleanup = The environment be busy with cleanup
panel-busy-with-snapshot = The environment be busy with snapshot
panel-busy-with-copy = The environment be busy with copy
panel-busy-with-trash = The environment be busy with trash
panel-busy-with-migrate = The environment be busy with migrate
panel-busy-with-update = The environment be busy with update
panel-busy-before-hook = The environment be busy firin' its before hook
panel-busy-after-hook = The environment be busy firin' its after hook
panel-no-wayland = There be no Wayland session to sail on
panel-asked-steam-install = Asked Steam to bring { $name } aboard.
panel-asked-steam-uninstall = Asked Steam to put { $name } ashore.

## Lines and buttons several flows share. $name is a runner's,
## build's, or prerequisite's name, $path a folder, $count how many,
## and $error, $reason what went wrong, from wineo's core, in English.

flows-force-stop-requested = Cuttin' the line, as ordered...
flows-download-ge-proton = Haul down the latest GE-Proton
flows-heroic-has-runner = Heroic keeps a runner, { $name }, at { $path }
flows-copy-heroic-runner = Copy the Heroic runner across
flows-choose-proton = Pick a compatible Proton runner
flows-choose-wine = Pick a compatible Wine runner
flows-heroic-copy-blocked = The Heroic runner can't be copied: { $reason }
flows-download-build = Haul down the { $name } build
flows-targets-changed = The targets changed on disk. Head to Settin's an' look 'em over.
flows-desktop-entry-error = Desktop entry ran aground: { $error }
flows-building-prefix = Layin' down the prefix in { $path }
flows-no = Nay
flows-yes = Aye
flows-hide-dependencies =
    { $count ->
        [one] Stow below { $count } external dependency
       *[other] Stow below { $count } external dependencies
    }
flows-show-dependencies =
    { $count ->
        [one] Show me { $count } external dependency
       *[other] Show me all { $count } external dependencies
    }
flows-copied =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
flows-copy-to = Copyin' to: { $path }
flows-preparing-review = Gettin' the review ready...
flows-destination-placeholder = Standard: the configured prefix root/name
flows-fetching-art = Reelin' in artwork...
flows-skipping-art = Passin' the artwork by...
flows-art-skipped = Artwork be skipped
flows-canceling-installer = Belayin' the installer...
flows-force-stopping-installer = Cuttin' the line on the installer...
flows-installer-warning = The installer warns: { $error }
flows-prerequisite-installed = Installed { $name }. It stays installed if this haul be belayed.
