# GOG itself: the account, its games, and what Heroic says about them.

## A request to GOG that failed. $reason is one of the core-gog-reason
## messages below.

core-gog-request-failed =
    { $request ->
        [setup] GOG client setup failed: { $reason }
        [token] GOG token request failed: { $reason }
        [owned] GOG owned games request failed: { $reason }
        [owned-ids] GOG owned products request failed: { $reason }
        [product] GOG product request failed: { $reason }
        [link] GOG download link request failed: { $reason }
        [builds] GOG build list request failed: { $reason }
        [playtime] GOG playtime request failed: { $reason }
        [game-art] GOG artwork request failed: { $reason }
        [profile] GOG profile request failed: { $reason }
        [download] GOG file download failed: { $reason }
        [checksum] GOG checksum request failed: { $reason }
        [cache] GOG download cache failed: { $reason }
        [repository] GOG build manifest request failed: { $reason }
        [depot-manifest] GOG depot manifest request failed: { $reason }
        [dependencies] GOG redistributables request failed: { $reason }
        [secure-link] GOG secure link request failed: { $reason }
       *[chunk] GOG chunk download failed: { $reason }
    }

core-gog-reason-connect = can't reach GOG
core-gog-reason-timeout = GOG didn't answer in time
core-gog-reason-request = the request didn't go through
core-gog-reason-invalid-grant = GOG no longer accepts this login
core-gog-reason-unauthorized = GOG rejected the login
core-gog-reason-rate-limited = GOG is limiting requests
# $status is an HTTP status, like 404.
core-gog-reason-status = GOG answered with status { $status }
core-gog-reason-body = GOG's answer couldn't be read
core-gog-reason-too-large = GOG's answer is too large
core-gog-reason-json = GOG's answer isn't valid JSON
core-gog-reason-malformed = GOG's answer isn't shaped as expected
core-gog-reason-untrusted-link = the download link doesn't point at GOG
core-gog-reason-canceled = the download was canceled
# $error is the system's own words.
core-gog-reason-disk = a cached file couldn't be read or written: { $error }
core-gog-reason-wrong-size = the file doesn't match its expected size
core-gog-reason-unknown-size = GOG's download server didn't say how large the file is
core-gog-reason-wrong-checksum = the file doesn't match GOG's checksum
core-gog-reason-wrong-range = GOG's download server sent the wrong part of the file

## What was pasted after logging in isn't a login.

core-gog-paste-empty = Nothing was pasted.
core-gog-paste-not-a-login = That isn't the address GOG's login ended on, or a login code.
core-gog-paste-no-code = That address has no login code. Log in again and paste the address you land on.

## Heroic, another launcher. $origin is which kind of it: native, flatpak, or
## folder, one whose folder was picked by hand. $folder is a path.

# Which Heroic a game is moved from. $others is a list of the two messages
# below it.
core-gog-heroic-note =
    { $origin ->
        [native] native ({ $folder }), also listed by { $others }
        [flatpak] Flatpak ({ $folder }), also listed by { $others }
       *[folder] Heroic ({ $folder }), also listed by { $others }
    }
core-gog-heroic-other =
    { $origin ->
        [native] native Heroic
        [flatpak] Flatpak Heroic
       *[folder] Heroic
    }
core-gog-heroic-other-at =
    { $origin ->
        [native] native Heroic ({ $folder })
        [flatpak] Flatpak Heroic ({ $folder })
       *[folder] Heroic ({ $folder })
    }

# The folders a game is listed at, for a sentence of a front end's. $places is a
# list of core-gog-heroic-place.
core-gog-heroic-places = { $places }
core-gog-heroic-place =
    { $origin ->
        [native] { $folder } (native Heroic)
        [flatpak] { $folder } (Flatpak Heroic)
       *[folder] { $folder } (Heroic)
    }
