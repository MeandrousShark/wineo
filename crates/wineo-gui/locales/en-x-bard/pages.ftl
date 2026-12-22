# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Turn back
pages-cancel = Forbear
pages-save = Inscribe
pages-reload = Lade once more
pages-revert = Put it aright
pages-reset = Put it aright
pages-discard = Cast away
pages-remove = Banish
pages-browse = Seek it out...
pages-log-in = Present thyself
pages-log-out = Take thy leave
pages-copy-link = Quill the link
pages-open-checkup = Open Checkup
pages-loading = Being laden...
pages-saving = Inscribing...
pages-checking = Looking...

## The file chooser's words. $error is what the system's portal said.

pages-select = Elect
pages-picker-not-local = Choose a file or folder that dwelleth here
pages-picker-unavailable = The file chooser is not to be had: { $error }. Enter a path in its stead.
pages-picker-failed = The file chooser is not to be had. Enter a path in its stead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Being laden with trash...
trash-check-again = Look once more
trash-empty = The trash standeth empty.
trash-removed-environments = Removed environments
trash-entry = { $name }   banished { $removed }
trash-entry-with-prefix = { $name }   banished { $removed }   prefix hath gone too
trash-hover-prefix = Prefix hath stayed in its place: { $path }
trash-hover-snapshots = Snapshots have stayed in their place: { $path }
trash-prefix-note = { $name }'s prefix at { $path } standeth where it is.
trash-restore = Call back
trash-delete-forever = Destroy forever
trash-delete-entry = Destroy this entry
trash-delete = Destroy
trash-empty-trash = Void the trash
trash-recover = Redeem
trash-interrupted = Interrupted operations
trash-interrupted-note = These trash operations need redeeming.
trash-name-id = { $name } ({ $id })
trash-cleanup = Scouring
trash-older-than = Destroy entries older than
trash-days = suns
trash-days-invalid = Age must needs be positive whole suns, such as 30.
trash-reviewing = Perusing trash entries...
trash-unreadable = Unreadable entries
trash-unreadable-blocks = { $id }   blocketh { $name }
trash-unreadable-blocks-all = { $id }   blocketh every environment
trash-unreadable-note = Could not be read: { $reason }.
trash-unreadable-by-hand = Could not be read ({ $reason }); peer into { $dir } and banish it by hand, since { $why }.
trash-confirm-title = Destroy trash entries
trash-confirm-intro = Permanently destroy these trash entries:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: cometh along
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: cometh not along

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Destroyed { $name } ({ $id }) forever.
trash-delete-failed = Could not destroy { $name } ({ $id }): { $error }
trash-restored = Environment { $name } hath been called back from trash { $id }.
trash-recovered = Redeemed { $name }.
trash-none-selected = Thou hast chosen no trash entries.
trash-review-failed = Could not peruse trash entry { $id }: { $error }

## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-separator = { ", " }
pages-list-two = { $first } and eke { $second }
pages-list-many = { $rest }, and eke { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Runners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = Hailing from Steam, Heroic, and Lutris
downloads-unused = Unemployed
downloads-used-by = employed by { $users }
downloads-different-one = { $source } hath a different build
downloads-different-many = { $sources } do have different builds
downloads-none-installed = Nought installed
downloads-delete = Destroy
downloads-refresh = Freshen
downloads-update-all = Mend all
downloads-choose = Fetch...
downloads-choose-title = Thou must choose a download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Lade more
downloads-install = Bring hither
downloads-download = Fetch
downloads-loading = Being laden with builds...
downloads-loading-releases = Being laden with releases...
downloads-warnings = Forewarnings
downloads-not-usable = Not fit for use
downloads-try-again = Once more
downloads-update-title = Mend downloads
downloads-update-ask =
    { $count ->
        [one] Wilt thou fetch this newer build?
       *[other] Wilt thou fetch these { $count } newer builds?
    }
downloads-older-kept = Older builds shall be kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, supplanting { $installed }
downloads-delete-title = Destroy download
downloads-delete-ask = Destroy { $name }?
downloads-frees = This freeth up { $size }.
downloads-measuring = Reckoning the size...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Setting out the download...
downloads-canceling-check = Forbearing the check...
downloads-canceling-download = Forbearing the download...
downloads-checking = Looking for newer builds
downloads-check-canceled = The look was forborne.
downloads-canceled = The fetch was forborne.
downloads-nothing-to-update = Nought to mend.
downloads-up-to-date = Everything standeth up to date.
downloads-no-releases = No supported stable releases did come to light.
downloads-deleted = Destroyed { $name }. { $size } hath been freed.
downloads-installed = Brought hither { $names }.
downloads-already = Already brought hither: { $names }.
downloads-update-canceled = The mending was forborne.
downloads-installed-in = Brought hither in { $path }
downloads-already-in = Already brought hither in { $path }
downloads-warning-skipped = Passed by { $path }: { $message }
downloads-skipped-runner = Runners / { $name }: { $reason }
downloads-skipped-external = { $source } / { $folder }: { $reason }
downloads-skipped-component = { $component } / { $name }: { $reason }
downloads-check-failed = Could not look upon { $provider }: { $error }
downloads-download-failed = Could not fetch { $name }: { $error }
downloads-step-downloaded = Fetched { $received } of { $total }
downloads-step = { $index } unto { $count }: { $line }
downloads-progress-downloading = Fetching { $provider }: { $received } of { $total }
downloads-progress-verifying = Proving { $provider }
downloads-progress-extracting = Drawing out { $provider }

pages-refresh = Freshen

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needeth heed)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = Nought of snapshots yet.
snapshots-loading = Being laden with snapshots...
snapshots-no-environments = No Wine environments dwell in this library.
snapshots-needs-recovery = A restore cut short needeth redeeming.
snapshots-marker-error = Restore redeeming marker: { $error }
snapshots-list-failed = Could not muster snapshots: { $error }
snapshots-roll-back = Wind back the restore
snapshots-restore = Call back
snapshots-delete = Destroy
snapshots-create = Forge
snapshots-create-ellipsis = Forge snapshot...
snapshots-create-title = Forge snapshot
snapshots-label = Snapshot label
snapshots-result = Outcome
snapshots-check = Look for problems
snapshots-create-ask = Forge snapshot { $label }?
snapshots-create-note = Snapshots need reflinks. Files beyond the walls are not included.
snapshots-restore-title = Call back snapshot
snapshots-restore-ask = Call back { $name } from { $label }?
snapshots-restore-note = The prefix and config shall be replaced. Files beyond the walls, art, and playtime bide in place.
snapshots-hide-config = Cloak config changes
snapshots-show-config = Reveal config changes
snapshots-delete-title = Destroy snapshot
snapshots-delete-ask = Destroy snapshot { $label }?
snapshots-delete-note = It cannot be called back from Trash.
snapshots-recover-title = Redeem the restore cut short
snapshots-recover-ask = Wind back the restore cut short?
snapshots-recover-note = This calleth back the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Forbearing snapshot work...
snapshots-finishing = Ending the changes...
snapshots-waiting = Tarrying for the prefix, then looking...
snapshots-checking-reviewed = Looking upon the perused snapshot...
snapshots-deleting = Destroying snapshot...
snapshots-rolling-back = Winding back the restore...
snapshots-invalid-label = Unfit snapshot label: employ letters, numbers, - or _.
snapshots-created = Forged snapshot { $label }.
snapshots-restored = Called back snapshot { $label }. Art and playtime bided in place.
snapshots-restored-keep-prefix = Called back snapshot { $label }. Art and playtime bided in place. Banish the old prefix by hand: { $path }
snapshots-deleted = Destroyed snapshot { $label }.
snapshots-recovered = Wound back the restore cut short.
snapshots-progress-checking =
    Looking upon { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-started =
    Copying out { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-copied = Copying out { $path }...
snapshots-progress-finished = The copying hath ended.

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Prefix: { $prefix }
    Runner: { $runner }
    Layout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = Links beyond the walls: nought
snapshots-report-link = External link: { $source } -> { $target }
snapshots-report-restore =
    Prefix: { $prefix }
    Snapshot: { $snapshot }
    Runner: { $current } -> { $saved }
    Layout: { $layout }
snapshots-report-current-config = Current config:
snapshots-report-saved-config = Saved config:


## The Tools pages (Run program and Winetricks). $name is an environment, $verb a winetricks verb, $code an exit code, $error what went wrong.

tools-run-program = Set program on
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg, or perchance /path/to/program.exe
tools-choose-program = Elect program
tools-arguments = Arguments (each chip standeth for one exact argument)
tools-argv = argv: { $preview }
tools-add-argument = Add an argument
tools-declared = Declared verbs
tools-no-verbs = Thou hast declared no verbs.
tools-verb-installed = { $verb }: Brought hither
tools-verb-missing = { $verb }: Wanting
tools-install-missing = Bring hither the wanting
tools-edit-settings = Amend in thy settings
tools-one-off = Verbs for once only
tools-add-verb = Add a verb hereto
tools-additional = Further arguments
tools-add-exact = Add the argument as writ
tools-installer-note = An installer window may unfold.
tools-variables = Temporary environment variables
tools-key = KEY
tools-value = VALUE
tools-add-variable = Add a variable hereto
tools-force-stop = Slay it
tools-run = Set it on
tools-run-verbs = Set them on
tools-open-winetricks = Unfold winetricks
tools-output = Output
tools-hint = Press Enter to set it on, Esc to turn back.

## What the Tools pages report while a run goes and when it ends.

tools-stopping = Ceasing...
tools-stopping-now = Ceasing now...
tools-preparing = Making ready...
tools-running = Runneth...
tools-starting = Setting out...
tools-building-prefix = Raising the prefix...
tools-preparing-components = Making ready the components...
tools-updating-desktop = Mending the desktop entries...
tools-preparing-winetricks = Making ready winetricks...
tools-asking-epic = Beseeching Epic...
tools-installing = Bringing hither { $verbs }...
tools-installing-step = Bringing hither { $verb } ({ $position } of { $total })...
tools-warning = Beware: { $note }
tools-choose-program-error = Thou must choose a program.
tools-add-verb-error = Thou must add a verb or argument.
tools-exec-exited-zero = Program made its exit with code 0. Other programs may yet be running in the prefix.
tools-exec-exited = Program made its exit with code { $code }. Other programs may yet be running in the prefix.
tools-winetricks-finished = Winetricks hath finished.
tools-winetricks-exited = Winetricks made its exit with code { $code }.
tools-installed-missing = Wanting declared verbs brought hither.
tools-canceled = Forborne.
tools-failed = Hath failed: { $error }

pages-none = Nought

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy it out unto the portable folder
portable-choose-folder = Thou must choose a portable folder.
portable-finishing = Ending the changes...
portable-canceling = Forbearing...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or name a path
portable-from-standard = Copy it out from the standard library.
portable-review = Peruse
portable-review-again = Peruse once more
portable-copy = Copy it out
portable-copy-name = Copy out { $name }
portable-preparing = Making ready the perusal...
portable-copied = Copied out { $name } unto the portable folder.
portable-copied-to = Copied out { $name } unto { $folder }.
portable-unchanged = The source environment standeth unchanged.
portable-warning = Beware: { $warning }
portable-another = Copy out unto another folder...
portable-source-failed = The source environment would not be laden.
portable-choose-error = Thou must choose a portable folder.
portable-waiting = Tarrying for the source to grow idle...
portable-rechecking = Looking whether the perusal still standeth true...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Looking upon source files... { $count } looked over
portable-progress-copying =
    { $count ->
        [one] Copying out { $count } file...
       *[other] Copying out { $count } files...
    }
portable-progress-checked =
    { $count ->
        [one] Looked over { $count } file.
       *[other] Looked over { $count } files.
    }
portable-progress-copied-so-far =
    { $count ->
        [one] Copied out { $count } file...
       *[other] Copied out { $count } files...
    }
portable-progress-copied =
    { $count ->
        [one] Copied out { $count } file.
       *[other] Copied out { $count } files.
    }

## The review of a portable copy. Headings end in a colon, and $list is a comma-separated list or the word for none.

portable-source-prefix = Source prefix: { $path }
portable-folder-line = Portable folder: { $path }
portable-destination-prefix = Destination prefix: { $path }
portable-runner-layout = Runner: { $runner } | layout: { $layout }
portable-targets = Targets: { $list }
portable-snapshots = Snapshots: { $list }
portable-art-copied = Art and playtime are copied out.
portable-desktop-disabled = Desktop entries do stay disabled.
portable-program-files = Program files bide where they are.
portable-full-space = This copy taketh full space.
portable-reflink-unknown = Reflink support: none can tell.
portable-snapshots-reflinks = Copied out snapshots need reflinks for future forging or calling back.
portable-changed-settings = Thy settings exchanged:
portable-external-paths = Paths beyond the walls:
portable-literal-paths = Source paths, as writ:
portable-external-files = Files and links beyond the walls (they bide at the source):
portable-snapshot-links = Links beyond the walls in snapshots:
portable-templates = Copied out templates:
portable-first-with-config = First copy: the source global config cometh along.
portable-first-no-config = First copy: the portable folder hath no config directory yet.
portable-keeps-config = The folder keepeth its own global config and templates.
portable-took-full-space = This copy did take full space.
portable-reflink-was-unknown = Reflink support was none could tell during the perusal.
portable-still-original = Some source paths and files beyond the walls still point unto their first homes.
portable-still-snapshot-links = Some copied snapshot links still point beyond the portable folder.
portable-still-outside = Some target or ROM paths still point beyond the portable folder.
portable-discard-title = Cast away portable copy details?
portable-discard-note = The folder path shall be made void.
portable-keep-editing = Keep amending


## The Art page and its picker. $name is an environment, $kind a kind of art (icon, grid, hero, or logo) that each message words in its own select, $id a SteamGridDB number.

art-where-icon = In the app menu and desktop entry
art-where-grid = Upon the library card
art-where-hero = Atop the detail panel
art-where-logo = Upon the hero, in the panel's corner
art-showing-target = Target: { $name }
art-showing-environment = Environment
art-not-picked = Not chosen
art-downloading-of = Fetching { $received } of { $total }
art-downloading = Fetching { $received }
art-downloading-start = Fetching...
art-select-artwork = Choose { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-no-matches = No matches to be had
art-picker-title = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } art unto { $name }
art-title = The art of { $name }
art-game = SteamGridDB game
art-change = Exchange
art-needs-key = Add a SteamGridDB key in thy settings to seek artwork or exchange the game.
art-settings = Unto thy settings
art-loading = Being laden with art...
art-showing = Revealing
art-from-environment = Lent by the environment
art-find = Seek...
art-fetch-missing = Fetch the wanting
art-fetching-missing = Fetching the wanting art...
art-use-environment = Employ the environment's art
art-enter-path = Name a path for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-file-path = Path unto the file
art-use-file = Employ the file
art-choose-game = Thou must choose a SteamGridDB game
art-search-games = Seek games
art-search = Seek
art-searching = Seeking...
art-game-matches = Games that match
art-use-game = Employ this game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = Of GOG, game { $game }
art-source-epic = Of Epic, game { $game }
art-source-manual = By hand
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = Could not reveal this image
art-no-art = Nought of art

## The picker of SteamGridDB images.

art-unknown-author = Author none can tell
art-unknown-size = Size none can tell
art-unknown-style = Style none can tell
art-unknown-score = Score none can tell
art-details = SteamGridDB #{ $id } drawn by { $author } - { $dimensions } - { $style } - scored { $score }
art-filters-open = Filters ^
art-filters-closed = Filters v
art-loading-images = Being laden with SteamGridDB images...
art-no-images = No images to be had.
art-select-image = Choose an image to behold its details.
art-use = Employ
art-animated = Lively
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Divers sizes
art-preview-unavailable = Preview not to be had
art-loading-preview = Preview being laden...
art-no-preview = Nought to preview
art-best-match = Fairest match
art-other-size = Divers size
art-selected = Chosen


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Digest
checkup-none-found = Nought amiss.
checkup-none-in =
    { $count ->
        [one] Nought amiss in { $count } environment.
       *[other] Nought amiss in { $count } environments.
    }
checkup-errors =
    { $count ->
        [one] Thou hast { $count } error
       *[other] Thou hast { $count } errors
    }
checkup-warnings =
    { $count ->
        [one] Thou hast { $count } warning
       *[other] Thou hast { $count } warnings
    }
checkup-fix =
    { $count ->
        [one] Mend { $count } problem
       *[other] Mend { $count } problems
    }
checkup-roll-back = Wind back the restore
checkup-install-log = Bringing hither log
checkup-recover-title = Redeem the restore cut short
checkup-recover-ask = Wind back the restore cut short for { $environment }?
checkup-recover-note = This calleth back the old prefix and config. The winding back must finish ere thou shuttest.
checkup-delete-title = Destroy trash entry none can read
checkup-delete-ask = Permanently destroy trash entry { $id }?
checkup-delete-note = This destroyeth everything it kept. What's done cannot be undone.

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Mending...
checkup-deleting-entry = Destroying trash entry...
checkup-rolling-back = Winding back the restore...
checkup-canceling = Forbearing...
checkup-force-stopping = Slaying it...
checkup-nothing-fixed = Nought was mended.
checkup-fixed =
    { $count ->
        [one] Mended { $count } problem.
       *[other] Mended { $count } problems.
    }
checkup-fix-failed = error: { $fix } hath failed: { $error }
checkup-warning = beware: { $warning }
checkup-canceled = Forborne.
checkup-canceled-skipped =
    { $count ->
        [one] Forborne. { $count } fix passed by.
       *[other] Forborne. { $count } fixes passed by.
    }
checkup-downloading = Fetching { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $kind is icon, grid, hero, or logo; $component, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Bring hither { $environment }'s wanting winetricks verbs
checkup-fix-download = Fetch { $component } { $version }
checkup-fix-download-latest = Fetch the newest { $component }
checkup-fix-lost-run = Scour { $environment }'s lost run
checkup-fix-installer = Scour after { $environment }'s unended installer
checkup-fix-state = Banish { $environment }'s leftover state
checkup-fix-desktop = Banish { $environment }'s desktop entry
checkup-fix-desktop-target = Banish { $environment }'s desktop entry for { $target }
checkup-fix-rewrite = Write anew the desktop entries of { $environment }
checkup-fix-art-record-target = Let fall { $environment }'s wanting { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record for { $target }
checkup-fix-art-record = Let fall { $environment }'s wanting { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record
checkup-fix-art-target = Let fall { $environment }'s art records for { $target }
checkup-fix-stats = Banish { $environment }'s leftover play stats
checkup-fix-recover-trash = Redeem trash entry { $id } cut short
checkup-fix-delete-trash = Destroy trash entry { $id } none can read
checkup-fix-snapshot = Wind back { $environment }'s snapshot restore cut short
checkup-fix-forget-gog = Forget the destroyed GOG folder { $folder }
checkup-fix-release-gog = Void { $owner } as the owner of { $folder }
checkup-fix-rename-global = Christen anew the global config's deprecated keys
checkup-fix-rename-environment = Christen anew { $name }'s deprecated keys
checkup-fix-rename-template = Christen anew template { $name }'s deprecated keys
checkup-fix-rename-art = Christen anew { $name }'s deprecated art keys
checkup-fix-repair-library = Mend library.toml, keeping a copy of the original
checkup-fix-stray-library = Banish library.toml entries for environments that exist not

## Log panels: the library panel, Snapshots reports, and Tools output.

log-copy = Quill it
log-copied = Quilled
log-jump-to-end = Hie to the end

## Legendary, on Settings, Stores, and the Epic pages. The offer says what
## the terminal says.

legendary-own = Legendary { $version }, fetched by wineo
legendary-setting = Legendary { $version }, as set by [epic] legendary ({ $path })
legendary-path = Legendary { $version }, upon PATH ({ $path })
legendary-older = The legendary upon PATH ({ $path }) is { $version }, older than { $floor }.
legendary-question = Epic needeth Legendary { $version } ({ $megabytes } MB, from its GitHub releases). Wilt thou fetch it?
legendary-no = Nay
legendary-yes = Yea
legendary-canceling = Forbearing...
legendary-downloading = Fetching Legendary { $version }: { $received } of { $size }
