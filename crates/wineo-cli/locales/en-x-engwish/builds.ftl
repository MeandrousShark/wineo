# Runners and DXVK and vkd3d-proton builds: listing, downloading, updating,
# and removing them. $component is DXVK or vkd3d-proton, and $dir a folder.

## $reason is core's English.

builds-skipped = skipped, { $reason }
builds-none = No { $component } buiwds instawwed. Extwact one into { $dir }
runners-alias = awias
runners-none = No wunners instawwed. Extwact one into { $dir }
# $source, $first, $second, and $last are launchers, like Steam; $rest is
# several of them joined with commas.
runners-different-one = ({ $source } has a diffewent buiwd)
runners-different-two = ({ $first } and { $second } have diffewent buiwds)
runners-different-many = ({ $rest }, and { $last } have diffewent buiwds)
runners-unknown-version = dunno vewsion

## Removing one. $freed is a size, like 320 MiB.

remove-build-needs-terminal = Wemoving wequiwes a tewminal or --yes; nothing was wemoved
remove-build-canceled = Cancewed. Nothing was wemoved.
remove-build-runner-removed = Wemoved wunner { $name } ({ $freed } fweed)
remove-build-removed = Wemoved { $component } buiwd { $name } ({ $freed } fweed)

## Downloading. $provider is a family, like GE-Proton or DXVK, $command a
## wineo command, and $path a folder.

download-canceled = Downwoad cancewed
download-deprecated = downwoad is depwecated; use { $replacement }
download-elsewhere = { $provider } downwoads with wineo { $command }.
download-more = Mowe weweases: { $command }
# $received and $total are sizes, like 320 MiB.
download-progress = Downwoaded { $received } / { $total }
download-verifying = Vewifying downwoad ^w^
download-extracting = Extwacting buiwd ^w^
download-installed = Instawwed in { $path }
download-already-installed = Awweady instawwed in { $path }
download-latest-picks-up = Enviwonments set to `latest` pick this up at their next weconciwiation owo
download-unpinned-can-select = New and unpinned enviwonments can sewect this wewease :3
download-asset = { "  " }asset: { $asset } ({ $size })
# $verification is core's English.
download-verification = { "  " }vewification: { $verification }
download-destination = { "  " }destination: { $path }

## runners update, dxvk update, and vkd3d update. $name and $installed are
## builds, $names several joined, and $provider a family, like GE-Proton.

build-update-nothing = Nothing to update ^w^
build-update-download-failed = Oh noes, couldn't downwoad { $name }: { $error }
build-update-installed = Yay, instawwed { $names }.
build-update-already = Awweady instawwed: { $names }.
build-update-downloading = Downwoading { $name }
build-update-canceled = Update cancewed
build-update-up-to-date = up to date ({ $installed })
build-update-available = { $installed } -> { $available } ({ $size })
# $error is core's English, and $command what downloads the family.
build-update-not-installed = { $error }. Downwoad it with wineo { $command }, pwease.
build-update-check-failed = Couldn't peek { $provider }: { $error }
build-update-check-summary =
    { $total ->
        [one] Couldn't peek { $failed } of { $total } famiwy: { $names }.
       *[other] Couldn't peek { $failed } of { $total } famiwies: { $names }.
    }
build-update-update-summary =
    { $total ->
        [one] Couldn't update { $failed } of { $total } famiwy: { $names }.
       *[other] Couldn't update { $failed } of { $total } famiwies: { $names }.
    }
# $commands are removal commands, joined.
build-update-unused =
    { $count ->
        [one] Nothing uses { $names } now. Wemove it with { $commands }.
       *[other] Nothing uses { $names } now. Wemove them with { $commands }.
    }
download-needs-terminal = guided downwoad needs a tewminal; use { $commands }
download-unguided-all = `wineo runners download <provider>`, `wineo dxvk download`, or `wineo vkd3d download`

## Picking a release to download. $provider is a tool's name, like
## GE-Proton, and $error core's English.

download-which-tool = What would you wike to downwoad?
download-tool-label = Tool
download-list-failed = Couldn't wist weweases: { $error }
download-releases = { $provider } weweases:
# $page counts from 1.
download-releases-page = { $provider } weweases (page { $page }):
download-release-label = Wewease
# $release is the release's row.
download-latest-row = { $release }  [watest]
download-more-choice = mowe
download-next-page = Onwawd page
download-previous-page = Pwevious page
download-this-release = Downwoad this wewease?
download-failed = Downwoad faiwed: { $error }

## Questions about builds. $size is how much room it takes.

remove-build-runner-question = Wemove wunner { $name } ({ $size })?
# $component is DXVK or vkd3d-proton.
remove-build-question = Wemove { $component } buiwd { $name } ({ $size })?
external-runners-question = Use Proton and Wine buiwds fwom Steam, Heroic, and Lutris too?

## Moving every environment from one runner to another. $from and $to are
## runner names, $names environment names joined with commas, and $error
## core's English.

runners-switch-moved =
    { $count ->
        [one] Moved { $count } enviwonment to { $to }.
       *[other] Moved { $count } enviwonments to { $to }.
    }
runners-switch-running =
    { $count ->
        [one] { $count } is wunning and was skipped: { $names }
       *[other] { $count } are wunning and were skipped: { $names }
    }
runners-switch-none = No enviwonments use { $from }.
runners-switch-refused = { $name } stays on { $from }: { $error }
runners-switch-changed = { $name } no longer uses { $from }, so it was skipped owo
runners-switch-warned = { $name } moved to { $to }, but: { $error }
