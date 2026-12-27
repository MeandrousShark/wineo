# Epic: logging in, installing, and listing, through Legendary. $app is an
# Epic game id, $title a game's title, and $name an environment.

epic-login-needs-terminal = Logging in to Epic needs a tewminal.
epic-dry-run-unchanged = Dwy wun, nothing was changed :3
epic-login-browser = Log in to Epic in your bwowser. If it doesn't open, go to:
epic-login-paste = Then paste what the page shows, or onwy its authorizationCode.
epic-login-no-code = No code entewed >.<
epic-logged-in = Logged in to Epic as { $name } :3
epic-logout-removed = Wemoved the Epic login.
epic-logout-none = No Epic login was saved.
# $id is the id as typed, in quotes.
epic-bad-id = { $id } isn't an Epic game id.
# $error is core's English.
epic-art-skipped = Skipped Epic awt: { $error }
epic-finish-install = Finish the intewwupted instaww with: wineo import epic --game { $app }
# $size is a size, like 3.2 GiB, or update-version-unknown.
epic-size-plus-dlc = { $size } pwus { $count } DLC
epic-downloading = Downwoading
epic-repairing = Wepaiwing
epic-downloading-of = Downwoading { $index } of { $total }
epic-repairing-of = Wepaiwing { $index } of { $total }
epic-stalled =
    No downwoad pwogwess for { $minutes ->
        [one] { $minutes } minute
       *[other] { $minutes } minutes
    }. It keeps twying; pwess Ctrl+C to stop, and wun the same command again to wesume owo
epic-forgot = Fowgot Epic game { $app }. Its fiwes are still in { $path }.

## Listing.

epic-list-failed = Faiwed: { $error }
epic-dry-run-not-fetched = Dwy wun, so the owned Epic games weren't fetched.
epic-dry-run-not-refreshed = Dwy wun, so the wist wasn't wefweshed.
epic-saved-list-no-legendary = Legendary isn't instawwed, so this is the saved wist owo
# $error is core's English, a sentence.
epic-saved-list-python = { $error } This is the saved wist.
epic-list-none = You don't own any Epic games owo
epic-state-unfinished = unfinished
epic-state-downloaded = downwoaded
epic-reason-third-party = unavaiwabwe: another wauncher manages it
epic-reason-no-windows = unavaiwabwe: no Windows buiwd
epic-reason-needs-linking = unavaiwabwe: needs an account at another wauncher

## Legendary. $version is its version.

epic-legendary-not-found = Oh noes, couldn't find the Legendary wineo just downwoaded.
epic-dry-run-not-asked = Dwy wun, so wineo didn't ask or downwoad anything.
epic-legendary-needs-yes = Downwoading Legendary needs a tewminal, or --yes to agwee to it.
epic-legendary-downloading = Downwoading Legendary { $version }...
epic-legendary-downloaded = Downwoaded Legendary { $version } :3

## The Epic questions.

# $version is the Legendary wineo downloads, and $megabytes its size.
epic-legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, fwom its GitHub weweases). Downwoad it?
epic-install-it = Instaww it?
epic-install-finish-it = Finish it?
# The label a pasted login code is typed after.
epic-login-code = Code
