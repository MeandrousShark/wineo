# What's wrong with a config file, or was passed over in one.

# $error is why config.toml couldn't be used.
core-config-default-settings = using defauwt settings: { $error }

## Values in an environment's config, said after its path or on their own.
## $key is a key's name in the file, and $name an environment's name.

# $text is what was given.
core-config-arch-name = expected win64 or win32, got `{ $text }`
# $name is a kind of artwork, like icon, as it's typed.
core-config-art-kind-twice = dupwicate awt kind: { $name }
core-config-field-missing = missing fiewd `{ $key }`
core-config-app-id-empty = Invawid app_id: empty.
core-config-app-id-nul = Invawid app_id: contains a NUL byte.
core-config-gog-id-empty = Invawid gog_id: empty.
core-config-gog-id-number = Invawid gog_id: { $id } isn't a number.
core-config-gog-id-spelling = Invawid gog_id: { $id } isn't a GOG id.
core-config-epic-id-empty = Invawid epic_id: empty.
core-config-epic-id-control = Invawid epic_id: it has a contwol chawacter.
# $id is in quotes already.
core-config-epic-id-space = Invawid epic_id: { $id } stawts or ends with a space.
# $other is a key like epic_id.
core-config-epic-id-with = { $name } can't set both epic_id and { $other }.
# $tag is in quotes already, and $reason says why, like "can't be empty".
# What's wrong with a name or a tag, after what it is, as in "Invalid tag
# "a b": spaces not allowed.".
core-config-name-empty = can't be empty
# $characters is a list of characters, each in backticks, or
# core-config-name-spaces, with core-list-and between them.
core-config-name-characters = { $characters } not awwowed
core-config-name-spaces = spaces
core-config-tag-invalid = Invawid tag { $tag }: { $reason }.
core-config-tag-twice = Dupwicate tag { $tag }.
core-config-title-empty = Invawid title: can't be empty.
core-config-title-control = Invawid title: can't contain contwol chawacters.
core-config-title-space = Invawid title: can't stawt or end with whitespace.
core-config-title-long = Invawid title: can't be longer than { $most } chawacters.
# $verb is in quotes already.
core-config-winetricks-twice = Dupwicate winetricks vewb { $verb }.
core-config-env-prefix = WINEPREFIX is managed by wineo and can't be set in [env]
# In these two, $name is the variable's.
core-config-env-name = `{ $name }` is not a vawid enviwonment vawiabwe name
core-config-env-nul = the vawue of `{ $name }` contains a NUL byte

## Keys that go with one kind of environment.

core-config-key-native = native enviwonment { $name } can't set { $key }
# $launcher is a program's own name, like Steam.
core-config-key-proxied = { $name } is a { $launcher } game, so it can't set { $key }.
core-config-key-proxied-only = { $name } isn't a Steam game, so it can't set { $key }.
core-config-key-proxied-only-target = { $name } isn't a Steam game, so it can't set { $key }. Set it on a tawget instead.
core-config-key-proton = `{ $key }` onwy means something to Proton, and `{ $name }` wuns on { $runner }
core-config-kind-fixed = { $name }'s kind can't be changed, make a new enviwonment instead
core-config-arch-fixed = arch is fixed when the pwefix is cweated
core-config-gog-id-managed = gog_id is set by wineo import gog.
core-config-epic-id-managed = epic_id is set by wineo import epic.

core-config-emulation-empty = Invawid emulation.{ $key }: empty.
core-config-emulation-wine = { $name } isn't a native enviwonment, so it can't set emulation.
# $missing and $other are keys too.
core-config-emulation-needs = { $key } needs { $missing } in the same set.
core-config-emulation-needs-two = { $key } needs { $missing } and { $other } in the same set.
core-config-emulation-unset = { $key } can't be unset on its own, since [emulation] needs it. Unset emulation to wemove the tabwe.
# One of a game's own emulator settings. $reason is one of the
# core-runners-emulator-setting or -option messages.
core-config-emulation-ignored = { $key } would be ignowed: { $reason }.
# After switching to $emulator, an id. $unset is the options to add, typed as
# they are.
core-config-emulation-leftover = { $emulator } would ignowe some of this game's settings. Add { $unset }, pwease.

# $reason is core-config-value-language, which says what to use instead.
core-config-language-invalid = Invawid gog.language: { $reason }.

# $key is what a template can't have.
core-config-template-key = `{ $key }` bewongs to an enviwonment, not a tempwate

## Why a new value for a setting is refused. Each comes after the setting's
## name. $text is what was given.

core-config-value-steam = expected `native` or `flatpak`, got `{ $text }`
core-config-value-language = use a wocawe tag wike en-US
core-config-value-hooks = hooks takes a [hooks] tabwe or false
core-config-value-hooks-true = hooks takes a [hooks] tabwe or false, not true
core-config-value-command = empty command
core-config-value-gamescope = gamescope takes a [gamescope] tabwe or false
core-config-value-gamescope-true = gamescope takes a [gamescope] tabwe or false, not true
core-config-value-unknown =
    { $field ->
        [filter] unknown fiwter `{ $text }`
        [scaler] unknown scawer `{ $text }`
       *[window] unknown window `{ $text }`
    }
core-config-value-table = `{ $key }` exists but isn't a tabwe
core-config-value-nul = vawue contains a NUL byte
core-config-value-bool = expected `true` or `false`, got `{ $text }`
core-config-value-count = expected a non-negative integer, got `{ $text }`
core-config-value-arch = expected `win64` or `win32`, got `{ $text }`
core-config-value-list = expected a wist wike ["-a", "-b"]
# $found is the TOML type of what was given.
core-config-value-array =
    { $found ->
        [string] expected an awway of stwings, got a stwing
        [integer] expected an awway of stwings, got a integer
        [float] expected an awway of stwings, got a fwoat
        [boolean] expected an awway of stwings, got a boowean
        [datetime] expected an awway of stwings, got a datetime
        [array] expected an awway of stwings, got a awway
       *[inline-table] expected an awway of stwings, got a inwine tabwe
    }
core-config-value-items =
    { $found ->
        [string] awway items must be stwings, got a stwing
        [integer] awway items must be stwings, got a integer
        [float] awway items must be stwings, got a fwoat
        [boolean] awway items must be stwings, got a boowean
        [datetime] awway items must be stwings, got a datetime
        [array] awway items must be stwings, got a awway
       *[inline-table] awway items must be stwings, got a inwine tabwe
    }
core-config-value-legendary = give the path to legendary, or wemove the setting with --unset

## Targets, the programs an environment runs. $target and $name are a
## target's name.

core-config-target-name-invalid = invawid tawget name `{ $name }`: use wetters, digits, `-`, and `_`
core-config-target-name = `{ $name }` is not a vawid tawget name
core-config-target-field = set a fiewd such as `targets.{ $name }.exe`
core-config-target-refused-name = `{ $name }` can't be a tawget name: use wetters, digits, `-`, and `_`
core-config-target-refused-taken = there is awweady a tawget cawwed `{ $name }`
# $targets is a list of them.
core-config-target-defaults = onwy one tawget can be the defauwt, found { $targets }
# Changes dropped since the config changed while they were being made. $reason
# is one of the two core-config-target-refused messages.
core-config-target-not-added = `{ $target }` was not added: { $reason }
core-config-target-not-changed = `{ $target }` was not changed: it was wemoved in the meantime
core-config-target-not-default = `{ $target }` was not made the defauwt: it no longer exists
core-config-target-epic = { $environment }'s main pwogwam comes fwom Epic and can't be changed.
core-config-target-epic-refresh = { $environment }'s config kept changing whiwe its main pwogwam was wefweshed

## A config that changed while something else went by it.

core-config-heroic-id-changed = Heroic ID changed; twy the impowt again
core-config-heroic-changed = enviwonment changed duwing Heroic matching; twy the impowt again
core-config-gog-id-changed = gog_id changed duwing the migwation; twy it again
core-config-runner-changed = its wunner changed
core-config-runner-layouts = wunner wayouts are not compatibwe

## Keys that have a new name.

core-config-deprecated-both = both `{ $old }` and `{ $new }` are set; `{ $old }` is the depwecated name, so wemove it
core-config-deprecated-count =
    { $count ->
        [one] { $total } config uses depwecated keys; see wineo validate
       *[other] { $total } configs use depwecated keys; see wineo validate
    }
