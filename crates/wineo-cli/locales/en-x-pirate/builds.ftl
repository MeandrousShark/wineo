# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = passed over, { $reason }
builds-none = No { $component } builds aboard. Unpack one into { $dir }
runners-alias = another name for
runners-none = No runners aboard. Unpack one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } carries a different build)
runners-different-two = ({ $first } an' { $second } carry different builds)
runners-different-many = ({ $rest }, an' { $last } carry different builds)
runners-unknown-version = version nobody knows

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = castin' off needs a terminal at the helm or --yes; nothin' was cast off
remove-build-canceled = Belayed. Nothin' was cast off.
remove-build-runner-removed = Cast off runner { $name } ({ $freed } freed up)
remove-build-removed = Cast off { $component } build { $name } ({ $freed } freed up)

## Downloading. $provider is a family, like GE-Proton or DXVK, $command a
## wineo command, and $path a folder.

download-canceled = Haulin' down belayed
download-deprecated = download be an old spellin'; use { $replacement }
download-elsewhere = { $provider } gets hauled down with wineo { $command }.
download-more = More releases further on: { $command }
# $received and $total are sizes, like 320 MiB.
download-progress = Hauled down { $received } / { $total }
download-verifying = Checkin' the haul
download-extracting = Unpackin' the build
download-installed = Brought aboard in { $path }
download-already-installed = Already aboard in { $path }
download-latest-picks-up = Environments set to `latest` pick this up at their next reckonin'.
download-unpinned-can-select = New environments, and ones not nailed down, can pick this release.
download-asset = { "  " }asset: { $asset } ({ $size })
# $verification is core's English.
download-verification = { "  " }checked by: { $verification }
download-destination = { "  " }bound for: { $path }

## runners update, dxvk update, and vkd3d update. $name and $installed are
## builds, $names several joined, and $provider a family, like GE-Proton.

build-update-nothing = Nothin' to refit.
build-update-download-failed = Couldn't haul down { $name }: { $error }
build-update-installed = Brought aboard { $names }.
build-update-already = Already aboard: { $names }.
build-update-downloading = Haulin' down { $name }
build-update-canceled = Refit belayed
build-update-up-to-date = shipshape ({ $installed })
build-update-available = { $installed } -> { $available } ({ $size })
# $error is core's English, and $command what downloads the family.
build-update-not-installed = { $error }. Haul it down with wineo { $command }.
build-update-check-failed = Couldn't check on { $provider }: { $error }
build-update-check-summary =
    { $total ->
        [one] Couldn't check on { $failed } o' { $total } family: { $names }.
       *[other] Couldn't check on { $failed } o' { $total } families: { $names }.
    }
build-update-update-summary =
    { $total ->
        [one] Couldn't refit { $failed } o' { $total } family: { $names }.
       *[other] Couldn't refit { $failed } o' { $total } families: { $names }.
    }
# $commands are removal commands, joined.
build-update-unused =
    { $count ->
        [one] Nobody sails with { $names } now. Cast it off with { $commands }.
       *[other] Nobody sails with { $names } now. Cast 'em off with { $commands }.
    }
download-needs-terminal = a guided haul needs a terminal at the helm; use { $commands }
download-unguided-all = `wineo runners download <provider>`, `wineo dxvk download`, or else `wineo vkd3d download`

## Picking a release to download. $provider is a tool's name, like
## GE-Proton, and $error core's English.

download-which-tool = What would ye haul down?
download-tool-label = Which tool
download-list-failed = Couldn't chart the releases: { $error }
download-releases = { $provider } releases on offer:
# $page counts from 1.
download-releases-page = { $provider } releases on offer (page { $page }):
download-release-label = Which release
# $release is the release's row.
download-latest-row = { $release }  [freshest]
download-more-choice = show more
download-next-page = Next page over
download-previous-page = Page afore
download-this-release = Haul down this release?
download-failed = Haulin' it down came to grief: { $error }

## Questions about builds. $size is how much room it takes.

remove-build-runner-question = Cast off runner { $name } ({ $size })?
# $component is DXVK or vkd3d-proton.
remove-build-question = Cast off { $component } build { $name } ({ $size })?
external-runners-question = Sail with the Proton and Wine builds from Steam, Heroic, and Lutris too?

## Moving every environment from one runner to another. $from and $to are
## runner names, $names environment names joined with commas, and $error
## core's English.

runners-switch-moved =
    { $count ->
        [one] Moved { $count } environment aboard { $to }.
       *[other] Moved { $count } environments aboard { $to }.
    }
runners-switch-running =
    { $count ->
        [one] { $count } be under sail and was passed over: { $names }
       *[other] { $count } be under sail and were passed over: { $names }
    }
runners-switch-none = No environments sail with { $from }.
runners-switch-refused = { $name } stays aboard { $from }: { $error }
runners-switch-changed = { $name } no longer sails with { $from }, so it was passed over.
runners-switch-warned = { $name } sailed over to { $to }, but: { $error }
