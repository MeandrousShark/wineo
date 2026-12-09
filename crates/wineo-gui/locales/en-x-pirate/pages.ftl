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
downloads-choose = Download...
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

pages-refresh = Refresh

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needs attention)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = No snapshots yet, matey.
snapshots-loading = Loadin' snapshots...
snapshots-no-environments = No Wine environments in this library.
snapshots-needs-recovery = An interrupted restore needs recovery.
snapshots-marker-error = Restore recovery marker: { $error }
snapshots-list-failed = Could not list snapshots: { $error }
snapshots-roll-back = Roll back restore
snapshots-restore = Restore
snapshots-delete = Scuttle
snapshots-create = Create
snapshots-create-ellipsis = Create snapshot...
snapshots-create-title = Create snapshot
snapshots-label = Snapshot label
snapshots-result = Result
snapshots-check = Check fer problems
snapshots-create-ask = Create snapshot { $label }?
snapshots-create-note = Snapshots need reflinks. External files ain't included.
snapshots-restore-title = Restore snapshot
snapshots-restore-ask = Restore { $name } from { $label }?
snapshots-restore-note = The prefix and config will be replaced. External files, art, and playtime stay in place.
snapshots-hide-config = Hide config changes
snapshots-show-config = Show config changes
snapshots-delete-title = Scuttle snapshot
snapshots-delete-ask = Scuttle snapshot { $label }?
snapshots-delete-note = It can't be fetched back from Trash.
snapshots-recover-title = Recover interrupted restore
snapshots-recover-ask = Roll back the interrupted restore?
snapshots-recover-note = This restores the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Cancelin' snapshot work...
snapshots-finishing = Finishin' changes...
snapshots-waiting = Waitin' fer the prefix, then checkin'...
snapshots-checking-reviewed = Checkin' reviewed snapshot...
snapshots-deleting = Scuttlin' snapshot...
snapshots-rolling-back = Rollin' back restore...
snapshots-invalid-label = Invalid snapshot label: use letters, numbers, - or _.
snapshots-created = Created snapshot { $label }.
snapshots-restored = Restored snapshot { $label }. Art and playtime stayed in place.
snapshots-restored-keep-prefix = Restored snapshot { $label }. Art and playtime stayed in place. Remove the old prefix by hand: { $path }
snapshots-deleted = Scuttled snapshot { $label }.
snapshots-recovered = Rolled back the interrupted restore.
snapshots-progress-checking =
    Checkin' { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-started =
    Copyin' { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-copied = Copyin' { $path }...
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


## The Tools pages (Run program and Winetricks). $name is an environment, $verb a winetricks verb, $code an exit code, $error what went wrong.

tools-run-program = Run program
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg or /path/to/program.exe
tools-choose-program = Choose program
tools-arguments = Arguments (each chip is one exact argument)
tools-add-argument = Add argument
tools-declared = Declared verbs
tools-no-verbs = No verbs declared.
tools-verb-installed = { $verb }: Installed
tools-verb-missing = { $verb }: Missin'
tools-install-missing = Install missin'
tools-edit-settings = Edit in Settin's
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

tools-stopping = Stoppin'...
tools-stopping-now = Stoppin' now...
tools-preparing = Preparin'...
tools-running = Runnin'...
tools-starting = Startin'...
tools-building-prefix = Buildin' prefix...
tools-preparing-components = Preparin' components...
tools-updating-desktop = Updatin' desktop entries...
tools-preparing-winetricks = Preparin' winetricks...
tools-asking-epic = Askin' Epic...
tools-installing = Installin' { $verbs }...
tools-installing-step = Installin' { $verb } ({ $position } of { $total })...
tools-warning = Warnin': { $note }
tools-choose-program-error = Choose a program.
tools-add-verb-error = Add a verb or argument.
tools-exec-exited-zero = Program exited with code 0. Other programs may still be runnin' in the prefix.
tools-exec-exited = Program exited with code { $code }. Other programs may still be runnin' in the prefix.
tools-winetricks-finished = Winetricks finished.
tools-winetricks-exited = Winetricks exited with code { $code }.
tools-installed-missing = Missin' declared verbs installed.
tools-canceled = Canceled.
tools-failed = Failed: { $error }

pages-none = Nothin'

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy to portable folder
portable-choose-folder = Choose a portable folder
portable-finishing = Finishin' changes...
portable-canceling = Cancelin'...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or enter a path
portable-from-standard = Copy from the standard library.
portable-review = Review
portable-review-again = Review again
portable-copy = Copy
portable-copy-name = Copy { $name }
portable-preparing = Preparin' review...
portable-copied = Copied { $name } to the portable folder.
portable-copied-to = Copied { $name } to { $folder }.
portable-unchanged = The source environment be unchanged.
portable-warning = Warnin': { $warning }
portable-another = Copy to another folder...
portable-source-failed = The source environment could not be loaded.
portable-choose-error = Choose a portable folder.
portable-waiting = Waitin' fer the source to go idle...
portable-rechecking = Checkin' that the review be still current...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Checkin' source files... { $count } checked
portable-progress-copying =
    { $count ->
        [one] Copyin' { $count } file...
       *[other] Copyin' { $count } files...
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
portable-art-copied = Art and playtime be copied.
portable-desktop-disabled = Desktop entries stay disabled.
portable-program-files = Program files stay where they be.
portable-full-space = This copy takes full space.
portable-reflink-unknown = Reflink support be unknown.
portable-snapshots-reflinks = Copied snapshots need reflinks fer future create or restore.
portable-changed-settings = Changed settin's:
portable-external-paths = External paths:
portable-literal-paths = Literal source paths:
portable-external-files = External files and links (they stay at the source):
portable-snapshot-links = External links in snapshots:
portable-templates = Copied templates:
portable-first-with-config = First copy: the source global config comes along.
portable-first-no-config = First copy: the portable folder has no existing config directory.
portable-keeps-config = The folder keeps its own global config and templates.
portable-took-full-space = This copy took full space.
portable-reflink-was-unknown = Reflink support were unknown durin' review.
portable-still-original = Some source paths and external files still point to the original locations.
portable-still-snapshot-links = Some copied snapshot links still point outside the portable folder.
portable-still-outside = Some target or ROM paths still point outside the portable folder.
portable-discard-title = Discard portable copy details?
portable-discard-note = The folder path will be cleared.
portable-keep-editing = Keep editin'


## The Art page and its picker. $name is an environment, $kind a kind of art as a lowercase word, $id a SteamGridDB number.

art-noun-icon = icon
art-noun-grid = grid
art-noun-hero = hero
art-noun-logo = logo
art-where-icon = App menu and desktop entry
art-where-grid = The library card
art-where-hero = The top of the detail panel
art-where-logo = Over the hero, in the panel corner
art-showing-target = Target: { $name }
art-showing-environment = Environment
art-not-picked = Not picked
art-downloading-of = Downloadin' { $received } of { $total }
art-downloading = Downloadin' { $received }
art-downloading-start = Downloadin'...
art-select-artwork = Select { $kind } artwork
art-no-matches = No matches found
art-picker-title = { $kind } art fer { $name }
art-title = { $name } art
art-game = SteamGridDB game
art-change = Change
art-needs-key = Add a SteamGridDB key in Settin's to find artwork or change the game.
art-settings = Settin's
art-loading = Loadin' art...
art-showing = Showin'
art-from-environment = From the environment
art-find = Find...
art-use-environment = Use environment art
art-enter-path = Enter a path fer { $kind } artwork
art-file-path = File path
art-use-file = Use file
art-choose-game = Choose a SteamGridDB game
art-search-games = Search games
art-search = Search
art-searching = Searchin'...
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
art-loading-images = Loadin' SteamGridDB images...
art-no-images = No images found.
art-select-image = Select an image to see its details.
art-use = Use
art-animated = Animated
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Other sizes
art-preview-unavailable = Preview unavailable
art-loading-preview = Loadin' preview...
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
        [one] { $count } warnin'
       *[other] { $count } warnin's
    }
checkup-fix =
    { $count ->
        [one] Fix { $count } problem
       *[other] Fix { $count } problems
    }
checkup-roll-back = Roll back restore
checkup-install-log = Install log
checkup-recover-title = Recover interrupted restore
checkup-recover-ask = Roll back the interrupted restore fer { $environment }?
checkup-recover-note = This restores the old prefix and config. The rollback must finish before closin'.
checkup-delete-title = Scuttle unreadable trash entry
checkup-delete-ask = Permanently scuttle trash entry { $id }?
checkup-delete-note = This scuttles everythin' it kept and can't be undone.

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Fixin'...
checkup-deleting-entry = Scuttlin' trash entry...
checkup-rolling-back = Rollin' back restore...
checkup-canceling = Cancelin'...
checkup-force-stopping = Force stoppin'...
checkup-nothing-fixed = Nothin' was fixed.
checkup-fixed =
    { $count ->
        [one] Fixed { $count } problem.
       *[other] Fixed { $count } problems.
    }
checkup-fix-failed = error: { $fix } failed: { $error }
checkup-warning = warnin': { $warning }
checkup-canceled = Canceled.
checkup-canceled-skipped =
    { $count ->
        [one] Canceled. { $count } fix skipped.
       *[other] Canceled. { $count } fixes skipped.
    }
checkup-downloading = Downloadin' { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $component, $kind, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Install { $environment }'s missin' winetricks verbs
checkup-fix-download = Download { $component } { $version }
checkup-fix-download-latest = Download the latest { $component }
checkup-fix-lost-run = Clean up { $environment }'s lost run
checkup-fix-installer = Clean up after { $environment }'s unfinished installer
checkup-fix-state = Remove { $environment }'s leftover state
checkup-fix-desktop = Remove { $environment }'s desktop entry
checkup-fix-desktop-target = Remove { $environment }'s desktop entry fer { $target }
checkup-fix-rewrite = Rewrite { $environment }'s desktop entries
checkup-fix-art-record-target = Drop { $environment }'s missin' { $kind } record fer { $target }
checkup-fix-art-record = Drop { $environment }'s missin' { $kind } record
checkup-fix-art-target = Drop { $environment }'s art records fer { $target }
checkup-fix-stats = Remove { $environment }'s leftover play stats
checkup-fix-recover-trash = Recover interrupted trash entry { $id }
checkup-fix-delete-trash = Scuttle unreadable trash entry { $id }
checkup-fix-snapshot = Roll back { $environment }'s interrupted snapshot restore
checkup-fix-forget-gog = Forget the deleted GOG folder { $folder }
checkup-fix-release-gog = Clear { $owner } as the owner o' { $folder }
checkup-fix-rename-global = Rename the global config's deprecated keys
checkup-fix-rename-environment = Rename { $name }'s deprecated keys
checkup-fix-rename-template = Rename template { $name }'s deprecated keys
checkup-fix-rename-art = Rename { $name }'s deprecated art keys
checkup-fix-repair-library = Repair library.toml, keepin' a copy o' the original
checkup-fix-stray-library = Remove library.toml entries fer environments that don't exist
