# GOG: logging in, installing, listing, and migrating from Heroic. $title is
# a game's title, $id its GOG id, and $name an environment.

gog-game = GOG game { $id }
gog-login-needs-terminal = Logging in to GOG needs a terminal.
gog-login-browser = Log in to GOG in your browser. If it doesn't open, go to:
gog-login-copy-address = Then copy the address of the page you land on.
gog-login-no-address = No address entered.
gog-logged-in = Logged in to GOG as { $name }.
gog-logged-in-account = Logged in to GOG as account { $id }.
gog-login-plain-text = no keyring, so the login is stored in plain text in { $path }
gog-logout-none = No GOG login was saved.
gog-logout-removed = Removed the GOG login.
gog-logout-owned-removed = Removed the owned-games list for account { $id }.
# $error is core's English.
gog-extras-skipped-playtime = Skipped GOG playtime: { $error }
gog-extras-skipped-both = Skipped GOG playtime and art: { $error }
gog-extras-failed = Couldn't import GOG playtime and art: { $error }

## Installing.

gog-install-canceled = Install canceled.
gog-install-dry-run = Dry run, nothing was installed.
gog-install-needs-yes = Installing without a terminal needs --yes.
gog-install-bad-id = { $id } isn't a GOG game id.
gog-install-already-owns = Already installed. { $name } owns { $path }.
gog-install-already = Already installed as { $name }.
# $flags are flags, joined.
gog-install-native-flags = { $title } installs natively, so leave out { $flags }.
gog-install-resume-flags = { $title }'s install didn't finish, so --game finishes it. Leave out { $flags }.
gog-install-no-program = { $title } names no program to start. Pick one with: wineo setup { $name }
gog-install-new-native = { " " }(new native environment)
gog-install-new-windows = { " " }(new Windows environment)
gog-install-heading = Install { $title } ({ $id })
gog-install-finish-heading = Finish the interrupted install of { $title } ({ $id })
# $label is a product, $detail core's English, and $code a number.
gog-install-setup-stopped = Setting up { $title } stopped: { $label } failed ({ $detail }).
gog-install-not-started = { $label }'s installer stopped before installing anything (exit code { $code }).
gog-install-moved-aside = Moved your files aside where the game has files:
gog-install-kept-changed = Kept these files you changed, which the game no longer ships:
gog-install-overwrote = Overwrote these files that differed from the game's:
gog-install-finished = Finished the interrupted install of { $name }.
gog-install-installed = Installed { $title } as { $name }.
# $id is a GOG product id, for a product the plan has no label for.
gog-product-fallback = GOG product { $id }

## Review rows.

gog-review-environment = environment
gog-review-platform = platform
gog-review-language = language
gog-review-runner = runner
gog-review-arch = arch
gog-review-downloads = downloads
gog-review-gamemode = gamemode
gog-review-gamemode-off = off (not installed)
gog-review-unknown-version = unknown version
gog-review-offline = none, uses the packages already downloaded
gog-review-installed = installed
# $size is a size, like 3.2 GiB.
gog-review-estimate = about { $size } (an estimate)
gog-review-heroic = heroic
gog-review-prefix = prefix
gog-review-folder-state = folder state

## Listing.

gog-list-in-heroic = in Heroic
gog-list-imported = imported
gog-list-heroic-unreadable = Couldn't read Heroic's games: { $error }
gog-list-heroic-gog-unreadable = Couldn't read Heroic's GOG games: { $error }
gog-list-none = You don't own any GOG games.
gog-list-column-id = ID
gog-list-column-environment = ENVIRONMENT
gog-list-column-track = TRACK
gog-list-column-update = UPDATE

## Migrating from Heroic.

gog-migrate-dry-run = Dry run, nothing was migrated.
gog-migrate-needs-yes = Migrating without a terminal needs --yes.
gog-migrate-not-in-heroic = Heroic doesn't have GOG game { $id }.
gog-migrate-install-flags = Heroic has { $title } installed, so --game migrates it. Leave out { $flags }.
# $places are folders, joined.
gog-migrate-places =
    { $count ->
        [2] installed in two places: { $places }
       *[other] installed in { $count } places: { $places }
    }
# $conflict is gog-migrate-places.
gog-migrate-conflict = GOG game { $id } is { $conflict }.
gog-migrate-already = Already migrated. { $name } owns { $path }.
gog-migrate-needs-proton = { $title } needs a Proton runner. Get one with: wineo runners download ge-proton
gog-migrate-needs-wine = { $title } needs a Wine runner, and Heroic's { $runner } isn't installed in wineo.
gog-migrate-heading = Migrate { $title } ({ $id })
gog-migrate-migrated = Migrated { $title } as { $name }.
gog-migrate-heroic-note = Remove it from Heroic's library, without deleting its files, so both don't update it.
gog-migrate-no-games = Heroic has no GOG games.
gog-migrate-summary =
    { $total ->
        [one] Migrated { $done } of { $total } game.
       *[other] Migrated { $done } of { $total } games.
    }
gog-migrate-nothing = Nothing to migrate.
gog-migrate-already-summary = { $count } already migrated: { $names }
gog-migrate-needs-terminal = guided GOG migration needs a terminal; pass --game <id>, or --all --yes
gog-migrate-none = Heroic has no GOG games to migrate.
# $path is a game's folder.
gog-forgot = Forgot the GOG state of { $path }.
gog-forget-none = No GOG state is saved for { $path }.

## Private branches. $branch is a branch's name.

gog-password-stdin-empty = No password was given on standard input.
gog-password-empty = No password entered.
gog-branch-private-flag = Branch { $branch } is private. Give its password with --password-stdin.
# $command is the command that was run.
gog-branch-private-command = Branch { $branch } is private. Give its password with: { $command } --password-stdin

## The GOG questions. $count is how many games.

gog-which-game = Which GOG game?
gog-migrate-it = Migrate it?
gog-migrate-many =
    { $count ->
        [one] Migrate { $count } game?
       *[other] Migrate { $count } games?
    }
# $error is core's English.
gog-migrate-cant = Can't migrate: { $error }
gog-install-it = Install it?
gog-install-finish-it = Finish it?
# $label is the game's title.
gog-run-setup-window = { $label }'s installer didn't start. Run its own setup window?
# The labels a pasted login address and a password are typed after.
gog-login-address = Address
gog-password = Password
# $branch is a GOG build branch's name and $title the game's.
gog-branch-password = Branch { $branch } of { $title } is private. Password
