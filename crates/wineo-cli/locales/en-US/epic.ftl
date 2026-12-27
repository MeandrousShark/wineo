# Epic: logging in, installing, and listing, through Legendary. $app is an
# Epic game id, $title a game's title, and $name an environment.

epic-login-needs-terminal = Logging in to Epic needs a terminal.
epic-dry-run-unchanged = Dry run, nothing was changed.
epic-login-browser = Log in to Epic in your browser. If it doesn't open, go to:
epic-login-paste = Then paste what the page shows, or only its authorizationCode.
epic-login-no-code = No code entered.
epic-logged-in = Logged in to Epic as { $name }.
epic-logout-removed = Removed the Epic login.
epic-logout-none = No Epic login was saved.
# $id is the id as typed, in quotes.
epic-bad-id = { $id } isn't an Epic game id.
# $error is core's English.
epic-art-skipped = Skipped Epic art: { $error }
epic-finish-install = Finish the interrupted install with: wineo import epic --game { $app }
# $size is a size, like 3.2 GiB, or update-version-unknown.
epic-size-plus-dlc = { $size } plus { $count } DLC
epic-downloading = Downloading
epic-repairing = Repairing
epic-downloading-of = Downloading { $index } of { $total }
epic-repairing-of = Repairing { $index } of { $total }
epic-stalled =
    No download progress for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keeps trying; press Ctrl+C to stop, and run the same command again to resume.
epic-forgot = Forgot Epic game { $app }. Its files are still in { $path }.

## Listing.

epic-list-failed = Failed: { $error }
epic-dry-run-not-fetched = Dry run, so the owned Epic games weren't fetched.
epic-dry-run-not-refreshed = Dry run, so the list wasn't refreshed.
epic-saved-list-no-legendary = Legendary isn't installed, so this is the saved list.
# $error is core's English, a sentence.
epic-saved-list-python = { $error } This is the saved list.
epic-list-none = You don't own any Epic games.
epic-state-unfinished = unfinished
epic-state-downloaded = downloaded
epic-reason-third-party = unavailable: another launcher manages it
epic-reason-no-windows = unavailable: no Windows build
epic-reason-needs-linking = unavailable: needs an account at another launcher

## Legendary. $version is its version.

epic-legendary-not-found = Couldn't find the Legendary wineo just downloaded.
epic-dry-run-not-asked = Dry run, so wineo didn't ask or download anything.
epic-legendary-needs-yes = Downloading Legendary needs a terminal, or --yes to agree to it.
epic-legendary-downloading = Downloading Legendary { $version }...
epic-legendary-downloaded = Downloaded Legendary { $version }.

## The Epic questions.

# $version is the Legendary wineo downloads, and $megabytes its size.
epic-legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Download it?
epic-install-it = Install it?
epic-install-finish-it = Finish it?
# The label a pasted login code is typed after.
epic-login-code = Code
