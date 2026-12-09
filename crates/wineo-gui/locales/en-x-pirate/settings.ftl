# Settings pages.

settings-global-title = Fleet settin's

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Language
appearance-language-system = Follow yer system
appearance-language-unshipped = { $tag } (not aboard this version)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (that be no language tag)
appearance-language-overridden = { $variable } be set and rules over this

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = global
settings-source-environment = environment
settings-source-here = set here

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

settings-env-name-empty = Needs a name, matey.
settings-env-duplicate = Variable { $key } be doubled.
settings-vkd3d-needs-dxvk = vkd3d-proton needs DXVK. Set vkd3d-proton to None first.
settings-remove-vkd3d-first = vkd3d-proton needs DXVK. Remove vkd3d-proton first.
settings-needs-default = Several targets need a default. Mark one as the default, arr.
settings-protonfixes-problem = Game id and store only suit Proton runners. Pick a Proton runner or clear 'em.
settings-prefix-empty = The prefix can't be empty, matey.
settings-prefix-relative = The prefix must be absolute or start with ~/, arr.
settings-target-needs-exe = Target { $name } needs an exe.
settings-target-exe-relative = Target { $name }'s exe must be absolute or start with ~/, arr.
settings-target-cwd-relative = Target { $name }'s working dir must be absolute or start with ~/, arr.
settings-target-invalid-name = Invalid input: { $reason }.
settings-target-exists = Already a target called `{ $name }`, matey.
settings-target-removed-name = `{ $name }` was cast overboard. Save first to reuse its name.
settings-target-enter-name = Enter a name, matey.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Save or revert advanced changes first, matey.
settings-hold-new-env = Add or clear the new variable first, matey.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = { $name } settin's
settings-open-config = Open config file
settings-changes =
    { $count ->
        [0] No changes
        [one] { $count } change
       *[other] { $count } changes
    }
settings-changed-config = The config file changed on disk, arr
settings-changed-library = library.toml changed on disk, arr
settings-changed-theme = A theme file changed on disk, arr
settings-leave-title = Scuttle yer unsaved changes?
settings-keep-editing = Keep editin'

## An environment's sections and rows.

settings-section-card = Card
settings-title = Title
settings-title-note = used when Steam doesn't know the game
settings-not-set = Not set
settings-runner = Runner
settings-arch = Arch
settings-arch-note = fixed when the prefix be created
settings-gamescope = Gamescope
settings-section-launch = Launch
settings-section-components = Components
settings-section-winetricks = Winetricks
settings-section-tags = Tags
settings-section-env = Environment variables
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

settings-no-targets = No targets yet, matey.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (default)
settings-remove-target = Remove target
settings-remove-target-ask = Cast { $target } off { $name }?
settings-remove-target-entry = Its desktop entry "{ $entry }" goes too, arr.
settings-remove-target-art = Its art in { $art } goes too, arr.
settings-remove-target-kept = The program's files and the prefix be left alone.
settings-keep-target = Keep it
settings-add-target = + Add target
settings-add-target-title = Add target
settings-add-native = A native environment has no prefix, so enter a path or a name on PATH.
settings-add-scanning = Scoutin' fer installed programs...
settings-add-no-prefix = The prefix don't exist yet, so enter a path.
settings-add-nothing-found = Nothin' installed was found, so enter a path.
settings-hide-held-back = Hide the ones held back
settings-show-held-back = Show { $count } held back as noise, like uninstallers
settings-add-exe-used = Already used by target `{ $name }`, matey.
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
settings-path-relative = The path must be absolute or start with ~/, arr.
settings-external-runners = Builds from Steam, Heroic, and Lutris
settings-portable-unused = Not used in a portable folder.
settings-steam-not-found = Steam wasn't found, matey.
settings-auto-import = Import new Steam games automatically
settings-auto-import-note = New installs, and any games the library be offerin' now, be imported with the same defaults as importin' them all. Games ye already have aren't touched, and nothin' is launched or downloaded.
settings-gog-language-hint = A locale tag like fr-FR. Games without it install in English.
settings-advanced-switch = Show advanced settin's
settings-advanced-note = Defaults fer new environments, run limits, and environment variables.

## The Desktop section.

settings-tray-icon = Show a tray icon
settings-closing-window = Closin' the window
settings-when-starts = When somethin' starts
settings-when-stops = When everythin' stops
settings-needs-tray = Needs the tray icon.
settings-close-quit = Quit
settings-close-tray = Keep runnin' in the tray
settings-on-start-keep = Keep the window open
settings-on-start-hide = Hide to the tray
settings-on-stop-restore = Bring back a hidden window
settings-on-stop-show = Always show the window
settings-coverflow-fullscreen = Open coverflow in full screen
settings-coverflow-note = Leavin' coverflow leaves full screen too. F11 toggles it in any layout.
settings-retroarch-quit = Quit RetroArch when its game closes
settings-retroarch-quit-note = While it's on, settin's changed from RetroArch's menu durin' these games aren't saved when it quits. Save Current Configuration in its menu also saves wineo's quit settin's into RetroArch's own config.

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Use a controller in the Library
settings-hint-bar-switch = Show button hints
settings-gamecube-adapter-switch = Use a GameCube adapter
settings-no-controller = No controller found, matey.
settings-adapter-free = GameCube adapter
settings-adapter-busy = GameCube adapter: in use by another program.
settings-adapter-no-access = GameCube adapter: no access. See the docs.
settings-capture-prompt = Press a button...
settings-unbound = Unbound
settings-reset-buttons = Reset to defaults
settings-action-confirm = Open or sail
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

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Account
settings-legendary = Legendary
settings-key-status-unavailable = Key status unavailable
settings-key-override = { $variable } be set and overrides the saved key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Fetch a key at { $url }.
settings-steam-key-placeholder = Steam Web API key
settings-key-saving = Checkin' and savin'...
settings-key-removing = Removin'...
settings-set-key = Set key...
settings-remove-key = Remove key
settings-gog-login-intro = Log in to GOG in yer browser. If it don't open, go to:
settings-gog-login-address = Then copy the address of the page ye land on.
settings-gog-address-placeholder = Address
settings-epic-login-intro = Log in to Epic in yer browser. If it don't open, go to:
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
settings-theme-copy = { $name } copy
settings-theme-copy-button = Copy to a custom theme
settings-theme-rename = Rename
settings-theme-delete = Delete
settings-theme-delete-ask = Scuttle { $name }?
settings-theme-name-taken = Name be taken.
settings-theme-built-in-readonly = Built-in themes be read-only.
settings-theme-newer-readonly = A newer wineo made this theme, so it be read-only.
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
settings-font-none = No fonts match, matey.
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
settings-key-plain-text-warning = warning: no keyring, so the key be stored in plain text in { $path }
settings-login-plain-text-warning = warning: no keyring, so the login be stored in plain text in { $path }
settings-steam-key-saved = Stowed the Steam Web API key in the keyring
settings-steam-key-removed = Removed the Steam Web API key
settings-steam-key-absent = No Steam Web API key was saved
settings-steam-key-check-failed = Couldn't check the key: { $error }
settings-steamgriddb-key-rejected = SteamGridDB rejected the key
settings-steamgriddb-key-saved = Stowed the SteamGridDB key in the keyring
settings-steamgriddb-key-removed = Removed the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was saved
settings-not-logged-in = Not logged in
settings-logging-in = Loggin' in...
settings-logging-out = Loggin' out...
settings-gog-opening = Openin' GOG's login page...
settings-gog-logged-in = Logged in to GOG as { $name }.
settings-gog-logged-in-id = Logged in to GOG as account { $id }.
settings-gog-login-absent = No GOG login was saved.
settings-gog-logout = Removed the GOG login.
settings-gog-logout-list = Removed the GOG login. Removed the owned-games list fer account { $id }.
settings-epic-opening = Openin' Epic's login page...
settings-epic-downloading = Downloadin' Legendary { $version }...
settings-epic-logged-in = Logged in to Epic as { $name }.
settings-epic-unread = A login be saved, but no Legendary can read it.
settings-epic-missing = Not installed. Log in offers to download it.
settings-epic-not-installed = Legendary isn't installed. Press Log in again to download it.
settings-epic-logout = Removed the Epic login.
settings-epic-login-absent = No Epic login was saved.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = global settin's
settings-global-unreadable = { $path } can't be read, so global settin's show their defaults
settings-shortcut-skipped = Skipped the shortcut { $shortcut }: { $reason }
settings-kind-mismatch = Can't switch between Wine and Proton runners. Make a new environment instead, matey.
settings-desktop-added = Added a desktop entry fer { $target }
settings-desktop-added-no-icon = Added a desktop entry fer { $target }, with no icon
settings-desktop-updated = Updated the desktop entry fer { $target }
settings-desktop-removed = Removed the desktop entry fer { $target }
settings-desktop-icon-unreadable = Icon art fer { $target } could not be read
settings-desktop-skipped = No desktop entry fer { $target }: { $reason }
settings-warning = Warnin': { $warning }
settings-component-installed = Installed { $component } { $build }
settings-component-replaced = Replaced { $component } { $from } with { $to }
settings-component-removed = Removed { $component } { $build }
settings-runner-changed = The prefix was not migrated. If it was set up by a newer wine than `{ $runner }`, it may not work
settings-running = { $name } be runnin', changes apply the next time it starts
settings-theme-not-saved = A new theme wasn't saved.
settings-open-failed = Failed to run xdg-open: { $error }
settings-open-status = xdg-open failed: { $status }
settings-pick-cwd = Select workin' directory
settings-pick-exe = Select executable
settings-pick-games = Select games folder
