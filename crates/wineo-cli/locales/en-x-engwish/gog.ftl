# GOG: logging in, installing, listing, and migrating from Heroic. $title is
# a game's title, $id its GOG id, and $name an environment.

gog-game = GOG game { $id }
gog-login-needs-terminal = Oh noes, logging in to GOG needs a tewminal.
gog-login-browser = Log in to GOG in your bwowser. If it doesn't open, go to:
gog-login-copy-address = Then pwease copy the addwess of the page you land on.
gog-login-no-address = No addwess entewed >w<
gog-logged-in = Logged in to GOG as { $name } :3
gog-logged-in-account = Logged in to GOG as account { $id } ^w^
gog-login-plain-text = no keywing, so the login is stowed in pwain text in { $path }
gog-logout-none = No GOG login was kept safe.
gog-logout-removed = Wemoved the GOG login.
gog-logout-owned-removed = Wemoved the owned-games wist for account { $id }.
# $error is core's English.
gog-extras-skipped-playtime = Skipped GOG pwaytime: { $error }
gog-extras-skipped-both = Skipped GOG pwaytime and awt: { $error }
gog-extras-failed = Couldn't impowt GOG pwaytime and awt: { $error }

## Installing.

gog-install-canceled = Instaww cancewed.
gog-install-dry-run = Dwy wun, nothing was instawwed ^w^
gog-install-needs-yes = Instawwing without a tewminal needs --yes.
gog-install-bad-id = { $id } isn't a GOG game id.
gog-install-already-owns = Awweady instawwed. { $name } owns { $path }.
gog-install-already = Awweady instawwed as { $name }.
# $flags are flags, joined.
gog-install-native-flags = { $title } instawws nativewy, so leave out { $flags }.
gog-install-resume-flags = { $title }'s instaww didn't finish, so --game finishes it. Leave out { $flags }.
gog-install-no-program = { $title } names no pwogwam to stawt. Pick one with: wineo setup { $name }
gog-install-new-native = { " " }(new native enviwonment)
gog-install-new-windows = { " " }(new Windows enviwonment)
gog-install-heading = Instaww { $title } ({ $id })
gog-install-finish-heading = Finish the intewwupted instaww of { $title } ({ $id })
# $label is a product, $detail core's English, and $code a number.
gog-install-setup-stopped = Setting up { $title } stopped: { $label } faiwed ({ $detail }).
gog-install-not-started = { $label }'s instawwer stopped befowe instawwing anything (exit code { $code }) ;w;
gog-install-moved-aside = Wemoved your fiwes aside where the game has fiwes:
gog-install-kept-changed = Kept these fiwes you changed, which the game no longer ships:
gog-install-overwrote = Overwrote these fiwes that diffewed fwom the game's:
gog-install-finished = Yay, finished the intewwupted instaww of { $name }.
gog-install-installed = Instawwed { $title } as { $name } :3
# $id is a GOG product id, for a product the plan has no label for.
gog-product-fallback = GOG pwoduct { $id }

## Review rows.

gog-review-environment = enviwonment
gog-review-platform = pwatfowm
gog-review-language = wanguage
gog-review-runner = wunner
gog-review-arch = awch
gog-review-downloads = downwoads
gog-review-gamemode = gamemode
gog-review-gamemode-off = off (not instawwed)
gog-review-unknown-version = dunno vewsion
gog-review-offline = none, uses the packages awweady downwoaded
gog-review-installed = instawwed
# $size is a size, like 3.2 GiB.
gog-review-estimate = about { $size } (an estimate)
gog-review-heroic = heroic
gog-review-prefix = pwefix
gog-review-folder-state = fowder state

## Listing.

gog-list-in-heroic = in Heroic
gog-list-imported = impowted
gog-list-heroic-unreadable = Couldn't wead the games in Heroic: { $error }
gog-list-heroic-gog-unreadable = Couldn't wead the GOG games in Heroic: { $error }
gog-list-none = You don't own any GOG games owo
gog-list-column-id = ID
gog-list-column-environment = ENVIWONMENT
gog-list-column-track = TWACK
gog-list-column-update = UPDATE

## Migrating from Heroic.

gog-migrate-dry-run = Dwy wun, nothing was migwated ^w^
gog-migrate-needs-yes = Migwating without a tewminal needs --yes.
gog-migrate-not-in-heroic = Oh noes, Heroic doesn't have GOG game { $id }.
gog-migrate-install-flags = Heroic has { $title } instawwed, so --game migwates it. Leave out { $flags }.
# $places are folders, joined.
gog-migrate-places =
    { $count ->
        [2] instawwed in two pwaces: { $places }
       *[other] instawwed in { $count } pwaces: { $places }
    }
# $conflict is gog-migrate-places.
gog-migrate-conflict = GOG game { $id } is { $conflict }.
gog-migrate-already = Awweady migwated. { $name } owns { $path }.
gog-migrate-needs-proton = { $title } needs a Proton wunner. Get one with: wineo runners download ge-proton
gog-migrate-needs-wine = { $title } needs a Wine wunner, and the { $runner } fwom Heroic isn't instawwed in wineo.
gog-migrate-heading = Migwate { $title } ({ $id })
gog-migrate-migrated = Migwated { $title } as { $name } :3
gog-migrate-heroic-note = Wemove it fwom the wibwawy in Heroic, without deweting its fiwes, so both don't update it.
gog-migrate-no-games = Heroic has no GOG games owo
gog-migrate-summary =
    { $total ->
        [one] Migwated { $done } of { $total } game.
       *[other] Migwated { $done } of { $total } games.
    }
gog-migrate-nothing = Nothing to migwate.
gog-migrate-already-summary = { $count } awweady migwated: { $names }
gog-migrate-needs-terminal = guided GOG migwation needs a tewminal; pass --game <id>, or --all --yes
gog-migrate-none = Heroic has no GOG games to migwate.
# $path is a game's folder.
gog-forgot = Fowgot the GOG state of { $path }.
gog-forget-none = No GOG state is kept safe for { $path }.

## Private branches. $branch is a branch's name.

gog-password-stdin-empty = No passwowd was given on standawd input.
gog-password-empty = No passwowd entewed.
gog-branch-private-flag = Bwanch { $branch } is pwivate. Give its passwowd with --password-stdin.
# $command is the command that was run.
gog-branch-private-command = Bwanch { $branch } is pwivate. Give its passwowd with: { $command } --password-stdin

## The GOG questions. $count is how many games.

gog-which-game = Which GOG game?
gog-migrate-it = Migwate it?
gog-migrate-many =
    { $count ->
        [one] Migwate { $count } game?
       *[other] Migwate { $count } games?
    }
# $error is core's English.
gog-migrate-cant = Can't migwate: { $error }
gog-install-it = Instaww it?
gog-install-finish-it = Finish it?
# $label is the game's title.
gog-run-setup-window = { $label }'s instawwer didn't stawt. Wun its own setup window?
# The labels a pasted login address and a password are typed after.
gog-login-address = Addwess
gog-password = Passwowd
# $branch is a GOG build branch's name and $title the game's.
gog-branch-password = Bwanch { $branch } of { $title } is pwivate. Passwowd
