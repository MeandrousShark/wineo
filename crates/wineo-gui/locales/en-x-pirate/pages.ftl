# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Back out
pages-cancel = Belay that
pages-save = Save it
pages-reload = Fetch it afresh
pages-revert = Put it back
pages-reset = Start over
pages-discard = Toss it
pages-remove = Cast off
pages-browse = Rummage...
pages-log-in = Sign aboard
pages-log-out = Sign off
pages-copy-link = Copy the link down
pages-open-checkup = Open Checkup
pages-loading = Gatherin' it up...
pages-saving = Lockin' it in...
pages-checking = Havin' a look...

## The file chooser's words. $error is what the system's portal said.

pages-select = Pick it
pages-picker-not-local = Pick a file or folder from this here machine
pages-picker-unavailable = The file chooser be out o' reach: { $error }. Type a path instead.
pages-picker-failed = The file chooser be out o' reach. Type a path instead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Gatherin' the trash...
trash-check-again = Have another look
trash-empty = The trash be empty.
trash-removed-environments = Removed environments
trash-entry = { $name }   cast off { $removed }
trash-entry-with-prefix = { $name }   removed { $removed }, prefix aboard
trash-hover-prefix = Prefix left aboard at { $path }
trash-hover-snapshots = Snapshots left aboard at { $path }
trash-prefix-note = { $name }'s prefix at { $path } stays where it be.
trash-restore = Haul back
trash-delete-forever = Scuttle forever
trash-delete-entry = Scuttle this entry
trash-delete = Scuttle
trash-empty-trash = Dump the trash overboard
trash-recover = Salvage
trash-interrupted = Interrupted operations
trash-interrupted-note = These trash jobs be needin' recovery.
trash-name-id = { $name } ({ $id })
trash-cleanup = Swab the deck
trash-older-than = Scuttle entries older than
trash-days = days at sea
trash-days-invalid = Age be needin' positive whole days, like 30.
trash-reviewing = Inspectin' trash entries...
trash-unreadable = Unreadable entries
trash-unreadable-blocks = { $id }   be blockin' { $name }
trash-unreadable-blocks-all = { $id }   be blockin' every environment
trash-unreadable-note = No readin' it: { $reason }.
trash-unreadable-by-hand = Can't be read ({ $reason }); inspect { $dir } and cast it off by hand, since { $why }.
trash-confirm-title = Scuttle trash entries
trash-confirm-intro = Permanently scuttle these trash entries:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: aboard
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: not aboard

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Scuttled { $name } ({ $id }) forever.
trash-delete-failed = Failed to scuttle { $name } ({ $id }): { $error }
trash-restored = Hauled environment { $name } back from trash { $id }.
trash-recovered = Salvaged { $name }.
# Recovering an interrupted delete finishes it.
trash-recover-deleted = Scuttled { $name }.
trash-none-selected = Ye've picked no trash entries.
trash-review-failed = Could not look over trash entry { $id }: { $error }

## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-list-two = { $first } an' { $second }
pages-list-many = { $rest }, an' { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Runners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = Hailin' from Steam, Heroic, and Lutris
downloads-unused = idle
downloads-used-by = in use by { $users }
downloads-different-one = { $source } carries a different build
downloads-different-many = { $sources } carry different builds
downloads-none-installed = Nothin' installed
downloads-delete = Scuttle
downloads-refresh = Refresh it
downloads-update-all = Refit the lot
downloads-choose = Haul down...
downloads-choose-title = Pick yer download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Fetch more
downloads-install = Bring aboard
downloads-download = Haul down
downloads-loading = Gatherin' builds...
downloads-loading-releases = Gatherin' releases...
downloads-warnings = Storm warnin's
downloads-not-usable = Not fit fer use
downloads-try-again = Have another go
downloads-update-title = Freshen the downloads
downloads-update-ask =
    { $count ->
        [one] Fetch this newer build?
       *[other] Fetch these { $count } newer builds?
    }
downloads-older-kept = Older builds be kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, takin' the place o' { $installed }
downloads-delete-title = Scuttle download
downloads-delete-ask = Scuttle { $name }?
downloads-frees = This frees up { $size } o' space.
downloads-measuring = Sizin' it up...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Kickin' off the haul down...
downloads-canceling-check = Belayin' the check...
downloads-canceling-download = Belayin' the haul down...
downloads-checking = Checkin' fer newer builds
downloads-check-canceled = Check belayed.
downloads-canceled = Download belayed.
downloads-nothing-to-update = Nothin' needs a refit.
downloads-up-to-date = Everythin' be up to date.
downloads-no-releases = No supported stable releases spotted.
downloads-deleted = Scuttled { $name }. { $size } freed.
downloads-installed = Got { $names } installed.
downloads-already = Already aboard: { $names }.
downloads-update-canceled = Update belayed.
downloads-installed-in = Installed over at { $path }
downloads-already-in = Already aboard in { $path }
downloads-warning-skipped = Passed over { $path }: { $message }
downloads-skipped-runner = Runners / { $name }: { $reason }
downloads-skipped-external = { $source } / { $folder }: { $reason }
downloads-skipped-component = { $component } / { $name }: { $reason }
downloads-check-failed = Couldn't get word from { $provider }: { $error }
downloads-download-failed = Couldn't fetch { $name }: { $error }
downloads-step-downloaded = Downloaded { $received } o' { $total }
downloads-step = { $index } o' { $count }: { $line }
downloads-progress-downloading = Haulin' down { $provider }: { $received } of { $total }
downloads-progress-verifying = Makin' sure { $provider } be sound
downloads-progress-extracting = Unpackin' { $provider }

pages-refresh = Refresh it

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needs a look)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = Nary a snapshot yet.
snapshots-loading = Gatherin' snapshots...
snapshots-no-environments = Nary a Wine environment in this library.
snapshots-needs-recovery = An interrupted restore needs salvagin'.
snapshots-marker-error = Trouble with the restore recovery marker: { $error }
snapshots-list-failed = Couldn't round up the snapshots: { $error }
snapshots-roll-back = Wind back the restore
snapshots-restore = Haul back
snapshots-delete = Scuttle
snapshots-create = Build it
snapshots-create-ellipsis = Build a snapshot...
snapshots-create-title = Build a snapshot
snapshots-label = Snapshot label
snapshots-result = Outcome
snapshots-check = Check fer problems
snapshots-create-ask = Shall we take snapshot { $label }?
snapshots-create-note = Snapshots need reflinks. External files ain't included.
snapshots-restore-title = Haul back a snapshot
snapshots-restore-ask = Haul { $name } back from { $label }?
snapshots-restore-note = The prefix and config will be replaced. External files, art, and playtime stay put.
snapshots-hide-config = Stow the config changes below
snapshots-show-config = Lay out the config changes
snapshots-delete-title = Scuttle snapshot
snapshots-delete-ask = Scuttle snapshot { $label }?
snapshots-delete-note = It can't be fetched back from Trash.
snapshots-recover-title = Salvage interrupted restore
snapshots-recover-ask = Wind back the restore that got cut short?
snapshots-recover-note = This hauls back the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Belayin' snapshot work...
snapshots-finishing = Wrappin' up changes...
snapshots-waiting = Waitin' fer the prefix, then checkin'...
snapshots-checking-reviewed = Havin' a look at the reviewed snapshot...
snapshots-deleting = Scuttlin' snapshot...
snapshots-rolling-back = Windin' back the restore...
snapshots-invalid-label = That snapshot label won't do: use letters, numbers, - or _.
snapshots-created = Took snapshot { $label }.
snapshots-restored = Hauled back snapshot { $label }. Art and playtime stayed put.
snapshots-restored-keep-prefix = Restored snapshot { $label }. Art and playtime stayed in place. Cast off the old prefix by hand: { $path }
snapshots-deleted = Scuttled snapshot { $label }.
snapshots-recovered = Wound back the restore that got cut short.
snapshots-progress-checking =
    Havin' a look at { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-started =
    Copyin' { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-copied = Copyin' { $path }...
snapshots-progress-finished = Copyin' be done.

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Prefix: { $prefix }
    Runner: { $runner }
    Layout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = External links: nary a one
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

tools-run-program = Run any program ye like
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg or /path/to/yer/program.exe
tools-choose-program = Pick a program
tools-arguments = Arguments (each chip be one exact argument)
tools-argv = argv: { $preview }
tools-add-argument = Add a fresh argument
tools-declared = Declared verbs
tools-no-verbs = Nary a verb declared.
tools-verb-installed = { $verb }: Aboard
tools-verb-missing = { $verb }: Gone missin'
tools-install-missing = Bring aboard what's missin'
tools-edit-settings = Change it in Settin's
tools-one-off = Single-use verbs
tools-add-verb = Add a fresh verb
tools-additional = Extra arguments
tools-add-exact = Add an argument word fer word
tools-installer-note = An installer window may pop open.
tools-variables = Temporary environment variables
tools-key = KEY
tools-value = VALUE
tools-add-variable = Add a fresh variable
tools-force-stop = Cut the line
tools-run = Run it
tools-run-verbs = Run them verbs
tools-open-winetricks = Crack open winetricks
tools-output = Output
tools-hint = Press Enter to run it, Esc to turn back.

## What the Tools pages report while a run goes and when it ends.

tools-stopping = Droppin' anchor...
tools-stopping-now = Cuttin' the line...
tools-preparing = Gettin' ready...
tools-running = Up an' runnin'...
tools-starting = Kickin' things off...
tools-building-prefix = Layin' down the prefix...
tools-preparing-components = Gettin' the components ready...
tools-updating-desktop = Refittin' the desktop entries...
tools-preparing-winetricks = Gettin' winetricks ready...
tools-asking-epic = Hailin' Epic...
tools-installing = Bringin' aboard { $verbs }...
tools-installing-step = Bringin' aboard { $verb } ({ $position } of { $total })...
tools-warning = Storm warnin': { $note }
tools-choose-program-error = Pick a program first.
tools-add-verb-error = Put in a verb or argument.
tools-exec-exited-zero = Program exited with code 0. Other programs may still be chuggin' along in the prefix.
tools-exec-exited = Program exited with code { $code }. Other programs may still be chuggin' along in the prefix.
tools-winetricks-finished = Winetricks be finished.
tools-winetricks-exited = Winetricks sailed off with code { $code }.
tools-installed-missing = Missin' declared verbs brought aboard.
tools-canceled = Belayed.
tools-failed = Went awry: { $error }

pages-none = Nothin'

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy it over to a portable folder
portable-choose-folder = Pick a portable folder
portable-finishing = Wrappin' up changes...
portable-canceling = Belayin'...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or type a path
portable-from-standard = Copy it over from the standard library.
portable-review = Look it over
portable-review-again = Look again
portable-copy = Copy it
portable-copy-name = Copy { $name } over
portable-preparing = Gettin' the review ready...
portable-copied = Copied { $name } over to the portable folder.
portable-copied-to = Copied { $name } over to { $folder }.
portable-unchanged = The source environment be unchanged.
portable-warning = Storm warnin': { $warning }
portable-another = Copy to yet another folder...
portable-source-failed = The source environment couldn't be loaded aboard.
portable-choose-error = Pick a portable folder first.
portable-waiting = Waitin' fer the source to go idle...
portable-canceled-waiting = portable copy belayed while waitin' fer the source to settle down
portable-rechecking = Checkin' that the review be still current...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Havin' a look at source files... { $count } checked
portable-progress-copying =
    { $count ->
        [one] Copyin' { $count } file...
       *[other] Copyin' { $count } files...
    }
portable-progress-checked =
    { $count ->
        [one] Looked over { $count } file.
       *[other] Looked over { $count } files.
    }
portable-progress-copied-so-far =
    { $count ->
        [one] Copied { $count } file so far...
       *[other] Copied { $count } files so far...
    }
portable-progress-copied =
    { $count ->
        [one] Copied over { $count } file.
       *[other] Copied over { $count } files.
    }

## The review of a portable copy. Headings end in a colon, and $list is a comma-separated list or the word for none.

portable-source-prefix = Source prefix: { $path }
portable-folder-line = Portable folder: { $path }
portable-destination-prefix = Destination prefix: { $path }
portable-runner-layout = Runner: { $runner } | layout: { $layout }
portable-targets = Targets: { $list }
portable-snapshots = Snapshots: { $list }
portable-art-copied = Art and playtime be copied.
portable-desktop-disabled = Desktop entries stay switched off.
portable-program-files = Program files stay where they be.
portable-full-space = This copy be takin' full space.
portable-reflink-unknown = Reflink support be unknown.
portable-snapshots-reflinks = Copied snapshots need reflinks fer future create or restore.
portable-changed-settings = These settings be changed:
portable-external-paths = These paths be external:
portable-literal-paths = These source paths be literal:
portable-external-files = External files and links (they stay put at the source):
portable-snapshot-links = The snapshots carry these external links:
portable-templates = Templates copied over:
portable-first-with-config = First copy: the source global config sails along.
portable-first-no-config = First copy: the portable folder has no config directory yet.
portable-keeps-config = The folder keeps its own global config and templates aboard.
portable-took-full-space = This copy ate up full space.
portable-reflink-was-unknown = Reflink support were unknown durin' review.
portable-still-original = Some source paths and external files still point at the original berths.
portable-still-snapshot-links = Some copied snapshot links still be pointin' outside the portable folder.
portable-still-outside = Some target or ROM paths still be pointin' outside the portable folder.
portable-discard-title = Toss the portable copy details?
portable-discard-note = The folder path will be wiped clean.
portable-keep-editing = Keep tinkerin'


## The Art page and its picker. $name is an environment, $kind a kind of art (icon, grid, hero, or logo) that each message words in its own select, $id a SteamGridDB number.

art-where-icon = In the app menu an' desktop entry
art-where-grid = On the library card
art-where-hero = The top o' the detail panel
art-where-logo = Over the hero, up in the panel corner
art-showing-target = Target: { $name }
art-showing-environment = Environment
art-not-picked = Not picked yet
art-downloading-of = Haulin' down { $received } of { $total }
art-downloading = Haulin' down { $received }
art-downloading-start = Haulin' down...
art-select-artwork = Choose { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-no-matches = No matches spotted
art-picker-title = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } art fer { $name }
art-title = { $name }'s art
art-game = SteamGridDB game
art-change = Swap
art-needs-key = Add a SteamGridDB key in Settin's to hunt down artwork or swap the game.
art-settings = Settin's
art-loading = Gatherin' art...
art-showing = Lookin' at
art-from-environment = Inherited from the environment
art-find = Hunt...
art-fetch-missing = Hunt the rest
art-fetching-missing = Huntin' the missin' art...
art-use-environment = Use the environment's art
art-enter-path = Enter a path fer { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-file-path = Path to the file
art-use-file = Take that file
art-choose-game = Choose yer SteamGridDB game
art-search-games = Search fer games
art-search = Search it
art-searching = Huntin'...
art-game-matches = Games that match
art-use-game = Use this game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = GOG's game { $game }
art-source-epic = Epic's game { $game }
art-source-manual = By hand
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = This image won't show
art-no-art = No art aboard

## The picker of SteamGridDB images.

art-unknown-author = Nobody knows the author
art-unknown-size = Size unknown
art-unknown-style = Style unknown
art-unknown-score = Score unknown
art-details = SteamGridDB #{ $id }, drawn by { $author } - { $dimensions } - { $style } - scored { $score }
art-filters-open = Filters ^
art-filters-closed = Filters v
art-loading-images = Gatherin' SteamGridDB images...
art-no-images = No images spotted.
art-select-image = Pick an image to see its details.
art-use = Take it
art-animated = Movin' picture
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Odd sizes
art-preview-unavailable = No preview to be had
art-loading-preview = Gatherin' the preview...
art-no-preview = No preview aboard
art-best-match = Best catch
art-other-size = Odd size
art-selected = Chosen


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Summary o' the voyage
checkup-none-found = No problems spotted.
checkup-none-in =
    { $count ->
        [one] Nary a problem in { $count } environment.
       *[other] Nary a problem in { $count } environments.
    }
checkup-errors =
    { $count ->
        [one] { $count } error aboard
       *[other] { $count } errors aboard
    }
checkup-warnings =
    { $count ->
        [one] { $count } storm warnin'
       *[other] { $count } storm warnin's
    }
checkup-fix =
    { $count ->
        [one] Mend { $count } problem
       *[other] Mend { $count } problems
    }
checkup-roll-back = Wind back the restore
checkup-install-log = Install logbook
checkup-recover-title = Salvage interrupted restore
checkup-recover-ask = Wind back the interrupted restore fer { $environment }?
checkup-recover-note = This restores the old prefix and config. The rollback must finish before ye close up.
checkup-delete-title = Scuttle unreadable trash entry
checkup-delete-ask = Permanently scuttle trash entry { $id }?
checkup-delete-note = This scuttles everythin' it kept and can't be undone.

## Prefixes no environment uses, each with its own buttons. checkup-unowned
## stands above them, among problems worded by wineo's core, and $count is how
## many follow. leftover-move is the other button.

checkup-unowned =
    { $count ->
        [one] no environment here sails with this prefix:
       *[other] no environment here sails with these { $count } prefixes:
    }
checkup-unowned-lost = Its config be missin', so it can't go to the trash from here.
checkup-unowned-unusable = It can't sail again: { $error }
checkup-use-again = Sail with it again

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Mendin'...
checkup-deleting-entry = Scuttlin' trash entry...
checkup-rolling-back = Windin' back the restore...
checkup-canceling = Belayin'...
checkup-force-stopping = Cuttin' the line...
checkup-nothing-fixed = Nothin' got mended.
checkup-fixed =
    { $count ->
        [one] Mended { $count } problem.
       *[other] Mended { $count } problems.
    }
checkup-fix-failed = error: { $fix } went awry: { $error }
checkup-warning = storm warnin': { $warning }
checkup-canceled = Belayed.
checkup-canceled-skipped =
    { $count ->
        [one] Belayed. { $count } fix skipped.
       *[other] Belayed. { $count } fixes skipped.
    }
checkup-downloading = Haulin' down { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $kind is icon, grid, hero, or logo; $component, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Bring aboard { $environment }'s missin' winetricks verbs
checkup-fix-download = Haul down { $component } { $version }
checkup-fix-download-latest = Haul down the newest { $component }
checkup-fix-lost-run = Tidy up { $environment }'s lost run
checkup-fix-installer = Tidy up after { $environment }'s unfinished installer
checkup-fix-state = Cast off { $environment }'s leftover state
checkup-fix-desktop = Cast off { $environment }'s desktop entry
checkup-fix-desktop-target = Cast off { $environment }'s desktop entry fer { $target }
checkup-fix-rewrite = Write { $environment }'s desktop entries afresh
checkup-fix-art-record-target = Drop { $environment }'s missin' { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record fer { $target }
checkup-fix-art-record = Drop { $environment }'s lost { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record
checkup-fix-art-target = Drop { $environment }'s art records fer { $target }
checkup-fix-stats = Cast off { $environment }'s leftover play stats
checkup-fix-recover-trash = Salvage interrupted trash entry { $id }
checkup-fix-delete-trash = Scuttle unreadable trash entry { $id }
checkup-fix-snapshot = Wind back { $environment }'s snapshot restore that got cut short
checkup-fix-forget-gog = Forget the scuttled GOG folder { $folder }
checkup-fix-release-gog = Clear { $owner } as the owner o' { $folder }
checkup-fix-gog-files = Heave the leftover GOG files { $path } overboard
checkup-fix-rename-global = Give the global config's deprecated keys their new names
checkup-fix-rename-environment = Give { $name }'s deprecated keys their new names
checkup-fix-rename-template = Give template { $name }'s deprecated keys their new names
checkup-fix-rename-art = Give { $name }'s deprecated art keys their new names
checkup-fix-repair-library = Repair library.toml, keepin' a copy o' the original
checkup-fix-stray-library = Cast off library.toml entries fer environments that don't exist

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

## What went wrong with a file or a picture. Each stands alone or after another sentence and a colon, so it starts small and has no full stop. $path is a whole path, and $error the system's own words.

panel-program-not-found = couldn't find the wineo-gui binary aboard
panel-hook-output-lost = couldn't catch the hook's output
panel-log-unopened = couldn't pry open { $path }
checkup-folder-not-created = couldn't build { $path }
remove-measuring-canceled = measurin' belayed
remove-unreadable = couldn't read { $path }: { $error }
art-changed-before-game = the environment changed afore its game could be stowed
art-changed-before-entries = the environment changed afore its desktop entries could be squared away
artwork-undecoded = couldn't make out { $path }
artwork-image-invalid = couldn't make out the picture
artwork-unreadable = couldn't read { $path }
artwork-svg-file-invalid = couldn't make sense o' { $path }
artwork-svg-invalid = couldn't make sense o' the SVG
artwork-svg-too-large = the SVG be too big fer the hold
