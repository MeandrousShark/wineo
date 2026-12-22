# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = passed by, { $reason }
builds-none = No { $component } builds brought hither. Unfold one into { $dir }
runners-alias = nickname
runners-none = No runners brought hither. Unfold one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } hath a different build)
runners-different-two = ({ $first } and { $second } bear different builds)
runners-different-many = ({ $rest }, and { $last } bear different builds)
runners-unknown-version = version none can tell

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = remove requireth a terminal or --yes; nought was banished
remove-build-canceled = Forborne. Nought was banished.
remove-build-runner-removed = Banished runner { $name } ({ $freed } freed)
remove-build-removed = Banished { $component } build { $name } ({ $freed } freed)

## Downloading. $provider is a family, like GE-Proton or DXVK, $command a
## wineo command, and $path a folder.

download-canceled = Fetch forborne
download-deprecated = download is outworn; employ { $replacement }
download-elsewhere = { $provider } fetcheth with wineo { $command }.
download-more = Further releases: { $command }
# $received and $total are sizes, like 320 MiB.
download-progress = Fetched { $received } / { $total }
download-verifying = Proving the fetch
download-extracting = Unfolding build
download-installed = Brought hither in { $path }
download-already-installed = Already brought hither in { $path }
download-latest-picks-up = Environments set to `latest` take this up at their next reckoning.
download-unpinned-can-select = New and unheld environments can choose this release.
download-asset = { "  " }asset: { $asset } ({ $size })
# $verification is core's English.
download-verification = { "  " }proof: { $verification }
download-destination = { "  " }resting place: { $path }

## runners update, dxvk update, and vkd3d update. $name and $installed are
## builds, $names several joined, and $provider a family, like GE-Proton.

build-update-nothing = Nought to mend.
build-update-download-failed = Could not fetch { $name }: { $error }
build-update-installed = Brought hither { $names }.
build-update-already = Already brought hither: { $names }.
build-update-downloading = Fetching { $name }
build-update-canceled = Mending forborne
build-update-up-to-date = abreast ({ $installed })
build-update-available = { $installed } -> { $available } ({ $size })
# $error is core's English, and $command what downloads the family.
build-update-not-installed = { $error }. Fetch it with wineo { $command }.
build-update-check-failed = Could not look upon { $provider }: { $error }
build-update-check-summary =
    { $total ->
        [one] Could not look upon { $failed } of { $total } family: { $names }.
       *[other] Could not look upon { $failed } of { $total } families: { $names }.
    }
build-update-update-summary =
    { $total ->
        [one] Could not mend { $failed } of { $total } family: { $names }.
       *[other] Could not mend { $failed } of { $total } families: { $names }.
    }
# $commands are removal commands, joined.
build-update-unused =
    { $count ->
        [one] Nought serveth { $names } now. Banish it with { $commands }.
       *[other] Nought serveth { $names } now. Banish them with { $commands }.
    }
download-needs-terminal = guided download needeth a terminal; employ { $commands }
download-unguided-all = either `wineo runners download <provider>`, `wineo dxvk download`, or `wineo vkd3d download`

## Picking a release to download. $provider is a tool's name, like
## GE-Proton, and $error core's English.

download-which-tool = What wouldst thou fetch?
download-tool-label = Instrument
download-list-failed = Could not list releases: { $error }
download-releases = Releases of { $provider }:
# $page counts from 1.
download-releases-page = Releases of { $provider } (page { $page }):
download-release-label = Edition
# $release is the release's row.
download-latest-row = { $release }  [newest]
download-more-choice = further
download-next-page = Proceed a page
download-previous-page = Turn back a page
download-this-release = Fetch this release?
download-failed = The fetch hath failed: { $error }

## Questions about builds. $size is how much room it takes.

remove-build-runner-question = Banish runner { $name } ({ $size })?
# $component is DXVK or vkd3d-proton.
remove-build-question = Banish { $component } build { $name } ({ $size })?
external-runners-question = Employ Proton and Wine builds from Steam, Heroic, and Lutris too?

## Moving every environment from one runner to another. $from and $to are
## runner names, $names environment names joined with commas, and $error
## core's English.

runners-switch-moved =
    { $count ->
        [one] Carried { $count } environment to { $to }.
       *[other] Carried { $count } environments to { $to }.
    }
runners-switch-running =
    { $count ->
        [one] { $count } runneth still and was passed by: { $names }
       *[other] { $count } run still and were passed by: { $names }
    }
runners-switch-none = No environment serveth { $from }.
runners-switch-refused = { $name } stayeth on { $from }: { $error }
runners-switch-changed = { $name } no longer serveth { $from }, so it was passed by.
runners-switch-warned = { $name } carried to { $to }, but: { $error }
