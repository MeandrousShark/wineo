# Settings pages.

settings-global-title = Thy global settings

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Language
appearance-language-system = Heed the system
appearance-language-unshipped = { $tag } (dwelleth not in this version)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (no true language tag)
appearance-language-overridden = { $variable } is set and overrideth this
appearance-language-unchecked = None fluent hath yet examined this translation.
appearance-language-report = Report an error

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = global
settings-source-environment = environment
settings-source-here = set herein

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
settings-emulator-automatic = Of itself
settings-emulator-stretch = Stretched wide
settings-emulator-on = Yea
settings-emulator-off = Nay
settings-emulator-note = Customary taketh { $emulator }'s own setting. If { $emulator } keepeth settings for this game, those prevail.
settings-emulator-resolution-note = Resolution dwelleth in RetroArch's core options.
settings-emulator-options = Further options
settings-emulator-options-note-dolphin = Each name is as writ in Dolphin.ini and GFX.ini, such as Dolphin.Core.DSPHLE or Graphics.Settings.wideScreenHack.
settings-emulator-options-note-retroarch = Each name is as writ in retroarch.cfg, such as video_smooth.
settings-emulator-option-name-dolphin = System.Section.Key
settings-emulator-option-name-retroarch = setting_name
settings-emulator-ignored = Unheeded: { $reason }.
settings-emulator-would-ignore = { $name } would go unheeded: { $reason }.
settings-emulator-option-duplicate = Option { $name } is given twice.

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
settings-build-latest = Newest

## Why a draft can't be saved, under the form. $key is a variable's name in
## quotes, $name a target's, and $reason says what's wrong with a name, from
## wineo's core, in English.

settings-env-name-empty = Name must not be empty.
settings-env-duplicate = Variable { $key } is given twice.
settings-vkd3d-needs-dxvk = vkd3d-proton needeth DXVK. Set vkd3d-proton to Nought first.
settings-remove-vkd3d-first = vkd3d-proton needeth DXVK. Banish vkd3d-proton first.
settings-needs-default = Several targets need a customary one. Mark one as the customary.
settings-protonfixes-problem = Game id and store apply only unto Proton runners. Choose a Proton runner or clear them.
settings-prefix-empty = The prefix must not be empty.
settings-prefix-relative = The prefix must be absolute or begin with ~/.
settings-target-needs-exe = Target { $name } needeth an exe.
settings-target-exe-relative = Target { $name }'s exe must be absolute or begin with ~/.
settings-target-cwd-relative = Target { $name }'s working dir must be absolute or begin with ~/.
settings-target-invalid-name = Unfit input: { $reason }.
settings-target-exists = There standeth already a target called `{ $name }`.
settings-target-removed-name = `{ $name }` was banished. Inscribe first to reuse its name.
settings-target-enter-name = Give a name.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Inscribe thine advanced changes or put them aright first.
settings-hold-new-env = First add the new variable, or clear it.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = Thy settings for { $name }
settings-open-config = Unfold config file
settings-changes =
    { $count ->
        [0] Nought changed
        [one] { $count } change
       *[other] { $count } changes
    }
settings-changed-config = The config file hath changed on disk
settings-changed-library = library.toml hath changed on disk
settings-changed-theme = A theme file hath changed on disk
settings-leave-title = Cast away uninscribed changes?
settings-keep-editing = Keep amending

## An environment's sections and rows.

settings-section-card = Card
settings-title = Title
settings-title-note = used when Steam knoweth not the game
settings-not-set = Not yet set
settings-runner = Runner
settings-arch = Arch
settings-arch-note = fixed once the prefix is forged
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
settings-unset = as yet unset
settings-value-on = yea
settings-kind = Kind
settings-kind-native = native
settings-kind-wine = wine
settings-prefix = Prefix
settings-game-id = Game id
settings-store = Store
settings-heroic-id = Heroic id

## The Hooks section. $targets is a list of targets' names.

settings-hooks-note = Shell commands, each run with sh -c.
settings-hooks-targets = These apply not unto { $targets }, whose hooks are set in the config.
settings-hook-before = Before launch
settings-hook-started = Once started
settings-hook-after = After exit
settings-hook-several-lines = Set within the config (several lines).
settings-target-own-hooks = This target's hooks are set in the config.

## Placeholders in empty fields.

settings-exe-placeholder = path unto the program
settings-cwd-placeholder = the exe's own self
settings-args-placeholder = a single argument
settings-gamescope-args-placeholder = a single flag or value
settings-winetricks-placeholder = a package, such as corefonts or dotnet48
settings-tags-placeholder = a tag of thine
settings-env-name-placeholder = NAME
settings-env-value-placeholder = value
settings-add-name-placeholder = proffered by the exe
settings-add-path-hint = a path, be it Unix or Windows
settings-add-path-hint-native = a path, or a name upon PATH

## Targets. $marker is an arrow showing whether the card is open, $target a target's name, and $name the environment's.

settings-no-targets = No targets as yet.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (customary)
settings-remove-target = Banish target
settings-remove-target-ask = Banish { $target } from { $name }?
settings-remove-target-entry = Its desktop entry "{ $entry }" goeth too.
settings-remove-target-art = Its art in { $art } goeth too.
settings-remove-target-kept = The program's files and the prefix abide untouched.
settings-keep-target = Keep it so
settings-add-target = + Add target
settings-add-target-title = Add target
settings-add-native = A native environment hath no prefix, so give a path or a name upon PATH.
settings-add-scanning = Seeking installed programs...
settings-add-no-prefix = The prefix existeth not yet, so give a path.
settings-add-nothing-found = Nought installed was found, so give a path.
settings-hide-held-back = Cloak the ones held back
settings-show-held-back = Reveal { $count } held back as noise, like uninstallers
settings-add-exe-used = Already in use by target `{ $name }`.
settings-gamescope-inherited-empty = The environment's gamescope hath no options set.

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
settings-section-details = Particulars of thy games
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
settings-path-relative = The path must be absolute or begin with ~/.
settings-external-runners = Builds kept by Steam, Heroic, and Lutris
settings-portable-unused = Of no use in a portable folder.
settings-steam-not-found = Steam was nowhere found.
settings-auto-import = Welcome in new Steam games automatically
settings-auto-import-note = New installs, and any games the library doth offer now, are welcomed in with the same defaults as when thou welcomest them all in. Games thou already hast are not touched, and nought is sent forth or fetched.
settings-gog-language-hint = A locale tag like fr-FR. Games without it are brought hither in English.
settings-advanced-switch = Reveal advanced settings
settings-advanced-note = Defaults for new environments, limits for runs, and environment variables.

## The Desktop section.

settings-tray-icon = Reveal a tray icon
settings-closing-window = Shutting the window
settings-when-starts = When something beginneth
settings-when-stops = When everything ceaseth
settings-needs-tray = Needeth the tray icon.
settings-close-quit = Exit the stage
settings-close-tray = Run on in the tray
settings-on-start-keep = Let the window stand open
settings-on-start-hide = Cloak to the tray
settings-on-start-hide-dock = Cloak to the Dock
settings-on-stop-restore = Call back a cloaked window
settings-on-stop-show = Ever reveal the window
settings-coverflow-fullscreen = Unfold coverflow in full screen
settings-coverflow-note = Leaving coverflow leaveth full screen too. F11 toggleth it in any layout.
settings-lookup = Seek out game details
settings-lookup-note = Seeketh out descriptions and genres for games from Steam, GOG, and Epic, and ratings for them. Their store ids go to Steam, GOG, and ProtonDB. GOG may know a GOG or Epic game's Steam numbers, and those go to Steam. The list of anti-cheat troubles cometh from GitHub, with nought about thy games sent.
# $source is a service, like Steam, and $when a time of day, or a date and time.
settings-lookup-slow-down = { $source } hath bid wineo make less haste. We ask again at { $when }.
settings-lookup-unreachable = { $source } answereth not our call. We ask again at { $when }.
# It failed or asked to slow down a while ago, and the wait isn't over.
settings-lookup-paused = wineo leaveth { $source } in peace a while. We ask again at { $when }.
# $reason is why an answer couldn't be saved, or a request sent, without a full stop.
settings-lookup-stopped = The search is stayed till wineo beginneth anew: { $reason }.
settings-retroarch-quit = Make RetroArch exit the stage when its game shutteth
settings-retroarch-quit-note = While it is on, settings changed from RetroArch's menu during these games are not inscribed when it quitteth. Save Current Configuration in its menu also inscribeth wineo's quit settings into RetroArch's own config.

## The Steam number field on a game's page. $number is what was typed, and
## $error is why it couldn't be saved.

settings-number = Steam number
settings-number-note = The number writ in the address of the game's page on Steam.
settings-number-check = Examine
settings-number-use = Use this
settings-number-use-anyway = Use it nonetheless
settings-number-clear = Strike it
settings-number-checking = Inquiring of Steam...
settings-number-not-shown = Steam shows no game of number { $number }. Use it nonetheless?
settings-number-not-a-game = { $number } on Steam is no game.
settings-number-unchecked = Steam could not be asked, so this number was not examined.
settings-number-unchecked-off = The seeking of game details is off, so this number was not examined.
settings-number-gone = This game hath changed, so naught was saved.
settings-number-save-failed = Could not save the number: { $error }

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Employ a controller in the Library
settings-hint-bar-switch = Reveal button hints
settings-gamecube-adapter-switch = Employ a GameCube adapter
settings-no-controller = No controller was found.
settings-adapter-free = GameCube adapter
settings-gamecube-controller = GameCube controller (at port { $port })
settings-adapter-busy = GameCube adapter: in another program's use.
settings-adapter-no-access = GameCube adapter: access denied. Consult the docs.
settings-pad-type = Manner of controller
settings-pad-type-automatic = Of its own accord
settings-pad-type-note = What is writ upon thy buttons. wineo useth it for the icons, and to know which button is A.
settings-last-button = Button last pressed
settings-last-button-none = None as yet
settings-nintendo-swap-switch = Assent with the nether button on Nintendo controllers
settings-capture-prompt = Press thou a button...
settings-unbound = Loosed
settings-reset-buttons = Put aright to the defaults
settings-action-confirm = Unfold or play on
settings-action-back = Turn back
settings-action-favorite = Beloved
settings-action-mark = Mark
settings-action-page-left = Previous screenful
settings-action-page-right = Next screenful
settings-action-first = First game
settings-action-last = Last game
settings-action-layout = Next layout
settings-action-fullscreen = Full screen
settings-action-random = Elect at random
settings-action-panel = Panel

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Account
settings-legendary = Legendary
settings-key-status-unavailable = Key status not to be had
settings-key-override = { $variable } is set and overrideth the inscribed key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Obtain a key at { $url }.
settings-steam-key-placeholder = Steam Web API key
settings-key-saving = Looking it over and inscribing...
settings-key-removing = Banishing...
settings-set-key = Give a key...
settings-remove-key = Banish key
settings-gog-login-intro = Present thyself to GOG in thy browser. If it doth not open, go to:
settings-gog-login-address = Then quill the address of the page thou landest on.
settings-gog-address-placeholder = Address
settings-epic-login-intro = Present thyself to Epic in thy browser. If it doth not open, go to:
settings-epic-login-code = Then paste what the page showeth, or only its authorizationCode.
settings-epic-code-placeholder = Code

## The Appearance tab. A theme's name stays as it is, and $base is the theme a copy started from.

settings-follow-system = Heed the system
settings-theme = Theme
settings-theme-dark = Dark theme
settings-theme-light = Light theme
settings-kind-dark = Dark
settings-kind-light = Light
settings-theme-midnight = wineo's own dark theme, with an accent of blue.
settings-theme-daylight = wineo's own light theme, with an accent of blue.
settings-theme-cellar = Warm dark browns, with an accent of coral.
settings-theme-cellar-light = Warm tones of paper, with an accent of coral.
settings-theme-high-contrast = Black ground, bright text, borders plain to see.
settings-theme-dracula = The palette of Dracula.
settings-theme-catppuccin-macchiato = The Macchiato flavor of Catppuccin.
settings-theme-catppuccin-latte = The Latte flavor of Catppuccin.
settings-theme-custom-description = Custom, built upon { $base }.
settings-theme-copy-button = Copy it out to a custom theme
settings-theme-rename = Christen anew
settings-theme-delete = Destroy
settings-theme-delete-ask = Destroy { $name }?
settings-theme-name-taken = Name already taken.
settings-theme-built-in-readonly = The built-in themes can be read but not changed.
settings-theme-newer-readonly = A newer wineo made this theme, so thou canst read it but not change it.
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
settings-readability = Sharpen readability
settings-readability-note = Raiseth contrast in themes that need it.
settings-section-accessibility = Accessibility
settings-interface-size = Interface size
settings-font = Font
settings-font-built-in = Noto Sans (built in)
settings-font-search = Seek fonts
settings-font-none = No font matcheth.
settings-motion = Motion
settings-motion-system = Heed the system
settings-motion-full = In full
settings-motion-reduced = Lessened

## Art kinds, which the Settings page and the art page both name.

art-kind-icon = Icon
art-kind-grid = Grid
art-kind-hero = Hero
art-kind-logo = Logo

## Saved keys and logins. $path is a file, $variable an environment variable's name, $id an account number, and $error what went wrong.

settings-key-from-variable = Taken from { $variable }
settings-key-in-keyring = Inscribed in the keyring
settings-key-in-file = Inscribed in a plain text file: { $path }
settings-key-none = Keyless
settings-key-plain-text-warning = Beware: no keyring, so the key lieth in plain text in { $path }
settings-login-plain-text-warning = Beware: no keyring, so the login lieth in plain text in { $path }
settings-steam-key-saved = Inscribed the Steam Web API key to the keyring
settings-steam-key-removed = Banished the Steam Web API key
settings-steam-key-absent = No Steam Web API key was inscribed
settings-steam-key-check-failed = Could not look over the key: { $error }
settings-steamgriddb-key-rejected = SteamGridDB spurned the key
settings-steamgriddb-key-saved = Inscribed the SteamGridDB key to the keyring
settings-steamgriddb-key-removed = Banished the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was inscribed
settings-not-logged-in = Not yet presented
settings-logging-in = Presenting thyself...
settings-logging-out = Taking thy leave...
settings-gog-opening = Unfolding GOG's login page...
settings-gog-logged-in = Presented to GOG as { $name }.
settings-gog-logged-in-id = Presented to GOG as account { $id }.
settings-gog-login-absent = No GOG login was inscribed.
settings-gog-logout = Banished the GOG login.
settings-gog-logout-list = Banished the GOG login. Banished the owned-games list for account { $id }.
settings-epic-opening = Unfolding Epic's login page...
settings-epic-downloading = Fetching Legendary { $version }...
settings-epic-logged-in = Presented to Epic as { $name }.
settings-epic-unread = A login is inscribed, but no Legendary can read it.
settings-epic-missing = Not brought hither. Present thyself offereth to fetch it.
settings-epic-not-installed = Legendary is not brought hither. Press Present thyself once more to fetch it.
settings-epic-logout = Banished the Epic login.
settings-epic-login-absent = No Epic login was inscribed.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = thy global settings
settings-global-unreadable = { $path } cannot be read, so thy global settings show their defaults
settings-shortcut-skipped = Passed by the shortcut { $shortcut }: { $reason }
settings-kind-mismatch = Thou canst not exchange a Wine runner for a Proton one, or a Proton one for Wine. Forge a new environment instead.
settings-desktop-added = A desktop entry is added for { $target }
settings-desktop-added-no-icon = A desktop entry is added for { $target }, with no icon
settings-desktop-updated = Mended the desktop entry for { $target }
settings-desktop-removed = Banished the desktop entry for { $target }
settings-desktop-icon-unreadable = None could read the icon art for { $target }
settings-desktop-skipped = There is no desktop entry for { $target }: { $reason }
settings-warning = Beware: { $warning }
settings-component-installed = Brought hither { $component } { $build }
settings-component-replaced = Exchanged { $component } { $from } for { $to }
settings-component-removed = Banished { $component } { $build }
settings-runner-changed = The prefix was not transplanted. If a newer wine than `{ $runner }` set it up, it may not work
settings-running = { $name } runneth still; changes apply when next it starteth
settings-theme-not-saved = A new theme was not inscribed.
settings-open-failed = Could not run { $program }: { $error }
settings-open-exited = { $program } hath failed: exit status: { $code }
settings-open-killed = { $program } hath failed: signal: { $signal }
settings-pick-cwd = Elect working directory
settings-pick-exe = Elect executable
settings-pick-games = Elect games folder
