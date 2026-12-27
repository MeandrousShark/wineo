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
pages-picker-failed = File chooser unavailable. Enter a path instead.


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
# Recovering an interrupted delete finishes it.
trash-recover-deleted = Deleted { $name }.
trash-none-selected = No trash entries selected.
trash-review-failed = Could not review trash entry { $id }: { $error }

## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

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
snapshots-layout-wine = Wine
snapshots-layout-proton = Proton compatdata


## The Tools pages (Run program and Winetricks). $name is an environment, $verb a winetricks verb, $code an exit code, $error what went wrong.

tools-run-program = Run program
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg or /path/to/program.exe
tools-choose-program = Choose program
tools-arguments = Arguments (each chip is one exact argument)
tools-argv = argv: { $preview }
tools-add-argument = Add argument
tools-declared = Declared verbs
tools-no-verbs = No verbs declared.
tools-verb-installed = { $verb }: Installed
tools-verb-missing = { $verb }: Missing
tools-install-missing = Install missing
tools-edit-settings = Edit in Settings
tools-one-off = One-off verbs
tools-add-verb = Add verb
tools-additional = Additional arguments
tools-add-exact = Add exact argument
tools-installer-note = An installer window may open.
tools-variables = Temporary environment variables
tools-key = KEY
tools-value = VALUE
tools-add-variable = Add variable
tools-force-stop = Force stop
tools-run = Run
tools-run-verbs = Run verbs
tools-open-winetricks = Open winetricks
tools-output = Output
tools-hint = Press Enter to run it, Esc to go back.

## What the Tools pages report while a run goes and when it ends.

tools-stopping = Stopping...
tools-stopping-now = Stopping now...
tools-preparing = Preparing...
tools-running = Running...
tools-starting = Starting...
tools-building-prefix = Building prefix...
tools-preparing-components = Preparing components...
tools-updating-desktop = Updating desktop entries...
tools-preparing-winetricks = Preparing winetricks...
tools-asking-epic = Asking Epic...
tools-installing = Installing { $verbs }...
tools-installing-step = Installing { $verb } ({ $position } of { $total })...
tools-warning = Warning: { $note }
tools-choose-program-error = Choose a program.
tools-add-verb-error = Add a verb or argument.
tools-exec-exited-zero = Program exited with code 0. Other programs may still be running in the prefix.
tools-exec-exited = Program exited with code { $code }. Other programs may still be running in the prefix.
tools-winetricks-finished = Winetricks finished.
tools-winetricks-exited = Winetricks exited with code { $code }.
tools-installed-missing = Missing declared verbs installed.
tools-canceled = Canceled.
tools-failed = Failed: { $error }

pages-none = None

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy to portable folder
portable-choose-folder = Choose a portable folder
portable-finishing = Finishing changes...
portable-canceling = Canceling...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or enter a path
portable-from-standard = Copy from the standard library.
portable-review = Review
portable-review-again = Review again
portable-copy = Copy
portable-copy-name = Copy { $name }
portable-preparing = Preparing review...
portable-copied = Copied { $name } to the portable folder.
portable-copied-to = Copied { $name } to { $folder }.
portable-unchanged = The source environment is unchanged.
portable-warning = Warning: { $warning }
portable-another = Copy to another folder...
portable-source-failed = The source environment could not be loaded.
portable-choose-error = Choose a portable folder.
portable-waiting = Waiting for the source to become idle...
portable-canceled-waiting = portable copy canceled while waiting for the source to become idle
portable-rechecking = Checking that the review is still current...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Checking source files... { $count } checked
portable-progress-copying =
    { $count ->
        [one] Copying { $count } file...
       *[other] Copying { $count } files...
    }
portable-progress-checked =
    { $count ->
        [one] Checked { $count } file.
       *[other] Checked { $count } files.
    }
portable-progress-copied-so-far =
    { $count ->
        [one] Copied { $count } file...
       *[other] Copied { $count } files...
    }
portable-progress-copied =
    { $count ->
        [one] Copied { $count } file.
       *[other] Copied { $count } files.
    }

## The review of a portable copy. Headings end in a colon, and $list is a comma-separated list or the word for none.

portable-source-prefix = Source prefix: { $path }
portable-folder-line = Portable folder: { $path }
portable-destination-prefix = Destination prefix: { $path }
portable-runner-layout = Runner: { $runner } | layout: { $layout }
portable-targets = Targets: { $list }
portable-snapshots = Snapshots: { $list }
portable-art-copied = Art and playtime are copied.
portable-desktop-disabled = Desktop entries stay disabled.
portable-program-files = Program files stay where they are.
portable-full-space = This copy takes full space.
portable-reflink-unknown = Reflink support is unknown.
portable-snapshots-reflinks = Copied snapshots need reflinks for future create or restore.
portable-changed-settings = Changed settings:
portable-external-paths = External paths:
portable-literal-paths = Literal source paths:
portable-external-files = External files and links (they stay at the source):
portable-snapshot-links = External links in snapshots:
portable-templates = Copied templates:
portable-first-with-config = First copy: the source global config comes along.
portable-first-no-config = First copy: the portable folder has no existing config directory.
portable-keeps-config = The folder keeps its own global config and templates.
portable-took-full-space = This copy took full space.
portable-reflink-was-unknown = Reflink support was unknown during review.
portable-still-original = Some source paths and external files still point to the original locations.
portable-still-snapshot-links = Some copied snapshot links still point outside the portable folder.
portable-still-outside = Some target or ROM paths still point outside the portable folder.
portable-discard-title = Discard portable copy details?
portable-discard-note = The folder path will be cleared.
portable-keep-editing = Keep editing


## The Art page and its picker. $name is an environment, $kind a kind of art (icon, grid, hero, or logo) that each message words in its own select, $id a SteamGridDB number.

art-where-icon = App menu and desktop entry
art-where-grid = The library card
art-where-hero = The top of the detail panel
art-where-logo = Over the hero, in the panel corner
art-showing-target = Target: { $name }
art-showing-environment = Environment
art-not-picked = Not picked
art-downloading-of = Downloading { $received } of { $total }
art-downloading = Downloading { $received }
art-downloading-start = Downloading...
art-select-artwork = Select { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-no-matches = No matches found
art-picker-title = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } art for { $name }
art-title = { $name } art
art-game = SteamGridDB game
art-change = Change
art-needs-key = Add a SteamGridDB key in Settings to find artwork or change the game.
art-settings = Settings
art-loading = Loading art...
art-showing = Showing
art-from-environment = From the environment
art-find = Find...
art-fetch-missing = Fetch missing
art-fetching-missing = Fetching missing art...
art-use-environment = Use environment art
art-enter-path = Enter a path for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-file-path = File path
art-use-file = Use file
art-choose-game = Choose a SteamGridDB game
art-search-games = Search games
art-search = Search
art-searching = Searching...
art-game-matches = Game matches
art-use-game = Use game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-manual = Manual
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = Can't show this image
art-no-art = No art

## The picker of SteamGridDB images.

art-unknown-author = Unknown author
art-unknown-size = Unknown size
art-unknown-style = Unknown style
art-unknown-score = Unknown score
art-details = SteamGridDB #{ $id } by { $author } - { $dimensions } - { $style } - score { $score }
art-filters-open = Filters ^
art-filters-closed = Filters v
art-loading-images = Loading SteamGridDB images...
art-no-images = No images found.
art-select-image = Select an image to see its details.
art-use = Use
art-animated = Animated
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Other sizes
art-preview-unavailable = Preview unavailable
art-loading-preview = Loading preview...
art-no-preview = No preview
art-best-match = Best match
art-other-size = Other size
art-selected = Selected


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Summary
checkup-none-found = No problems found.
checkup-none-in =
    { $count ->
        [one] No problems in { $count } environment.
       *[other] No problems in { $count } environments.
    }
checkup-errors =
    { $count ->
        [one] { $count } error
       *[other] { $count } errors
    }
checkup-warnings =
    { $count ->
        [one] { $count } warning
       *[other] { $count } warnings
    }
checkup-fix =
    { $count ->
        [one] Fix { $count } problem
       *[other] Fix { $count } problems
    }
checkup-roll-back = Roll back restore
checkup-install-log = Install log
checkup-recover-title = Recover interrupted restore
checkup-recover-ask = Roll back the interrupted restore for { $environment }?
checkup-recover-note = This restores the old prefix and config. The rollback must finish before closing.
checkup-delete-title = Delete unreadable trash entry
checkup-delete-ask = Permanently delete trash entry { $id }?
checkup-delete-note = This deletes everything it kept and can't be undone.

## Prefixes no environment uses, each with its own buttons. checkup-unowned
## stands above them, among problems worded by wineo's core, and $count is how
## many follow. leftover-move is the other button.

checkup-unowned =
    { $count ->
        [one] no environment here uses this prefix:
       *[other] no environment here uses these { $count } prefixes:
    }
checkup-unowned-lost = Its config is missing, so it can't go to the trash from here.
checkup-unowned-unusable = It can't be used again: { $error }
checkup-use-again = Use again

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Fixing...
checkup-deleting-entry = Deleting trash entry...
checkup-rolling-back = Rolling back restore...
checkup-canceling = Canceling...
checkup-force-stopping = Force stopping...
checkup-nothing-fixed = Nothing was fixed.
checkup-fixed =
    { $count ->
        [one] Fixed { $count } problem.
       *[other] Fixed { $count } problems.
    }
checkup-fix-failed = error: { $fix } failed: { $error }
checkup-warning = warning: { $warning }
checkup-canceled = Canceled.
checkup-canceled-skipped =
    { $count ->
        [one] Canceled. { $count } fix skipped.
       *[other] Canceled. { $count } fixes skipped.
    }
checkup-downloading = Downloading { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $kind is icon, grid, hero, or logo; $component, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Install { $environment }'s missing winetricks verbs
checkup-fix-download = Download { $component } { $version }
checkup-fix-download-latest = Download the latest { $component }
checkup-fix-lost-run = Clean up { $environment }'s lost run
checkup-fix-installer = Clean up after { $environment }'s unfinished installer
checkup-fix-state = Remove { $environment }'s leftover state
checkup-fix-desktop = Remove { $environment }'s desktop entry
checkup-fix-desktop-target = Remove { $environment }'s desktop entry for { $target }
checkup-fix-rewrite = Rewrite { $environment }'s desktop entries
checkup-fix-art-record-target = Drop { $environment }'s missing { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record for { $target }
checkup-fix-art-record = Drop { $environment }'s missing { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record
checkup-fix-art-target = Drop { $environment }'s art records for { $target }
checkup-fix-stats = Remove { $environment }'s leftover play stats
checkup-fix-recover-trash = Recover interrupted trash entry { $id }
checkup-fix-delete-trash = Delete unreadable trash entry { $id }
checkup-fix-snapshot = Roll back { $environment }'s interrupted snapshot restore
checkup-fix-forget-gog = Forget the deleted GOG folder { $folder }
checkup-fix-release-gog = Clear { $owner } as the owner of { $folder }
checkup-fix-gog-files = Remove the leftover GOG files { $path }
checkup-fix-rename-global = Rename the global config's deprecated keys
checkup-fix-rename-environment = Rename { $name }'s deprecated keys
checkup-fix-rename-template = Rename template { $name }'s deprecated keys
checkup-fix-rename-art = Rename { $name }'s deprecated art keys
checkup-fix-repair-library = Repair library.toml, keeping a copy of the original
checkup-fix-stray-library = Remove library.toml entries for environments that don't exist

## Log panels: the library panel, Snapshots reports, and Tools output.

log-copy = Copy
log-copied = Copied
log-jump-to-end = Jump to end

## Legendary, on Settings, Stores, and the Epic pages. The offer says what
## the terminal says.

legendary-own = Legendary { $version }, downloaded by wineo
legendary-setting = Legendary { $version }, from [epic] legendary ({ $path })
legendary-path = Legendary { $version }, on PATH ({ $path })
legendary-older = The legendary on PATH ({ $path }) is { $version }, older than { $floor }.
legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Download it?
legendary-no = No
legendary-yes = Yes
legendary-canceling = Canceling...
legendary-downloading = Downloading Legendary { $version }: { $received } of { $size }

## What went wrong with a file or a picture. Each stands alone or after another sentence and a colon, so it starts small and has no full stop. $path is a whole path, and $error the system's own words.

panel-program-not-found = failed to find wineo-gui binary
panel-hook-output-lost = failed to capture hook output
panel-log-unopened = failed to open { $path }
checkup-folder-not-created = failed to create { $path }
remove-measuring-canceled = measurement canceled
remove-unreadable = failed to read { $path }: { $error }
art-changed-before-game = environment changed before its game could be saved
art-changed-before-entries = environment changed before desktop entries could be reconciled
artwork-undecoded = failed to decode { $path }
artwork-image-invalid = failed to decode the image
artwork-unreadable = failed to read { $path }
artwork-svg-file-invalid = failed to parse { $path }
artwork-svg-invalid = failed to parse the SVG
artwork-svg-too-large = SVG dimensions are too large
