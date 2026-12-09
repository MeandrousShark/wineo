# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Back
pages-cancel = Cancel
pages-save = Save
pages-reload = Reload
pages-revert = Revert
pages-reset = Reset
pages-discard = Discard
pages-remove = Remove
pages-browse = Browse...
pages-log-in = Log in
pages-log-out = Log out
pages-copy-link = Copy link
pages-open-checkup = Open Checkup
pages-loading = Loading...
pages-saving = Saving...
pages-checking = Checking...

## The file chooser's words. $error is what the system's portal said.

pages-select = Select
pages-picker-not-local = Choose a local file or folder
pages-picker-unavailable = File chooser unavailable: { $error }. Enter a path instead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Loading trash...
trash-check-again = Check again
trash-empty = The trash is empty.
trash-removed-environments = Removed environments
trash-entry = { $name }   removed { $removed }
trash-entry-with-prefix = { $name }   removed { $removed }   prefix included
trash-hover-prefix = Prefix left in place: { $path }
trash-hover-snapshots = Snapshots left in place: { $path }
trash-prefix-note = { $name }'s prefix at { $path } stays where it is.
trash-restore = Restore
trash-delete-forever = Delete forever
trash-delete-entry = Delete this entry
trash-delete = Delete
trash-empty-trash = Empty trash
trash-recover = Recover
trash-interrupted = Interrupted operations
trash-interrupted-note = These trash operations need recovery.
trash-name-id = { $name } ({ $id })
trash-cleanup = Cleanup
trash-older-than = Delete entries older than
trash-days = days
trash-days-invalid = Age must be positive whole days, such as 30.
trash-reviewing = Reviewing trash entries...
trash-unreadable = Unreadable entries
trash-unreadable-blocks = { $id }   blocks { $name }
trash-unreadable-blocks-all = { $id }   blocks every environment
trash-unreadable-note = Can't be read: { $reason }.
trash-unreadable-by-hand = Can't be read ({ $reason }); inspect { $dir } and remove it by hand, since { $why }.
trash-confirm-title = Delete trash entries
trash-confirm-intro = Permanently delete these trash entries:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: included
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: not included

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Deleted { $name } ({ $id }) forever.
trash-delete-failed = Failed to delete { $name } ({ $id }): { $error }
trash-restored = Restored environment { $name } from trash { $id }.
trash-recovered = Recovered { $name }.
trash-none-selected = No trash entries selected.
trash-review-failed = Could not review trash entry { $id }: { $error }

## What a Trash change is doing, which the busy notices name.

trash-work-restoring = restoring { $name }
trash-work-deleting = deleting trash entries
trash-work-recovering = recovering { $name }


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
downloads-none-installed = None installed
downloads-delete = Delete
downloads-refresh = Refresh
downloads-update-all = Update all
downloads-choose = Download...
downloads-choose-title = Choose a download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Load more
downloads-install = Install
downloads-download = Download
downloads-loading = Loading builds...
downloads-loading-releases = Loading releases...
downloads-warnings = Warnings
downloads-not-usable = Not usable
downloads-try-again = Try again
downloads-update-title = Update downloads
downloads-update-ask =
    { $count ->
        [one] Download this newer build?
       *[other] Download these { $count } newer builds?
    }
downloads-older-kept = Older builds are kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, replacing { $installed }
downloads-delete-title = Delete download
downloads-delete-ask = Delete { $name }?
downloads-frees = This frees { $size }.
downloads-measuring = Measuring size...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Starting download...
downloads-canceling-check = Canceling check...
downloads-canceling-download = Canceling download...
downloads-checking = Checking for newer builds
downloads-check-canceled = Check canceled.
downloads-canceled = Download canceled.
downloads-nothing-to-update = Nothing to update.
downloads-up-to-date = Everything is up to date.
downloads-no-releases = No supported stable releases found.
downloads-deleted = Deleted { $name }. { $size } freed.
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
downloads-progress-downloading = Downloading { $provider }: { $received } of { $total }
downloads-progress-verifying = Verifying { $provider }
downloads-progress-extracting = Extracting { $provider }
downloads-work-deleting = deleting { $name }
downloads-work-downloading = downloading { $name }
downloads-work-checking = checking for newer builds

pages-refresh = Refresh

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needs attention)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = No snapshots yet.
snapshots-loading = Loading snapshots...
snapshots-no-environments = No Wine environments in this library.
snapshots-needs-recovery = An interrupted restore needs recovery.
snapshots-marker-error = Restore recovery marker: { $error }
snapshots-list-failed = Could not list snapshots: { $error }
snapshots-roll-back = Roll back restore
snapshots-restore = Restore
snapshots-delete = Delete
snapshots-create = Create
snapshots-create-ellipsis = Create snapshot...
snapshots-create-title = Create snapshot
snapshots-label = Snapshot label
snapshots-result = Result
snapshots-check = Check for problems
snapshots-create-ask = Create snapshot { $label }?
snapshots-create-note = Snapshots need reflinks. External files aren't included.
snapshots-restore-title = Restore snapshot
snapshots-restore-ask = Restore { $name } from { $label }?
snapshots-restore-note = The prefix and config will be replaced. External files, art, and playtime stay in place.
snapshots-hide-config = Hide config changes
snapshots-show-config = Show config changes
snapshots-delete-title = Delete snapshot
snapshots-delete-ask = Delete snapshot { $label }?
snapshots-delete-note = It cannot be restored from Trash.
snapshots-recover-title = Recover interrupted restore
snapshots-recover-ask = Roll back the interrupted restore?
snapshots-recover-note = This restores the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Canceling snapshot work...
snapshots-finishing = Finishing changes...
snapshots-waiting = Waiting for the prefix, then checking...
snapshots-checking-reviewed = Checking reviewed snapshot...
snapshots-deleting = Deleting snapshot...
snapshots-rolling-back = Rolling back restore...
snapshots-invalid-label = Invalid snapshot label: use letters, numbers, - or _.
snapshots-created = Created snapshot { $label }.
snapshots-restored = Restored snapshot { $label }. Art and playtime stayed in place.
snapshots-restored-keep-prefix = Restored snapshot { $label }. Art and playtime stayed in place. Remove the old prefix manually: { $path }
snapshots-deleted = Deleted snapshot { $label }.
snapshots-recovered = Rolled back the interrupted restore.
snapshots-progress-checking =
    Checking { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-started =
    Copying { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-copied = Copying { $path }...
snapshots-progress-finished = Copy complete.

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Prefix: { $prefix }
    Runner: { $runner }
    Layout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = External links: none
snapshots-report-link = External link: { $source } -> { $target }
snapshots-report-restore =
    Prefix: { $prefix }
    Snapshot: { $snapshot }
    Runner: { $current } -> { $saved }
    Layout: { $layout }
snapshots-report-current-config = Current config:
snapshots-report-saved-config = Saved config:
