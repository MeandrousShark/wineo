# Artwork: art set, list, fetch, rm, and key, and the art new and import
# fetch. $kind is an art kind as typed, like cover; $spot an environment or
# environment.target; $name an environment.

art-set = Set { $kind } for { $spot } :3
art-removed = Wemoved { $kind } fwom { $spot }
art-canceled = Cancewed.

## API keys. $service is a service's name, like SteamGridDB, and $var the
## variable that overrides its saved key.

art-key-rejected = SteamGridDB wejected the key
art-key-overridden = { $var } is set and ovewwides the key kept safe
art-key-removed = Wemoved the { $service } key
art-key-none-saved = No { $service } key was kept safe
art-key-not-entered = no key entewed
art-key-saved = Kept the { $service } key safe in the keywing
art-key-plain-text = no keywing, so the key is stowed in pwain text in { $path }
art-no-key = wun `wineo art key` to fetch awt fwom SteamGridDB
# $error is core's English.
art-key-failed = { $error }, skipping awt

## Fetching. $asset and $id are SteamGridDB ids, $term a search, and $game
## a game's name.

art-desktop-not-updated = library.toml can't be wead. The desktop entwies for `{ $name }` weren't updated.
art-app-id-invalid = Invawid app_id: not a number.
art-no-steam-game = Oh noes, SteamGridDB has no game for Steam app { $app_id }
art-fetched = { $kind }: fetched SteamGridDB { $asset } :3
art-fetch-skipped = { $kind }: skipped, it awweady has awt owo
art-fetch-none-found = { $kind }: nothing found ;w;
art-asset-not-found = asset { $asset } is not among this game's { $kind } awt
art-no-games = no SteamGridDB games match `{ $term }`
art-review-searching = Awt fwom SteamGridDB, seawching "{ $term }":
art-review-game = { "  " }{ $number }. { $name }, game { $id }
art-review-game-picked = { "  " }{ $number }. { $name }, game { $id } <- would be picked automaticawwy
art-fetch-failed = awt fetch faiwed: { $error }
art-picked-top = { $name }: awt fwom SteamGridDB game { $id }, { $game }
art-skipped = Skipped awt. Fetch later with: wineo art fetch { $name } --search <term>
art-pick-needs-terminal = picking a game needs a tewminal, pass --game instead

## art list. $path and $used are art files.

art-list-game = { $name } (SteamGridDB game { $game })
art-list-none = { "  " }{ $kind }  none
art-ignored-recorded = { $path } ignowed, { $used } is wecowded
art-ignored-precedence = { $path } ignowed, { $used } takes pwecedence
art-missing = { $path } is missing
art-unknown-target = awt for unknown tawget `{ $target }`
art-source-steamgriddb = SteamGridDB { $asset }
art-source-manual = manual, fwom { $original }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-unrecorded = unwecowded

## Picking a SteamGridDB game. $term is the search.

art-pick-which = Which game is it?
art-pick-search-again = Seawch for something ewse
art-pick-skip = None of these, skip awt
art-pick-no-matches = No SteamGridDB games match `{ $term }`.
# The label each service's key is typed after.
art-key-ask-steamgriddb = SteamGridDB API key
art-key-ask-steam = Steam Web API key
