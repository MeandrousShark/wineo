# GOG: logging in, installing, listing, and migrating from Heroic. $title is
# a game's title, $id its GOG id, and $name an environment.

gog-game = GOG game { $id }
gog-login-needs-terminal = Signin' aboard GOG needs a terminal at the helm.
gog-login-browser = Sign aboard GOG in yer browser. If she won't open, sail to:
gog-login-copy-address = Then copy the address o' the page ye land on.
gog-login-no-address = Nary an address entered.
gog-logged-in = Signed aboard GOG as { $name }.
gog-logged-in-account = Signed aboard GOG as account { $id }.
gog-login-plain-text = no keyring aboard, so the login be tucked away in plain text in { $path }
gog-logout-none = No GOG login was tucked away.
gog-logout-removed = Threw the GOG login overboard.
gog-logout-owned-removed = Threw the list o' owned games for account { $id } overboard.
# $error is core's English.
gog-extras-skipped-playtime = Passed over GOG playtime: { $error }
gog-extras-skipped-both = Passed over GOG playtime an' art: { $error }
gog-extras-failed = Couldn't haul in GOG playtime an' art: { $error }

## Installing.

gog-install-canceled = Install belayed.
gog-install-dry-run = A dry run, nothin' was brought aboard.
gog-install-needs-yes = Installin' without a terminal at the helm needs --yes.
gog-install-bad-id = { $id } ain't a GOG game id.
gog-install-already-owns = Already aboard. { $name } lays claim to { $path }.
gog-install-already = Already aboard as { $name }.
# $flags are flags, joined.
gog-install-native-flags = { $title } comes aboard native, so leave off { $flags }.
gog-install-resume-flags = { $title }'s install never finished, so --game finishes it. Leave off { $flags }.
gog-install-no-program = { $title } don't say which program to fire up. Pick one with: wineo setup { $name }
gog-install-new-native = { " " }(fresh native environment)
gog-install-new-windows = { " " }(new Windows environment, fresh built)
gog-install-heading = Bring { $title } aboard ({ $id })
gog-install-finish-heading = Finish loadin' { $title } ({ $id })
# $label is a product, $detail core's English, and $code a number.
gog-install-setup-stopped = Riggin' { $title } stopped: { $label } ran aground ({ $detail }).
gog-install-not-started = { $label }'s installer stopped before bringin' anythin' aboard (exit code { $code }).
gog-install-moved-aside = Moved yer files aside where the game has files o' its own:
gog-install-kept-changed = Kept these files ye changed, which the game no longer carries:
gog-install-overwrote = Wrote over these files that differed from the game's:
gog-install-finished = Finished loadin' { $name }.
gog-install-installed = Brought { $title } aboard as { $name }.
# $id is a GOG product id, for a product the plan has no label for.
gog-product-fallback = GOG wares { $id }

## Review rows.

gog-review-environment = environment
gog-review-platform = platform
gog-review-language = language
gog-review-runner = runner
gog-review-arch = arch
gog-review-downloads = downloads
gog-review-gamemode = gamemode
gog-review-gamemode-off = nay (not aboard)
gog-review-unknown-version = version unknown to all
gog-review-offline = nary a one, uses the packages already hauled down
gog-review-installed = installed
# $size is a size, like 3.2 GiB.
gog-review-estimate = about { $size } (a rough reckonin')
gog-review-heroic = heroic
gog-review-prefix = prefix
gog-review-folder-state = folder state

## Listing.

gog-list-in-heroic = in Heroic's hold
gog-list-imported = hauled in
gog-list-heroic-unreadable = Couldn't make out Heroic's games: { $error }
gog-list-heroic-gog-unreadable = Couldn't make out Heroic's GOG games: { $error }
gog-list-none = Ye don't own any GOG games, matey.
gog-list-column-id = ID
gog-list-column-environment = ENVIRONMENT
gog-list-column-track = TRACK
gog-list-column-update = UPDATE

## Migrating from Heroic.

gog-migrate-dry-run = A dry run, nothin' changed ships.
gog-migrate-needs-yes = Changin' ships without a terminal at the helm needs --yes.
gog-migrate-not-in-heroic = Heroic ain't got GOG game { $id }.
gog-migrate-install-flags = Heroic has { $title } aboard, so --game moves it over. Leave off { $flags }.
# $places are folders, joined.
gog-migrate-places =
    { $count ->
        [2] aboard in two places: { $places }
       *[other] aboard in { $count } places: { $places }
    }
# $conflict is gog-migrate-places.
gog-migrate-conflict = GOG game { $id } be { $conflict }.
gog-migrate-already = Already moved over. { $name } lays claim to { $path }.
gog-migrate-needs-proton = { $title } needs a Proton runner. Haul one down with: wineo runners download ge-proton
gog-migrate-needs-wine = { $title } needs a Wine runner, an' Heroic's { $runner } ain't aboard wineo.
gog-migrate-heading = Move { $title } over ({ $id })
gog-migrate-migrated = Moved { $title } over as { $name }.
gog-migrate-heroic-note = Strike it from Heroic's library, without scuttlin' its files, so they don't both refit it.
gog-migrate-no-games = Heroic has no GOG games aboard.
gog-migrate-summary =
    { $total ->
        [one] Moved { $done } o' { $total } game over.
       *[other] Moved { $done } o' { $total } games over.
    }
gog-migrate-nothing = Nothin' to move over.
gog-migrate-already-summary = { $count } already moved over: { $names }
gog-migrate-needs-terminal = a guided GOG move needs a terminal at the helm; pass --game <id>, or --all --yes
gog-migrate-none = Heroic has no GOG games to move over.
# $path is a game's folder.
gog-forgot = Forgot the GOG log o' { $path }.
gog-forget-none = No GOG log be kept for { $path }.

## Private branches. $branch is a branch's name.

gog-password-stdin-empty = Nary a password came in on standard input.
gog-password-empty = Nary a password entered.
gog-branch-private-flag = Branch { $branch } be a secret one. Hand over its password with --password-stdin.
# $command is the command that was run.
gog-branch-private-command = Branch { $branch } be a secret one. Hand over its password with: { $command } --password-stdin

## The GOG questions. $count is how many games.

gog-which-game = Which GOG game, then?
gog-migrate-it = Move it over?
gog-migrate-many =
    { $count ->
        [one] Move { $count } game over?
       *[other] Move { $count } games over?
    }
# $error is core's English.
gog-migrate-cant = Can't move it over: { $error }
gog-install-it = Bring it aboard?
gog-install-finish-it = Finish loadin' it?
# $label is the game's title.
gog-run-setup-window = { $label }'s installer never got under way. Run its own setup window?
# The labels a pasted login address and a password are typed after.
gog-login-address = Address from yer browser
gog-password = Secret word
# $branch is a GOG build branch's name and $title the game's.
gog-branch-password = Branch { $branch } of { $title } be private. Secret word
