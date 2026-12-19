# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = skipped, { $reason }
builds-none = No { $component } builds installed. Extract one into { $dir }
runners-alias = alias
runners-none = No runners installed. Extract one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } has a different build)
runners-different-two = ({ $first } and { $second } have different builds)
runners-different-many = ({ $rest }, and { $last } have different builds)
runners-unknown-version = unknown version

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = remove requires a terminal or --yes; nothing was removed
remove-build-canceled = Canceled. Nothing was removed.
remove-build-runner-removed = Removed runner { $name } ({ $freed } freed)
remove-build-removed = Removed { $component } build { $name } ({ $freed } freed)

## Downloading. $provider is a family, like GE-Proton or DXVK, $command a
## wineo command, and $path a folder.

download-canceled = Download canceled
download-deprecated = download is deprecated; use { $replacement }
download-elsewhere = { $provider } downloads with wineo { $command }.
download-more = More releases: { $command }
# $received and $total are sizes, like 320 MiB.
download-progress = Downloaded { $received } / { $total }
download-verifying = Verifying download
download-extracting = Extracting build
download-installed = Installed in { $path }
download-already-installed = Already installed in { $path }
download-latest-picks-up = Environments set to `latest` pick this up at their next reconciliation.
download-unpinned-can-select = New and unpinned environments can select this release.
download-asset = { "  " }asset: { $asset } ({ $size })
# $verification is core's English.
download-verification = { "  " }verification: { $verification }
download-destination = { "  " }destination: { $path }

## runners update, dxvk update, and vkd3d update. $name and $installed are
## builds, $names several joined, and $provider a family, like GE-Proton.

build-update-nothing = Nothing to update.
build-update-download-failed = Couldn't download { $name }: { $error }
build-update-installed = Installed { $names }.
build-update-already = Already installed: { $names }.
build-update-downloading = Downloading { $name }
build-update-canceled = Update canceled
build-update-up-to-date = up to date ({ $installed })
build-update-available = { $installed } -> { $available } ({ $size })
# $error is core's English, and $command what downloads the family.
build-update-not-installed = { $error }. Download it with wineo { $command }.
build-update-check-failed = Couldn't check { $provider }: { $error }
build-update-check-summary =
    { $total ->
        [one] Couldn't check { $failed } of { $total } family: { $names }.
       *[other] Couldn't check { $failed } of { $total } families: { $names }.
    }
build-update-update-summary =
    { $total ->
        [one] Couldn't update { $failed } of { $total } family: { $names }.
       *[other] Couldn't update { $failed } of { $total } families: { $names }.
    }
# $commands are removal commands, joined.
build-update-unused =
    { $count ->
        [one] Nothing uses { $names } now. Remove it with { $commands }.
       *[other] Nothing uses { $names } now. Remove them with { $commands }.
    }
download-needs-terminal = guided download needs a terminal; use { $commands }
download-unguided-all = `wineo runners download <provider>`, `wineo dxvk download`, or `wineo vkd3d download`

## Picking a release to download. $provider is a tool's name, like
## GE-Proton, and $error core's English.

download-which-tool = What would you like to download?
download-tool-label = Tool
download-list-failed = Couldn't list releases: { $error }
download-releases = { $provider } releases:
# $page counts from 1.
download-releases-page = { $provider } releases (page { $page }):
download-release-label = Release
# $release is the release's row.
download-latest-row = { $release }  [latest]
download-more-choice = more
download-next-page = Next page
download-previous-page = Previous page
download-this-release = Download this release?
download-failed = Download failed: { $error }

## Questions about builds. $size is how much room it takes.

remove-build-runner-question = Remove runner { $name } ({ $size })?
# $component is DXVK or vkd3d-proton.
remove-build-question = Remove { $component } build { $name } ({ $size })?
external-runners-question = Use Proton and Wine builds from Steam, Heroic, and Lutris too?

## Moving every environment from one runner to another. $from and $to are
## runner names, $names environment names joined with commas, and $error
## core's English.

runners-switch-moved =
    { $count ->
        [one] Moved { $count } environment to { $to }.
       *[other] Moved { $count } environments to { $to }.
    }
runners-switch-running =
    { $count ->
        [one] { $count } is running and was skipped: { $names }
       *[other] { $count } are running and were skipped: { $names }
    }
runners-switch-none = No environments use { $from }.
runners-switch-refused = { $name } stays on { $from }: { $error }
runners-switch-changed = { $name } no longer uses { $from }, so it was skipped.
runners-switch-warned = { $name } moved to { $to }, but: { $error }
