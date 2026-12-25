# Files core couldn't use, and what its lists, statistics, themes, and
# desktop entries say. $path is a whole path, shown as it is, and $error is the
# system's or a parser's own words unless a comment says otherwise.

## What couldn't be done with a file or a folder. The system's own words come
## after it.

core-app-read = failed to read { $path }
core-app-inspect = failed to inspect { $path }
core-app-create = failed to create { $path }
core-app-resolve = failed to resolve { $path }
core-app-write = failed to write { $path }
core-app-remove = failed to remove { $path }
core-app-restore = failed to restore { $path }
core-app-rotate = failed to rotate { $path }
core-app-open = failed to open { $path }
core-app-lock = failed to lock { $path }
core-app-clear = failed to clear { $path }

## What an environment's report says.

core-app-steam-not-found = Steam isn't found
core-app-steam-library = Steam's library at { $path } isn't available
core-app-winetricks-log = warning: cannot read winetricks log for { $name }: { $error }

# The dxvk or vkd3d line. $asked is what the config says: latest, or a build's
# name. $build is the build that latest picks.
core-app-component-pending = { $asked }, will be installed on the next launch
core-app-component-picked = { $asked } ({ $build })
core-app-component-picked-pending = { $asked } ({ $build }), will be installed on the next launch
core-app-component-none = { $asked } (nothing installed)
core-app-component-none-pending = { $asked } (nothing installed), will be installed on the next launch

## Statistics and desktop entries.

# $line is a line's number.
core-app-stats-line = skipping unreadable line { $line } in { $path }: { $error }
# $error is wineo's own.
core-app-desktop-art = art for { $target } could not be read, so its icon was left as it is: { $error }

## Why a theme file can't be used.

core-app-theme-file-name = the file name isn't a usable theme id
core-app-theme-version = unsupported schema_version { $version }
# $reason is the parser's own words.
core-app-theme-line = line { $line }: { $reason }
# $role is a color's name in the file.
core-app-theme-color = { $role }: use #rrggbb
