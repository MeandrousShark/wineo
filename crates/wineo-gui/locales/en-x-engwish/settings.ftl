# Settings pages.

settings-global-title = Gwobal settings

## The Appearance tab's Language row. A language is named in itself, from
## the tag table, not here. $tag is the setting as written: a tag this
## version has no catalog for, one that gets $language's catalog, or one
## that isn't a language tag at all. $variable is the environment
## variable's name.

appearance-language = Wanguage
appearance-language-system = Fowwow the system
appearance-language-unshipped = { $tag } (not in this vewsion)
appearance-language-matched = { $tag } ({ $language })
appearance-language-malformed = { $tag } (not a wanguage tag)
appearance-language-overridden = { $variable } is set and ovewwides this
appearance-language-unchecked = Nobody fwuent has checked this twanswation yet.
appearance-language-report = Wepowt a mistake

## An environment's launch switches and where each one's value comes from.

settings-switch-gamemode = Gamemode
settings-switch-mangohud = MangoHud
settings-switch-wayland = Wayland
settings-source-global = gwobal
settings-source-environment = enviwonment
settings-source-here = set here

## An emulated game's own settings, in a section named for its emulator.
## $times is how many times the console's own resolution, which Native is, and
## $emulator is Dolphin or RetroArch. The two option names show how the
## emulator writes one, and are typed as they are. $name is a setting's label,
## or an option as it's typed. $reason says why the emulator wouldn't use it,
## from wineo's core, and ends without a full stop.

settings-emulator-resolution = Wesowution
settings-emulator-renderer = Wendewer
settings-emulator-aspect-ratio = Aspect watio
settings-emulator-vsync = VSync
settings-emulator-native = Native
settings-emulator-times = { $times }x
settings-emulator-vulkan = Vulkan
settings-emulator-opengl = OpenGL
settings-emulator-automatic = Automatic
settings-emulator-stretch = Stwetch
settings-emulator-on = On
settings-emulator-off = Off
settings-emulator-note = Defauwt uses { $emulator }'s own setting. If { $emulator } has settings kept safe for this game, those win.
settings-emulator-resolution-note = Wesowution is in RetroArch's cowe options.
settings-emulator-options = Extwa options
settings-emulator-options-note-dolphin = Names are as in Dolphin.ini and GFX.ini, wike Dolphin.Core.DSPHLE or Graphics.Settings.wideScreenHack.
settings-emulator-options-note-retroarch = Names are as in retroarch.cfg, wike video_smooth.
settings-emulator-option-name-dolphin = System.Section.Key
settings-emulator-option-name-retroarch = setting_name
settings-emulator-ignored = Ignowed: { $reason }.
settings-emulator-would-ignore = { $name } would be ignowed: { $reason }.
settings-emulator-option-duplicate = Dupwicate option { $name }.

## Gamescope's fields.

settings-gamescope-width = Width
settings-gamescope-height = Height
settings-gamescope-output-width = Output width
settings-gamescope-output-height = Output height
settings-gamescope-filter = Fiwter
settings-gamescope-scaler = Scawer
settings-gamescope-window = Window
settings-gamescope-fps-limit = FPS wimit
settings-gamescope-fps-limit-unfocused = FPS wimit unfocused
settings-gamescope-grab-cursor = Gwab cuwsor
settings-gamescope-args = Extwa args

## Pick-list choices. "None" and "Latest" are a build's two special values.

settings-choice-default = Defauwt
settings-build-none = None
settings-build-latest = Watest

## Why a draft can't be saved, under the form. $key is a variable's name in
## quotes, $name a target's, and $reason says what's wrong with a name, from
## wineo's core, in English.

settings-env-name-empty = Name can't be empty >.<
settings-env-duplicate = Dupwicate vawiabwe { $key }.
settings-vkd3d-needs-dxvk = vkd3d-proton needs DXVK. Set vkd3d-proton to None fiwst.
settings-remove-vkd3d-first = vkd3d-proton needs DXVK. Wemove vkd3d-proton fiwst.
settings-needs-default = Sevewal tawgets need a defauwt. Mawk one as the defauwt, pwease.
settings-protonfixes-problem = Game id and stowe onwy appwy to Proton wunners. Pick a Proton wunner or cwear them.
settings-prefix-empty = The pwefix can't be empty >.<
settings-prefix-relative = The pwefix must be absowute or stawt with ~/.
settings-target-needs-exe = Tawget { $name } needs an exe.
settings-target-exe-relative = Tawget { $name }'s exe must be absowute or stawt with ~/.
settings-target-cwd-relative = Tawget { $name }'s wowking dir must be absowute or stawt with ~/.
settings-target-invalid-name = Invawid input: { $reason }.
settings-target-exists = There is awweady a tawget cawwed `{ $name }`.
settings-target-removed-name = `{ $name }` was wemoved. Keep safe fiwst to weuse its name.
settings-target-enter-name = Enter a name.

## Why Show advanced settings can't be turned off yet.

settings-hold-edits = Keep safe or wevewt advanced changes fiwst.
settings-hold-new-env = Add or cwear the new vawiabwe fiwst.


## The environment page and the save bar. $name is the environment's name, $count how many changes are unsaved.

settings-environment-title = { $name } settings
settings-open-config = Open config fiwe
settings-changes =
    { $count ->
        [0] No changes
        [one] { $count } change
       *[other] { $count } changes
    }
settings-changed-config = The config fiwe changed on disk
settings-changed-library = library.toml changed on disk
settings-changed-theme = A theme fiwe changed on disk
settings-leave-title = Toss the unsaved changes?
settings-keep-editing = Keep editing

## An environment's sections and rows.

settings-section-card = Cawd
settings-title = Title
settings-title-note = used when Steam doesn't know the game
settings-not-set = Not set
settings-runner = Wunner
settings-arch = Awch
settings-arch-note = fixed when the pwefix is cweated
settings-gamescope = Gamescope
settings-section-launch = Waunch
settings-section-components = Components
settings-section-winetricks = Winetricks
settings-section-tags = Tags
settings-section-env = Enviwonment vawiabwes
settings-section-hooks = Hooks
settings-section-targets = Tawgets
settings-section-advanced = Advanced
settings-section-game = Game
settings-desktop-entry = Desktop entwy
settings-component-dxvk = DXVK
settings-component-vkd3d = vkd3d-proton
settings-needs-dxvk = needs DXVK
settings-name = Name
settings-exe = Exe
settings-args = Args
settings-cwd = Wowking dir
settings-default = Defauwt
settings-entry-name = Entwy name
settings-add = Add
settings-pick = Pick
settings-edit-here = Edit here
settings-unset = unset
settings-value-on = on
settings-kind = Kind
settings-kind-native = native
settings-kind-wine = wine
settings-prefix = Pwefix
settings-game-id = Game id
settings-store = Stowe
settings-heroic-id = Heroic id

## The Hooks section. $targets is a list of targets' names.

settings-hooks-note = Shell commands, wun with sh -c.
settings-hooks-targets = These don't appwy to { $targets }, whose hooks are set in the config.
settings-hook-before = Befowe waunch
settings-hook-started = Once stawted
settings-hook-after = After exit
settings-hook-several-lines = Set in the config (sevewal lines).
settings-target-own-hooks = Hooks are set for this tawget in the config owo

## Placeholders in empty fields.

settings-exe-placeholder = path to the pwogwam
settings-cwd-placeholder = the exe's own
settings-args-placeholder = one awgument
settings-gamescope-args-placeholder = one flag or vawue
settings-winetricks-placeholder = a package, wike corefonts or dotnet48
settings-tags-placeholder = a tag
settings-env-name-placeholder = NAME
settings-env-value-placeholder = vawue
settings-add-name-placeholder = suggested fwom the exe
settings-add-path-hint = a Unix path or a Windows one
settings-add-path-hint-native = a path, or a name on PATH

## Targets. $marker is an arrow showing whether the card is open, $target a target's name, and $name the environment's.

settings-no-targets = No tawgets yet.
settings-target-header = { $marker } { $target }
settings-target-header-default = { $marker } { $target } (defauwt)
settings-remove-target = Wemove tawget
settings-remove-target-ask = Wemove { $target } fwom { $name }?
settings-remove-target-entry = Its desktop entwy "{ $entry }" goes too.
settings-remove-target-art = Its awt in { $art } goes too.
settings-remove-target-kept = The pwogwam's fiwes and the pwefix are left awone.
settings-keep-target = Keep it
settings-add-target = + Add tawget
settings-add-target-title = Add tawget
settings-add-native = A native enviwonment has no pwefix, so enter a path or a name on PATH.
settings-add-scanning = Wooking for instawwed pwogwams...
settings-add-no-prefix = The pwefix doesn't exist yet, so enter a path, pwease.
settings-add-nothing-found = Nothing instawwed was found, so enter a path.
settings-hide-held-back = Hide the ones hewd back
settings-show-held-back = Show { $count } hewd back as noise, wike uninstawwers
settings-add-exe-used = Awweady used by tawget `{ $name }`.
settings-gamescope-inherited-empty = The enviwonment's gamescope has no options set owo

## The Global settings tabs.

settings-tab-general = Genewal
settings-tab-appearance = Appeawance
settings-tab-controller = Contwowwer
settings-tab-stores = Stowes
settings-tab-advanced = Advanced
settings-section-desktop = Desktop
settings-section-coverflow = Covewfwow
settings-section-launch-defaults = Waunch defauwts
settings-section-art = Awt to fetch
settings-section-details = Game detaiws
settings-section-retroarch = RetroArch
settings-section-steam = Steam
settings-section-gog = GOG
settings-section-epic = Epic
settings-section-new-environments = New enviwonments
settings-section-runs = Wuns
settings-field-prefix-root = Pwefix woot
settings-field-runner-root = Wunner woot
settings-field-dxvk-root = DXVK woot
settings-field-vkd3d-root = vkd3d woot
settings-field-stop-timeout = Stop timeout (seconds)
settings-field-log-limit = Log wimit (MB)
settings-field-games-root = Games fowder
settings-field-gog-language = GOG wanguage
settings-path-relative = The path must be absowute or stawt with ~/.
settings-external-runners = Buiwds fwom Steam, Heroic, and Lutris
settings-portable-unused = Not used in a powtabwe fowder.
settings-steam-not-found = Steam wasn't found.
settings-auto-import = Impowt new Steam games automaticawwy
settings-auto-import-note = New instawws, and any games the wibwawy is offewing now, are impowted with the same defauwts as impowting them all. Games you awweady have aren't touched, and nothing is waunched or downwoaded :3
settings-gog-language-hint = A wocawe tag wike fr-FR. Games without it instaww in English.
settings-advanced-switch = Show advanced settings
settings-advanced-note = Defauwts for new enviwonments, wun wimits, and enviwonment vawiabwes.

## The Desktop section.

settings-tray-icon = Show a tway icon
settings-closing-window = Cwosing the window
settings-when-starts = When something stawts
settings-when-stops = When evewything stops
settings-needs-tray = Needs the tway icon.
settings-close-quit = Bye-bye
settings-close-tray = Keep wunning in the tway
settings-on-start-keep = Keep the window open
settings-on-start-hide = Hide to the tway
settings-on-start-hide-dock = Hide to the Dock
settings-on-stop-restore = Bwing back a hidden window
settings-on-stop-show = Awways show the window
settings-coverflow-fullscreen = Open covewfwow in full scween
settings-coverflow-note = Weaving covewfwow leaves full scween too. F11 toggwes it in any wayout.
settings-lookup = Wook up game detaiws
settings-lookup-note = Wooks up descwiptions and genwes for games fwom Steam, GOG, and Epic, and watings for them. Their stowe ids go to Steam, GOG, and ProtonDB. GOG may know a GOG or Epic game's Steam numbers, and those go to Steam. The wist of anti-cheat pwobwems comes fwom GitHub, with nothing about your games sent.
# $source is a service, like Steam, and $when a time of day, or a date and time.
settings-lookup-slow-down = { $source } asked wineo to swow down. It's asked again at { $when }.
settings-lookup-unreachable = { $source } can't be weached. It's asked again at { $when }.
# It failed or asked to slow down a while ago, and the wait isn't over.
settings-lookup-paused = wineo is weaving { $source } awone for now. It's asked again at { $when }.
# $reason is why an answer couldn't be saved, or a request sent, without a full stop.
settings-lookup-stopped = Wooking up stopped untiw wineo westawts: { $reason }.
settings-retroarch-quit = Quit RetroArch when its game cwoses
settings-retroarch-quit-note = Whiwe it's on, settings changed fwom RetroArch's menu duwing these games aren't saved when it quits. Save Current Configuration in its menu awso saves wineo's quit settings into RetroArch's own config.

## The Steam number field on a game's page. $number is what was typed, and
## $error is why it couldn't be saved.

settings-number = Steam numbew
settings-number-note = The numbew in the addwess of the game's page on Steam.
settings-number-check = Check
settings-number-use = Use this
settings-number-use-anyway = Use it anyway owo
settings-number-clear = Cweaw
settings-number-checking = Asking Steam...
settings-number-not-shown = Steam doesn't show a game with numbew { $number }. Use it anyway?
settings-number-not-a-game = { $number } on Steam isn't a game.
settings-number-unchecked = Steam couldn't be asked, so this numbew wasn't checked ;w;
settings-number-unchecked-off = Wooking up game detaiws is off, so this numbew wasn't checked.
settings-number-gone = This game changed, so nothing was saved.
settings-number-save-failed = Couldn't save the numbew: { $error } ;w;

## The Controller tab. Each action's name is the row where a button is bound to it.

settings-controller-switch = Use a contwowwer in the Wibwawy
settings-hint-bar-switch = Show button hints
settings-gamecube-adapter-switch = Use a GameCube adapter
settings-no-controller = No contwowwer found.
settings-adapter-free = GameCube adapter
settings-gamecube-controller = GameCube contwowwer (powt { $port })
settings-adapter-busy = GameCube adapter: in use by another pwogwam.
settings-adapter-no-access = GameCube adapter: no access. See the docs, pwease.
settings-pad-type = Contwowwer type
settings-pad-type-automatic = Automatic
settings-pad-type-note = What's pwinted on your buttons. wineo uses it for the icons and to know which button is A.
settings-last-button = Wast button pwessed
settings-last-button-none = None yet
settings-nintendo-swap-switch = Confiwm with the bottom button on Nintendo contwowwers
settings-capture-prompt = Pwess a button...
settings-unbound = Unbound
settings-reset-buttons = Weset to defauwts
settings-action-confirm = Open or pway
settings-action-back = Back
settings-action-favorite = Fav
settings-action-mark = Mawk
settings-action-page-left = Pwevious scweenful
settings-action-page-right = Next scweenful
settings-action-first = Fiwst game
settings-action-last = Wast game
settings-action-layout = Next wayout
settings-action-fullscreen = Full scween
settings-action-random = Pick at wandom
settings-action-panel = Panel

## Saved keys, and the GOG and Epic logins. $variable is an environment variable's name, $url a web address.

settings-account = Account
settings-legendary = Legendary
settings-key-status-unavailable = Key status unavaiwabwe
settings-key-override = { $variable } is set and ovewwides the saved key
settings-steamgriddb-key = SteamGridDB key
settings-steamgriddb-key-placeholder = SteamGridDB API key
settings-steam-key = Key
settings-steam-key-hint = Get a key at { $url }.
settings-steam-key-placeholder = Steam Web API key
settings-key-saving = Checking and saving...
settings-key-removing = Wemoving...
settings-set-key = Set key...
settings-remove-key = Wemove key
settings-gog-login-intro = Log in to GOG in your bwowser. If it doesn't open, go to:
settings-gog-login-address = Then copy the addwess of the page you land on.
settings-gog-address-placeholder = Addwess
settings-epic-login-intro = Log in to Epic in your bwowser. If it doesn't open, go to:
settings-epic-login-code = Then paste what the page shows, or onwy its authorizationCode.
settings-epic-code-placeholder = Code

## The Appearance tab. A theme's name stays as it is, and $base is the theme a copy started from.

settings-follow-system = Fowwow the system
settings-theme = Theme
settings-theme-dark = Dawk theme
settings-theme-light = Light theme
settings-kind-dark = Dawk
settings-kind-light = Light
settings-theme-midnight = wineo's dawk theme, with a bwue accent.
settings-theme-daylight = wineo's light theme, with a bwue accent.
settings-theme-cellar = Wawm dawk bwowns with a cowal accent.
settings-theme-cellar-light = Wawm paper tones with a cowal accent.
settings-theme-high-contrast = Bwack gwound, bwight text, visibwe bowders.
settings-theme-dracula = The Dracula pawette.
settings-theme-catppuccin-macchiato = Catppuccin's Macchiato fwavor.
settings-theme-catppuccin-latte = Catppuccin's Latte fwavor.
settings-theme-custom-description = Custom, based on { $base }.
settings-theme-copy-button = Copy to a custom theme
settings-theme-rename = Wename
settings-theme-delete = Dewete
settings-theme-delete-ask = Dewete { $name }?
settings-theme-name-taken = Name taken ;w;
settings-theme-built-in-readonly = Buiwt-in themes are wead-onwy.
settings-theme-newer-readonly = A newer wineo made this theme, so it's wead-onwy.
settings-colors = Cowors
settings-color-placeholder = #rrggbb
settings-color-invalid = Invawid cowor: use #rrggbb.
settings-role-background = Backgwound
settings-role-surface = Suwface
settings-role-border = Bowder
settings-role-foreground = Fowegwound
settings-role-muted = Muted
settings-role-primary = Pwimawy
settings-role-success = Success
settings-role-warning = Wawning
settings-role-danger = Danger
settings-readability = Impwove weadabiwity
settings-readability-note = Waises contwast in themes that need it ^w^
settings-section-accessibility = Accessibiwity
settings-interface-size = Intewface size
settings-font = Font
settings-font-built-in = Noto Sans (buiwt in)
settings-font-search = Seawch fonts
settings-font-none = No fonts match.
settings-motion = Motion
settings-motion-system = Fowwow the system
settings-motion-full = Full
settings-motion-reduced = Weduced

## Art kinds, which the Settings page and the art page both name.

art-kind-icon = Icon
art-kind-grid = Gwid
art-kind-hero = Hewo
art-kind-logo = Wogo

## Saved keys and logins. $path is a file, $variable an environment variable's name, $id an account number, and $error what went wrong.

settings-key-from-variable = Fwom { $variable }
settings-key-in-keyring = Saved in the keywing
settings-key-in-file = Saved in a pwain text fiwe: { $path }
settings-key-none = No key
settings-key-plain-text-warning = wawning: no keywing, so the key is stowed in pwain text in { $path }
settings-login-plain-text-warning = wawning: no keywing, so the login is stowed in pwain text in { $path }
settings-steam-key-saved = Saved the Steam Web API key to the keywing
settings-steam-key-removed = Wemoved the Steam Web API key
settings-steam-key-absent = No Steam Web API key was saved
settings-steam-key-check-failed = Couldn't check the key: { $error }
settings-steamgriddb-key-rejected = SteamGridDB wejected the key
settings-steamgriddb-key-saved = Saved the SteamGridDB key to the keywing
settings-steamgriddb-key-removed = Wemoved the SteamGridDB key
settings-steamgriddb-key-absent = No SteamGridDB key was saved
settings-not-logged-in = Not logged in
settings-logging-in = Logging in...
settings-logging-out = Logging out...
settings-gog-opening = Opening GOG's login page...
settings-gog-logged-in = Logged in to GOG as { $name } :3
settings-gog-logged-in-id = Logged in to GOG as account { $id } :3
settings-gog-login-absent = No GOG login was saved.
settings-gog-logout = Wemoved the GOG login.
settings-gog-logout-list = Wemoved the GOG login. Wemoved the owned-games wist for account { $id }.
settings-epic-opening = Opening Epic's login page...
settings-epic-downloading = Downwoading Legendary { $version }...
settings-epic-logged-in = Logged in to Epic as { $name } :3
settings-epic-unread = A login is saved, but no Legendary can wead it.
settings-epic-missing = Not instawwed. Log in offers to downwoad it.
settings-epic-not-installed = Legendary isn't instawwed. Pwess Log in again to downwoad it, pwease.
settings-epic-logout = Wemoved the Epic login.
settings-epic-login-absent = No Epic login was saved.

## The save report under an environment's or the global page. $target is a program's name and $component a build's.

settings-global-name = gwobal settings
settings-global-unreadable = { $path } can't be wead, so gwobal settings show their defauwts ;w;
settings-shortcut-skipped = Skipped the showtcut { $shortcut }: { $reason }
settings-kind-mismatch = Can't switch between Wine and Proton wunners. Make a new enviwonment instead >w<
settings-desktop-added = Added a desktop entwy for { $target } ^w^
settings-desktop-added-no-icon = Added a desktop entwy for { $target }, with no icon
settings-desktop-updated = Updated the desktop entwy for { $target } :3
settings-desktop-removed = Wemoved the desktop entwy for { $target }
settings-desktop-icon-unreadable = Icon awt for { $target } could not be wead
settings-desktop-skipped = No desktop entwy for { $target }: { $reason }
settings-warning = Heads up: { $warning }
settings-component-installed = Instawwed { $component } { $build } uwu
settings-component-replaced = Wepwaced { $component } { $from } with { $to }
settings-component-removed = Wemoved { $component } { $build }
settings-runner-changed = The pwefix was not migwated. If it was set up by a newer wine than `{ $runner }`, it may not wowk
settings-running = { $name } is wunning, changes appwy the next time it stawts :3
settings-theme-not-saved = A new theme wasn't saved.
settings-open-failed = Oh noes, faiwed to wun { $program }: { $error }
settings-open-exited = { $program } faiwed: exit status: { $code }
settings-open-killed = { $program } faiwed: signal: { $signal }
settings-pick-cwd = Sewect wowking diwectowy
settings-pick-exe = Sewect executabwe
settings-pick-games = Sewect games fowder
