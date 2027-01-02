# Settings pages.

settings-global-title = Fleet settin's

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Tongue
appearance-language-system = Follow yer system
appearance-language-unshipped = { $tag } (not aboard this version)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (that be no language tag)
appearance-language-overridden = { $variable } be set and rules over this
appearance-language-unchecked = No fluent soul has looked over this translation yet.
appearance-language-report = Report a blunder

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = fleet-wide
settings-source-environment = from the environment
settings-source-here = set right here

## An emulated game's own settings, in a section named for its emulator.
## $times is how many times the console's own resolution, which Native is, and
## $emulator is Dolphin or RetroArch. The two option names show how the
## emulator writes one, and are typed as they are. $name is a setting's label,
## or an option as it's typed. $reason says why the emulator wouldn't use it,
## from wineo's core, and ends without a full stop.

settings-emulator-resolution = Resolution
settings-emulator-renderer = Renderer
settings-emulator-aspect-ratio = Aspect ratio
settings-emulator-vsync = VSync
settings-emulator-native = Native
settings-emulator-times = { $times }x
settings-emulator-vulkan = Vulkan
settings-emulator-opengl = OpenGL
settings-emulator-automatic = Let 'er choose
settings-emulator-stretch = Stretched taut
settings-emulator-on = aye
settings-emulator-off = nay
settings-emulator-note = Standard uses { $emulator }'s own settin'. If { $emulator } be keepin' settin's for this game, those win.
settings-emulator-resolution-note = Resolution be found in RetroArch's core options.
settings-emulator-options = Options o' yer own
settings-emulator-options-note-dolphin = Names be as writ in Dolphin.ini an' GFX.ini, like Dolphin.Core.DSPHLE or Graphics.Settings.wideScreenHack.
settings-emulator-options-note-retroarch = Names be as writ in retroarch.cfg, like video_smooth.
settings-emulator-option-name-dolphin = System.Section.Key
settings-emulator-option-name-retroarch = setting_name
settings-emulator-ignored = Paid no heed: { $reason }.
settings-emulator-would-ignore = { $name } would be paid no heed: { $reason }.
settings-emulator-option-duplicate = Option { $name } be doubled.

## Gamescope's fields.

settings-gamescope-width = Width
settings-gamescope-height = Height
settings-gamescope-output-width = Output width
settings-gamescope-output-height = Output height
settings-gamescope-filter = Filter
settings-gamescope-scaler = Scaler
settings-gamescope-window = Window
settings-gamescope-fps-limit = FPS limit
settings-gamescope-fps-limit-unfocused = FPS limit when unfocused
settings-gamescope-grab-cursor = Snatch cursor
settings-gamescope-args = Extra args

## Pick-list choices. "None" and "Latest" are a build's two special values.

settings-choice-default = Standard
settings-build-none = Nothin'
settings-build-latest = Newest

## Why a draft can't be saved, under the form. $key is a variable's name in
## quotes, $name a target's, and $reason says what's wrong with a name, from
## wineo's core, in English.

settings-env-name-empty = It be needin' a name.
settings-env-duplicate = Variable { $key } be doubled.
settings-vkd3d-needs-dxvk = vkd3d-proton be needin' DXVK. Set vkd3d-proton to Nothin' first.
settings-remove-vkd3d-first = vkd3d-proton be needin' DXVK. Cast off vkd3d-proton first.
settings-needs-default = Several targets be needin' a default. Mark one as Standard.
settings-protonfixes-problem = Game id and store only suit Proton runners. Pick a Proton runner or clear 'em.
settings-prefix-empty = The prefix can't sit empty.
settings-prefix-relative = The prefix be needin' to be absolute or start with ~/.
settings-target-needs-exe = Target { $name } be needin' an exe.
settings-target-exe-relative = Target { $name }'s exe has to be absolute or start with ~/.
settings-target-cwd-relative = Target { $name }'s workin' dir has to be absolute or start with ~/.
settings-target-invalid-name = That input won't do: { $reason }.
settings-target-exists = There be a target called `{ $name }` already.
settings-target-removed-name = `{ $name }` was cast off. Save it first to reuse its name.
settings-target-enter-name = Give it a name.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Save or put back yer advanced changes first.
settings-hold-new-env = Add yer new variable or clear it first.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = { $name }'s settin's
settings-open-config = Crack open the config file
settings-changes =
    { $count ->
        [0] Nothin' changed
        [one] { $count } change aboard
       *[other] { $count } changes aboard
    }
settings-changed-config = The config file be changed on disk
settings-changed-library = library.toml be changed on disk
settings-changed-theme = A theme file be changed on disk
settings-leave-title = Toss yer unsaved changes?
settings-keep-editing = Keep tinkerin'

## An environment's sections and rows.

settings-section-card = Card
settings-title = Title
settings-title-note = used when Steam don't know the game
settings-not-set = Not set yet
settings-runner = Runner
settings-arch = Arch
settings-arch-note = fixed when the prefix be created
settings-gamescope = Gamescope
settings-section-launch = Launch
settings-section-components = Components
settings-section-winetricks = Winetricks
settings-section-tags = Tags
settings-section-env = Environment variables
settings-section-hooks = Hooks
settings-section-targets = Targets
settings-section-advanced = Advanced
settings-section-game = Game
settings-desktop-entry = Desktop entry
settings-component-dxvk = DXVK
settings-component-vkd3d = vkd3d-proton
settings-needs-dxvk = be needin' DXVK
settings-name = Name
settings-exe = Exe
settings-args = Args
settings-cwd = Dir fer the work
settings-default = Standard
settings-entry-name = Entry's name
settings-add = Add
settings-pick = Choose
settings-edit-here = Change it here
settings-unset = not set
settings-value-on = aye
settings-kind = Kind
settings-kind-native = native
settings-kind-wine = wine
settings-prefix = Prefix
settings-game-id = Game id
settings-store = Store
settings-heroic-id = Heroic id

## The Hooks section. $targets is a list of targets' names.

settings-hooks-note = Shell commands, each one fired off with sh -c.
settings-hooks-targets = These don't reach { $targets }, whose hooks be set in the config.
settings-hook-before = Before launch
settings-hook-started = Once started
settings-hook-after = After exit
settings-hook-several-lines = Writ in the config (over several lines).
settings-target-own-hooks = This target's hooks be set in the config.

## Placeholders in empty fields.

settings-exe-placeholder = where the program lies
settings-cwd-placeholder = the exe's own berth
settings-args-placeholder = a single argument
settings-gamescope-args-placeholder = a single flag or value
settings-winetricks-placeholder = a package, such as corefonts or dotnet48
settings-tags-placeholder = a tag fer the crew
settings-env-name-placeholder = NAME
settings-env-value-placeholder = yer value
settings-add-name-placeholder = guessed from the exe
settings-add-path-hint = a Unix path, or a Windows one'll do
settings-add-path-hint-native = a path, or a name ye'd find on PATH

## Targets. $marker is an arrow showing whether the card is open, $target a target's name, and $name the environment's.

settings-no-targets = Nary a target yet.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (standard)
settings-remove-target = Cast off target
settings-remove-target-ask = Cast { $target } off { $name }?
settings-remove-target-entry = Its desktop entry "{ $entry }" goes overboard too.
settings-remove-target-art = Its art in { $art } goes overboard too.
settings-remove-target-kept = The program's files and the prefix be left alone.
settings-keep-target = Keep 'er
settings-add-target = + Add a fresh target
settings-add-target-title = Add a fresh target
settings-add-native = A native environment has no prefix, so give a path or a name on PATH.
settings-add-scanning = Scoutin' fer installed programs...
settings-add-no-prefix = The prefix don't exist yet, so enter a path.
settings-add-nothing-found = Not a thing installed turned up, so enter a path.
settings-hide-held-back = Stow below the ones held back
settings-show-held-back = Show { $count } held back as flotsam, like uninstallers
settings-add-exe-used = Target `{ $name }` already be usin' it.
settings-gamescope-inherited-empty = The environment's gamescope carries no options.

## The Global settings tabs.

settings-tab-general = General
settings-tab-appearance = Appearance
settings-tab-controller = Controller
settings-tab-stores = Stores
settings-tab-advanced = Advanced
settings-section-desktop = Desktop
settings-section-coverflow = Coverflow
settings-section-launch-defaults = Launch defaults
settings-section-art = Art to fetch aboard
settings-section-details = Game particulars
settings-section-retroarch = RetroArch
settings-section-steam = Steam
settings-section-gog = GOG
settings-section-epic = Epic
settings-section-new-environments = Fresh environments
settings-section-runs = Runs
settings-field-prefix-root = Prefix root
settings-field-runner-root = Runner root
settings-field-dxvk-root = DXVK root
settings-field-vkd3d-root = vkd3d root
settings-field-stop-timeout = Stop timeout (in seconds)
settings-field-log-limit = Log limit (in MB)
settings-field-games-root = Games folder
settings-field-gog-language = GOG tongue
settings-path-relative = The path be needin' to be absolute or start with ~/.
settings-external-runners = Builds hailin' from Steam, Heroic, and Lutris
settings-portable-unused = Of no use in a portable folder.
settings-steam-not-found = Couldn't spot Steam.
settings-auto-import = Haul in new Steam games automatically
settings-auto-import-note = New installs, and any games the library be offerin' now, be imported with the same defaults as importin' them all. Games ye already have aren't touched, and nothin' is launched or downloaded.
settings-gog-language-hint = A locale tag like fr-FR. Games lackin' it install in English.
settings-advanced-switch = Reveal the advanced settings
settings-advanced-note = Defaults fer new environments, run limits, and environment variables.

## The Desktop section.

settings-tray-icon = Fly a tray icon
settings-closing-window = Shuttin' the window
settings-when-starts = When anythin' fires up
settings-when-stops = When everythin' winds down
settings-needs-tray = Can't do without the tray icon.
settings-close-quit = Abandon ship
settings-close-tray = Keep lurkin' in the tray
settings-on-start-keep = Leave the window open
settings-on-start-hide = Stow below in the tray
settings-on-start-hide-dock = Stow below in the Dock
settings-on-stop-restore = Haul a hidden window back up
settings-on-stop-show = Show the window every time
settings-coverflow-fullscreen = Throw coverflow open in full screen
settings-coverflow-note = Backin' out o' coverflow leaves full screen too. F11 toggles it in any layout.
settings-lookup = Scout out game particulars
settings-lookup-note = Scouts out descriptions and genres for games from Steam, GOG, and Epic, and ratings to boot. Their store ids go to Steam, GOG, and ProtonDB. GOG may know a GOG or Epic game's Steam numbers, and those go to Steam. The list o' anti-cheat troubles comes from GitHub, with nothin' about yer games sent.
# $source is a service, like Steam, and $when a time of day, or a date and time.
settings-lookup-slow-down = { $source } bade wineo ease the sails. We hail it again at { $when }.
settings-lookup-unreachable = { $source } be beyond hailin'. We hail it again at { $when }.
# It failed or asked to slow down a while ago, and the wait isn't over.
settings-lookup-paused = wineo be leavin' { $source } in peace for now. We hail it again at { $when }.
# $reason is why an answer couldn't be saved, or a request sent, without a full stop.
settings-lookup-stopped = The scoutin' be stopped 'til wineo sets sail anew: { $reason }.
settings-retroarch-quit = Quit RetroArch when its game be done
settings-retroarch-quit-note = While it's on, settin's changed from RetroArch's menu in the midst o' these games aren't saved when it quits. Save Current Configuration in its menu also saves wineo's quit settin's into RetroArch's own config.

## The Steam number field on a game's page. $number is what was typed, and
## $error is why it couldn't be saved.

settings-number = Steam number
settings-number-note = The number in the address o' the game's page on Steam.
settings-number-check = Check it
settings-number-use = Use this
settings-number-use-anyway = Take it anyway
settings-number-clear = Toss it
settings-number-checking = Hailin' Steam...
settings-number-not-shown = Steam shows no game with number { $number }. Use it anyway?
settings-number-not-a-game = { $number } on Steam be no game.
settings-number-unchecked = Steam couldn't be hailed, so this number weren't checked.
settings-number-unchecked-off = Lookin' up game details be off, so this number weren't checked.
settings-number-gone = This game changed, so nothin' was stowed.
settings-number-save-failed = Couldn't stow the number: { $error }

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Steer the Library with a controller
settings-hint-bar-switch = Reveal the button hints
settings-gamecube-adapter-switch = Plug in a GameCube adapter
settings-no-controller = Nary a controller found.
settings-adapter-free = GameCube adapter, ready fer use
settings-gamecube-controller = GameCube controller (berth { $port })
settings-adapter-busy = GameCube adapter: another program has it.
settings-adapter-no-access = GameCube adapter: no access. Consult the docs.
settings-pad-type = Make o' controller
settings-pad-type-automatic = Let wineo tell
settings-pad-type-note = What be painted on yer buttons. wineo goes by it fer the icons and to know which button be A.
settings-last-button = Last button ye pressed
settings-last-button-none = None as yet
settings-nintendo-swap-switch = Say aye with the bottom button on Nintendo controllers
settings-capture-prompt = Give a button a press...
settings-unbound = Nothin' bound
settings-reset-buttons = Back to the defaults
settings-action-confirm = Crack open or set sail
settings-action-back = Back out
settings-action-favorite = Treasure
settings-action-mark = Mark it
settings-action-page-left = Screenful back
settings-action-page-right = Screenful ahead
settings-action-first = First game o' the fleet
settings-action-last = Last game o' the fleet
settings-action-layout = Switch the layout
settings-action-fullscreen = Full screen
settings-action-random = Pick by chance
settings-action-panel = Panel

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Yer account
settings-legendary = Legendary
settings-key-status-unavailable = No word on the key
settings-key-override = { $variable } be set and overrides the saved key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = yer SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Fetch a key at { $url }.
settings-steam-key-placeholder = yer Steam Web API key
settings-key-saving = Havin' a look an' lockin' it in...
settings-key-removing = Castin' off...
settings-set-key = Stash key...
settings-remove-key = Cast off key
settings-gog-login-intro = Log in to GOG in yer browser. If it don't open, go to:
settings-gog-login-address = Then copy the address of the page ye land on.
settings-gog-address-placeholder = Address o' the page
settings-epic-login-intro = Log in to Epic in yer browser. If it don't open, go to:
settings-epic-login-code = Then paste what the page shows ye, or just its authorizationCode.
settings-epic-code-placeholder = Yer code

## The Appearance tab. A theme's name stays as it is, and $base is the theme a copy started from.

settings-follow-system = Sail with the system
settings-theme = Theme
settings-theme-dark = Dark theme, fer night watches
settings-theme-light = Light theme, fer fair weather
settings-kind-dark = Dark
settings-kind-light = Light
settings-theme-midnight = wineo's dark theme, with a blue accent, like deep water.
settings-theme-daylight = wineo's light theme, with a blue accent, like a clear sky.
settings-theme-cellar = Warm dark browns with a coral accent, like a ship's hold.
settings-theme-cellar-light = Warm paper tones with a coral accent, like an old map.
settings-theme-high-contrast = Black ground, bright text, borders ye can see.
settings-theme-dracula = Dracula's own palette.
settings-theme-catppuccin-macchiato = Catppuccin's Macchiato blend.
settings-theme-catppuccin-latte = Catppuccin's Latte blend.
settings-theme-custom-description = Custom, built on { $base }.
settings-theme-copy-button = Copy it to a custom theme o' yer own
settings-theme-rename = Rechristen
settings-theme-delete = Scuttle
settings-theme-delete-ask = Scuttle { $name }?
settings-theme-name-taken = Name be taken.
settings-theme-built-in-readonly = Built-in themes be read-only.
settings-theme-newer-readonly = A newer wineo made this theme, so it be read-only.
settings-colors = Colors
settings-color-placeholder = #rrggbb
settings-color-invalid = That color won't do: use #rrggbb.
settings-role-background = Backdrop
settings-role-surface = Deck
settings-role-border = Trim
settings-role-foreground = Ink
settings-role-muted = Hushed
settings-role-primary = Main
settings-role-success = Triumph
settings-role-warning = Storm warnin'
settings-role-danger = Peril
settings-readability = Sharpen the lettering
settings-readability-note = Raises contrast in themes that be needin' it.
settings-section-accessibility = Accessibility
settings-interface-size = Size o' the interface
settings-font = Font
settings-font-built-in = Noto Sans (built right in)
settings-font-search = Search fer fonts
settings-font-none = Nary a font matches.
settings-motion = Motion
settings-motion-system = Sail with the system
settings-motion-full = Full sail
settings-motion-reduced = Reefed

## Art kinds, which the Settings page and the art page both name.

art-kind-icon = Icon
art-kind-grid = Grid
art-kind-hero = Hero
art-kind-logo = Logo

## Saved keys and logins. $path is a file, $variable an environment variable's name, $id an account number, and $error what went wrong.

settings-key-from-variable = Taken from { $variable }
settings-key-in-keyring = Kept safe in the keyring
settings-key-in-file = Kept in a plain text file: { $path }
settings-key-none = No key aboard
settings-key-plain-text-warning = warning: no keyring, so the key be stored in plain text in { $path }
settings-login-plain-text-warning = warning: no keyring, so the login be stored in plain text in { $path }
settings-steam-key-saved = Locked the Steam Web API key in the keyring
settings-steam-key-removed = Cast off the Steam Web API key
settings-steam-key-absent = No Steam Web API key was kept
settings-steam-key-check-failed = Couldn't put the key to the test: { $error }
settings-steamgriddb-key-rejected = SteamGridDB turned the key away
settings-steamgriddb-key-saved = Locked the SteamGridDB key in the keyring
settings-steamgriddb-key-removed = Cast off the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was kept
settings-not-logged-in = Not signed aboard
settings-logging-in = Signin' aboard...
settings-logging-out = Signin' off...
settings-gog-opening = Crackin' open GOG's sign-aboard page...
settings-gog-logged-in = Signed aboard GOG as { $name }.
settings-gog-logged-in-id = Signed aboard GOG as account { $id }.
settings-gog-login-absent = No GOG login was kept.
settings-gog-logout = Cast off the GOG login.
settings-gog-logout-list = Cast off the GOG login. Cast off the owned-games list fer account { $id }.
settings-epic-opening = Crackin' open Epic's sign-aboard page...
settings-epic-downloading = Haulin' down Legendary { $version }...
settings-epic-logged-in = Signed aboard Epic as { $name }.
settings-epic-unread = A login be saved, but no Legendary can read it.
settings-epic-missing = Ain't installed. Sign aboard offers to fetch it.
settings-epic-not-installed = Legendary ain't installed. Press Sign aboard again to fetch it.
settings-epic-logout = Cast off the Epic login.
settings-epic-login-absent = No Epic login was kept.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = fleet settin's
settings-global-unreadable = { $path } can't be read, so the fleet settin's fall back to their defaults
settings-shortcut-skipped = Passed over the shortcut { $shortcut }: { $reason }
settings-kind-mismatch = Ye can't swap between Wine and Proton runners. Make a new environment instead.
settings-desktop-added = Added a desktop entry fer { $target }
settings-desktop-added-no-icon = Added a desktop entry fer { $target }, with no icon
settings-desktop-updated = Updated the desktop entry fer { $target }
settings-desktop-removed = Cast off the desktop entry fer { $target }
settings-desktop-icon-unreadable = Icon art fer { $target } could not be read
settings-desktop-skipped = No desktop entry fer { $target }: { $reason }
settings-warning = Storm warnin': { $warning }
settings-component-installed = Got { $component } { $build } installed
settings-component-replaced = Swapped { $component } { $from } fer { $to }
settings-component-removed = Cast off { $component } { $build }
settings-runner-changed = The prefix weren't migrated. If a newer wine than `{ $runner }` set it up, it may not work
settings-running = { $name } be runnin', changes apply the next time it starts
settings-theme-not-saved = A new theme weren't saved.
settings-open-failed = Couldn't get { $program } runnin': { $error }
settings-open-exited = { $program } went awry: exit status: { $code }
settings-open-killed = { $program } went awry: signal: { $signal }
settings-pick-cwd = Pick the dir fer the work
settings-pick-exe = Choose the executable
settings-pick-games = Choose the games folder
