# Errors any part of core can end with. $path, $dir, $root, and $log are whole
# paths, and $name, $environment, $runner, and $target are names, all shown as
# they are. Words in backticks are typed or read back exactly, like a name, a
# config key, or a command.

# A warning among lines that aren't.
core-error-warning = warning: { $warning }
# Two messages said one after the other.
core-error-and-then = { $before }. { $after }

## Folders and files.

core-error-no-home = HOME is not set to an absolute path
core-error-portable-empty = the portable folder path is empty
core-error-portable-prefix-outside = portable prefixes must be directly in { $path }
core-error-portable-prefix-root = a portable prefix_root must be { $path }
core-error-portable-desktop = desktop entries aren't supported for portable environments
core-error-desktop-entry-conflict = unrelated desktop shortcut at { $path } was not overwritten
core-error-path-not-utf8 = { $path } is not valid UTF-8, which config files require

## Config files.

core-error-name-invalid = invalid name `{ $name }`: use letters, digits, `-`, and `_`
# What's wrong comes after it, in the parser's own words.
core-error-config-syntax = invalid config { $path }
# $detail is the parser's own words, on several lines.
core-error-config-unknown-key =
    invalid config { $path }: { $detail }
    A newer version of wineo may have written it; update wineo or remove the key.
core-error-config-version =
    unsupported schema_version { $version } in { $path }
    A newer version of wineo wrote it; update wineo to use this file.
# $problem is a sentence of wineo's, or an error.
core-error-config-invalid = invalid config { $path }: { $problem }
core-error-state-syntax = invalid state file { $path }
core-error-env-assignment = expected KEY=VALUE, got `{ $text }`

## Changing a setting. $key is its name in the file, and $reason what's wrong.

core-error-setting-unknown = `{ $key }` is not a known setting
core-error-setting-invalid = invalid value for `{ $key }`: { $reason }
core-error-setting-read-only = `{ $key }` can't be changed: { $reason }

## Themes, presets, and notes. The first three are shown under the field the
## name was typed in.

core-error-theme-name-taken = Name taken.
core-error-preset-name-taken = The name { $name } is taken.
core-error-preset-unknown = There is no preset named { $name }.
core-error-theme-unknown = There is no custom theme `{ $id }`.
core-error-theme-id-invalid = invalid theme id `{ $id }`
# $most and $length have their digits grouped already.
core-error-notes-too-long = Notes can be at most { $most } characters long, and these are { $length }.
# $number is what was typed.
core-error-app-id-invalid = invalid Steam number `{ $number }`: use only digits, with no 0 in front, up to 4294967295
# $kind is what the game is.
core-error-app-id-refused =
    { $kind ->
        [steam] A Steam game has its own Steam number, so it can't be given one.
        [native] A native game can't be given a Steam number. Only Windows games can.
       *[emulated] An emulated game can't be given a Steam number. Only Windows games can.
    }
core-error-library-newer = library.toml was written by a newer wineo; update wineo to use it.
# Checkup is a page of the desktop app.
core-error-library-unreadable = Can't save to library.toml: it can't be read. Fix it, or repair it in Checkup.

## Something else is using it. $doing is one of the core-operation messages.

core-error-busy-environment = environment `{ $name }` is busy: { $doing }
core-error-busy-prefix = prefix { $path } is busy: { $doing }
core-error-busy-config = config { $path } is busy: { $doing }
# $id is Steam's number for the game.
core-error-busy-steam-app = Steam app { $id } is busy: { $doing }
core-error-busy-emulated = emulated game imports is busy: { $doing }
# In these two, $doing is running a hook, which isn't a clause of its own.
core-error-busy-environment-hook = { $name } is busy { $doing }
core-error-busy-prefix-hook = prefix { $path } is busy { $doing }

core-error-already-running = { $name } is already running
core-error-already-running-steam = { $name } is already running (started from Steam).
core-error-running-first = { $name } is running, stop it first
core-error-running-winetricks = { $name } is running, stop it before running winetricks
core-error-running-removing = { $name } is running, stop it before removing it
core-error-running-target = { $name } is already running target `{ $running }`, stop it before starting `{ $requested }`
core-error-run-lost = { $name }'s last run was lost, so wine may still be running in its prefix. Clean it up with `wineo stop { $name }` first
core-error-installer-unresolved = { $name }'s last installer did not finish cleanly, so wine may still be running in its prefix. Clean it up with `wineo stop { $name }` first
core-error-prefix-changed = { $name }'s prefix changed while this was being prepared, so nothing ran. Try again
core-error-still-running =
    { $count ->
        [one] still running after { $seconds } second
       *[other] still running after { $seconds } seconds
    }

## Stopped before it was done.

# $what was asked for and canceled.
core-error-canceled =
    { $what ->
        [artwork] artwork canceled
        [download] download canceled
        [exec] exec canceled
        [hook] hook canceled
        [launch] launch canceled
        [legendary] legendary canceled
        [legendary-download] Legendary download canceled
        [playtime-import] playtime import canceled
        [prefix-creation] prefix creation canceled
        [removing] removing environment canceled
        [source-prefix] waiting for source prefix canceled
        [steamgriddb-game] SteamGridDB game canceled
        [stop] stop canceled
        [update] the update canceled
        [update-check] update check canceled
       *[winetricks] winetricks canceled
    }
# $code is the program's exit code.
core-error-before-hook-failed = Launch canceled: the before hook exited with code { $code }.

## Environments.

core-error-environment-unknown = environment `{ $name }` does not exist
core-error-environment-exists = environment `{ $name }` already exists
# $names is a list of environments.
core-error-environments-unreadable = could not inspect environments: { $names }
core-error-native-no-prefix = { $name } is a native environment, so it has no prefix
# $launcher is a program's own name, like Steam.
core-error-proxied-no-prefix = { $launcher } manages { $name }'s prefix.
core-error-template-unknown = there is no template `{ $name }`, the templates are: { $available }
core-error-template-none = there is no template `{ $name }`, and none are installed in { $dir }
core-error-target-unknown = environment `{ $environment }` has no target `{ $target }`
core-error-target-none = environment `{ $environment }` has no targets, add one with `wineo set { $environment } targets.<target>.exe=<path>`
core-error-target-ambiguous = environment `{ $environment }` has several targets and none is the default, pick one with --target: { $targets }

## Prefixes. An environment's prefix is the folder Wine keeps its Windows in.

core-error-prefix-nested = { $inner }'s prefix is inside { $outer }'s prefix. Move one of them first.
core-error-prefix-taken = { $path } is already { $owner }'s prefix. Pick another directory.
core-error-prefix-relative = invalid prefix `{ $path }`: use an absolute path or one starting with ~/
core-error-prefix-not = { $path } is not empty and is not a wine prefix
core-error-prefix-missing = prefix { $path } is missing or is not a wine prefix
core-error-prefix-parent-missing = prefix { $prefix } is missing, and so is { $parent }
core-error-prefix-empty = prefix { $path } is empty
core-error-prefix-parent-empty = prefix { $prefix } is missing, and { $parent } is empty
# $actual and $requested are win32 or win64.
core-error-prefix-arch = prefix { $path } is { $actual }, not { $requested }
# "either" is a Wine or a Proton prefix. "wine-one" and "proton-one" are for
# when the other kind of the two was found, so "prefix" isn't said twice.
core-error-prefix-layout =
    { $path } holds { $found ->
        [wine] a Wine prefix
        [proton] a Proton prefix
       *[bottle] a CrossOver bottle
    }, but runner { $runner } needs { $needed ->
        [wine] a Wine prefix
        [proton] a Proton prefix
        [bottle] a CrossOver bottle
        [wine-one] a Wine one
        [proton-one] a Proton one
       *[either] a Wine or Proton prefix
    }
core-error-prefix-proton-win32 = Proton prefixes are always win64, so --arch win32 can't be used with `{ $name }`
core-error-prefix-creation = wine failed to create the prefix, full output in { $log }
# $reason is Wine's own words.
core-error-prefix-creation-reason = wine failed to create the prefix: { $reason }, full output in { $log }
core-error-menu-builder = wine failed to write the menu builder override, full output in { $log }
core-error-dll-override = wine failed to set the `{ $dll }` DLL override

## Runners and builds. A runner is a version of Wine, Proton, or CrossOver, and
## a build is one of those or of $component, dxvk or vkd3d.

core-error-runner-name-invalid = invalid runner name `{ $name }`: use letters, digits, `-`, `_`, and `.`
core-error-runner-unknown = runner `{ $name }` is not installed, installed runners are: { $installed }
core-error-runner-none = runner `{ $name }` is not installed, and nothing is installed in { $root }
core-error-crossover-unknown = runner `{ $name }` is not installed, installed runners are: { $installed }. CrossOver runs on macOS only.
core-error-crossover-none = runner `{ $name }` is not installed, and nothing is installed in { $root }. CrossOver runs on macOS only.
core-error-runner-not = `{ $name }` is not a wine build: { $reason }
# $reason is one of the three below it.
core-error-alias = cannot resolve runner alias `{ $name }`: { $reason }
core-error-alias-exists = { $path } already exists; rename it before using this alias
core-error-alias-platform = only Linux x86_64 builds are supported
# $family is typed as it is.
core-error-alias-not-installed = no compatible stable release is installed; use `wineo runners download { $family }` or select an installed version
core-error-build-name-invalid = invalid { $component } name `{ $name }`: use letters, digits, `-`, `_`, and `.`
core-error-build-unknown =
    { $component } build `{ $name }` is not installed, installed builds are: { $installed }
    Get one with: wineo { $component } download
core-error-build-none =
    { $component } build `{ $name }` is not installed, and nothing is installed in { $root }
    Get one with: wineo { $component } download
core-error-build-latest-none =
    no { $component } builds are installed, so `latest` has nothing to pick. Extract one into { $root }
    Get one with: wineo { $component } download
core-error-build-not = `{ $name }` is not a { $component } build: { $reason }
core-error-build-unmanaged = { $name } is not a managed build and cannot be removed
# $launcher is a program's own name, like Lutris.
core-error-build-external = { $name } belongs to { $launcher }.
core-error-component-on-proton = `{ $component }` only means something to wine, and `{ $environment }` runs on { $runner }, which bundles its own
core-error-vkd3d-needs-dxvk = vkd3d-proton uses DXVK's DXGI rather than shipping its own, so `vkd3d` needs `dxvk` set as well. Set one with `wineo set { $name } dxvk=latest`

# Each error goes on a line of its own after the sentence, so $errors has to
# stay at the very end.
core-error-configs-unreadable =
    { $count ->
        [one] { $name } is kept, since a config can't be read{ $errors }
       *[other] { $name } is kept, since { $total } configs can't be read{ $errors }
    }

## What the platform or the system lacks.

core-error-not-on-macos = Not available on macOS.
core-error-only-crossover = Only CrossOver runs Windows programs on macOS.
core-error-program-not-found = `{ $program }` was not found on PATH
core-error-gamemode-missing =
    gamemode is on for `{ $name }`, but it was not found or is not installed.
    Install gamemode, or turn it off with `wineo set { $name } gamemode=false`
core-error-gamescope-missing =
    gamescope is on for `{ $name }`, but it was not found or is not installed.
    Install gamescope, or turn it off with `wineo set { $name } gamescope=false`
core-error-mangohud-missing =
    mangohud is on for `{ $name }`, but it was not found or is not installed.
    Install MangoHud, or turn it off with `wineo set { $name } mangohud=false`
core-error-wayland-unsupported = wayland is on for { $environment }, but { $runner } doesn't support it
# $reason is the keyring's own words, or a sentence of wineo's.
core-error-keyring = the keyring failed: { $reason }

## Artwork.

core-error-art-environment-changed = environment `{ $name }` changed before artwork could be written
core-error-art-not-stored = library.toml can't be read. Artwork for `{ $name }` wasn't stored.
core-error-art-not-removed = library.toml can't be read. Artwork for `{ $name }` wasn't removed.
# $most is a size, like 32 MiB.
core-error-art-too-large = { $path } is larger than { $most }
# $accepted is image formats, like PNG, JPEG, or WebP.
core-error-art-format = { $path } is not a { $accepted } image
core-error-icon-decode = { $path } could not be decoded as an image
core-error-art-none =
    { $kind ->
        [icon] `{ $name }` has no icon art
        [grid] `{ $name }` has no grid art
        [hero] `{ $name }` has no hero art
       *[logo] `{ $name }` has no logo art
    }
core-error-steamgriddb-no-key = no SteamGridDB key, run `wineo art key` or set WINEO_STEAMGRIDDB_KEY

## A target, which is a program an environment runs.

core-error-exe-not-found = `{ $path }` does not exist
core-error-exe-relative = invalid exe `{ $path }`: use an absolute path or one starting with ~/
core-error-exe-native-windows = { $name } is native, so its target can't be a Windows program
core-error-exe-not-executable = { $path } is not executable. Run chmod +x on it.
core-error-exe-app-bundle = { $path } is a macOS app. Name the program inside it, in Contents/MacOS, instead.
core-error-cwd-not-found = working directory `{ $path }` does not exist
