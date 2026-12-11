# Artwork: art set, list, fetch, rm, and key, and the art new and import
# fetch. $kind is an art kind as typed, like cover; $spot an environment or
# environment.target; $name an environment.

art-set = Set { $kind } for { $spot }
art-removed = Removed { $kind } from { $spot }
art-canceled = Canceled.

## API keys. $service is a service's name, like SteamGridDB, and $var the
## variable that overrides its saved key.

art-key-rejected = SteamGridDB rejected the key
art-key-overridden = { $var } is set and overrides the saved key
art-key-removed = Removed the { $service } key
art-key-none-saved = No { $service } key was saved
art-key-not-entered = no key entered
art-key-saved = Saved the { $service } key to the keyring
art-key-plain-text = no keyring, so the key is stored in plain text in { $path }
art-no-key = run `wineo art key` to fetch art from SteamGridDB
# $error is core's English.
art-key-failed = { $error }, skipping art

## Fetching. $asset and $id are SteamGridDB ids, $term a search, and $game
## a game's name.

art-desktop-not-updated = library.toml can't be read. The desktop entries for `{ $name }` weren't updated.
art-app-id-invalid = Invalid app_id: not a number.
art-no-steam-game = SteamGridDB has no game for Steam app { $app_id }
art-fetched = { $kind }: fetched SteamGridDB { $asset }
art-fetch-skipped = { $kind }: skipped, it already has art
art-fetch-none-found = { $kind }: nothing found
art-asset-not-found = asset { $asset } is not among this game's { $kind } art
art-no-games = no SteamGridDB games match `{ $term }`
art-review-searching = Art from SteamGridDB, searching "{ $term }":
art-review-game = { "  " }{ $number }. { $name }, game { $id }
art-review-game-picked = { "  " }{ $number }. { $name }, game { $id } <- would be picked automatically
art-fetch-failed = art fetch failed: { $error }
art-picked-top = { $name }: art from SteamGridDB game { $id }, { $game }
art-skipped = Skipped art. Fetch later with: wineo art fetch { $name } --search <term>
art-pick-needs-terminal = picking a game needs a terminal, pass --game instead

## art list. $path and $used are art files.

art-list-game = { $name } (SteamGridDB game { $game })
art-list-none = { "  " }{ $kind }  none
art-ignored-recorded = { $path } ignored, { $used } is recorded
art-ignored-precedence = { $path } ignored, { $used } takes precedence
art-missing = { $path } is missing
art-unknown-target = art for unknown target `{ $target }`
art-source-steamgriddb = SteamGridDB { $asset }
art-source-manual = manual, from { $original }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-unrecorded = unrecorded

## Picking a SteamGridDB game. $term is the search.

art-pick-which = Which game is it?
art-pick-search-again = Search for something else
art-pick-skip = None of these, skip art
art-pick-no-matches = No SteamGridDB games match `{ $term }`.
# The label each service's key is typed after.
art-key-ask-steamgriddb = SteamGridDB API key
art-key-ask-steam = Steam Web API key
