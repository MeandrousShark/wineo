# Looking up a game's description, genres, and rating online. Each says why one
# request failed.

core-details-not-https = game details are only asked for over HTTPS
# $status is a number and its name, like 500 Internal Server Error.
core-details-answered = the server answered { $status }
core-details-too-slow = the server took too long to answer
core-details-too-large = the server's answer is too large
core-details-other-server = the server redirected to another server
core-details-redirects = the server redirected too many times
# $reason is the system's own words, in English.
core-details-cut-off = the connection failed: { $reason }
# WINEO_TEST_DETAILS_API is a variable only wineo's own tests set.
core-details-test-address = WINEO_TEST_DETAILS_API must be a plain http:// address
core-details-malformed = the server's answer isn't in the form wineo expects
core-details-left-out = the server's answer leaves this game out
# $result is Steam's own number for what happened.
core-details-result = the server answered with result { $result } for this game

# wineo's own genres, each on its own in a list or a filter.
core-genre-action = Action
core-genre-adventure = Adventure
core-genre-rpg = Role-playing
core-genre-strategy = Strategy
core-genre-simulation = Simulation
core-genre-sports = Sports
core-genre-racing = Racing
core-genre-casual = Casual
core-genre-indie = Indie
core-genre-mmo = Massively multiplayer
core-genre-shooter = Shooter
core-genre-platformer = Platformer
core-genre-puzzle = Puzzle
core-genre-fighting = Fighting
core-genre-hack-and-slash = Hack and slash
core-genre-arcade = Arcade
core-genre-music = Music
core-genre-visual-novel = Visual novel
core-genre-horror = Horror
core-genre-survival = Survival
