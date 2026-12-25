# What's wrong with a config file, or was passed over in one.

# $error is why config.toml couldn't be used.
core-config-default-settings = using default settings: { $error }

## Values in an environment's config, said after its path or on their own.
## $key is a key's name in the file, and $name an environment's name.

# $text is what was given.
core-config-arch-name = expected win64 or win32, got `{ $text }`
# $name is a kind of artwork, like icon, as it's typed.
core-config-art-kind-twice = duplicate art kind: { $name }
core-config-field-missing = missing field `{ $key }`
core-config-app-id-empty = Invalid app_id: empty.
core-config-app-id-nul = Invalid app_id: contains a NUL byte.
core-config-gog-id-empty = Invalid gog_id: empty.
core-config-gog-id-number = Invalid gog_id: { $id } isn't a number.
core-config-gog-id-spelling = Invalid gog_id: { $id } isn't a GOG id.
core-config-epic-id-empty = Invalid epic_id: empty.
core-config-epic-id-control = Invalid epic_id: it has a control character.
# $id is in quotes already.
core-config-epic-id-space = Invalid epic_id: { $id } starts or ends with a space.
# $other is a key like epic_id.
core-config-epic-id-with = { $name } can't set both epic_id and { $other }.
# $tag is in quotes already, and $reason says why, like "can't be empty".
# What's wrong with a name or a tag, after what it is, as in "Invalid tag
# "a b": spaces not allowed.".
core-config-name-empty = can't be empty
# $characters is a list of characters, each in backticks, or
# core-config-name-spaces, with core-list-and between them.
core-config-name-characters = { $characters } not allowed
core-config-name-spaces = spaces
core-config-tag-invalid = Invalid tag { $tag }: { $reason }.
core-config-tag-twice = Duplicate tag { $tag }.
core-config-title-empty = Invalid title: can't be empty.
core-config-title-control = Invalid title: can't contain control characters.
core-config-title-space = Invalid title: can't start or end with whitespace.
core-config-title-long = Invalid title: can't be longer than { $most } characters.
# $verb is in quotes already.
core-config-winetricks-twice = Duplicate winetricks verb { $verb }.
core-config-env-prefix = WINEPREFIX is managed by wineo and can't be set in [env]
# In these two, $name is the variable's.
core-config-env-name = `{ $name }` is not a valid environment variable name
core-config-env-nul = the value of `{ $name }` contains a NUL byte

## Keys that go with one kind of environment.

core-config-key-native = native environment { $name } can't set { $key }
# $launcher is a program's own name, like Steam.
core-config-key-proxied = { $name } is a { $launcher } game, so it can't set { $key }.
core-config-key-proxied-only = { $name } isn't a Steam game, so it can't set { $key }.
core-config-key-proxied-only-target = { $name } isn't a Steam game, so it can't set { $key }. Set it on a target instead.
core-config-key-proton = `{ $key }` only means something to Proton, and `{ $name }` runs on { $runner }
core-config-kind-fixed = { $name }'s kind can't be changed, make a new environment instead
core-config-arch-fixed = arch is fixed when the prefix is created
core-config-gog-id-managed = gog_id is set by wineo import gog.
core-config-epic-id-managed = epic_id is set by wineo import epic.

core-config-emulation-empty = Invalid emulation.{ $key }: empty.
core-config-emulation-wine = { $name } isn't a native environment, so it can't set emulation.
# $missing and $other are keys too.
core-config-emulation-needs = { $key } needs { $missing } in the same set.
core-config-emulation-needs-two = { $key } needs { $missing } and { $other } in the same set.
core-config-emulation-unset = { $key } can't be unset on its own, since [emulation] needs it. Unset emulation to remove the table.
# One of a game's own emulator settings. $reason is one of the
# core-runners-emulator-setting or -option messages.
core-config-emulation-ignored = { $key } would be ignored: { $reason }.
# After switching to $emulator, an id. $unset is the options to add, typed as
# they are.
core-config-emulation-leftover = { $emulator } would ignore some of this game's settings. Add { $unset }.

# $reason is core-config-value-language, which says what to use instead.
core-config-language-invalid = Invalid gog.language: { $reason }.

# $key is what a template can't have.
core-config-template-key = `{ $key }` belongs to an environment, not a template

## Why a new value for a setting is refused. Each comes after the setting's
## name. $text is what was given.

core-config-value-steam = expected `native` or `flatpak`, got `{ $text }`
core-config-value-language = use a locale tag like en-US
core-config-value-hooks = hooks takes a [hooks] table or false
core-config-value-hooks-true = hooks takes a [hooks] table or false, not true
core-config-value-command = empty command
core-config-value-gamescope = gamescope takes a [gamescope] table or false
core-config-value-gamescope-true = gamescope takes a [gamescope] table or false, not true
core-config-value-unknown =
    { $field ->
        [filter] unknown filter `{ $text }`
        [scaler] unknown scaler `{ $text }`
       *[window] unknown window `{ $text }`
    }
core-config-value-table = `{ $key }` exists but isn't a table
core-config-value-nul = value contains a NUL byte
core-config-value-bool = expected `true` or `false`, got `{ $text }`
core-config-value-count = expected a non-negative integer, got `{ $text }`
core-config-value-arch = expected `win64` or `win32`, got `{ $text }`
core-config-value-list = expected a list like ["-a", "-b"]
# $found is the TOML type of what was given.
core-config-value-array =
    { $found ->
        [string] expected an array of strings, got a string
        [integer] expected an array of strings, got a integer
        [float] expected an array of strings, got a float
        [boolean] expected an array of strings, got a boolean
        [datetime] expected an array of strings, got a datetime
        [array] expected an array of strings, got a array
       *[inline-table] expected an array of strings, got a inline table
    }
core-config-value-items =
    { $found ->
        [string] array items must be strings, got a string
        [integer] array items must be strings, got a integer
        [float] array items must be strings, got a float
        [boolean] array items must be strings, got a boolean
        [datetime] array items must be strings, got a datetime
        [array] array items must be strings, got a array
       *[inline-table] array items must be strings, got a inline table
    }
core-config-value-legendary = give the path to legendary, or remove the setting with --unset

## Targets, the programs an environment runs. $target and $name are a
## target's name.

core-config-target-name-invalid = invalid target name `{ $name }`: use letters, digits, `-`, and `_`
core-config-target-name = `{ $name }` is not a valid target name
core-config-target-field = set a field such as `targets.{ $name }.exe`
core-config-target-refused-name = `{ $name }` can't be a target name: use letters, digits, `-`, and `_`
core-config-target-refused-taken = there is already a target called `{ $name }`
# $targets is a list of them.
core-config-target-defaults = only one target can be the default, found { $targets }
# Changes dropped since the config changed while they were being made. $reason
# is one of the two core-config-target-refused messages.
core-config-target-not-added = `{ $target }` was not added: { $reason }
core-config-target-not-changed = `{ $target }` was not changed: it was removed in the meantime
core-config-target-not-default = `{ $target }` was not made the default: it no longer exists
core-config-target-epic = { $environment }'s main program comes from Epic and can't be changed.
core-config-target-epic-refresh = { $environment }'s config kept changing while its main program was refreshed

## A config that changed while something else went by it.

core-config-heroic-id-changed = Heroic ID changed; retry the import
core-config-heroic-changed = environment changed during Heroic matching; retry the import
core-config-gog-id-changed = gog_id changed during the migration; retry it
core-config-runner-changed = its runner changed
core-config-runner-layouts = runner layouts are not compatible

## Keys that have a new name.

core-config-deprecated-both = both `{ $old }` and `{ $new }` are set; `{ $old }` is the deprecated name, so remove it
core-config-deprecated-count =
    { $count ->
        [one] { $total } config uses deprecated keys; see wineo validate
       *[other] { $total } configs use deprecated keys; see wineo validate
    }
