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
