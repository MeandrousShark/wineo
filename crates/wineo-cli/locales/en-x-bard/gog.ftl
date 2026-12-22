# GOG: logging in, installing, listing, and migrating from Heroic. $title is
# a game's title, $id its GOG id, and $name an environment.

gog-game = GOG game { $id }
gog-login-needs-terminal = Presenting thyself to GOG needeth a terminal.
gog-login-browser = Present thyself to GOG in thy browser. If it doth not open, go to:
gog-login-copy-address = Then quill the address of the page thou landest on.
gog-login-no-address = No address was entered.
gog-logged-in = Presented thyself to GOG as { $name }.
gog-logged-in-account = Presented thyself to GOG as account { $id }.
gog-login-plain-text = no keyring, so the login is kept in plain text in { $path }
gog-logout-none = No GOG login was inscribed.
gog-logout-removed = Banished the GOG login.
gog-logout-owned-removed = Banished the owned-games list for account { $id }.
# $error is core's English.
gog-extras-skipped-playtime = Passed by GOG playtime: { $error }
gog-extras-skipped-both = Passed by GOG playtime and art: { $error }
gog-extras-failed = Could not welcome in GOG playtime and art: { $error }

## Installing.

gog-install-canceled = The install was forborne.
gog-install-dry-run = Dry run, nought was brought hither.
gog-install-needs-yes = Bringing hither without a terminal needeth --yes.
gog-install-bad-id = { $id } is not a GOG game id.
gog-install-already-owns = Already brought hither. { $name } owneth { $path }.
gog-install-already = Already brought hither as { $name }.
# $flags are flags, joined.
gog-install-native-flags = { $title } is brought hither natively, so leave out { $flags }.
gog-install-resume-flags = { $title }'s install did not end, so --game endeth it. Leave out { $flags }.
gog-install-no-program = { $title } nameth no program to start. Choose one with: wineo setup { $name }
gog-install-new-native = { " " }(newly forged native environment)
gog-install-new-windows = { " " }(newly forged Windows environment)
gog-install-heading = Bring hither { $title } ({ $id })
gog-install-finish-heading = End the cut-short install of { $title } ({ $id })
# $label is a product, $detail core's English, and $code a number.
gog-install-setup-stopped = Setting up { $title } ceased: { $label } hath failed ({ $detail }).
gog-install-not-started = { $label }'s installer ceased ere bringing anything hither (exit code { $code }).
gog-install-moved-aside = Moved thy files aside where the game hath files:
gog-install-kept-changed = Kept these files thou changedst, which the game no longer shippeth:
gog-install-overwrote = Writ over these files that differed from the game's:
gog-install-finished = Ended the cut-short install of { $name }.
gog-install-installed = Brought hither { $title } as { $name }.
# $id is a GOG product id, for a product the plan has no label for.
gog-product-fallback = Product { $id } of GOG

## Review rows.

gog-review-environment = environment
gog-review-platform = platform
gog-review-language = language
gog-review-runner = runner
gog-review-arch = arch
gog-review-downloads = downloads
gog-review-gamemode = gamemode
gog-review-gamemode-off = nay (not brought hither)
gog-review-unknown-version = version none can tell
gog-review-offline = nought, useth the packages already fetched
gog-review-installed = installed
# $size is a size, like 3.2 GiB.
gog-review-estimate = about { $size } (a reckoning)
gog-review-heroic = heroic
gog-review-prefix = prefix
gog-review-folder-state = folder state

## Listing.

gog-list-in-heroic = within Heroic
gog-list-imported = welcomed in
gog-list-heroic-unreadable = Could not read Heroic's games: { $error }
gog-list-heroic-gog-unreadable = Could not read Heroic's GOG games: { $error }
gog-list-none = Thou dost not own any GOG games.
gog-list-column-id = ID
gog-list-column-environment = ENVIRONMENT
gog-list-column-track = TRACK
gog-list-column-update = UPDATE

## Migrating from Heroic.

gog-migrate-dry-run = Dry run, nought was transplanted.
gog-migrate-needs-yes = Transplanting without a terminal needeth --yes.
gog-migrate-not-in-heroic = Heroic hath not GOG game { $id }.
gog-migrate-install-flags = Heroic hath { $title } brought hither, so --game transplanteth it. Leave out { $flags }.
# $places are folders, joined.
gog-migrate-places =
    { $count ->
        [2] brought hither in two places: { $places }
       *[other] brought hither in { $count } places: { $places }
    }
# $conflict is gog-migrate-places.
gog-migrate-conflict = GOG game { $id } lieth { $conflict }.
gog-migrate-already = Already transplanted. { $name } owneth { $path }.
gog-migrate-needs-proton = { $title } needeth a Proton runner. Fetch one with: wineo runners download ge-proton
gog-migrate-needs-wine = { $title } needeth a Wine runner, and Heroic's { $runner } is not brought hither in wineo.
gog-migrate-heading = Transplant { $title } ({ $id })
gog-migrate-migrated = Transplanted { $title } as { $name }.
gog-migrate-heroic-note = Banish it from Heroic's library, without destroying its files, so that both do not mend it.
gog-migrate-no-games = Heroic hath no GOG games.
gog-migrate-summary =
    { $total ->
        [one] Transplanted { $done } of { $total } game.
       *[other] Transplanted { $done } of { $total } games.
    }
gog-migrate-nothing = Nought to transplant.
gog-migrate-already-summary = { $count } already transplanted: { $names }
gog-migrate-needs-terminal = guided GOG migration needeth a terminal; pass --game <id>, or --all --yes
gog-migrate-none = Heroic hath no GOG games to transplant.
# $path is a game's folder.
gog-forgot = Let go of the GOG state of { $path }.
gog-forget-none = No GOG state is inscribed for { $path }.

## Private branches. $branch is a branch's name.

gog-password-stdin-empty = No watchword was given on standard input.
gog-password-empty = No watchword entered.
gog-branch-private-flag = Branch { $branch } lieth behind a watchword. Give its watchword with --password-stdin.
# $command is the command that was run.
gog-branch-private-command = Branch { $branch } lieth behind a watchword. Give its watchword with: { $command } --password-stdin

## The GOG questions. $count is how many games.

gog-which-game = Which GOG game wouldst thou have?
gog-migrate-it = Transplant it?
gog-migrate-many =
    { $count ->
        [one] Transplant { $count } game?
       *[other] Transplant { $count } games?
    }
# $error is core's English.
gog-migrate-cant = Cannot transplant: { $error }
gog-install-it = Bring it hither?
gog-install-finish-it = End it?
# $label is the game's title.
gog-run-setup-window = { $label }'s installer did not start. Wilt thou set its own setup window on?
# The labels a pasted login address and a password are typed after.
gog-login-address = Whereabouts
gog-password = Watchword
# $branch is a GOG build branch's name and $title the game's.
gog-branch-password = Branch { $branch } of { $title } lieth behind a watchword. Watchword
