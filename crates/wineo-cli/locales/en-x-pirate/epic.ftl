# Epic: logging in, installing, and listing, through Legendary. $app is an
# Epic game id, $title a game's title, and $name an environment.

epic-login-needs-terminal = Signin' aboard Epic needs a terminal at the helm.
epic-dry-run-unchanged = Dry run only, so nothin' got changed.
epic-login-browser = Sign aboard Epic in yer browser. If she won't open, sail to:
epic-login-paste = Then paste what the page shows, or just its authorizationCode.
epic-login-no-code = Nary a code entered.
epic-logged-in = Signed aboard Epic as { $name }.
epic-logout-removed = Threw the Epic login overboard.
epic-logout-none = No Epic login was tucked away.
# $id is the id as typed, in quotes.
epic-bad-id = { $id } ain't an Epic game id.
# $error is core's English.
epic-art-skipped = Passed over Epic art: { $error }
epic-finish-install = Finish the install with: wineo import epic --game { $app }
# $size is a size, like 3.2 GiB, or update-version-unknown.
epic-size-plus-dlc = { $size } an' { $count } DLC besides
epic-downloading = Haulin' down
epic-repairing = Patchin' up
epic-downloading-of = Haulin' down { $index } o' { $total }
epic-repairing-of = Patchin' up { $index } o' { $total }
epic-stalled =
    No headway on the download for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. She keeps tryin'; press Ctrl+C to stop, an' run the same command again to pick up where ye left off.
epic-forgot = Forgot Epic game { $app }. Its files still lie in { $path }.

## Listing.

epic-list-failed = Ran aground: { $error }
epic-dry-run-not-fetched = A dry run, so the owned Epic games weren't fetched aboard.
epic-dry-run-not-refreshed = A dry run, so the list weren't freshened.
epic-saved-list-no-legendary = Legendary ain't aboard, so this be the saved list.
# $error is core's English, a sentence.
epic-saved-list-python = { $error } This be the saved list.
epic-list-none = Ye don't own any Epic games, matey.
epic-state-unfinished = half-built
epic-state-downloaded = hauled down
epic-reason-third-party = not to be had: another launcher minds it
epic-reason-no-windows = not to be had: no Windows build
epic-reason-needs-linking = not to be had: needs an account with another launcher

## Legendary. $version is its version.

epic-legendary-not-found = Couldn't find the Legendary wineo just hauled down.
epic-dry-run-not-asked = A dry run, so wineo didn't ask or haul down anythin'.
epic-legendary-needs-yes = Haulin' down Legendary needs a terminal at the helm, or --yes to agree to it.
epic-legendary-downloading = Haulin' down Legendary { $version }...
epic-legendary-downloaded = Hauled down Legendary { $version }.

## The Epic questions.

# $version is the Legendary wineo downloads, and $megabytes its size.
epic-legendary-question = Epic be needin' Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Haul it down?
epic-install-it = Bring it aboard?
epic-install-finish-it = Finish loadin' it?
# The label a pasted login code is typed after.
epic-login-code = Code ye were given
