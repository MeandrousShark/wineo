# Looking up a game's description, genres, and rating online. Each says why one
# request failed.

core-details-not-https = game detaiws are onwy asked fow ovew HTTPS
# $status is a number and its name, like 500 Internal Server Error.
core-details-answered = the sewvew answewed { $status }
core-details-too-slow = the sewvew took too wong to answew
core-details-too-large = the sewvew's answew is too wawge
core-details-other-server = the sewvew wediwected to anothew sewvew
core-details-redirects = the sewvew wediwected too many times
# $reason is the system's own words, in English.
core-details-cut-off = the connection faiwed: { $reason }
# WINEO_TEST_DETAILS_API is a variable only wineo's own tests set.
core-details-test-address = WINEO_TEST_DETAILS_API must be a pwain http:// addwess
core-details-malformed = the sewvew's answew isn't in the fowm wineo expects
core-details-left-out = the sewvew's answew weaves this game out
# $result is Steam's own number for what happened.
core-details-result = the sewvew answewed with wesuwt { $result } fow this game
