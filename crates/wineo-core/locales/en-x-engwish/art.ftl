# A game's artwork: its icon, and the grid, hero, and logo images Steam shows.
# icon, grid, hero, and logo are the names people type.

core-art-unknown-kind = expected icon, grid, hero, or logo, got `{ $kind }`
core-art-stage = faiwed to cweate a staging fowder in { $path }
core-art-create-for = faiwed to cweate awt diwectowy for { $path }
core-art-copy = faiwed to copy { $path }
core-art-publish = cannot pubwish without wepwacing { $path }

## art.toml, which records where a game's art came from. $key is a name in
## it, like icon or targets.game.icon.

core-art-out-of-range = `{ $key }` is out of range: { $id }
# $names is a list of file names, like icon.png.
core-art-file-name = `{ $key }.file` must be one of { $names }
core-art-one-source = `{ $key }` needs exactwy one of `steamgriddb`, `manual`, `gog`, and `epic`

## SteamGridDB, a website of artwork, and downloading an image. $url is a web
## address, and $status a number like 404.

core-art-steamgriddb-no-game = SteamGridDB has no game for Steam app { $steam_id }
# $asset is an image's number there, and $formats image formats, like PNG,
# JPEG, or WebP.
core-art-asset-format = asset { $asset } is not a { $formats } image
core-art-steamgriddb-status = SteamGridDB answewed with status { $status }
core-art-steamgriddb-key = SteamGridDB wejected the key
core-art-steamgriddb-url = bad API URL
core-art-steamgriddb-unreadable = SteamGridDB sent an unweadabwe answer: { $error }
# $errors is a list of what SteamGridDB said, in English.
core-art-steamgriddb-refused = SteamGridDB wefused the wequest: { $errors }
# $most is a size, like 32 MiB.
core-art-too-large = { $url } is wawger than { $most }
core-art-download-status = the downwoad answewed with status { $status }
core-art-download-read = faiwed to downwoad { $url }: { $error }
