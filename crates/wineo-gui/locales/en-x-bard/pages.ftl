# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Turn back
pages-cancel = Forbear
pages-save = Inscribe
pages-reload = Summon anew
pages-revert = Put it aright
pages-reset = Put it aright
pages-discard = Cast away
pages-remove = Banish
pages-browse = Seek it out...
pages-log-in = Present thyself
pages-log-out = Take thy leave
pages-copy-link = Quill the link
pages-open-checkup = Unfold Checkup
pages-loading = Summoning...
pages-saving = Inscribing...
pages-checking = Looking...

## The file chooser's words. $error is what the system's portal said.

pages-select = Elect
pages-picker-not-local = Choose a file or folder upon this machine
pages-picker-unavailable = The file chooser is not to be had: { $error }. Give a path instead.
pages-picker-failed = The file chooser is not to be had. Give a path instead.


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Summoning the trash...
trash-check-again = Look once more
trash-empty = The trash standeth empty.
trash-removed-environments = Removed environments
trash-entry = { $name }   banished { $removed }
trash-entry-with-prefix = { $name }   banished { $removed }   prefix included
trash-hover-prefix = Prefix left where it lay: { $path }
trash-hover-snapshots = Snapshots left where they lay: { $path }
trash-prefix-note = { $name }'s prefix at { $path } stayeth where it is.
trash-restore = Call back
trash-delete-forever = Destroy forever
trash-delete-entry = Destroy this entry
trash-delete = Destroy
trash-empty-trash = Void the trash
trash-recover = Redeem
trash-interrupted = Interrupted operations
trash-interrupted-note = These trash operations need redeeming.
trash-name-id = { $name } ({ $id })
trash-cleanup = Tidying
trash-older-than = Destroy entries older than
trash-days = days
trash-days-invalid = Age must needs be positive whole days, such as 30.
trash-reviewing = Perusing trash entries...
trash-unreadable = Unreadable entries
trash-unreadable-blocks = { $id }   blocketh { $name }
trash-unreadable-blocks-all = { $id }   blocketh every environment
trash-unreadable-note = Cannot be read: { $reason }.
trash-unreadable-by-hand = Cannot be read ({ $reason }); look into { $dir } and banish it by hand, since { $why }.
trash-confirm-title = Destroy trash entries
trash-confirm-intro = Destroy these trash entries forever:
trash-confirm-entry-with-prefix = { $name } ({ $id })   prefix: included
trash-confirm-entry-without-prefix = { $name } ({ $id })   prefix: not included

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Destroyed { $name } ({ $id }) forever.
trash-delete-failed = Could not destroy { $name } ({ $id }): { $error }
trash-restored = Called back environment { $name } from trash { $id }.
trash-recovered = Redeemed { $name }.
# Recovering an interrupted delete finishes it.
trash-recover-deleted = Destroyed { $name }.
trash-none-selected = Thou hast chosen no trash entries.
trash-review-failed = Could not peruse trash entry { $id }: { $error }

## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-list-two = { $first } and { $second }
pages-list-many = { $rest }, and { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Runners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = Kept by Steam, Heroic, and Lutris
downloads-unused = unused
downloads-used-by = in use by { $users }
downloads-different-one = { $source } holdeth a different build
downloads-different-many = { $sources } hold different builds
downloads-none-installed = Nought installed
downloads-delete = Destroy
downloads-refresh = Freshen
downloads-update-all = Mend all
downloads-choose = Fetch...
downloads-choose-title = Elect a download
downloads-provider = Provider
downloads-release = Release
downloads-load-more = Summon more
downloads-install = Bring hither
downloads-download = Fetch
downloads-loading = Summoning builds...
downloads-loading-releases = Summoning releases...
downloads-warnings = Warnings
downloads-not-usable = Unfit for use
downloads-try-again = Once more
downloads-update-title = Mend downloads
downloads-update-ask =
    { $count ->
        [one] Wilt thou fetch this newer build?
       *[other] Wilt thou fetch these { $count } newer builds?
    }
downloads-older-kept = Older builds shall be kept.
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, in place of { $installed }
downloads-delete-title = Destroy download
downloads-delete-ask = Destroy { $name }?
downloads-frees = This freeth { $size }.
downloads-measuring = Taking its measure...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Setting the download forth...
downloads-canceling-check = Forbearing the check...
downloads-canceling-download = Forbearing the download...
downloads-checking = Looking for newer builds
downloads-check-canceled = Check forborne.
downloads-canceled = Download forborne.
downloads-nothing-to-update = Nought to mend.
downloads-up-to-date = Everything is already the newest.
downloads-no-releases = No supported stable releases were found.
downloads-deleted = Destroyed { $name }. { $size } hath been freed.
downloads-installed = Brought hither { $names }.
downloads-already = Already brought hither: { $names }.
downloads-update-canceled = Mending forborne.
downloads-installed-in = Brought hither in { $path }
downloads-already-in = Already brought hither in { $path }
downloads-warning-skipped = Passed by { $path }: { $message }
downloads-skipped-runner = Runners / { $name }: { $reason }
downloads-skipped-external = { $source } / { $folder }: { $reason }
downloads-skipped-component = { $component } / { $name }: { $reason }
downloads-check-failed = Could not look over { $provider }: { $error }
downloads-download-failed = Could not fetch { $name }: { $error }
downloads-step-downloaded = Fetched { $received } of { $total }
downloads-step = { $index } of { $count }: { $line }
downloads-progress-downloading = Fetching { $provider }: { $received } of { $total }
downloads-progress-verifying = Proving { $provider }
downloads-progress-extracting = Drawing out { $provider }

pages-refresh = Freshen

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needeth attention)
snapshots-environment = Environment
snapshots-saved = Saved snapshots
snapshots-none = No snapshots as yet.
snapshots-loading = Summoning snapshots...
snapshots-no-environments = No Wine environments dwell in this library.
snapshots-needs-recovery = An interrupted restore needeth redeeming.
snapshots-marker-error = Marker for redeeming the restore: { $error }
snapshots-list-failed = Could not call the roll of snapshots: { $error }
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
snapshots-create-note = Snapshots need reflinks. External files are not included.
snapshots-restore-title = Call back snapshot
snapshots-restore-ask = Call back { $name } from { $label }?
snapshots-restore-note = The prefix and config shall be replaced. External files, art, and playtime stay in place.
snapshots-hide-config = Cloak config changes
snapshots-show-config = Reveal config changes
snapshots-delete-title = Destroy snapshot
snapshots-delete-ask = Destroy snapshot { $label }?
snapshots-delete-note = It cannot be called back from Trash.
snapshots-recover-title = Redeem interrupted restore
snapshots-recover-ask = Wind back the interrupted restore?
snapshots-recover-note = This calleth back the old prefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Forbearing snapshot work...
snapshots-finishing = Ending the changes...
snapshots-waiting = Awaiting the prefix, then looking...
snapshots-checking-reviewed = Looking over the perused snapshot...
snapshots-deleting = Destroying snapshot...
snapshots-rolling-back = Winding back the restore...
snapshots-invalid-label = Unfit snapshot label: use letters, numbers, - or _.
snapshots-created = Forged snapshot { $label }.
snapshots-restored = Called back snapshot { $label }. Art and playtime stayed in place.
snapshots-restored-keep-prefix = Called back snapshot { $label }. Art and playtime stayed in place. Banish the old prefix by hand: { $path }
snapshots-deleted = Destroyed snapshot { $label }.
snapshots-recovered = Wound back the interrupted restore.
snapshots-progress-checking =
    Looking over { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-started =
    Copying out { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }...
snapshots-progress-copied = Copying out { $path }...
snapshots-progress-finished = The copy is complete.

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Prefix: { $prefix }
    Runner: { $runner }
    Layout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = External links: nought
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

tools-run-program = Set a program on
tools-winetricks = Winetricks
tools-environment = Environment: { $name }
tools-program-placeholder = winecfg, or perchance /path/to/program.exe
tools-choose-program = Elect program
tools-arguments = Arguments (each chip standeth for one exact argument)
tools-argv = argv: { $preview }
tools-add-argument = Add an argument
tools-declared = Declared verbs
tools-no-verbs = Thou hast declared no verbs.
tools-verb-installed = { $verb }: Installed
tools-verb-missing = { $verb }: Absent
tools-install-missing = Bring hither the absent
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
tools-running = Running...
tools-starting = Setting forth...
tools-building-prefix = Forging the prefix...
tools-preparing-components = Making ready the components...
tools-updating-desktop = Mending the desktop entries...
tools-preparing-winetricks = Making winetricks ready...
tools-asking-epic = Asking Epic...
tools-installing = Bringing hither { $verbs }...
tools-installing-step = Bringing hither { $verb } ({ $position } of { $total })...
tools-warning = Beware: { $note }
tools-choose-program-error = Thou must choose a program.
tools-add-verb-error = Thou must add a verb or argument.
tools-exec-exited-zero = The program hath exited with code 0. Other programs may yet be running in the prefix.
tools-exec-exited = The program hath exited with code { $code }. Other programs may yet be running in the prefix.
tools-winetricks-finished = Winetricks hath ended.
tools-winetricks-exited = Winetricks hath exited with code { $code }.
tools-installed-missing = Absent declared verbs brought hither.
tools-canceled = Forborne.
tools-failed = It hath failed: { $error }

pages-none = Nought

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy it out to the portable folder
portable-choose-folder = Elect a portable folder
portable-finishing = Ending the changes...
portable-canceling = Forbearing...
portable-source = Source: { $name }
portable-folder = Portable folder
portable-folder-placeholder = Choose a folder or give a path
portable-from-standard = Copy it out from the standard library.
portable-review = Peruse
portable-review-again = Peruse once more
portable-copy = Copy it out
portable-copy-name = Copy out { $name }
portable-preparing = Making ready the perusal...
portable-copied = Copied out { $name } to the portable folder.
portable-copied-to = Copied out { $name } to { $folder }.
portable-unchanged = The source environment standeth unchanged.
portable-warning = Beware: { $warning }
portable-another = Copy it out to another folder...
portable-source-failed = Could not summon the source environment.
portable-choose-error = Thou must choose a portable folder.
portable-waiting = Awaiting an idle source...
portable-canceled-waiting = portable copy forborne whilst awaiting an idle source
portable-rechecking = Looking whether the perusal still holdeth true...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Looking over source files... { $count } looked over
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
portable-program-files = Program files stay where they lie.
portable-full-space = This copy taketh full space.
portable-reflink-unknown = None can tell whether reflinks are supported.
portable-snapshots-reflinks = Copied snapshots need reflinks for any later forging or calling back.
portable-changed-settings = Changed settings:
portable-external-paths = External paths:
portable-literal-paths = Literal source paths:
portable-external-files = External files and links (these stay at the source):
portable-snapshot-links = External links in snapshots:
portable-templates = Copied out templates:
portable-first-with-config = First copy: the source global config cometh along.
portable-first-no-config = First copy: the portable folder hath no config directory yet.
portable-keeps-config = The folder keepeth its own global config and templates.
portable-took-full-space = This copy did take full space.
portable-reflink-was-unknown = During the perusal, none could tell whether reflinks were supported.
portable-still-original = Some source paths and external files still point unto the original locations.
portable-still-snapshot-links = Some copied snapshot links still point beyond the portable folder.
portable-still-outside = Some target or ROM paths still point beyond the portable folder.
portable-discard-title = Cast away the portable copy's details?
portable-discard-note = The folder path shall be cleared.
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
art-select-artwork = Elect { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-no-matches = No matches were found
art-picker-title = { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } art made for { $name }
art-title = Art of { $name }
art-game = SteamGridDB game
art-change = Exchange
art-needs-key = Add a SteamGridDB key in thy settings to seek artwork or change the game.
art-settings = Thy settings
art-loading = Summoning art...
art-showing = Revealing
art-from-environment = Lent by the environment
art-find = Seek...
art-fetch-missing = Fetch the absent
art-fetching-missing = Fetching the absent art...
art-use-environment = Employ the environment's art
art-enter-path = Give a path for { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } artwork
art-file-path = File path
art-use-file = Employ the file
art-choose-game = Elect a SteamGridDB game
art-search-games = Seek games
art-search = Seek
art-searching = Seeking...
art-game-matches = Games that match
art-use-game = Employ this game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-manual = By hand
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = Cannot reveal this image
art-no-art = Sans art

## The picker of SteamGridDB images.

art-unknown-author = Author none can tell
art-unknown-size = Size none can tell
art-unknown-style = Style none can tell
art-unknown-score = Score none can tell
art-details = SteamGridDB #{ $id } drawn by { $author } - { $dimensions } - { $style } - scored { $score }
art-filters-open = Filters ^
art-filters-closed = Filters v
art-loading-images = Summoning SteamGridDB images...
art-no-images = No images were found.
art-select-image = Choose an image to behold its details.
art-use = Employ
art-animated = Animated
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Divers sizes
art-preview-unavailable = Preview not to be had
art-loading-preview = Summoning the preview...
art-no-preview = Sans preview
art-best-match = Fairest match
art-other-size = Another size
art-selected = Chosen


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Summary
checkup-none-found = Nought amiss.
checkup-none-in =
    { $count ->
        [one] Nought amiss in { $count } environment.
       *[other] Nought amiss in { $count } environments.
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
        [one] Set right { $count } problem
       *[other] Set right { $count } problems
    }
checkup-roll-back = Wind back the restore
checkup-install-log = Install log
checkup-recover-title = Redeem interrupted restore
checkup-recover-ask = Wind back the interrupted restore for { $environment }?
checkup-recover-note = This calleth back the old prefix and config. The winding back must end ere wineo may shut.
checkup-delete-title = Destroy unreadable trash entry
checkup-delete-ask = Destroy trash entry { $id } forever?
checkup-delete-note = This destroyeth everything it kept. What's done cannot be undone.

## Prefixes no environment uses, each with its own buttons. checkup-unowned
## stands above them, among problems worded by wineo's core, and $count is how
## many follow. leftover-move is the other button.

checkup-unowned =
    { $count ->
        [one] no environment here useth this prefix:
       *[other] no environment here useth these { $count } prefixes:
    }
checkup-unowned-lost = Its config is lost, so it may not go hence to the trash.
checkup-unowned-unusable = It cannot be used anew: { $error }
checkup-use-again = Use anew

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Setting right...
checkup-deleting-entry = Destroying trash entry...
checkup-rolling-back = Winding back the restore...
checkup-canceling = Forbearing...
checkup-force-stopping = Slaying it...
checkup-nothing-fixed = Nought was set right.
checkup-fixed =
    { $count ->
        [one] Set right { $count } problem.
       *[other] Set right { $count } problems.
    }
checkup-fix-failed = Alack: { $fix } hath failed: { $error }
checkup-warning = Beware: { $warning }
checkup-canceled = Forborne.
checkup-canceled-skipped =
    { $count ->
        [one] Forborne. { $count } fix passed by.
       *[other] Forborne. { $count } fixes passed by.
    }
checkup-downloading = Fetching { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $kind is icon, grid, hero, or logo; $component, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Bring hither { $environment }'s absent winetricks verbs
checkup-fix-download = Fetch { $component } { $version }
checkup-fix-download-latest = Fetch the newest { $component }
checkup-fix-lost-run = Tidy up { $environment }'s lost run
checkup-fix-installer = Tidy up after { $environment }'s unfinished installer
checkup-fix-state = Banish { $environment }'s leftover state
checkup-fix-desktop = Banish { $environment }'s desktop entry
checkup-fix-desktop-target = Banish { $environment }'s desktop entry for { $target }
checkup-fix-rewrite = Write { $environment }'s desktop entries anew
checkup-fix-art-record-target = Cast away { $environment }'s absent { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record for { $target }
checkup-fix-art-record = Cast away { $environment }'s absent { $kind ->
        [icon] icon
        [grid] grid
        [hero] hero
       *[logo] logo
    } record
checkup-fix-art-target = Cast away { $environment }'s art records for { $target }
checkup-fix-stats = Banish { $environment }'s leftover play stats
checkup-fix-recover-trash = Redeem interrupted trash entry { $id }
checkup-fix-delete-trash = Destroy unreadable trash entry { $id }
checkup-fix-snapshot = Wind back { $environment }'s interrupted snapshot restore
checkup-fix-forget-gog = Forget the destroyed GOG folder { $folder }
checkup-fix-release-gog = Strike { $owner } as the owner of { $folder }
checkup-fix-gog-files = Banish the forsaken GOG files { $path }
checkup-fix-rename-global = Christen anew the global config's outmoded keys
checkup-fix-rename-environment = Christen anew { $name }'s outmoded keys
checkup-fix-rename-template = Christen anew template { $name }'s outmoded keys
checkup-fix-rename-art = Christen anew { $name }'s outmoded art keys
checkup-fix-repair-library = Make library.toml whole, keeping a copy of the original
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

## What went wrong with a file or a picture. Each stands alone or after another sentence and a colon, so it starts small and has no full stop. $path is a whole path, and $error the system's own words.

panel-program-not-found = wineo-gui binary is nowhere to be found
panel-hook-output-lost = the hook's output could not be caught
panel-log-unopened = { $path } would not open
checkup-folder-not-created = { $path } could not be made
remove-measuring-canceled = the measuring is forborne
remove-unreadable = { $path } could not be read: { $error }
art-changed-before-game = the environment did change ere its game could be saved
art-changed-before-entries = the environment did change ere its desktop entries could be reconciled
artwork-undecoded = { $path } could not be deciphered
artwork-image-invalid = the image could not be deciphered
artwork-unreadable = { $path } could not be read
artwork-svg-file-invalid = no sense could be made of { $path }
artwork-svg-invalid = no sense could be made of the SVG
artwork-svg-too-large = the SVG is of too great a size
