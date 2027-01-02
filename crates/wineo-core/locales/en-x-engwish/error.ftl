# Errors any part of core can end with. $path, $dir, $root, and $log are whole
# paths, and $name, $environment, $runner, and $target are names, all shown as
# they are. Words in backticks are typed or read back exactly, like a name, a
# config key, or a command.

# A warning among lines that aren't.
core-error-warning = wawning: { $warning }
# Two messages said one after the other.
core-error-and-then = { $before }. { $after }

## Folders and files.

core-error-no-home = HOME is not set to an absowute path
core-error-portable-empty = the powtabwe fowder path is empty
core-error-portable-prefix-outside = powtabwe pwefixes must be diwectwy in { $path }
core-error-portable-prefix-root = a powtabwe prefix_root must be { $path }
core-error-portable-desktop = desktop entwies aren't suppowted for powtabwe enviwonments
core-error-desktop-entry-conflict = unwewated desktop showtcut at { $path } was not overwritten
core-error-path-not-utf8 = { $path } is not vawid UTF-8, which config fiwes wequiwe

## Config files.

core-error-name-invalid = invawid name `{ $name }`: use wetters, digits, `-`, and `_`
# What's wrong comes after it, in the parser's own words.
core-error-config-syntax = invawid config { $path }
# $detail is the parser's own words, on several lines.
core-error-config-unknown-key =
    invawid config { $path }: { $detail }
    A newer vewsion of wineo may have witten it; update wineo or wemove the key.
core-error-config-version =
    unsuppowted schema_version { $version } in { $path }
    A newer vewsion of wineo wote it; update wineo to use this fiwe.
# $problem is a sentence of wineo's, or an error.
core-error-config-invalid = invawid config { $path }: { $problem }
core-error-state-syntax = invawid state fiwe { $path }
core-error-env-assignment = expected KEY=VALUE, got `{ $text }`

## Changing a setting. $key is its name in the file, and $reason what's wrong.

core-error-setting-unknown = `{ $key }` is not a known setting
core-error-setting-invalid = invawid vawue for `{ $key }`: { $reason }
core-error-setting-read-only = `{ $key }` can't be changed: { $reason }

## Themes, presets, and notes. The first three are shown under the field the
## name was typed in.

core-error-theme-name-taken = Name taken ;w;
core-error-preset-name-taken = The name { $name } is taken ;w;
core-error-preset-unknown = There is no pweset named { $name }.
core-error-theme-unknown = There is no custom theme `{ $id }`.
core-error-theme-id-invalid = invawid theme id `{ $id }`
# $most and $length have their digits grouped already.
core-error-notes-too-long = Notes can be at most { $most } chawacters long, and these are { $length }.
# $number is what was typed.
core-error-app-id-invalid = invawid Steam numbew `{ $number }`: use onwy digits, with no 0 in fwont, up to 4294967295
# $kind is what the game is.
core-error-app-id-refused =
    { $kind ->
        [steam] A Steam game has its own Steam numbew, so it can't be given one.
        [native] A native game can't be given a Steam numbew. Onwy Windows games can.
       *[emulated] An emuwated game can't be given a Steam numbew. Onwy Windows games can.
    }
core-error-library-newer = library.toml was witten by a newer wineo; update wineo to use it.
# Checkup is a page of the desktop app.
core-error-library-unreadable = Can't keep changes safe in library.toml: it can't be wead. Fix it, or wepair it in Checkup.

## Something else is using it. $doing is one of the core-operation messages.

core-error-busy-environment = enviwonment `{ $name }` is busy: { $doing }
core-error-busy-prefix = pwefix { $path } is busy: { $doing }
core-error-busy-config = config { $path } is busy: { $doing }
# $id is Steam's number for the game.
core-error-busy-steam-app = Steam app { $id } is busy: { $doing }
core-error-busy-emulated = emuwated game impowts is busy: { $doing }
# In these two, $doing is running a hook, which isn't a clause of its own.
core-error-busy-environment-hook = { $name } is busy { $doing }
core-error-busy-prefix-hook = pwefix { $path } is busy { $doing }

core-error-already-running = { $name } is awweady wunning >.<
core-error-already-running-steam = { $name } is awweady wunning (stawted fwom Steam) >.<
core-error-running-first = { $name } is wunning, stop it fiwst ;-;
core-error-running-winetricks = { $name } is wunning, stop it befowe wunning winetricks ;-;
core-error-running-removing = { $name } is wunning, stop it befowe wemoving it
core-error-running-target = { $name } is awweady wunning tawget `{ $running }`, stop it befowe stawting `{ $requested }`
core-error-run-lost = { $name }'s wast wun was lost, so wine may still be wunning in its pwefix. Cwean it up with `wineo stop { $name }` fiwst
core-error-installer-unresolved = { $name }'s wast instawwer did not finish cweanwy, so wine may still be wunning in its pwefix. Cwean it up with `wineo stop { $name }` fiwst
core-error-prefix-changed = { $name }'s pwefix changed whiwe this was being pwepawed, so nothing ran. Twy again
core-error-still-running =
    { $count ->
        [one] still wunning after { $seconds } second
       *[other] still wunning after { $seconds } seconds
    }

## Stopped before it was done.

# $what was asked for and canceled.
core-error-canceled =
    { $what ->
        [artwork] awtwowk cancewed
        [download] downwoad cancewed
        [exec] exec cancewed
        [hook] hook cancewed
        [launch] waunch cancewed
        [legendary] legendary cancewed
        [legendary-download] Legendary downwoad cancewed
        [playtime-import] pwaytime impowt cancewed
        [prefix-creation] pwefix cweation cancewed
        [removing] wemoving enviwonment cancewed
        [source-prefix] waiting for souwce pwefix cancewed
        [steamgriddb-game] SteamGridDB game cancewed
        [stop] stop cancewed
        [update] the update cancewed
        [update-check] update check cancewed
       *[winetricks] winetricks cancewed
    }
# $code is the program's exit code.
core-error-before-hook-failed = Waunch cancewed: the befowe hook exited with code { $code }.

## Environments.

core-error-environment-unknown = enviwonment `{ $name }` does not exist >.<
core-error-environment-exists = enviwonment `{ $name }` awweady exists
# $names is a list of environments.
core-error-environments-unreadable = could not inspect enviwonments: { $names }
core-error-native-no-prefix = { $name } is a native enviwonment, so it has no pwefix
# $launcher is a program's own name, like Steam.
core-error-proxied-no-prefix = { $launcher } manages { $name }'s pwefix.
core-error-template-unknown = there is no tempwate `{ $name }`, the tempwates are: { $available }
core-error-template-none = there is no tempwate `{ $name }`, and none are instawwed in { $dir }
core-error-target-unknown = enviwonment `{ $environment }` has no tawget `{ $target }`
core-error-target-none = enviwonment `{ $environment }` has no tawgets, add one with `wineo set { $environment } targets.<target>.exe=<path>`
core-error-target-ambiguous = enviwonment `{ $environment }` has sevewal tawgets and none is the defauwt, pick one with --target: { $targets }

## Prefixes. An environment's prefix is the folder Wine keeps its Windows in.

core-error-prefix-nested = { $inner }'s pwefix is inside { $outer }'s pwefix. Move one of them fiwst.
core-error-prefix-taken = { $path } is awweady { $owner }'s pwefix. Pick another diwectowy.
core-error-prefix-relative = invawid pwefix `{ $path }`: use an absowute path or one stawting with ~/
core-error-prefix-not = { $path } is not empty and is not a wine pwefix
core-error-prefix-missing = pwefix { $path } is missing or is not a wine pwefix
core-error-prefix-parent-missing = pwefix { $prefix } is missing, and so is { $parent }
core-error-prefix-empty = pwefix { $path } is empty
core-error-prefix-parent-empty = pwefix { $prefix } is missing, and { $parent } is empty
# $actual and $requested are win32 or win64.
core-error-prefix-arch = pwefix { $path } is { $actual }, not { $requested }
# "either" is a Wine or a Proton prefix. "wine-one" and "proton-one" are for
# when the other kind of the two was found, so "prefix" isn't said twice.
core-error-prefix-layout =
    { $path } howds { $found ->
        [wine] a Wine pwefix
        [proton] a Proton pwefix
       *[bottle] a CrossOver bottwe
    }, but wunner { $runner } needs { $needed ->
        [wine] a Wine pwefix
        [proton] a Proton pwefix
        [bottle] a CrossOver bottwe
        [wine-one] a Wine one
        [proton-one] a Proton one
       *[either] a Wine or Proton pwefix
    }
core-error-prefix-proton-win32 = Proton pwefixes are awways win64, so --arch win32 can't be used with `{ $name }`
core-error-prefix-creation = wine faiwed to cweate the pwefix, full output in { $log }
# $reason is Wine's own words.
core-error-prefix-creation-reason = wine faiwed to cweate the pwefix: { $reason }, full output in { $log }
core-error-menu-builder = wine faiwed to wite the menu buiwder ovewwide, full output in { $log }
core-error-dll-override = wine faiwed to set the `{ $dll }` DLL ovewwide

## Runners and builds. A runner is a version of Wine, Proton, or CrossOver, and
## a build is one of those or of $component, dxvk or vkd3d.

core-error-runner-name-invalid = invawid wunner name `{ $name }`: use wetters, digits, `-`, `_`, and `.`
core-error-runner-unknown = wunner `{ $name }` is not instawwed, instawwed wunners are: { $installed }
core-error-runner-none = wunner `{ $name }` is not instawwed, and nothing is instawwed in { $root }
core-error-crossover-unknown = wunner `{ $name }` is not instawwed, instawwed wunners are: { $installed }. CrossOver wuns on macOS onwy.
core-error-crossover-none = wunner `{ $name }` is not instawwed, and nothing is instawwed in { $root }. CrossOver wuns on macOS onwy.
core-error-runner-not = `{ $name }` is not a wine buiwd: { $reason }
# $reason is one of the three below it.
core-error-alias = cannot wesowve wunner awias `{ $name }`: { $reason }
core-error-alias-exists = { $path } awweady exists; wename it befowe using this awias
core-error-alias-platform = onwy Linux x86_64 buiwds are suppowted
# $family is typed as it is.
core-error-alias-not-installed = no compatibwe stabwe wewease is instawwed; use `wineo runners download { $family }` or sewect an instawwed vewsion
core-error-build-name-invalid = invawid { $component } name `{ $name }`: use wetters, digits, `-`, `_`, and `.`
core-error-build-unknown =
    { $component } buiwd `{ $name }` is not instawwed, instawwed buiwds are: { $installed }
    Get one with: wineo { $component } download
core-error-build-none =
    { $component } buiwd `{ $name }` is not instawwed, and nothing is instawwed in { $root }
    Get one with: wineo { $component } download
core-error-build-latest-none =
    no { $component } buiwds are instawwed, so `latest` has nothing to pick. Extwact one into { $root }
    Get one with: wineo { $component } download
core-error-build-not = `{ $name }` is not a { $component } buiwd: { $reason }
core-error-build-unmanaged = { $name } is not a managed buiwd and cannot be wemoved
# $launcher is a program's own name, like Lutris.
core-error-build-external = { $name } bewongs to { $launcher }.
core-error-component-on-proton = `{ $component }` onwy means something to wine, and `{ $environment }` wuns on { $runner }, which bundwes its own
core-error-vkd3d-needs-dxvk = vkd3d-proton uses DXVK's DXGI wather than shipping its own, so `vkd3d` needs `dxvk` set as well. Set one with `wineo set { $name } dxvk=latest`

# Each error goes on a line of its own after the sentence, so $errors has to
# stay at the very end.
core-error-configs-unreadable =
    { $count ->
        [one] { $name } is kept, since a config can't be wead{ $errors }
       *[other] { $name } is kept, since { $total } configs can't be wead{ $errors }
    }

## What the platform or the system lacks.

core-error-not-on-macos = Not avaiwabwe on macOS.
core-error-only-crossover = Onwy CrossOver wuns Windows pwogwams on macOS.
core-error-program-not-found = `{ $program }` was not found on PATH
core-error-gamemode-missing =
    gamemode is on for `{ $name }`, but it was not found or is not instawwed.
    Instaww gamemode, or tuwn it off with `wineo set { $name } gamemode=false`
core-error-gamescope-missing =
    gamescope is on for `{ $name }`, but it was not found or is not instawwed.
    Instaww gamescope, or tuwn it off with `wineo set { $name } gamescope=false`
core-error-mangohud-missing =
    mangohud is on for `{ $name }`, but it was not found or is not instawwed.
    Instaww MangoHud, or tuwn it off with `wineo set { $name } mangohud=false`
core-error-wayland-unsupported = wayland is on for { $environment }, but { $runner } doesn't suppowt it
# $reason is the keyring's own words, or a sentence of wineo's.
core-error-keyring = the keywing faiwed: { $reason }

## Artwork.

core-error-art-environment-changed = enviwonment `{ $name }` changed befowe awtwowk could be witten
core-error-art-not-stored = library.toml can't be wead. Awtwowk for `{ $name }` wasn't stowed.
core-error-art-not-removed = library.toml can't be wead. Awtwowk for `{ $name }` wasn't wemoved.
# $most is a size, like 32 MiB.
core-error-art-too-large = { $path } is wawger than { $most }
# $accepted is image formats, like PNG, JPEG, or WebP.
core-error-art-format = { $path } is not a { $accepted } image
core-error-icon-decode = { $path } could not be decoded as an image
core-error-art-none =
    { $kind ->
        [icon] `{ $name }` has no icon awt
        [grid] `{ $name }` has no gwid awt
        [hero] `{ $name }` has no hewo awt
       *[logo] `{ $name }` has no wogo awt
    }
core-error-steamgriddb-no-key = no SteamGridDB key, wun `wineo art key` or set WINEO_STEAMGRIDDB_KEY

## A target, which is a program an environment runs.

core-error-exe-not-found = `{ $path }` does not exist
core-error-exe-relative = invawid exe `{ $path }`: use an absowute path or one stawting with ~/
core-error-exe-native-windows = { $name } is native, so its tawget can't be a Windows pwogwam
core-error-exe-not-executable = { $path } is not executabwe. Wun chmod +x on it, pwease.
core-error-exe-app-bundle = { $path } is a macOS app. Name the pwogwam inside it, in Contents/MacOS, instead.
core-error-cwd-not-found = wowking diwectowy `{ $path }` does not exist ;-;
