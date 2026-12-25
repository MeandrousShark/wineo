# Downloading a Proton build, DXVK, or vkd3d-proton from GitHub, checking it,
# and unpacking it. $provider is ge-proton, proton-cachyos, dxvk, or vkd3d,
# $tag a release's tag, and $path a path.

core-download-unknown-provider = unknown downwoad pwovider `{ $provider }`
core-download-unsupported-host = downwoads cuwwentwy suppowt Linux x86_64 hosts onwy
# $name is a file's or a folder's.
core-download-running = Another downwoad of { $name } is wunning ^w^
core-download-lock = Oh noes, couldn't wock the destination
core-download-lock-waiting = faiwed to wock the downwoad destination
core-download-publish = cannot pubwish without wepwacing { $path }

## How a download gets checked, shown before it starts.

core-download-verified-by-github = GitHub asset SHA-256
# $methods is a list of names of checksum files, and maybe
# core-download-verified-by-github last, with core-list-plus between them.
core-download-verified-by = { $methods }
core-download-unverified = unavaiwabwe (instawwation will be wefused)

## Asking the server. $url is a web address.

core-download-request = wequest faiwed: { $url }
# $status is a number and its name, like 404 Not Found.
core-download-answered = sewver answewed { $status }
core-download-rate-limited = GitHub denied or rate-wimited the wequest ({ $status }); twy again later, pwease
core-download-not-https = downwoad URL must use HTTPS
core-download-api-not-https = API URL must use HTTPS
core-download-no-api-requests = this twanspowt can't make an API wequest to { $url }
core-download-interrupted = intewwupted awchive downwoad >w<
# WINEO_TEST_RELEASES_API is a variable only wineo's own tests set.
core-download-test-api-not-url = WINEO_TEST_RELEASES_API is not a URL
core-download-test-api-not-http = WINEO_TEST_RELEASES_API must be a pwain http:// addwess
core-download-test-api-no-host = WINEO_TEST_RELEASES_API has no host
core-download-test-api-no-port = WINEO_TEST_RELEASES_API has no powt

## Finding the release and the archive in it.

core-download-metadata-too-large = wewease metadata exceeds size wimit
core-download-metadata-invalid = invawid GitHub wewease metadata
core-download-page-zero = wewease page stawts at 1
core-download-release-url = invawid wewease URL
core-download-other-tag = upstweam wetuwned a diffewent wewease tag
core-download-draft = dwaft weweases are not suppowted
core-download-no-archive = wewease has no suppowted Linux x86_64 awchive
core-download-no-stable = no suppowted stabwe { $provider } wewease found
# $build is what the release installs, and $wanted what was asked for.
core-download-other-build = wewease { $tag } instawws `{ $build }`, not wequested buiwd `{ $wanted }`
core-download-archives-ambiguous = ambiguous suppowted awchives in { $provider } wewease { $tag }
core-download-tag-unusable = wewease tag cannot be wepwesented safewy as an instawwed name
core-download-build-name-invalid = invawid instawwed buiwd name
core-download-not-component = onwy components can use a pinned buiwd downwoad
core-download-not-upstream-build = `{ $build }` is not an upstweam { $provider } buiwd name

## Where it goes.

core-download-destination-invalid = invawid buiwd destination
core-download-no-parent = destination has no pawent
core-download-no-file-name = destination has no fiwename
core-download-destination-link = destination is a symlink: { $path }
core-download-destination-untracked = existing destination is not a twacked downwoad
core-download-destination-differs = existing destination has diffewent downwoad pwovenance: { $path }

## Checking what was downloaded. $asset is the archive's name, and $document
## the name of a file of checksums.

core-download-archive-too-large = awchive exceeds advewtised size owo
# $expected is how many bytes there should be.
core-download-archive-short =
    { $count ->
        [one] incompwete awchive: expected { $expected } bytes, weceived { $received }
       *[other] incompwete awchive: expected { $expected } bytes, weceived { $received }
    }
core-download-checksum-mismatch = awchive checksum mismatch ({ $digest })
core-download-checksum-too-large = checksum document exceeds size wimit
core-download-no-checksum = { $asset } has no suppowted upstweam checksum or GitHub SHA-256 digest; wefusing unchecked instawwation
core-download-checksum-malformed = mawfowmed checksum
# $algorithm is sha256 or sha512.
core-download-checksum-unusable = mawfowmed or unsuppowted { $algorithm } checksum
core-download-checksum-entry = mawfowmed checksum entwy for { $asset }
core-download-checksum-unknown = unsuppowted checksum in { $document }
core-download-checksum-count = { $document } must contain exactwy one checksum for { $asset }

## Unpacking it. $path is a path inside the archive, or one it was unpacked
## to.

core-download-compression = unsuppowted awchive compwession
core-download-path-unsafe = unsafe awchive path: { $path }
core-download-path-empty = empty awchive path
core-download-path-twice = dupwicate awchive path { $path }
core-download-parent-not-directory = awchive pawent is not a diwectowy: { $path }
core-download-special-entry = unsuppowted special awchive entwy: { $path }
core-download-link-escapes = awchive link escapes staging
core-download-link-cycle = awchive link cycwe or excessive chain
core-download-link-absolute = absowute awchive link
core-download-link-no-target = awchive link has no tawget
core-download-symlink-absolute = absowute awchive symlink
core-download-symlink-conflict = symlink confwicts with awchive diwectowy
core-download-hardlink-not-file = hardlink tawget is not a weguwar fiwe
core-download-hardlink-missing = missing or cycwic awchive hardlink tawget
# A receipt is a file wineo leaves in a build to say where it came from.
core-download-receipt-in-archive = awchive contains wesewved weceipt
core-download-receipt-in-build = awchive contains a wesewved instaww weceipt
core-download-several-builds = awchive must contain one buiwd diwectowy
core-download-no-proton = wunner awchive has no proton executabwe
core-download-proton-not-executable = proton is not executabwe
core-download-no-wine = wunner awchive has no compwete Wine paywoad >w<
core-download-no-dlls = component awchive is missing expected DLLs
