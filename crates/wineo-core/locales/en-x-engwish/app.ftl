# Files core couldn't use, and what its lists, statistics, themes, and
# desktop entries say. $path is a whole path, shown as it is, and $error is the
# system's or a parser's own words unless a comment says otherwise.

## What an environment's report says.

core-app-steam-not-found = Steam isn't found
core-app-steam-library = Steam's wibwawy at { $path } isn't avaiwabwe
core-app-winetricks-log = wawning: cannot wead winetricks log for { $name }: { $error }

# The dxvk or vkd3d line. $asked is what the config says: latest, or a build's
# name. $build is the build that latest picks.
core-app-component-pending = { $asked }, will be instawwed on the next waunch
core-app-component-picked = { $asked } ({ $build })
core-app-component-picked-pending = { $asked } ({ $build }), will be instawwed on the next waunch
core-app-component-none = { $asked } (nothing instawwed)
core-app-component-none-pending = { $asked } (nothing instawwed), will be instawwed on the next waunch

## Statistics and desktop entries.

# $line is a line's number.
core-app-stats-line = skipping unweadabwe line { $line } in { $path }: { $error }
# $error is wineo's own.
core-app-desktop-art = awt for { $target } could not be wead, so its icon was left as it is: { $error }

## Why a theme file can't be used.

core-app-theme-file-name = the fiwe name isn't a usabwe theme id
core-app-theme-version = unsuppowted schema_version { $version }
# $reason is the parser's own words.
core-app-theme-line = line { $line }: { $reason }
# $role is a color's name in the file.
core-app-theme-color = { $role }: use #rrggbb
