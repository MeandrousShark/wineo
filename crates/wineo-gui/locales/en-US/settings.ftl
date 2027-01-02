# Settings pages.

settings-global-title = Global settings

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Language
appearance-language-system = Follow the system
appearance-language-unshipped = { $tag } (not in this version)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (not a language tag)
appearance-language-overridden = { $variable } is set and overrides this
appearance-language-unchecked = Nobody fluent has checked this translation yet.
appearance-language-report = Report a mistake

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = global
settings-source-environment = environment
settings-source-here = set here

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
settings-emulator-automatic = Automatic
settings-emulator-stretch = Stretch
settings-emulator-on = On
settings-emulator-off = Off
settings-emulator-note = Default uses { $emulator }'s own setting. If { $emulator } has settings saved for this game, those win.
settings-emulator-resolution-note = Resolution is in RetroArch's core options.
settings-emulator-options = Extra options
settings-emulator-options-note-dolphin = Names are as in Dolphin.ini and GFX.ini, like Dolphin.Core.DSPHLE or Graphics.Settings.wideScreenHack.
settings-emulator-options-note-retroarch = Names are as in retroarch.cfg, like video_smooth.
settings-emulator-option-name-dolphin = System.Section.Key
settings-emulator-option-name-retroarch = setting_name
settings-emulator-ignored = Ignored: { $reason }.
settings-emulator-would-ignore = { $name } would be ignored: { $reason }.
settings-emulator-option-duplicate = Duplicate option { $name }.

## Gamescope's fields.

settings-gamescope-width = Width
settings-gamescope-height = Height
settings-gamescope-output-width = Output width
settings-gamescope-output-height = Output height
settings-gamescope-filter = Filter
settings-gamescope-scaler = Scaler
settings-gamescope-window = Window
settings-gamescope-fps-limit = FPS limit
settings-gamescope-fps-limit-unfocused = FPS limit unfocused
settings-gamescope-grab-cursor = Grab cursor
settings-gamescope-args = Extra args

## Pick-list choices. "None" and "Latest" are a build's two special values.

settings-choice-default = Default
settings-build-none = None
settings-build-latest = Latest

## Why a draft can't be saved, under the form. $key is a variable's name in
## quotes, $name a target's, and $reason says what's wrong with a name, from
## wineo's core, in English.

settings-env-name-empty = Name can't be empty.
settings-env-duplicate = Duplicate variable { $key }.
settings-vkd3d-needs-dxvk = vkd3d-proton needs DXVK. Set vkd3d-proton to None first.
settings-remove-vkd3d-first = vkd3d-proton needs DXVK. Remove vkd3d-proton first.
settings-needs-default = Several targets need a default. Mark one as the default.
settings-protonfixes-problem = Game id and store only apply to Proton runners. Pick a Proton runner or clear them.
settings-prefix-empty = The prefix can't be empty.
settings-prefix-relative = The prefix must be absolute or start with ~/.
settings-target-needs-exe = Target { $name } needs an exe.
settings-target-exe-relative = Target { $name }'s exe must be absolute or start with ~/.
settings-target-cwd-relative = Target { $name }'s working dir must be absolute or start with ~/.
settings-target-invalid-name = Invalid input: { $reason }.
settings-target-exists = There is already a target called `{ $name }`.
settings-target-removed-name = `{ $name }` was removed. Save first to reuse its name.
settings-target-enter-name = Enter a name.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Save or revert advanced changes first.
settings-hold-new-env = Add or clear the new variable first.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = { $name } settings
settings-open-config = Open config file
settings-changes =
    { $count ->
        [0] No changes
        [one] { $count } change
       *[other] { $count } changes
    }
settings-changed-config = The config file changed on disk
settings-changed-library = library.toml changed on disk
settings-changed-theme = A theme file changed on disk
settings-leave-title = Discard unsaved changes?
settings-keep-editing = Keep editing

## An environment's sections and rows.

settings-section-card = Card
settings-title = Title
settings-title-note = used when Steam doesn't know the game
settings-not-set = Not set
settings-runner = Runner
settings-arch = Arch
settings-arch-note = fixed when the prefix is created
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
settings-needs-dxvk = needs DXVK
settings-name = Name
settings-exe = Exe
settings-args = Args
settings-cwd = Working dir
settings-default = Default
settings-entry-name = Entry name
settings-add = Add
settings-pick = Pick
settings-edit-here = Edit here
settings-unset = unset
settings-value-on = on
settings-kind = Kind
settings-kind-native = native
settings-kind-wine = wine
settings-prefix = Prefix
settings-game-id = Game id
settings-store = Store
settings-heroic-id = Heroic id

## The Hooks section. $targets is a list of targets' names.

settings-hooks-note = Shell commands, run with sh -c.
settings-hooks-targets = These don't apply to { $targets }, whose hooks are set in the config.
settings-hook-before = Before launch
settings-hook-started = Once started
settings-hook-after = After exit
settings-hook-several-lines = Set in the config (several lines).
settings-target-own-hooks = Hooks are set for this target in the config.

## Placeholders in empty fields.

settings-exe-placeholder = path to the program
settings-cwd-placeholder = the exe's own
settings-args-placeholder = one argument
settings-gamescope-args-placeholder = one flag or value
settings-winetricks-placeholder = a package, like corefonts or dotnet48
settings-tags-placeholder = a tag
settings-env-name-placeholder = NAME
settings-env-value-placeholder = value
settings-add-name-placeholder = suggested from the exe
settings-add-path-hint = a Unix path or a Windows one
settings-add-path-hint-native = a path, or a name on PATH

## Targets. $marker is an arrow showing whether the card is open, $target a target's name, and $name the environment's.

settings-no-targets = No targets yet.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (default)
settings-remove-target = Remove target
settings-remove-target-ask = Remove { $target } from { $name }?
settings-remove-target-entry = Its desktop entry "{ $entry }" goes too.
settings-remove-target-art = Its art in { $art } goes too.
settings-remove-target-kept = The program's files and the prefix are left alone.
settings-keep-target = Keep it
settings-add-target = + Add target
settings-add-target-title = Add target
settings-add-native = A native environment has no prefix, so enter a path or a name on PATH.
settings-add-scanning = Looking for installed programs...
settings-add-no-prefix = The prefix doesn't exist yet, so enter a path.
settings-add-nothing-found = Nothing installed was found, so enter a path.
settings-hide-held-back = Hide the ones held back
settings-show-held-back = Show { $count } held back as noise, like uninstallers
settings-add-exe-used = Already used by target `{ $name }`.
settings-gamescope-inherited-empty = The environment's gamescope has no options set.

## The Global settings tabs.

settings-tab-general = General
settings-tab-appearance = Appearance
settings-tab-controller = Controller
settings-tab-stores = Stores
settings-tab-advanced = Advanced
settings-section-desktop = Desktop
settings-section-coverflow = Coverflow
settings-section-launch-defaults = Launch defaults
settings-section-art = Art to fetch
settings-section-details = Game details
settings-section-retroarch = RetroArch
settings-section-steam = Steam
settings-section-gog = GOG
settings-section-epic = Epic
settings-section-new-environments = New environments
settings-section-runs = Runs
settings-field-prefix-root = Prefix root
settings-field-runner-root = Runner root
settings-field-dxvk-root = DXVK root
settings-field-vkd3d-root = vkd3d root
settings-field-stop-timeout = Stop timeout (seconds)
settings-field-log-limit = Log limit (MB)
settings-field-games-root = Games folder
settings-field-gog-language = GOG language
settings-path-relative = The path must be absolute or start with ~/.
settings-external-runners = Builds from Steam, Heroic, and Lutris
settings-portable-unused = Not used in a portable folder.
settings-steam-not-found = Steam wasn't found.
settings-auto-import = Import new Steam games automatically
settings-auto-import-note = New installs, and any games the library is offering now, are imported with the same defaults as importing them all. Games you already have aren't touched, and nothing is launched or downloaded.
settings-gog-language-hint = A locale tag like fr-FR. Games without it install in English.
settings-advanced-switch = Show advanced settings
settings-advanced-note = Defaults for new environments, run limits, and environment variables.

## The Desktop section.

settings-tray-icon = Show a tray icon
settings-closing-window = Closing the window
settings-when-starts = When something starts
settings-when-stops = When everything stops
settings-needs-tray = Needs the tray icon.
settings-close-quit = Quit
settings-close-tray = Keep running in the tray
settings-on-start-keep = Keep the window open
settings-on-start-hide = Hide to the tray
settings-on-start-hide-dock = Hide to the Dock
settings-on-stop-restore = Bring back a hidden window
settings-on-stop-show = Always show the window
settings-coverflow-fullscreen = Open coverflow in full screen
settings-coverflow-note = Leaving coverflow leaves full screen too. F11 toggles it in any layout.
settings-lookup = Look up game details
settings-lookup-note = Looks up descriptions and genres for games from Steam, GOG, and Epic, and ratings for them. Their store ids go to Steam, GOG, and ProtonDB. GOG may know a GOG or Epic game's Steam numbers, and those go to Steam. The list of anti-cheat problems comes from GitHub, with nothing about your games sent.
# $source is a service, like Steam, and $when a time of day, or a date and time.
settings-lookup-slow-down = { $source } asked wineo to slow down. It's asked again at { $when }.
settings-lookup-unreachable = { $source } can't be reached. It's asked again at { $when }.
# It failed or asked to slow down a while ago, and the wait isn't over.
settings-lookup-paused = wineo isn't asking { $source } anything for now. It's asked again at { $when }.
# $reason is why an answer couldn't be saved, or a request sent, without a full stop.
settings-lookup-stopped = Looking up stopped until wineo restarts: { $reason }.
settings-retroarch-quit = Quit RetroArch when its game closes
settings-retroarch-quit-note = While it's on, settings changed from RetroArch's menu during these games aren't saved when it quits. Save Current Configuration in its menu also saves wineo's quit settings into RetroArch's own config.

## The Steam number field on a game's page. $number is what was typed, and
## $error is why it couldn't be saved.

settings-number = Steam number
settings-number-note = The number in the address of the game's page on Steam.
settings-number-check = Check
settings-number-use = Use this
settings-number-use-anyway = Use it anyway
settings-number-clear = Clear
settings-number-checking = Asking Steam...
settings-number-not-shown = Steam doesn't show a game with number { $number }. Use it anyway?
settings-number-not-a-game = { $number } on Steam isn't a game.
settings-number-unchecked = Steam couldn't be asked, so this number wasn't checked.
settings-number-unchecked-off = Looking up game details is off, so this number wasn't checked.
settings-number-gone = This game changed, so nothing was saved.
settings-number-save-failed = Couldn't save the number: { $error }

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Use a controller in the Library
settings-hint-bar-switch = Show button hints
settings-gamecube-adapter-switch = Use a GameCube adapter
settings-no-controller = No controller found.
settings-adapter-free = GameCube adapter
settings-gamecube-controller = GameCube controller (port { $port })
settings-adapter-busy = GameCube adapter: in use by another program.
settings-adapter-no-access = GameCube adapter: no access. See the docs.
settings-pad-type = Controller type
settings-pad-type-automatic = Automatic
settings-pad-type-note = What's printed on your buttons. wineo uses it for the icons and to know which button is A.
settings-last-button = Last button pressed
settings-last-button-none = None yet
settings-nintendo-swap-switch = Confirm with the bottom button on Nintendo controllers
settings-capture-prompt = Press a button...
settings-unbound = Unbound
settings-reset-buttons = Reset to defaults
settings-action-confirm = Open or play
settings-action-back = Back
settings-action-favorite = Favorite
settings-action-mark = Mark
settings-action-page-left = Previous screenful
settings-action-page-right = Next screenful
settings-action-first = First game
settings-action-last = Last game
settings-action-layout = Next layout
settings-action-fullscreen = Full screen
settings-action-random = Pick at random
settings-action-panel = Panel

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Account
settings-legendary = Legendary
settings-key-status-unavailable = Key status unavailable
settings-key-override = { $variable } is set and overrides the saved key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Get a key at { $url }.
settings-steam-key-placeholder = Steam Web API key
settings-key-saving = Checking and saving...
settings-key-removing = Removing...
settings-set-key = Set key...
settings-remove-key = Remove key
settings-gog-login-intro = Log in to GOG in your browser. If it doesn't open, go to:
settings-gog-login-address = Then copy the address of the page you land on.
settings-gog-address-placeholder = Address
settings-epic-login-intro = Log in to Epic in your browser. If it doesn't open, go to:
settings-epic-login-code = Then paste what the page shows, or only its authorizationCode.
settings-epic-code-placeholder = Code

## The Appearance tab. A theme's name stays as it is, and $base is the theme a copy started from.

settings-follow-system = Follow the system
settings-theme = Theme
settings-theme-dark = Dark theme
settings-theme-light = Light theme
settings-kind-dark = Dark
settings-kind-light = Light
settings-theme-midnight = wineo's dark theme, with a blue accent.
settings-theme-daylight = wineo's light theme, with a blue accent.
settings-theme-cellar = Warm dark browns with a coral accent.
settings-theme-cellar-light = Warm paper tones with a coral accent.
settings-theme-high-contrast = Black ground, bright text, visible borders.
settings-theme-dracula = The Dracula palette.
settings-theme-catppuccin-macchiato = Catppuccin's Macchiato flavor.
settings-theme-catppuccin-latte = Catppuccin's Latte flavor.
settings-theme-custom-description = Custom, based on { $base }.
settings-theme-copy-button = Copy to a custom theme
settings-theme-rename = Rename
settings-theme-delete = Delete
settings-theme-delete-ask = Delete { $name }?
settings-theme-name-taken = Name taken.
settings-theme-built-in-readonly = Built-in themes are read-only.
settings-theme-newer-readonly = A newer wineo made this theme, so it's read-only.
settings-colors = Colors
settings-color-placeholder = #rrggbb
settings-color-invalid = Invalid color: use #rrggbb.
settings-role-background = Background
settings-role-surface = Surface
settings-role-border = Border
settings-role-foreground = Foreground
settings-role-muted = Muted
settings-role-primary = Primary
settings-role-success = Success
settings-role-warning = Warning
settings-role-danger = Danger
settings-readability = Improve readability
settings-readability-note = Raises contrast in themes that need it.
settings-section-accessibility = Accessibility
settings-interface-size = Interface size
settings-font = Font
settings-font-built-in = Noto Sans (built in)
settings-font-search = Search fonts
settings-font-none = No fonts match.
settings-motion = Motion
settings-motion-system = Follow the system
settings-motion-full = Full
settings-motion-reduced = Reduced

## Art kinds, which the Settings page and the art page both name.

art-kind-icon = Icon
art-kind-grid = Grid
art-kind-hero = Hero
art-kind-logo = Logo

## Saved keys and logins. $path is a file, $variable an environment variable's name, $id an account number, and $error what went wrong.

settings-key-from-variable = From { $variable }
settings-key-in-keyring = Saved in the keyring
settings-key-in-file = Saved in a plain text file: { $path }
settings-key-none = No key
settings-key-plain-text-warning = warning: no keyring, so the key is stored in plain text in { $path }
settings-login-plain-text-warning = warning: no keyring, so the login is stored in plain text in { $path }
settings-steam-key-saved = Saved the Steam Web API key to the keyring
settings-steam-key-removed = Removed the Steam Web API key
settings-steam-key-absent = No Steam Web API key was saved
settings-steam-key-check-failed = Couldn't check the key: { $error }
settings-steamgriddb-key-rejected = SteamGridDB rejected the key
settings-steamgriddb-key-saved = Saved the SteamGridDB key to the keyring
settings-steamgriddb-key-removed = Removed the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was saved
settings-not-logged-in = Not logged in
settings-logging-in = Logging in...
settings-logging-out = Logging out...
settings-gog-opening = Opening GOG's login page...
settings-gog-logged-in = Logged in to GOG as { $name }.
settings-gog-logged-in-id = Logged in to GOG as account { $id }.
settings-gog-login-absent = No GOG login was saved.
settings-gog-logout = Removed the GOG login.
settings-gog-logout-list = Removed the GOG login. Removed the owned-games list for account { $id }.
settings-epic-opening = Opening Epic's login page...
settings-epic-downloading = Downloading Legendary { $version }...
settings-epic-logged-in = Logged in to Epic as { $name }.
settings-epic-unread = A login is saved, but no Legendary can read it.
settings-epic-missing = Not installed. Log in offers to download it.
settings-epic-not-installed = Legendary isn't installed. Press Log in again to download it.
settings-epic-logout = Removed the Epic login.
settings-epic-login-absent = No Epic login was saved.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = global settings
settings-global-unreadable = { $path } can't be read, so global settings show their defaults
settings-shortcut-skipped = Skipped the shortcut { $shortcut }: { $reason }
settings-kind-mismatch = Can't switch between Wine and Proton runners. Make a new environment instead.
settings-desktop-added = Added a desktop entry for { $target }
settings-desktop-added-no-icon = Added a desktop entry for { $target }, with no icon
settings-desktop-updated = Updated the desktop entry for { $target }
settings-desktop-removed = Removed the desktop entry for { $target }
settings-desktop-icon-unreadable = Icon art for { $target } could not be read
settings-desktop-skipped = No desktop entry for { $target }: { $reason }
settings-warning = Warning: { $warning }
settings-component-installed = Installed { $component } { $build }
settings-component-replaced = Replaced { $component } { $from } with { $to }
settings-component-removed = Removed { $component } { $build }
settings-runner-changed = The prefix was not migrated. If it was set up by a newer wine than `{ $runner }`, it may not work
settings-running = { $name } is running, changes apply the next time it starts
settings-theme-not-saved = A new theme wasn't saved.
settings-open-failed = Failed to run { $program }: { $error }
settings-open-exited = { $program } failed: exit status: { $code }
settings-open-killed = { $program } failed: signal: { $signal }
settings-pick-cwd = Select working directory
settings-pick-exe = Select executable
settings-pick-games = Select games folder
