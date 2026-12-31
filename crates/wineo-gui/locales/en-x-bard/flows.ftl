# Words the Add flows share: the Add choices, the buttons and lines on
# several flows' pages, the question about other launchers' builds, the
# Remove dialog, and the panel's words around core's errors. Each flow's
# own words are in its own file.

## The Add dialog's first page. Each choice has a name and a line on what
## it does; the number is the key that picks it.

flows-add-title = Add to thy library
flows-add-new = 1 - New environment
flows-add-new-detail = An installer, an executable already there, or an empty environment
flows-add-prefix = 2 - Welcome in prefix
flows-add-prefix-detail = Copy out or register a Wine prefix or Proton compatdata already there
flows-add-heroic = 3 - Welcome in from Heroic
flows-add-heroic-detail = Windows and native Linux games added by hand
flows-add-steam = 4 - Welcome in from Steam
flows-add-steam-detail = Steam games, both installed and owned
flows-add-gog = 5 - Welcome in from GOG
flows-add-gog-detail = Bring hither the games thou ownest, or transplant Heroic's
flows-add-epic = 6 - Welcome in from Epic
flows-add-epic-detail = Bring hither the Epic games thou ownest
flows-add-emulated = 7 - Add emulated games
flows-add-emulated-detail = A folder of games to serve Dolphin, RetroArch, or another emulator

## Buttons and fields the flows share.

flows-back = Turn back
flows-back-to-library = Turn back to the library
flows-cancel = Forbear
flows-force-stop = Slay it
flows-keep-editing = Keep amending
flows-discard = Cast away
flows-browse = Seek it out...
flows-skip = Pass by
flows-skip-for-now = Pass by for now
flows-confirm = Affirm
flows-open-settings = Unfold thy settings
flows-choose-artwork = Elect artwork...
flows-retry-artwork = Try artwork once more
flows-skip-artwork = Pass by artwork
flows-create-desktop-entry = Forge desktop entry
flows-name = Name
flows-environment-name = Environment name
flows-executable-path = Executable path

## The one-time question about runners other launchers installed. Its
## answers are flows-no and flows-yes.

flows-external-runners = Shall wineo use Proton and Wine builds from Steam, Heroic, and Lutris too?

## The Remove dialog, which moves an environment to the trash. $name is
## the environment's name, $error what went wrong, from wineo's core, in
## English.

remove-title = Banish { $name }?
remove-explain =
    To the trash go its config, art, and playtime.
    Thou canst call them back from Trash.
remove-include-prefix = Also send the prefix and snapshots to the trash
remove-measuring = taking its measure...
remove-size-unavailable = Size not to be had: { $error }
remove-moving = Carrying it to the trash...
remove-waiting-for-wine = Awaiting wine's exit
remove-removing = Banishing...
remove-confirm = Banish
remove-unfinished =
    Banishing { $name } did not end. Redeem it from Trash.
    { $error }

## The question before a prefix no environment uses goes to the trash, from
## the Checkup page. $name is a folder's name in leftover-title and what the
## trash will call it in leftover-name, $when is like "3 days ago", $labels
## are snapshots' names, and $path is a folder. leftover-move is a button.

leftover-title = Send { $name } unto the trash?
leftover-measuring = Taking its measure...
leftover-size = Girth: { $size }
leftover-changed = Last altered by Windows: { $when }
leftover-items = Therein, and not Windows' own:
leftover-items-none = Therein, and not Windows' own: I found not anything
leftover-items-more = And { $count } more besides
leftover-name = Its name within the trash: { $name }
leftover-snapshots = Snapshots that go with it: { $labels } in { $path }
leftover-snapshots-stay = Snapshots that remain: { $path }
leftover-unchecked = wineo cannot tell whether other programs, other wineo folders, or thy hooks and scripts use it.
leftover-move = Send to trash
leftover-checking = Beholding it once more...
leftover-reading = Reading it ere it departs. A great prefix taketh a while.
leftover-moving = Sending it unto the trash...
# $error is what core says stopped it.
leftover-stopped =
    { $error }
    It dwelleth in the Library now. Remove it there, with its prefix, to send it unto the trash.

## The panel's words around what core says when a launch or stop can't
## go ahead. $holder is core's own words for what holds the environment,
## and $name is an environment's name.

panel-busy-holder = Environment standeth busy: { $holder }
panel-busy-with-create = Environment standeth busy with forging
panel-busy-with-remove = Environment standeth busy with banishing
panel-busy-with-winetricks = Environment standeth busy with winetricks
panel-busy-with-configure = Environment standeth busy with configuring
panel-busy-with-launch = Environment standeth busy with sending forth
panel-busy-with-install = Environment standeth busy with bringing hither
panel-busy-with-cleanup = Environment standeth busy with tidying
panel-busy-with-snapshot = Environment standeth busy with snapshot
panel-busy-with-copy = Environment standeth busy with copying out
panel-busy-with-trash = Environment standeth busy with trash
panel-busy-with-migrate = Environment standeth busy with transplanting
panel-busy-with-update = Environment standeth busy with mending
panel-busy-before-hook = Environment standeth busy running its before hook
panel-busy-after-hook = Environment standeth busy running its after hook
panel-no-wayland = No Wayland session is to be had
panel-asked-steam-install = Asked Steam to bring hither { $name }.
panel-asked-steam-uninstall = Asked Steam to take away { $name }.

## Lines and buttons several flows share. $name is a runner's,
## build's, or prerequisite's name, $path a folder, $count how many,
## and $error, $reason what went wrong, from wineo's core, in English.

flows-force-stop-requested = Asked to slay it...
flows-download-ge-proton = Fetch newest GE-Proton
flows-heroic-has-runner = Heroic hath runner { $name } at { $path }
flows-copy-heroic-runner = Copy out the Heroic runner
flows-choose-proton = Elect a compatible Proton runner
flows-choose-wine = Elect a compatible Wine runner
flows-heroic-copy-blocked = The Heroic runner cannot be copied out: { $reason }
flows-download-build = Fetch { $name } build
flows-targets-changed = Targets changed on disk. Unfold thy settings and peruse them.
flows-desktop-entry-error = Desktop entry: { $error }
flows-building-prefix = Forging the prefix in { $path }
flows-no = Nay
flows-yes = Yea
flows-hide-dependencies =
    { $count ->
        [one] Cloak { $count } external dependency
       *[other] Cloak { $count } external dependencies
    }
flows-show-dependencies =
    { $count ->
        [one] Reveal { $count } external dependency
       *[other] Reveal all { $count } external dependencies
    }
flows-copied =
    { $count ->
        [one] Copied out { $count } file...
       *[other] Copied out { $count } files...
    }
flows-copy-to = Copy to: { $path }
flows-preparing-review = Making ready the perusal...
flows-destination-placeholder = Customary: configured prefix root/name
flows-fetching-art = Fetching artwork, e'en now...
flows-skipping-art = Passing by the artwork...
flows-art-skipped = Artwork passed by
flows-canceling-installer = Forbearing the installer...
flows-force-stopping-installer = Slaying the installer...
flows-installer-warning = Warning from the installer: { $error }
flows-prerequisite-installed = Brought hither { $name }. It stayeth, though this import be forborne.
