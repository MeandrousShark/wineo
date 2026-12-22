# Epic: logging in, installing, and listing, through Legendary. $app is an
# Epic game id, $title a game's title, and $name an environment.

epic-login-needs-terminal = Presenting thyself to Epic needeth a terminal.
epic-dry-run-unchanged = Dry run, nought was changed.
epic-login-browser = Present thyself to Epic in thy browser. If it doth not open, go to:
epic-login-paste = Then paste what the page showeth, or only its authorizationCode.
epic-login-no-code = No code was entered.
epic-logged-in = Presented thyself to Epic as { $name }.
epic-logout-removed = Banished the Epic login.
epic-logout-none = No Epic login was inscribed.
# $id is the id as typed, in quotes.
epic-bad-id = { $id } is not an Epic game id.
# $error is core's English.
epic-art-skipped = Passed by Epic art: { $error }
epic-finish-install = End the cut-short install with: wineo import epic --game { $app }
# $size is a size, like 3.2 GiB, or update-version-unknown.
epic-size-plus-dlc = { $size } besides { $count } DLC
epic-downloading = Fetching
epic-repairing = Making whole
epic-downloading-of = Fetching { $index } of { $total }
epic-repairing-of = Making whole { $index } of { $total }
epic-stalled = No progress in the fetching for { $minutes } minutes. It keepeth trying; press Ctrl+C to cease, and run the same command again to resume.
epic-forgot = Let go of Epic game { $app }. Its files are still in { $path }.

## Listing.

epic-list-failed = Hath failed: { $error }
epic-dry-run-not-fetched = Dry run, so the owned Epic games were not fetched.
epic-dry-run-not-refreshed = Dry run, so the list was not freshened.
epic-saved-list-no-legendary = Legendary is not brought hither, so this is the inscribed list.
# $error is core's English, a sentence.
epic-saved-list-python = { $error } This is the inscribed list.
epic-list-none = Thou dost not own any Epic games.
epic-state-unfinished = unended
epic-state-downloaded = fetched
epic-reason-third-party = not to be had: another launcher ruleth it
epic-reason-no-windows = not to be had: no build for Windows
epic-reason-needs-linking = not to be had: needeth an account at another launcher

## Legendary. $version is its version.

epic-legendary-not-found = Could not find the Legendary wineo just fetched.
epic-dry-run-not-asked = Dry run, so wineo did not ask or fetch anything.
epic-legendary-needs-yes = Fetching Legendary needeth a terminal, or --yes to agree to it.
epic-legendary-downloading = Fetching Legendary { $version }...
epic-legendary-downloaded = Fetched Legendary { $version }.

## The Epic questions.

# $version is the Legendary wineo downloads, and $megabytes its size.
epic-legendary-question = Epic needeth Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Fetch it?
epic-install-it = Bring it hither?
epic-install-finish-it = End it?
# The label a pasted login code is typed after.
epic-login-code = Cipher
