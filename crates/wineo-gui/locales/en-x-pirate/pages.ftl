# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Back out
pages-cancel = Belay that
pages-save = Save it
pages-reload = Reload it
pages-revert = Undo it
pages-reset = Start over
pages-discard = Scuttle
pages-remove = Scuttle
pages-browse = Rummage...
pages-log-in = Sign aboard
pages-log-out = Sign off
pages-copy-link = Copy the link
pages-open-checkup = Open Checkup
pages-loading = Loadin'...
pages-saving = Savin'...
pages-checking = Checkin'...

## The file chooser's words. $error is what the system's portal said.

pages-select = Pick it
pages-picker-not-local = Choose a local file or folder, matey
pages-picker-unavailable = File chooser unavailable, arr: { $error }. Type a path instead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }, arr: { $error }
trash-loading = Loadin' the bilge...
trash-check-again = Have another look
trash-empty = Nothin' in the bilge yet.
trash-removed-environments = Removed environments, arr
trash-entry = { $name }   removed { $removed }, arr
trash-entry-with-prefix = { $name }   removed { $removed }, prefix aboard
trash-hover-prefix = Prefix left aboard at { $path }
trash-hover-snapshots = Snapshots left aboard at { $path }
trash-prefix-note = { $name }'s prefix at { $path } stays where it be.
trash-restore = Haul back
trash-delete-forever = Scuttle forever
trash-delete-entry = Scuttle this entry
trash-delete = Scuttle
trash-empty-trash = Empty the trash
trash-recover = Salvage
trash-interrupted = Interrupted operations, arr
trash-interrupted-note = These trash operations need recovery, arr.
trash-name-id = { $name } ({ $id })
trash-cleanup = Swab the deck
trash-older-than = Scuttle entries older than
trash-days = days, matey
trash-days-invalid = Age must be a whole number o' days, such as 30, matey.
trash-reviewing = Inspectin' trash entries...
trash-unreadable = Unreadable entries, arr
trash-unreadable-blocks = { $id }   be blockin' { $name }
trash-unreadable-blocks-all = { $id }   be blockin' every environment
trash-unreadable-note = Can't be read, arr: { $reason }.
trash-unreadable-by-hand = Can't be read ({ $reason }); inspect { $dir } and scuttle it by hand, since { $why }.
trash-confirm-title = Scuttle trash entries
trash-confirm-intro = Permanently scuttle these trash entries:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: aboard
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: not aboard

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Scuttled { $name } ({ $id }) forever.
trash-delete-failed = Failed to scuttle { $name } ({ $id }): { $error }
trash-restored = Hauled environment { $name } back from trash { $id }.
trash-recovered = Salvaged { $name }.
trash-none-selected = No trash entries selected, matey.
trash-review-failed = Could not look over trash entry { $id }, arr: { $error }

## What a Trash change is doing, which the busy notices name.



## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-separator = { ", " }
pages-list-two = { $first } an' { $second }
pages-list-many = { $rest }, an' { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Runners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = From Steam, Heroic, and Lutris
downloads-unused = idle
downloads-used-by = in use by { $users }
downloads-different-one = { $source } carries a different build
downloads-different-many = { $sources } carry different builds
downloads-none-installed = Nothin' installed
downloads-delete = Scuttle
downloads-refresh = Refresh it
downloads-update-all = Update the lot
downloads-choose = Download one...
downloads-choose-title = Pick yer download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Fetch more
downloads-install = Install it
downloads-download = Download it
downloads-loading = Loadin' builds...
downloads-loading-releases = Loadin' releases...
downloads-warnings = Warnin's
downloads-not-usable = Not usable, arr
downloads-try-again = Try again, matey
downloads-update-title = Update downloads, arr
downloads-update-ask =
    { $count ->
        [one] Download this newer build, matey?
       *[other] Download these { $count } newer builds, matey?
    }
downloads-older-kept = Older builds be kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, replacin' { $installed }
downloads-delete-title = Scuttle download
downloads-delete-ask = Scuttle { $name }?
downloads-frees = This frees { $size }, arr.
downloads-measuring = Measurin' size...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Startin' download...
downloads-canceling-check = Cancelin' check...
downloads-canceling-download = Cancelin' download...
downloads-checking = Checkin' fer newer builds
downloads-check-canceled = Check belayed.
downloads-canceled = Download belayed.
downloads-nothing-to-update = Nothin' to update.
downloads-up-to-date = Everythin' be up to date.
downloads-no-releases = No supported stable releases spotted.
downloads-deleted = Scuttled { $name }. { $size } freed.
downloads-installed = Installed { $names }, arr.
downloads-already = Already aboard: { $names }.
downloads-update-canceled = Update belayed.
downloads-installed-in = Installed in { $path }, arr
downloads-already-in = Already aboard in { $path }
downloads-warning-skipped = Skipped { $path }, arr: { $message }
downloads-skipped-runner = Runners / { $name }, arr: { $reason }
downloads-skipped-external = { $source } / { $folder }, arr: { $reason }
downloads-skipped-component = { $component } / { $name }, arr: { $reason }
downloads-check-failed = Couldn't check { $provider }, arr: { $error }
downloads-download-failed = Couldn't download { $name }, arr: { $error }
downloads-step-downloaded = Downloaded { $received } o' { $total }
downloads-step = { $index } o' { $count }: { $line }
downloads-progress-downloading = Downloadin' { $provider }: { $received } of { $total }
downloads-progress-verifying = Verifyin' { $provider }
downloads-progress-extracting = Extractin' { $provider }

pages-refresh = Refresh it

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needs a look)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = No snapshots yet, matey.
snapshots-loading = Loadin' snapshots...
snapshots-no-environments = No Wine environments in this library, arr.
snapshots-needs-recovery = An interrupted restore needs salvagin'.
snapshots-marker-error = Restore recovery marker, arr: { $error }
snapshots-list-failed = Could not list snapshots, arr: { $error }
snapshots-roll-back = Roll back the restore
snapshots-restore = Haul back
snapshots-delete = Scuttle
snapshots-create = Make it
snapshots-create-ellipsis = Make a snapshot...
snapshots-create-title = Make a snapshot
snapshots-label = Snapshot label
snapshots-result = Outcome
snapshots-check = Check fer problems
snapshots-create-ask = Create snapshot { $label }, matey?
snapshots-create-note = Snapshots need reflinks. External files ain't included.
snapshots-restore-title = Haul back a snapshot
snapshots-restore-ask = Haul { $name } back from { $label }?
snapshots-restore-note = The prefix and config will be replaced. External files, art, and playtime stay put.
snapshots-hide-config = Hide the config changes
snapshots-show-config = Show the config changes
snapshots-delete-title = Scuttle snapshot
snapshots-delete-ask = Scuttle snapshot { $label }?
snapshots-delete-note = It can't be fetched back from Trash.
snapshots-recover-title = Salvage interrupted restore
snapshots-recover-ask = Roll back the interrupted restore, matey?
snapshots-recover-note = This hauls back the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Cancelin' snapshot work...
snapshots-finishing = Finishin' changes...
snapshots-waiting = Waitin' fer the prefix, then checkin'...
snapshots-checking-reviewed = Checkin' reviewed snapshot...
snapshots-deleting = Scuttlin' snapshot...
snapshots-rolling-back = Rollin' back restore...
snapshots-invalid-label = Invalid snapshot label, arr: use letters, numbers, - or _.
snapshots-created = Created snapshot { $label }, arr.
snapshots-restored = Hauled back snapshot { $label }. Art and playtime stayed put.
snapshots-restored-keep-prefix = Restored snapshot { $label }. Art and playtime stayed in place. Remove the old prefix by hand: { $path }
snapshots-deleted = Scuttled snapshot { $label }.
snapshots-recovered = Rolled back the interrupted restore, arr.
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
snapshots-progress-finished = Copy complete, matey.

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Prefix: { $prefix }
    Runner: { $runner }
    Layout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = External links: none, arr
snapshots-report-link = External link: { $source } -> { $target }
snapshots-report-restore =
    Prefix: { $prefix }
    Snapshot: { $snapshot }
    Runner: { $current } -> { $saved }
    Layout: { $layout }
snapshots-report-current-config = Current config:
snapshots-report-saved-config = Saved config:


## The Tools pages (Run program and Winetricks). $name is an environment, $verb a winetricks verb, $code an exit code, $error what went wrong.

tools-run-program = Run a program
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg or /path/to/program.exe
tools-choose-program = Choose a program
tools-arguments = Arguments (each chip be one exact argument)
tools-add-argument = Add an argument
tools-declared = Declared verbs
tools-no-verbs = No verbs declared, arr.
tools-verb-installed = { $verb }: Aboard
tools-verb-missing = { $verb }: Missin'
tools-install-missing = Install missin'
tools-edit-settings = Edit in Settin's
tools-one-off = Single-use verbs
tools-add-verb = Add a verb
tools-additional = Extra arguments
tools-add-exact = Add an exact argument
tools-installer-note = An installer window may pop open.
tools-variables = Temporary environment variables
tools-key = KEY
tools-value = VALUE
tools-add-variable = Add a variable
tools-force-stop = Force a halt
tools-run = Set sail
tools-run-verbs = Run the verbs
tools-open-winetricks = Open up winetricks
tools-output = Output
tools-hint = Press Enter to run it, Esc to turn back.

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
tools-choose-program-error = Choose a program first, matey.
tools-add-verb-error = Add a verb or argument, arr.
tools-exec-exited-zero = Program exited with code 0. Other programs may still be runnin' in the prefix.
tools-exec-exited = Program exited with code { $code }. Other programs may still be runnin' in the prefix.
tools-winetricks-finished = Winetricks be finished.
tools-winetricks-exited = Winetricks sailed off with code { $code }.
tools-installed-missing = Missin' declared verbs installed.
tools-canceled = Belayed.
tools-failed = Failed, arr: { $error }

pages-none = Nothin'

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy to a portable folder
portable-choose-folder = Pick a portable folder
portable-finishing = Finishin' changes...
portable-canceling = Cancelin'...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or type a path
portable-from-standard = Copy it over from the standard library.
portable-review = Look it over
portable-review-again = Look again
portable-copy = Copy it
portable-copy-name = Copy { $name } over
portable-preparing = Preparin' review...
portable-copied = Copied { $name } to the portable folder, arr.
portable-copied-to = Copied { $name } to { $folder }, arr.
portable-unchanged = The source environment be unchanged.
portable-warning = Warnin': { $warning }
portable-another = Copy to yet another folder...
portable-source-failed = The source environment could not be loaded, arr.
portable-choose-error = Choose a portable folder first, matey.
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
        [one] Checked { $count } file, arr.
       *[other] Checked { $count } files, arr.
    }
portable-progress-copied-so-far =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
portable-progress-copied =
    { $count ->
        [one] Copied { $count } file, arr.
       *[other] Copied { $count } files, arr.
    }

## The review of a portable copy. Headings end in a colon, and $list is a comma-separated list or the word for none.

portable-source-prefix = Source prefix: { $path }
portable-folder-line = Portable folder: { $path }
portable-destination-prefix = Destination prefix: { $path }
portable-runner-layout = Runner: { $runner } | layout: { $layout }
portable-targets = Targets: { $list }
portable-snapshots = Snapshots: { $list }
portable-art-copied = Art and playtime be copied.
portable-desktop-disabled = Desktop entries stay disabled, arr.
portable-program-files = Program files stay where they be.
portable-full-space = This copy takes full space, arr.
portable-reflink-unknown = Reflink support be unknown.
portable-snapshots-reflinks = Copied snapshots need reflinks fer future create or restore.
portable-changed-settings = Changed settin's:
portable-external-paths = External paths, arr:
portable-literal-paths = Literal source paths, arr:
portable-external-files = External files and links (they stay at the source), arr:
portable-snapshot-links = External links in snapshots, arr:
portable-templates = Copied templates, arr:
portable-first-with-config = First copy: the source global config sails along.
portable-first-no-config = First copy: the portable folder has no config directory yet.
portable-keeps-config = The folder keeps its own global config and templates, arr.
portable-took-full-space = This copy took full space, arr.
portable-reflink-was-unknown = Reflink support were unknown durin' review.
portable-still-original = Some source paths and external files still point at the original berths.
portable-still-snapshot-links = Some copied snapshot links still point outside the portable folder, arr.
portable-still-outside = Some target or ROM paths still point outside the portable folder, arr.
portable-discard-title = Discard portable copy details, matey?
portable-discard-note = The folder path will be wiped clean.
portable-keep-editing = Keep editin'


## The Art page and its picker. $name is an environment, $kind a kind of art as a lowercase word, $id a SteamGridDB number.

art-noun-icon = icon
art-noun-grid = grid
art-noun-hero = hero
art-noun-logo = logo
art-where-icon = App menu and desktop entry, arr
art-where-grid = The library card, arr
art-where-hero = The top o' the detail panel
art-where-logo = Over the hero, in the panel corner, arr
art-showing-target = Target: { $name }
art-showing-environment = Environment
art-not-picked = Not picked yet
art-downloading-of = Downloadin' { $received } of { $total }
art-downloading = Downloadin' { $received }
art-downloading-start = Downloadin'...
art-select-artwork = Choose { $kind } artwork
art-no-matches = No matches spotted
art-picker-title = { $kind } art fer { $name }
art-title = { $name }'s art
art-game = SteamGridDB game
art-change = Swap
art-needs-key = Add a SteamGridDB key in Settin's to find artwork or change the game.
art-settings = Settin's
art-loading = Loadin' art...
art-showing = Showin'
art-from-environment = Inherited from the environment
art-find = Hunt...
art-use-environment = Use the environment's art
art-enter-path = Enter a path fer { $kind } artwork
art-file-path = Path to the file
art-use-file = Use the file
art-choose-game = Choose yer SteamGridDB game
art-search-games = Search fer games
art-search = Search it
art-searching = Searchin'...
art-game-matches = Games that match
art-use-game = Use this game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-manual = By hand
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = Can't show this image, arr
art-no-art = No art aboard

## The picker of SteamGridDB images.

art-unknown-author = Unknown author, arr
art-unknown-size = Size unknown
art-unknown-style = Style unknown
art-unknown-score = Score unknown
art-details = SteamGridDB #{ $id } by { $author } - { $dimensions } - { $style } - score { $score }
art-filters-open = Filters ^
art-filters-closed = Filters v
art-loading-images = Loadin' SteamGridDB images...
art-no-images = No images spotted, arr.
art-select-image = Pick an image to see its details, matey.
art-use = Use it
art-animated = Animated, arr
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Other sizes
art-preview-unavailable = Preview unavailable, arr
art-loading-preview = Loadin' preview...
art-no-preview = No preview aboard
art-best-match = Best match, arr
art-other-size = Odd size
art-selected = Chosen


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Summary o' the voyage
checkup-none-found = No problems spotted, arr.
checkup-none-in =
    { $count ->
        [one] No problems in { $count } environment, arr.
       *[other] No problems in { $count } environments, arr.
    }
checkup-errors =
    { $count ->
        [one] { $count } error, arr
       *[other] { $count } errors, arr
    }
checkup-warnings =
    { $count ->
        [one] { $count } warnin'
       *[other] { $count } warnin's
    }
checkup-fix =
    { $count ->
        [one] Mend { $count } problem
       *[other] Mend { $count } problems
    }
checkup-roll-back = Roll back the restore
checkup-install-log = Install log, arr
checkup-recover-title = Salvage interrupted restore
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
        [one] Mended { $count } problem.
       *[other] Mended { $count } problems.
    }
checkup-fix-failed = error, arr: { $fix } failed: { $error }
checkup-warning = warnin': { $warning }
checkup-canceled = Belayed.
checkup-canceled-skipped =
    { $count ->
        [one] Belayed. { $count } fix skipped.
       *[other] Belayed. { $count } fixes skipped.
    }
checkup-downloading = Downloadin' { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $component, $kind, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Install { $environment }'s missin' winetricks verbs
checkup-fix-download = Download { $component } { $version }
checkup-fix-download-latest = Download the newest { $component }
checkup-fix-lost-run = Clean up { $environment }'s lost run, arr
checkup-fix-installer = Clean up after { $environment }'s unfinished installer, arr
checkup-fix-state = Scuttle { $environment }'s leftover state
checkup-fix-desktop = Scuttle { $environment }'s desktop entry
checkup-fix-desktop-target = Remove { $environment }'s desktop entry fer { $target }
checkup-fix-rewrite = Rewrite { $environment }'s desktop entries, arr
checkup-fix-art-record-target = Drop { $environment }'s missin' { $kind } record fer { $target }
checkup-fix-art-record = Drop { $environment }'s missin' { $kind } record
checkup-fix-art-target = Drop { $environment }'s art records fer { $target }
checkup-fix-stats = Scuttle { $environment }'s leftover play stats
checkup-fix-recover-trash = Salvage interrupted trash entry { $id }
checkup-fix-delete-trash = Scuttle unreadable trash entry { $id }
checkup-fix-snapshot = Roll back { $environment }'s interrupted snapshot restore, arr
checkup-fix-forget-gog = Forget the scuttled GOG folder { $folder }
checkup-fix-release-gog = Clear { $owner } as the owner o' { $folder }
checkup-fix-rename-global = Rename the global config's deprecated keys, arr
checkup-fix-rename-environment = Rename { $name }'s deprecated keys, arr
checkup-fix-rename-template = Rename template { $name }'s deprecated keys, arr
checkup-fix-rename-art = Rename { $name }'s deprecated art keys, arr
checkup-fix-repair-library = Repair library.toml, keepin' a copy o' the original
checkup-fix-stray-library = Remove library.toml entries fer environments that don't exist

## Log panels: the library panel, Snapshots reports, and Tools output.

log-copy = Copy it down
log-copied = Copied down
log-jump-to-end = Sail to the end

## Legendary, on Settings, Stores, and the Epic pages. The offer says what
## the terminal says.

legendary-own = Legendary { $version }, fetched aboard by wineo
legendary-setting = Legendary { $version }, as [epic] legendary charts it ({ $path })
legendary-path = Legendary { $version }, spotted on PATH ({ $path })
legendary-older = The legendary on PATH ({ $path }) be { $version }, older'n { $floor }.
legendary-question = Epic be needin' Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Fetch it aboard?
legendary-no = Nay
legendary-yes = Aye
legendary-canceling = Belayin'...
legendary-downloading = Fetchin' Legendary { $version }: { $received } of { $size }
