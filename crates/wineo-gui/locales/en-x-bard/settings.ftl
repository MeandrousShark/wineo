# Settings pages.

settings-global-title = Thy realm-wide settings

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Language
appearance-language-system = Heed the system
appearance-language-unshipped = { $tag } (dwelleth not in this version)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (not a tongue's tag)
appearance-language-overridden = { $variable } is set and overrideth this

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = realm-wide
settings-source-environment = environment
settings-source-here = set hither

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
settings-gamescope-grab-cursor = Seize cursor
settings-gamescope-args = Extra args

## Pick-list choices. "None" and "Latest" are a build's two special values.

settings-choice-default = Customary
settings-build-none = Nought
settings-build-latest = Latest-born

## Why a draft can't be saved, under the form. $key is a variable's name in
## quotes, $name a target's, and $reason says what's wrong with a name, from
## wineo's core, in English.

settings-env-name-empty = Name must not lie empty.
settings-env-duplicate = Variable { $key } is given twice.
settings-vkd3d-needs-dxvk = vkd3d-proton needeth DXVK. Set vkd3d-proton to Nought first.
settings-remove-vkd3d-first = vkd3d-proton needeth DXVK. Banish vkd3d-proton first.
settings-needs-default = Several targets need a customary one. Brand one as the customary.
settings-protonfixes-problem = Game id and store apply only unto Proton runners. Choose a Proton runner or clear them.
settings-prefix-empty = The prefix must not lie empty.
settings-prefix-relative = Absolute must the prefix be, or begin with ~/.
settings-target-needs-exe = Target { $name } needeth an exe.
settings-target-exe-relative = Absolute must the exe of Target { $name } be, or begin with ~/.
settings-target-cwd-relative = Absolute must the working dir of Target { $name } be, or begin with ~/.
settings-target-invalid-name = Unfit input: { $reason }.
settings-target-exists = There already standeth a target called `{ $name }`.
settings-target-removed-name = `{ $name }` was banished. Inscribe first to reuse its name.
settings-target-enter-name = Bestow a name.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Inscribe or put aright thy advanced changes first.
settings-hold-new-env = Add or wipe clean the new variable first.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = Thy settings for { $name }
settings-open-config = Unfold config file
settings-changes =
    { $count ->
        [0] Nought amended
        [one] { $count } alteration
       *[other] { $count } alterations
    }
settings-changed-config = The config file hath changed on disk
settings-changed-library = library.toml hath changed on disk
settings-changed-theme = A theme file hath changed on disk
settings-leave-title = Cast away uninscribed alterations?
settings-keep-editing = Keep amending

## An environment's sections and rows.

settings-section-card = Card
settings-title = Title
settings-title-note = used when Steam knoweth not the game
settings-not-set = Nought set
settings-runner = Runner
settings-arch = Arch
settings-arch-note = Fixed ere the prefix is forged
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
settings-needs-dxvk = needeth DXVK
settings-name = Name
settings-exe = Exe
settings-args = Args
settings-cwd = Working dir
settings-default = Customary
settings-entry-name = Entry name
settings-add = Add
settings-pick = Elect
settings-edit-here = Amend here
settings-unset = unsettled
settings-value-on = yea
settings-kind = Kind
settings-kind-native = native
settings-kind-wine = wine
settings-prefix = Prefix
settings-game-id = Game id
settings-store = Store
settings-heroic-id = Heroic id

## The Hooks section. $targets is a list of targets' names.

settings-hooks-note = Commands of the shell, run with sh -c.
settings-hooks-targets = These apply not to { $targets }, whose hooks are set in the config.
settings-hook-before = Before launch
settings-hook-started = Once started
settings-hook-after = After exit
settings-hook-several-lines = Laid in the config (several lines).
settings-target-own-hooks = Hooks are laid for this target in the config.

## Placeholders in empty fields.

settings-exe-placeholder = path unto the program
settings-cwd-placeholder = the exe's own self
settings-args-placeholder = a single argument
settings-gamescope-args-placeholder = a flag or value of thine
settings-winetricks-placeholder = a package, such as corefonts or dotnet48
settings-tags-placeholder = a tag of thine
settings-env-name-placeholder = NAME
settings-env-value-placeholder = worth
settings-add-name-placeholder = Proffered by the exe
settings-add-path-hint = a path of Unix or Windows kind
settings-add-path-hint-native = a path, or a name upon PATH

## Targets. $marker is an arrow showing whether the card is open, $target a target's name, and $name the environment's.

settings-no-targets = Targets none as yet.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (customary)
settings-remove-target = Banish target
settings-remove-target-ask = Banish { $target } from { $name }?
settings-remove-target-entry = Its desktop entry "{ $entry }" goeth too.
settings-remove-target-art = Its art in { $art } goeth too.
settings-remove-target-kept = The program's files and the prefix are let be.
settings-keep-target = Keep it so
settings-add-target = + Add target
settings-add-target-title = Add target
settings-add-native = A native environment hath no prefix, so enter a path or a name upon PATH.
settings-add-scanning = Seeking out installed programs...
settings-add-no-prefix = The prefix existeth not yet, so enter a path.
settings-add-nothing-found = Nought installed was found, so enter a path.
settings-hide-held-back = Cloak the ones held back
settings-show-held-back = Reveal { $count } held back as noise, like uninstallers
settings-add-exe-used = Already employed by target `{ $name }`.
settings-gamescope-inherited-empty = The gamescope of the environment hath no options set.

## The Global settings tabs.

settings-tab-general = General
settings-tab-appearance = Appearance
settings-tab-controller = Controller
settings-tab-stores = Stores
settings-tab-advanced = Advanced
settings-section-desktop = Desktop
settings-section-coverflow = Coverflow
settings-section-launch-defaults = Launch defaults
settings-section-art = Art to be fetched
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
settings-field-stop-timeout = Cease timeout (seconds)
settings-field-log-limit = Log limit (MB)
settings-field-games-root = Games folder
settings-field-gog-language = GOG language
settings-path-relative = Absolute must the path be, or begin with ~/.
settings-external-runners = Builds kept by Steam, Heroic, and Lutris
settings-portable-unused = Used not in a portable folder.
settings-steam-not-found = Steam was not to be found.
settings-auto-import = Welcome in new Steam games automatically
settings-auto-import-note = New installs, and any games the library doth offer now, are welcomed in on the same customary terms as welcoming them all in. Games thou already hast are not touched, and nought is sent forth or fetched.
settings-gog-language-hint = A locale tag, such as fr-FR. Games without it are brought hither in English.
settings-advanced-switch = Reveal advanced settings
settings-advanced-note = The customary for new environments, run limits, and environment variables.

## The Desktop section.

settings-tray-icon = Reveal a tray icon
settings-closing-window = Shutting the window
settings-when-starts = When aught beginneth
settings-when-stops = When everything ceaseth
settings-needs-tray = Needeth the tray icon.
settings-close-quit = Exit the stage
settings-close-tray = Keep thyself running in the tray
settings-on-start-keep = Let the window stand open
settings-on-start-hide = Cloak thyself in the tray
settings-on-start-hide-dock = Cloak thyself in the Dock
settings-on-stop-restore = Call back a cloaked window
settings-on-stop-show = Ever reveal the window
settings-coverflow-fullscreen = Unfold coverflow in full screen
settings-coverflow-note = Leaving coverflow leaveth full screen too. F11 toggleth it in any layout.
settings-retroarch-quit = Make RetroArch exit the stage when its game shuts
settings-retroarch-quit-note = While it be on, settings changed from RetroArch's menu during these games are not inscribed when it quits. Save Current Configuration in its menu also inscribeth wineo's quit settings into RetroArch's own config.

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Employ a controller in the Library
settings-hint-bar-switch = Reveal button hints
settings-gamecube-adapter-switch = Employ a GameCube adapter
settings-no-controller = No controller hath been found.
settings-adapter-free = GameCube adapter
settings-adapter-busy = GameCube adapter: employed by another program.
settings-adapter-no-access = GameCube adapter: no access. Behold the docs.
settings-capture-prompt = Lay thy hand on a button...
settings-unbound = Loosed
settings-reset-buttons = Put aright to the customary
settings-action-confirm = Unfold or play on
settings-action-back = Turn back
settings-action-favorite = Beloved
settings-action-mark = Brand
settings-action-page-left = Former screenful
settings-action-page-right = Proceed one screenful
settings-action-first = Foremost game
settings-action-last = Hindmost game
settings-action-layout = Proceed to layout
settings-action-fullscreen = Full screen
settings-action-random = Elect at random

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Account
settings-legendary = Legendary
settings-key-status-unavailable = Key status hath gone unavailable
settings-key-override = { $variable } is set and overrideth the saved key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Obtain a key at { $url }.
settings-steam-key-placeholder = Steam Web API key
settings-key-saving = Looking and inscribing...
settings-key-removing = Banishing...
settings-set-key = Enter key...
settings-remove-key = Banish key
settings-gog-login-intro = Present thyself to GOG in thy browser. If it openeth not, go to:
settings-gog-login-address = Then quill the address of the page thou landest on.
settings-gog-address-placeholder = Address
settings-epic-login-intro = Present thyself to Epic in thy browser. If it openeth not, go to:
settings-epic-login-code = Then paste what the page showeth, or only its authorizationCode.
settings-epic-code-placeholder = Code

## The Appearance tab. A theme's name stays as it is, and $base is the theme a copy started from.

settings-follow-system = Heed the system
settings-theme = Theme
settings-theme-dark = Theme of the night
settings-theme-light = Theme of the day
settings-kind-dark = Dark
settings-kind-light = Light
settings-theme-midnight = wineo's theme of the night, with a blue accent.
settings-theme-daylight = wineo's theme of the day, with a blue accent.
settings-theme-cellar = Warm browns of the night, with a coral accent.
settings-theme-cellar-light = Tones of warm paper, with a coral accent.
settings-theme-high-contrast = Black ground, bright text, borders thou canst see.
settings-theme-dracula = The palette of Dracula.
settings-theme-catppuccin-macchiato = Macchiato flavor of Catppuccin.
settings-theme-catppuccin-latte = Latte flavor of Catppuccin.
settings-theme-custom-description = Custom, built upon { $base }.
settings-theme-copy-button = Copy it out to a custom theme
settings-theme-rename = Rechristen
settings-theme-delete = Destroy
settings-theme-delete-ask = Destroy { $name }?
settings-theme-name-taken = Name already claimed.
settings-theme-built-in-readonly = Read-only are the themes built in.
settings-theme-newer-readonly = A newer wineo made this theme, so read-only it is.
settings-colors = Colors
settings-color-placeholder = #rrggbb
settings-color-invalid = Unfit color: use #rrggbb.
settings-role-background = Background
settings-role-surface = Surface
settings-role-border = Border
settings-role-foreground = Foreground
settings-role-muted = Muted
settings-role-primary = Primary
settings-role-success = Success
settings-role-warning = Warning
settings-role-danger = Danger
settings-readability = Sharpen legibility
settings-readability-note = Raiseth contrast in themes that need it.
settings-section-accessibility = Accessibility
settings-interface-size = Interface size
settings-font = Font
settings-font-built-in = Noto Sans (wrought within)
settings-font-search = Seek fonts
settings-font-none = Nought fonts match.
settings-motion = Motion
settings-motion-system = Heed the system
settings-motion-full = Whole
settings-motion-reduced = Lessened

## Art kinds, which the Settings page and the art page both name.

art-kind-icon = Icon
art-kind-grid = Grid
art-kind-hero = Hero
art-kind-logo = Logo

## Saved keys and logins. $path is a file, $variable an environment variable's name, $id an account number, and $error what went wrong.

settings-key-from-variable = Drawn from { $variable }
settings-key-in-keyring = Inscribed in the keyring
settings-key-in-file = Inscribed in a plain text file: { $path }
settings-key-none = Keyless
settings-key-plain-text-warning = warning: no keyring, so the key lieth stored in plain text in { $path }
settings-login-plain-text-warning = warning: no keyring, so the login lieth stored in plain text in { $path }
settings-steam-key-saved = Inscribed the Steam Web API key to the keyring
settings-steam-key-removed = Banished the Steam Web API key
settings-steam-key-absent = No Steam Web API key was inscribed
settings-steam-key-check-failed = Could not look upon the key: { $error }
settings-steamgriddb-key-rejected = SteamGridDB spurned the key
settings-steamgriddb-key-saved = Inscribed the SteamGridDB key to the keyring
settings-steamgriddb-key-removed = Banished the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was inscribed
settings-not-logged-in = Not yet presented
settings-logging-in = Presenting thyself...
settings-logging-out = Taking thy leave...
settings-gog-opening = Unfolding GOG's login page...
settings-gog-logged-in = Presented thyself to GOG as { $name }.
settings-gog-logged-in-id = Presented thyself to GOG as account { $id }.
settings-gog-login-absent = No GOG login was inscribed.
settings-gog-logout = Banished the GOG login.
settings-gog-logout-list = Banished the GOG login. Banished the owned-games list for account { $id }.
settings-epic-opening = Unfolding Epic's login page...
settings-epic-downloading = Fetching Legendary { $version }...
settings-epic-logged-in = Presented thyself to Epic as { $name }.
settings-epic-unread = A login is inscribed, but no Legendary can read it.
settings-epic-missing = Not brought hither. Present thyself and it shall be fetched.
settings-epic-not-installed = Legendary is not brought hither. Once more present thyself to fetch it.
settings-epic-logout = Banished the Epic login.
settings-epic-login-absent = No Epic login was inscribed.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = thy realm-wide settings
settings-global-unreadable = { $path } may not be read, so the realm-wide settings reveal their customary values
settings-shortcut-skipped = Passed by the shortcut { $shortcut }: { $reason }
settings-kind-mismatch = Thou mayst not exchange Wine and Proton runners. Forge a new environment instead.
settings-desktop-added = Hath added a desktop entry for { $target }
settings-desktop-added-no-icon = Hath added a desktop entry for { $target }, bearing no icon
settings-desktop-updated = Mended the desktop entry for { $target }
settings-desktop-removed = Banished the desktop entry for { $target }
settings-desktop-icon-unreadable = Icon art for { $target } could not be perused
settings-desktop-skipped = Nought of a desktop entry for { $target }: { $reason }
settings-warning = Beware: { $warning }
settings-component-installed = Brought hither { $component } { $build }
settings-component-replaced = Exchanged { $component } { $from } for { $to }
settings-component-removed = Banished { $component } { $build }
settings-runner-changed = The prefix was not borne across. If a newer wine than `{ $runner }` did set it up, it may not work
settings-running = { $name } runneth still, changes apply the next time it starteth
settings-theme-not-saved = A new theme was not inscribed.
settings-open-failed = Could not set { $program } on: { $error }
settings-open-status = { $program } hath failed: { $status }
settings-pick-cwd = Elect working directory
settings-pick-exe = Elect executable
settings-pick-games = Elect games folder
