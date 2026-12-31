# The pages beside the library: Downloads, Tools, Trash, Snapshots,
# Portable, Art, and Checkup, with the buttons they share with Settings.

## Buttons and words several pages share.

pages-back = Back
pages-cancel = Nevewmind
pages-save = Keep safe
pages-reload = Wewoad
pages-revert = Wevewt
pages-reset = Weset
pages-discard = Toss it
pages-remove = Wemove
pages-browse = Go peek...
pages-log-in = Log in
pages-log-out = Log out
pages-copy-link = Copy link
pages-open-checkup = Open Checkup
pages-loading = Woading...
pages-saving = Keeping safe...
pages-checking = Peeking...

## The file chooser's words. $error is what the system's portal said.

pages-select = Sewect
pages-picker-not-local = Choose a wocal fiwe or fowder
pages-picker-unavailable = Fiwe chooser unavaiwabwe: { $error }. Enter a path instead.
pages-picker-failed = Fiwe chooser unavaiwabwe. Enter a path instead ;w;


## The Trash page. $name is an environment's name, $id its trash entry's id, $removed how long ago it was removed, $path a folder, $reason and $why come from wineo's core, in English, and $error says what went wrong.

pages-id-error = { $id }: { $error }
trash-loading = Woading twash...
trash-check-again = Peek again
trash-empty = The twash is empty :3
trash-removed-environments = Wemoved enviwonments
trash-entry = { $name }   wemoved { $removed }
trash-entry-with-prefix = { $name }   wemoved { $removed }   pwefix incwuded
trash-hover-prefix = Pwefix left in pwace: { $path }
trash-hover-snapshots = Snapshots left in pwace: { $path }
trash-prefix-note = { $name }'s pwefix at { $path } stays where it is.
trash-restore = Bwing back
trash-delete-forever = Dewete fowever
trash-delete-entry = Dewete this entwy
trash-delete = Dewete
trash-empty-trash = Empty twash
trash-recover = Wecover
trash-interrupted = Intewwupted opewations
trash-interrupted-note = These twash opewations need wecovewy.
trash-name-id = { $name } ({ $id })
trash-cleanup = Cweanup
trash-older-than = Dewete entwies owder than
trash-days = days
trash-days-invalid = Age must be positive whole days, such as 30.
trash-reviewing = Weviewing twash entwies...
trash-unreadable = Unweadabwe entwies
trash-unreadable-blocks = { $id }   bwocks { $name }
trash-unreadable-blocks-all = { $id }   bwocks evewy enviwonment
trash-unreadable-note = Can't be wead: { $reason }.
trash-unreadable-by-hand = Can't be wead ({ $reason }); inspect { $dir } and wemove it by hand, since { $why }.
trash-confirm-title = Dewete twash entwies
trash-confirm-intro = Pewmanentwy dewete these twash entwies:
trash-confirm-entry-with-prefix = { $name } ({ $id })   pwefix: incwuded
trash-confirm-entry-without-prefix = { $name } ({ $id })   pwefix: not incwuded

## What the Trash page reports. Each is one sentence, shown until another replaces it.

trash-deleted = Deweted { $name } ({ $id }) fowever.
trash-delete-failed = Faiwed to dewete { $name } ({ $id }): { $error }
trash-restored = Bwought back enviwonment { $name } fwom twash { $id } ^w^
trash-recovered = Wecovewed { $name }.
# Recovering an interrupted delete finishes it.
trash-recover-deleted = Deweted { $name }.
trash-none-selected = No twash entwies sewected.
trash-review-failed = Could not weview twash entwy { $id }: { $error }

## Lists of names. $first, $second, $rest, and $last are names, $names a list of them.

pages-list-two = { $first } and { $second }
pages-list-many = { $rest }, and { $last }

## The Downloads page. $name is a build's folder, $size a size, $source a launcher, $path a folder, $provider a runner source, and $error or $reason what went wrong.

downloads-runners = Wunners
downloads-dxvk = DXVK
downloads-vkd3d = vkd3d-proton
downloads-external = Fwom Steam, Heroic, and Lutris
downloads-unused = unused
downloads-used-by = used by { $users }
downloads-different-one = { $source } has a diffewent buiwd
downloads-different-many = { $sources } have diffewent buiwds
downloads-none-installed = None instawwed
downloads-delete = Dewete
downloads-refresh = Wefwesh
downloads-update-all = Update all
downloads-choose = Downwoad...
downloads-choose-title = Choose a downwoad
downloads-provider = Pwovider
downloads-release = Wewease
downloads-load-more = Woad mowe
downloads-install = Instaww
downloads-download = Downwoad
downloads-loading = Woading buiwds...
downloads-loading-releases = Woading weweases...
downloads-warnings = Heads up
downloads-not-usable = Not usabwe
downloads-try-again = Twy again
downloads-update-title = Update downwoads
downloads-update-ask =
    { $count ->
        [one] Downwoad this newer buiwd?
       *[other] Downwoad these { $count } newer buiwds?
    }
downloads-older-kept = Owder buiwds are kept :3
downloads-offer-name = { $name } ({ $size })
downloads-offer-replacing = { $provider }, wepwacing { $installed }
downloads-delete-title = Dewete downwoad
downloads-delete-ask = Dewete { $name }?
downloads-frees = This fwees { $size }.
downloads-measuring = Measuwing size...

## What the Downloads page reports. Each is one sentence, shown until another replaces it.

downloads-starting = Stawting downwoad...
downloads-canceling-check = Stopping peek...
downloads-canceling-download = Stopping downwoad...
downloads-checking = Peeking for newer buiwds
downloads-check-canceled = Peek cancewed.
downloads-canceled = Downwoad cancewed.
downloads-nothing-to-update = Nothing to update ^w^
downloads-up-to-date = Evewything is up to date ^w^
downloads-no-releases = Oh noes, no suppowted stabwe weweases found ;w;
downloads-deleted = Deweted { $name }. { $size } fweed.
downloads-installed = Instawwed { $names } ^w^
downloads-already = Awweady instawwed: { $names }.
downloads-update-canceled = Update cancewed.
downloads-installed-in = Instawwed in { $path }
downloads-already-in = Awweady instawwed in { $path }
downloads-warning-skipped = Skipped { $path }: { $message }
downloads-skipped-runner = Wunners / { $name }: { $reason }
downloads-skipped-external = { $source } / { $folder }: { $reason }
downloads-skipped-component = { $component } / { $name }: { $reason }
downloads-check-failed = Couldn't check { $provider }: { $error }
downloads-download-failed = Couldn't downwoad { $name }: { $error }
downloads-step-downloaded = Downwoaded { $received } of { $total }
downloads-step = { $index } of { $count }: { $line }
downloads-progress-downloading = Downwoading { $provider }: { $received } of { $total }
downloads-progress-verifying = Vewifying { $provider }
downloads-progress-extracting = Extwacting { $provider }

pages-refresh = Wefwesh

## The Snapshots page. $label is a snapshot's label, $name an environment, $path a folder, and $error what went wrong, from wineo's core in English.

snapshots-needs-attention = { $name } (needs attention)
snapshots-environment = Enviwonment
snapshots-saved = Saved snapshots
snapshots-none = No snapshots yet :3
snapshots-loading = Woading snapshots...
snapshots-no-environments = No Wine enviwonments in this wibwawy.
snapshots-needs-recovery = An intewwupted westowe needs wecovewy.
snapshots-marker-error = Westowe wecovewy mawker: { $error }
snapshots-list-failed = Oh noes, could not wist snapshots: { $error }
snapshots-roll-back = Roll back westowe
snapshots-restore = Bwing back
snapshots-delete = Dewete
snapshots-create = Cweate
snapshots-create-ellipsis = Cweate snapshot...
snapshots-create-title = Cweate snapshot
snapshots-label = Snapshot wabel
snapshots-result = Wesuwt
snapshots-check = Peek for pwobwems
snapshots-create-ask = Cweate snapshot { $label }?
snapshots-create-note = Snapshots need reflinks. Extewnal fiwes aren't incwuded.
snapshots-restore-title = Bwing back snapshot
snapshots-restore-ask = Bwing back { $name } fwom { $label }?
snapshots-restore-note = The pwefix and config will be wepwaced. Extewnal fiwes, awt, and pwaytime stay in pwace.
snapshots-hide-config = Hide config changes
snapshots-show-config = Show config changes
snapshots-delete-title = Dewete snapshot
snapshots-delete-ask = Dewete snapshot { $label }?
snapshots-delete-note = It cannot be bwought back fwom Twash.
snapshots-recover-title = Wecover intewwupted westowe
snapshots-recover-ask = Roll back the intewwupted westowe?
snapshots-recover-note = This bwings back the owd pwefix and config.

## What the Snapshots page reports while it works and when it is done.

snapshots-canceling = Stopping snapshot wowk...
snapshots-finishing = Finishing changes...
snapshots-waiting = Waiting for the pwefix, then peeking...
snapshots-checking-reviewed = Peeking at weviewed snapshot...
snapshots-deleting = Deweting snapshot...
snapshots-rolling-back = Rolling back westowe...
snapshots-invalid-label = Invawid snapshot wabel: use wetters, numbers, - or _.
snapshots-created = Cweated snapshot { $label } ^w^
snapshots-restored = Bwought back snapshot { $label }. Awt and pwaytime stayed in pwace ^w^
snapshots-restored-keep-prefix = Bwought back snapshot { $label }. Awt and pwaytime stayed in pwace. Wemove the owd pwefix manuawwy: { $path }
snapshots-deleted = Deweted snapshot { $label }.
snapshots-recovered = Rolled back the intewwupted westowe ^w^
snapshots-progress-checking =
    Peeking at { $count ->
        [one] { $count } entwy
       *[other] { $count } entwies
    }...
snapshots-progress-started =
    Copying { $count ->
        [one] { $count } entwy
       *[other] { $count } entwies
    }...
snapshots-progress-copied = Copying { $path }...
snapshots-progress-finished = Copy compwete, yay!

## The review report beside a snapshot. Each is a block of lines; the code adds the final newline.

snapshots-report-create =
    Pwefix: { $prefix }
    Wunner: { $runner }
    Wayout: { $layout }
    Destination: { $destination }
snapshots-report-no-links = Extewnal links: none
snapshots-report-link = Extewnal link: { $source } -> { $target }
snapshots-report-restore =
    Pwefix: { $prefix }
    Snapshot: { $snapshot }
    Wunner: { $current } -> { $saved }
    Wayout: { $layout }
snapshots-report-current-config = Cuwwent config:
snapshots-report-saved-config = Saved config:
snapshots-layout-wine = Wine
snapshots-layout-proton = Proton compatdata


## The Tools pages (Run program and Winetricks). $name is an environment, $verb a winetricks verb, $code an exit code, $error what went wrong.

tools-run-program = Wun pwogwam
tools-winetricks = Winetricks
tools-environment = Enviwonment: { $name }
tools-program-placeholder = winecfg or /path/to/program.exe
tools-choose-program = Choose pwogwam
tools-arguments = Awguments (each chip is one exact awgument)
tools-argv = argv: { $preview }
tools-add-argument = Add awgument
tools-declared = Decwawed vewbs
tools-no-verbs = No vewbs decwawed.
tools-verb-installed = { $verb }: Instawwed
tools-verb-missing = { $verb }: Missing
tools-install-missing = Instaww missing
tools-edit-settings = Edit in Settings
tools-one-off = One-off vewbs
tools-add-verb = Add vewb
tools-additional = Additional awguments
tools-add-exact = Add exact awgument
tools-installer-note = An instawwer window may open owo
tools-variables = Tempowawy enviwonment vawiabwes
tools-key = KEY
tools-value = VAWUE
tools-add-variable = Add vawiabwe
tools-force-stop = Fowce stop
tools-run = Wun
tools-run-verbs = Wun vewbs
tools-open-winetricks = Open winetricks
tools-output = Output
tools-hint = Pwess Enter to wun it, Esc to go back.

## What the Tools pages report while a run goes and when it ends.

tools-stopping = Stopping...
tools-stopping-now = Stopping now...
tools-preparing = Pwepawing...
tools-running = Wunning...
tools-starting = Stawting...
tools-building-prefix = Buiwding pwefix...
tools-preparing-components = Pwepawing components...
tools-updating-desktop = Updating desktop entwies...
tools-preparing-winetricks = Pwepawing winetricks...
tools-asking-epic = Asking Epic...
tools-installing = Instawwing { $verbs }...
tools-installing-step = Instawwing { $verb } ({ $position } of { $total })...
tools-warning = Heads up: { $note }
tools-choose-program-error = Choose a pwogwam >.<
tools-add-verb-error = Add a vewb or awgument >.<
tools-exec-exited-zero = Pwogwam exited with code 0. Other pwogwams may still be wunning in the pwefix.
tools-exec-exited = Pwogwam exited with code { $code }. Other pwogwams may still be wunning in the pwefix.
tools-winetricks-finished = Winetricks finished, yay!
tools-winetricks-exited = Winetricks exited with code { $code }.
tools-installed-missing = Missing decwawed vewbs instawwed ^w^
tools-canceled = Cancewed.
tools-failed = Faiwed: { $error }

pages-none = None

## The Portable page. $name is an environment, $folder and $path are folders, $list is a list of names, $count a number of files.

portable-title = Copy to powtabwe fowder
portable-choose-folder = Choose a powtabwe fowder
portable-finishing = Finishing changes...
portable-canceling = Stopping...
portable-source = Souwce: { $name }
portable-folder = Powtabwe fowder
portable-folder-placeholder = Choose a fowder or enter a path
portable-from-standard = Copy fwom the standawd wibwawy.
portable-review = Weview
portable-review-again = Weview again
portable-copy = Copy
portable-copy-name = Copy { $name }
portable-preparing = Pwepawing weview...
portable-copied = Copied { $name } to the powtabwe fowder ^w^
portable-copied-to = Copied { $name } to { $folder }.
portable-unchanged = The souwce enviwonment is unchanged.
portable-warning = Heads up: { $warning }
portable-another = Copy to another fowder...
portable-source-failed = The souwce enviwonment could not be woaded ;w;
portable-choose-error = Choose a powtabwe fowder >.<
portable-waiting = Waiting for the souwce to become idwe...
portable-canceled-waiting = powtabwe copy cancewed whiwe waiting for the souwce to become idwe
portable-rechecking = Checking that the weview is still cuwwent...

## Progress while a portable copy is reviewed and made.

portable-progress-checking = Peeking at souwce fiwes... { $count } checked
portable-progress-copying =
    { $count ->
        [one] Copying { $count } fiwe...
       *[other] Copying { $count } fiwes...
    }
portable-progress-checked =
    { $count ->
        [one] Checked { $count } fiwe.
       *[other] Checked { $count } fiwes.
    }
portable-progress-copied-so-far =
    { $count ->
        [one] Copied { $count } fiwe...
       *[other] Copied { $count } fiwes...
    }
portable-progress-copied =
    { $count ->
        [one] Copied { $count } fiwe.
       *[other] Copied { $count } fiwes.
    }

## The review of a portable copy. Headings end in a colon, and $list is a comma-separated list or the word for none.

portable-source-prefix = Souwce pwefix: { $path }
portable-folder-line = Powtabwe fowder: { $path }
portable-destination-prefix = Destination pwefix: { $path }
portable-runner-layout = Wunner: { $runner } | wayout: { $layout }
portable-targets = Tawgets: { $list }
portable-snapshots = Snapshots: { $list }
portable-art-copied = Awt and pwaytime are copied.
portable-desktop-disabled = Desktop entwies stay disabwed.
portable-program-files = Pwogwam fiwes stay where they are.
portable-full-space = This copy takes full space.
portable-reflink-unknown = Reflink suppowt isn't known.
portable-snapshots-reflinks = Copied snapshots need reflinks for futuwe cweate or westowe.
portable-changed-settings = Changed settings:
portable-external-paths = Extewnal paths:
portable-literal-paths = Witewal souwce paths:
portable-external-files = Extewnal fiwes and links (they stay at the souwce):
portable-snapshot-links = Extewnal links in snapshots:
portable-templates = Copied tempwates:
portable-first-with-config = Fiwst copy: the souwce gwobal config comes awong.
portable-first-no-config = Fiwst copy: the powtabwe fowder has no existing config diwectowy.
portable-keeps-config = The fowder keeps its own gwobal config and tempwates.
portable-took-full-space = This copy took full space.
portable-reflink-was-unknown = Reflink suppowt wasn't known duwing weview.
portable-still-original = Some souwce paths and extewnal fiwes still point to the owiginal wocations.
portable-still-snapshot-links = Some copied snapshot links still point outside the powtabwe fowder.
portable-still-outside = Some tawget or ROM paths still point outside the powtabwe fowder.
portable-discard-title = Toss the powtabwe copy details?
portable-discard-note = The fowder path will be cweawed.
portable-keep-editing = Keep editing


## The Art page and its picker. $name is an environment, $kind a kind of art (icon, grid, hero, or logo) that each message words in its own select, $id a SteamGridDB number.

art-where-icon = App menu and desktop entwy
art-where-grid = The wibwawy cawd
art-where-hero = The top of the detail panel
art-where-logo = Over the hewo, in the panel cowner
art-showing-target = Tawget: { $name }
art-showing-environment = Enviwonment
art-not-picked = Not picked
art-downloading-of = Downwoading { $received } of { $total }
art-downloading = Downwoading { $received }
art-downloading-start = Downwoading...
art-select-artwork = Sewect { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk
art-no-matches = No matches found ;w;
art-picker-title = { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awt for { $name }
art-title = { $name } awt
art-game = SteamGridDB game
art-change = Change
art-needs-key = Add a SteamGridDB key in Settings to find awtwowk or change the game.
art-settings = Settings
art-loading = Woading awt...
art-showing = Showing
art-from-environment = Fwom the enviwonment
art-find = Find...
art-fetch-missing = Fetch missing
art-fetching-missing = Fetching missing awt...
art-use-environment = Use enviwonment awt
art-enter-path = Enter a path for { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } awtwowk
art-file-path = Fiwe path
art-use-file = Use fiwe
art-choose-game = Choose a SteamGridDB game
art-search-games = Seawch games
art-search = Seawch
art-searching = Seawching...
art-game-matches = Game matches
art-use-game = Use game
art-source-steamgriddb = SteamGridDB { $id }
art-source-gog = GOG, game { $game }
art-source-epic = Epic, game { $game }
art-source-manual = Manual
art-source-size = { $source }, { $width }x{ $height }
art-cant-show = Can't show this image
art-no-art = No awt

## The picker of SteamGridDB images.

art-unknown-author = Unknown author
art-unknown-size = Unknown size
art-unknown-style = Unknown stywe
art-unknown-score = Unknown scowe
art-details = SteamGridDB #{ $id } by { $author } - { $dimensions } - { $style } - scowe { $score }
art-filters-open = Fiwters ^
art-filters-closed = Fiwters v
art-loading-images = Woading SteamGridDB images...
art-no-images = No images found.
art-select-image = Sewect an image to see its details.
art-use = Use
art-animated = Animated
art-nsfw = NSFW
art-humor = Humor
art-other-sizes = Other sizes
art-preview-unavailable = Pweview unavaiwabwe
art-loading-preview = Woading pweview...
art-no-preview = No pweview
art-best-match = Best match
art-other-size = Other size
art-selected = Sewected


## The Checkup page. $environment is an environment's name, $count a number of problems, errors, or fixes, and $error comes from wineo's core in English.

checkup-summary = Summawy
checkup-none-found = No pwobwems found :3
checkup-none-in =
    { $count ->
        [one] No pwobwems in { $count } enviwonment :3
       *[other] No pwobwems in { $count } enviwonments :3
    }
checkup-errors =
    { $count ->
        [one] { $count } ewwor
       *[other] { $count } ewwors
    }
checkup-warnings =
    { $count ->
        [one] { $count } wawning
       *[other] { $count } wawnings
    }
checkup-fix =
    { $count ->
        [one] Fix { $count } pwobwem
       *[other] Fix { $count } pwobwems
    }
checkup-roll-back = Roll back westowe
checkup-install-log = Instaww log
checkup-recover-title = Wecover intewwupted westowe
checkup-recover-ask = Roll back the intewwupted westowe for { $environment }?
checkup-recover-note = This bwings back the owd pwefix and config. Rolling back must finish befowe cwosing.
checkup-delete-title = Dewete unweadabwe twash entwy
checkup-delete-ask = Pewmanentwy dewete twash entwy { $id }?
checkup-delete-note = This dewetes evewything it kept and can't be undone.

## Prefixes no environment uses, each with its own buttons. checkup-unowned
## stands above them, among problems worded by wineo's core, and $count is how
## many follow. leftover-move is the other button.

checkup-unowned =
    { $count ->
        [one] no enviwonment here uses this pwefix:
       *[other] no enviwonment here uses these { $count } pwefixes:
    }
checkup-unowned-lost = Its config is missing, so it can't go to the twash fwom here.
checkup-unowned-unusable = It can't be used again: { $error }
checkup-use-again = Use again

## What the Checkup page reports while it fixes and when it is done.

checkup-fixing = Fixing...
checkup-deleting-entry = Deweting twash entwy...
checkup-rolling-back = Rolling back westowe...
checkup-canceling = Stopping...
checkup-force-stopping = Fowce stopping...
checkup-nothing-fixed = Nothing was fixed.
checkup-fixed =
    { $count ->
        [one] Fixed { $count } pwobwem ^w^
       *[other] Fixed { $count } pwobwems ^w^
    }
checkup-fix-failed = ewwor: { $fix } faiwed: { $error }
checkup-warning = wawning: { $warning }
checkup-canceled = Cancewed.
checkup-canceled-skipped =
    { $count ->
        [one] Cancewed. { $count } fix skipped.
       *[other] Cancewed. { $count } fixes skipped.
    }
checkup-downloading = Downwoading { $tag } ({ $verification })

## What each fix does, in a few words. These match core's own labels; $kind is icon, grid, hero, or logo; $component, $target, and $folder name what they act on.

checkup-fix-install-winetricks = Instaww { $environment }'s missing winetricks vewbs
checkup-fix-download = Downwoad { $component } { $version }
checkup-fix-download-latest = Downwoad the watest { $component }
checkup-fix-lost-run = Cwean up { $environment }'s lost wun
checkup-fix-installer = Cwean up after { $environment }'s unfinished instawwer
checkup-fix-state = Wemove { $environment }'s weftover state
checkup-fix-desktop = Wemove { $environment }'s desktop entwy
checkup-fix-desktop-target = Wemove { $environment }'s desktop entwy for { $target }
checkup-fix-rewrite = Wewite { $environment }'s desktop entwies
checkup-fix-art-record-target = Dwop { $environment }'s missing { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } wecowd for { $target }
checkup-fix-art-record = Dwop { $environment }'s missing { $kind ->
        [icon] icon
        [grid] gwid
        [hero] hewo
       *[logo] wogo
    } wecowd
checkup-fix-art-target = Dwop { $environment }'s awt wecowds for { $target }
checkup-fix-stats = Wemove { $environment }'s weftover pway stats
checkup-fix-recover-trash = Wecover intewwupted twash entwy { $id }
checkup-fix-delete-trash = Dewete unweadabwe twash entwy { $id }
checkup-fix-snapshot = Roll back { $environment }'s intewwupted snapshot westowe
checkup-fix-forget-gog = Fowget the deweted GOG fowder { $folder }
checkup-fix-release-gog = Cwear { $owner } as the owner of { $folder }
checkup-fix-gog-files = Wemove the weftover GOG fiwes { $path }
checkup-fix-rename-global = Wename the gwobal config's depwecated keys
checkup-fix-rename-environment = Wename { $name }'s depwecated keys
checkup-fix-rename-template = Wename tempwate { $name }'s depwecated keys
checkup-fix-rename-art = Wename { $name }'s depwecated awt keys
checkup-fix-repair-library = Wepair library.toml, keeping a copy of the owiginal
checkup-fix-stray-library = Wemove library.toml entwies for enviwonments that don't exist

## Log panels: the library panel, Snapshots reports, and Tools output.

log-copy = Copy
log-copied = Copied
log-jump-to-end = Jump to end

## Legendary, on Settings, Stores, and the Epic pages. The offer says what
## the terminal says.

legendary-own = Legendary { $version }, downwoaded by wineo
legendary-setting = Legendary { $version }, fwom [epic] legendary ({ $path })
legendary-path = Legendary { $version }, on PATH ({ $path })
legendary-older = The legendary on PATH ({ $path }) is { $version }, owder than { $floor }.
legendary-question = Epic needs Legendary { $version } ({ $megabytes } MB, fwom its GitHub weweases). Downwoad it?
legendary-no = No
legendary-yes = Yes
legendary-canceling = Stopping...
legendary-downloading = Downwoading Legendary { $version }: { $received } of { $size }

## What went wrong with a file or a picture. Each stands alone or after another sentence and a colon, so it starts small and has no full stop. $path is a whole path, and $error the system's own words.

panel-program-not-found = faiwed to find wineo-gui binawy
panel-hook-output-lost = faiwed to captuwe hook output
panel-log-unopened = faiwed to open { $path }
checkup-folder-not-created = faiwed to cweate { $path }
remove-measuring-canceled = measuwement cancewed
remove-unreadable = faiwed to wead { $path }: { $error }
art-changed-before-game = enviwonment changed befowe its game could be saved
art-changed-before-entries = enviwonment changed befowe desktop entwies could be weconciwed
artwork-undecoded = faiwed to decode { $path }
artwork-image-invalid = faiwed to decode the image
artwork-unreadable = faiwed to wead { $path }
artwork-svg-file-invalid = faiwed to parse { $path }
artwork-svg-invalid = faiwed to parse the SVG
artwork-svg-too-large = SVG dimensions are too wawge
