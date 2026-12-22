# Artwork: art set, list, fetch, rm, and key, and the art new and import
# fetch. $kind is an art kind as typed, like cover; $spot an environment or
# environment.target; $name an environment.

art-set = Lay { $kind } upon { $spot }
art-removed = Banished { $kind } from { $spot }
art-canceled = Forborne.

## API keys. $service is a service's name, like SteamGridDB, and $var the
## variable that overrides its saved key.

art-key-rejected = SteamGridDB spurned the key
art-key-overridden = { $var } is set and overrideth the saved key
art-key-removed = Banished the { $service } key
art-key-none-saved = No { $service } key was inscribed
art-key-not-entered = no key was given
art-key-saved = Inscribed the { $service } key unto the keyring
art-key-plain-text = no keyring, so the key lieth in plain text in { $path }
art-no-key = run `wineo art key` so thou mayst fetch art from SteamGridDB
# $error is core's English.
art-key-failed = { $error }, passing art by

## Fetching. $asset and $id are SteamGridDB ids, $term a search, and $game
## a game's name.

art-desktop-not-updated = library.toml could not be perused. The desktop entries for `{ $name }` were not mended.
art-app-id-invalid = Unfit app_id: not a number.
art-no-steam-game = SteamGridDB hath no game for Steam app { $app_id }
art-fetched = { $kind }: SteamGridDB { $asset } hath been fetched
art-fetch-skipped = { $kind }: passed by, it already hath art
art-fetch-none-found = { $kind }: nought was found
art-asset-not-found = asset { $asset } is not to be found among this game's { $kind } art
art-no-games = no SteamGridDB games suit `{ $term }`
art-review-searching = Art from SteamGridDB, seeking "{ $term }":
art-review-game = { "  " }{ $number }. { $name }, game { $id }
art-review-game-picked = { "  " }{ $number }. { $name }, game { $id } <- would be chosen of its own accord
art-fetch-failed = Could not fetch art: { $error }
art-picked-top = { $name }: art hath come from SteamGridDB game { $id }, { $game }
art-skipped = Passed by art. Fetch hereafter with: wineo art fetch { $name } --search <term>
art-pick-needs-terminal = choosing a game doth need a terminal, so pass --game instead

## art list. $path and $used are art files.

art-list-game = { $name } (SteamGridDB game { $game })
art-list-none = { "  " }{ $kind }  nought
art-ignored-recorded = { $path } is disregarded, { $used } is writ down
art-ignored-precedence = { $path } is disregarded, { $used } taketh precedence
art-missing = { $path } is gone astray
art-unknown-target = art for a target none can tell `{ $target }`
art-source-steamgriddb = SteamGridDB { $asset }
art-source-manual = by hand, from { $original }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-unrecorded = nowhere writ

## Picking a SteamGridDB game. $term is the search.

art-pick-which = Which game be it?
art-pick-search-again = Seek for something else
art-pick-skip = Nought of these, pass art by
art-pick-no-matches = No SteamGridDB games suit `{ $term }`.
# The label each service's key is typed after.
art-key-ask-steamgriddb = key unto the SteamGridDB API
art-key-ask-steam = key unto the Steam Web API
