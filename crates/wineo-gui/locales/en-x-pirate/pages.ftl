# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Back
pages-cancel = Cancel
pages-save = Save
pages-reload = Reload
pages-revert = Revert
pages-reset = Reset
pages-discard = Scuttle
pages-remove = Remove
pages-browse = Browse...
pages-log-in = Log in
pages-log-out = Log out
pages-copy-link = Copy link
pages-open-checkup = Open Checkup
pages-loading = Loadin'...
pages-saving = Savin'...
pages-checking = Checkin'...

## The file chooser's words. $error is what the system's portal said.

pages-select = Select
pages-picker-not-local = Choose a local file or folder, matey
pages-picker-unavailable = File chooser unavailable: { $error }. Enter a path instead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Loadin' the bilge...
trash-check-again = Check again
trash-empty = Nothin' in the bilge yet.
trash-removed-environments = Removed environments
trash-entry = { $name }   removed { $removed }
trash-entry-with-prefix = { $name }   removed { $removed }   prefix included
trash-hover-prefix = Prefix left in place: { $path }
trash-hover-snapshots = Snapshots left in place: { $path }
trash-prefix-note = { $name }'s prefix at { $path } stays where it be.
trash-restore = Restore
trash-delete-forever = Scuttle forever
trash-delete-entry = Scuttle this entry
trash-delete = Scuttle
trash-empty-trash = Empty the trash
trash-recover = Recover
trash-interrupted = Interrupted operations
trash-interrupted-note = These trash operations need recovery, arr.
trash-name-id = { $name } ({ $id })
trash-cleanup = Cleanup
trash-older-than = Scuttle entries older than
trash-days = days
trash-days-invalid = Age must be positive whole days, such as 30.
trash-reviewing = Inspectin' trash entries...
trash-unreadable = Unreadable entries
trash-unreadable-blocks = { $id }   blocks { $name }
trash-unreadable-blocks-all = { $id }   blocks every environment
trash-unreadable-note = Can't be read: { $reason }.
trash-unreadable-by-hand = Can't be read ({ $reason }); inspect { $dir } and remove it by hand, since { $why }.
trash-confirm-title = Scuttle trash entries
trash-confirm-intro = Permanently scuttle these trash entries:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: included
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: not included

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Scuttled { $name } ({ $id }) forever.
trash-delete-failed = Failed to scuttle { $name } ({ $id }): { $error }
trash-restored = Restored environment { $name } from trash { $id }.
trash-recovered = Recovered { $name }.
trash-none-selected = No trash entries selected, matey.
trash-review-failed = Could not review trash entry { $id }: { $error }

## What a Trash change is doing, which the busy notices name.

trash-work-restoring = restorin' { $name }
trash-work-deleting = scuttlin' trash entries
trash-work-recovering = recoverin' { $name }


## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-separator = { ", " }
pages-list-two = { $first } and { $second }
pages-list-many = { $rest }, and { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Runners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = From Steam, Heroic, and Lutris
downloads-unused = unused
downloads-used-by = used by { $users }
downloads-different-one = { $source } has a different build
downloads-different-many = { $sources } have different builds
downloads-none-installed = Nothin' installed
downloads-delete = Scuttle
downloads-refresh = Refresh
downloads-update-all = Update all
downloads-choose = Plunder...
downloads-choose-title = Choose a download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Load more
downloads-install = Install
downloads-download = Download
downloads-loading = Loadin' builds...
downloads-loading-releases = Loadin' releases...
downloads-warnings = Warnin's
downloads-not-usable = Not usable
downloads-try-again = Try again
downloads-update-title = Update downloads
downloads-update-ask =
    { $count ->
        [one] Download this newer build?
       *[other] Download these { $count } newer builds?
    }
downloads-older-kept = Older builds be kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, replacin' { $installed }
downloads-delete-title = Scuttle download
downloads-delete-ask = Scuttle { $name }?
downloads-frees = This frees { $size }.
downloads-measuring = Measurin' size...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Startin' download...
downloads-canceling-check = Cancelin' check...
downloads-canceling-download = Cancelin' download...
downloads-checking = Checkin' fer newer builds
downloads-check-canceled = Check canceled.
downloads-canceled = Download canceled.
downloads-nothing-to-update = Nothin' to update.
downloads-up-to-date = Everythin' be up to date.
downloads-no-releases = No supported stable releases found.
downloads-deleted = Scuttled { $name }. { $size } freed.
downloads-installed = Installed { $names }.
downloads-already = Already installed: { $names }.
downloads-update-canceled = Update canceled.
downloads-installed-in = Installed in { $path }
downloads-already-in = Already installed in { $path }
downloads-warning-skipped = Skipped { $path }: { $message }
downloads-skipped-runner = Runners / { $name }: { $reason }
downloads-skipped-external = { $source } / { $folder }: { $reason }
downloads-skipped-component = { $component } / { $name }: { $reason }
downloads-check-failed = Couldn't check { $provider }: { $error }
downloads-download-failed = Couldn't download { $name }: { $error }
downloads-step-downloaded = Downloaded { $received } of { $total }
downloads-step = { $index } of { $count }: { $line }
downloads-progress-downloading = Downloadin' { $provider }: { $received } of { $total }
downloads-progress-verifying = Verifyin' { $provider }
downloads-progress-extracting = Extractin' { $provider }
downloads-work-deleting = scuttlin' { $name }
downloads-work-downloading = downloadin' { $name }
downloads-work-checking = checkin' fer newer builds
