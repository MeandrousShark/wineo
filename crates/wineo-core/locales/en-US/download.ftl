# Downloading a Proton build, DXVK, or vkd3d-proton from GitHub, checking it,
# and unpacking it. $provider is ge-proton, proton-cachyos, dxvk, or vkd3d,
# $tag a release's tag, and $path a path.

core-download-unknown-provider = unknown download provider `{ $provider }`
core-download-unsupported-host = downloads currently support Linux x86_64 hosts only
# $name is a file's or a folder's.
core-download-running = Another download of { $name } is running.
core-download-lock = couldn't lock the destination
core-download-lock-waiting = failed to lock the download destination
core-download-publish = cannot publish without replacing { $path }

## How a download gets checked, shown before it starts.

core-download-verified-by-github = GitHub asset SHA-256
# $methods is a list of names of checksum files, and maybe
# core-download-verified-by-github last, with core-list-plus between them.
core-download-verified-by = { $methods }
core-download-unverified = unavailable (installation will be refused)

## Asking the server. $url is a web address.

core-download-request = request failed: { $url }
# $status is a number and its name, like 404 Not Found.
core-download-answered = server answered { $status }
core-download-rate-limited = GitHub denied or rate-limited the request ({ $status }); try again later
core-download-not-https = download URL must use HTTPS
core-download-api-not-https = API URL must use HTTPS
core-download-no-api-requests = this transport can't make an API request to { $url }
core-download-interrupted = interrupted archive download
# WINEO_TEST_RELEASES_API is a variable only wineo's own tests set.
core-download-test-api-not-url = WINEO_TEST_RELEASES_API is not a URL
core-download-test-api-not-http = WINEO_TEST_RELEASES_API must be a plain http:// address
core-download-test-api-no-host = WINEO_TEST_RELEASES_API has no host
core-download-test-api-no-port = WINEO_TEST_RELEASES_API has no port

## Finding the release and the archive in it.

core-download-metadata-too-large = release metadata exceeds size limit
core-download-metadata-invalid = invalid GitHub release metadata
core-download-page-zero = release page starts at 1
core-download-release-url = invalid release URL
core-download-other-tag = upstream returned a different release tag
core-download-draft = draft releases are not supported
core-download-no-archive = release has no supported Linux x86_64 archive
core-download-no-stable = no supported stable { $provider } release found
# $build is what the release installs, and $wanted what was asked for.
core-download-other-build = release { $tag } installs `{ $build }`, not requested build `{ $wanted }`
core-download-archives-ambiguous = ambiguous supported archives in { $provider } release { $tag }
core-download-tag-unusable = release tag cannot be represented safely as an installed name
core-download-build-name-invalid = invalid installed build name
core-download-not-component = only components can use a pinned build download
core-download-not-upstream-build = `{ $build }` is not an upstream { $provider } build name

## Where it goes.

core-download-destination-invalid = invalid build destination
core-download-no-parent = destination has no parent
core-download-no-file-name = destination has no filename
core-download-destination-link = destination is a symlink: { $path }
core-download-destination-untracked = existing destination is not a tracked download
core-download-destination-differs = existing destination has different download provenance: { $path }

## Checking what was downloaded. $asset is the archive's name, and $document
## the name of a file of checksums.

core-download-archive-too-large = archive exceeds advertised size
# $expected is how many bytes there should be.
core-download-archive-short =
    { $count ->
        [one] incomplete archive: expected { $expected } bytes, received { $received }
       *[other] incomplete archive: expected { $expected } bytes, received { $received }
    }
core-download-checksum-mismatch = archive checksum mismatch ({ $digest })
core-download-checksum-too-large = checksum document exceeds size limit
core-download-no-checksum = { $asset } has no supported upstream checksum or GitHub SHA-256 digest; refusing unchecked installation
core-download-checksum-malformed = malformed checksum
# $algorithm is sha256 or sha512.
core-download-checksum-unusable = malformed or unsupported { $algorithm } checksum
core-download-checksum-entry = malformed checksum entry for { $asset }
core-download-checksum-unknown = unsupported checksum in { $document }
core-download-checksum-count = { $document } must contain exactly one checksum for { $asset }

## Unpacking it. $path is a path inside the archive, or one it was unpacked
## to.

core-download-compression = unsupported archive compression
core-download-path-unsafe = unsafe archive path: { $path }
core-download-path-empty = empty archive path
core-download-path-twice = duplicate archive path { $path }
core-download-parent-not-directory = archive parent is not a directory: { $path }
core-download-special-entry = unsupported special archive entry: { $path }
core-download-link-escapes = archive link escapes staging
core-download-link-cycle = archive link cycle or excessive chain
core-download-link-absolute = absolute archive link
core-download-link-no-target = archive link has no target
core-download-symlink-absolute = absolute archive symlink
core-download-symlink-conflict = symlink conflicts with archive directory
core-download-hardlink-not-file = hardlink target is not a regular file
core-download-hardlink-missing = missing or cyclic archive hardlink target
# A receipt is a file wineo leaves in a build to say where it came from.
core-download-receipt-in-archive = archive contains reserved receipt
core-download-receipt-in-build = archive contains a reserved install receipt
core-download-several-builds = archive must contain one build directory
core-download-no-proton = runner archive has no proton executable
core-download-proton-not-executable = proton is not executable
core-download-no-wine = runner archive has no complete Wine payload
core-download-no-dlls = component archive is missing expected DLLs
