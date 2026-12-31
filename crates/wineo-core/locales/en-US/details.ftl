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
