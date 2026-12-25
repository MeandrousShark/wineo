# GOG itself: the account, its games, and what Heroic says about them.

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
