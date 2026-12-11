# Artwork: art set, list, fetch, rm, and key, and the art new and import
# fetch. $kind is an art kind as typed, like cover; $spot an environment or
# environment.target; $name an environment.

art-set = Hung { $kind } on { $spot }
art-removed = Took { $kind } down from { $spot }
art-canceled = Belayed.

## API keys. $service is a service's name, like SteamGridDB, and $var the
## variable that overrides its saved key.

art-key-rejected = SteamGridDB turned the key away
art-key-overridden = { $var } be set and beats the saved key
art-key-removed = Threw the { $service } key overboard
art-key-none-saved = No { $service } key was tucked away
art-key-not-entered = nary a key entered
art-key-saved = Tucked away the { $service } key in the keyring
art-key-plain-text = no keyring aboard, so the key be tucked away in plain text in { $path }
art-no-key = run `wineo art key` so ye can fetch art from SteamGridDB
# $error is core's English.
art-key-failed = { $error }, passin' over the art

## Fetching. $asset and $id are SteamGridDB ids, $term a search, and $game
## a game's name.

art-desktop-not-updated = library.toml can't be read. The desktop entries for `{ $name }` weren't refitted.
art-app-id-invalid = Bad app_id: that ain't a number.
art-no-steam-game = SteamGridDB knows no game for Steam app { $app_id }
art-fetched = { $kind }: fetched SteamGridDB { $asset } aboard
art-fetch-skipped = { $kind }: passed over, it already has art
art-fetch-none-found = { $kind }: not a thing found
art-asset-not-found = asset { $asset } ain't among this game's { $kind } art
art-no-games = no SteamGridDB games be matchin' `{ $term }`
art-review-searching = Art from SteamGridDB, searchin' for "{ $term }":
art-review-game = { "  " }{ $number }. { $name }, game { $id }
art-review-game-picked = { "  " }{ $number }. { $name }, game { $id } <- would be picked on its own
art-fetch-failed = art fetch ran aground: { $error }
art-picked-top = { $name }: art from SteamGridDB game { $id }, { $game }, fetched aboard
art-skipped = Passed over the art. Fetch it later with: wineo art fetch { $name } --search <term>
art-pick-needs-terminal = pickin' a game needs a terminal at the helm, pass --game instead

## art list. $path and $used are art files.

art-list-game = { $name } (SteamGridDB game { $game })
art-list-none = { "  " }{ $kind }  nary a one
art-ignored-recorded = { $path } passed over, { $used } be the one on record
art-ignored-precedence = { $path } passed over, { $used } comes first
art-missing = { $path } has gone missin'
art-unknown-target = art for a target nobody knows, `{ $target }`
art-source-steamgriddb = SteamGridDB { $asset }
art-source-manual = by hand, from { $original }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-unrecorded = not on record

## Picking a SteamGridDB game. $term is the search.

art-pick-which = Which game be it?
art-pick-search-again = Hunt fer somethin' else
art-pick-skip = None o' these, pass over the art
art-pick-no-matches = No SteamGridDB games answer to `{ $term }`.
# The label each service's key is typed after.
art-key-ask-steamgriddb = SteamGridDB API key to the chest
art-key-ask-steam = Steam Web API key to the chest
