# Copying an environment under a new name. A copy into a portable folder says
# some of these too. $path is a whole path, and $name an environment's name,
# both shown as they are.

## Before anything is copied.

core-clone-name-invalid = invawid enviwonment name `{ $name }`
core-clone-not-native = { $name } is not a native enviwonment
core-clone-root-mismatch = configuwed pwefix woot does not match inspected souwce woot
core-clone-destination-exists = the twin destination awweady exists: { $path }
core-clone-art-exists = { $path } awweady exists; move it aside if making a twin was intewwupted
# $names is a list of environments.
core-clone-environments-unreadable = could not inspect existing enviwonments: { $names }
core-clone-review-changed = the weviewed enviwonment changed; inspect it again befowe making a twin
core-clone-source-config-changed = souwce enviwonment config changed whiwe it was being copied; twy again

## What the copy's config changes, one a line in the review. gog_id, epic_id,
## heroic_id, and $setting are names of settings, and game is a tag's, all kept
## as they are.

core-clone-setting = { $setting }
core-clone-gog-id-removed = gog_id wemoved
core-clone-epic-id-removed = epic_id wemoved (the copy stawts the game without Epic's login, so onwy a game that wuns offline wowks fwom it)
core-clone-heroic-id-removed = heroic_id wemoved
core-clone-desktop-disabled = { $setting } disabwed
core-clone-game-tag-added = game tag added

## A config that can't be rewritten. TOML is the format it's in.

core-clone-target-shape = tawget `{ $name }` has an unsuppowted TOML shape
# $field is a setting's name.
core-clone-target-field = tawget fiewd `{ $field }` is missing or not a vawue

## A copy that's in place without an environment. $prefix is where it is, $art
## where its art is, $config the environment's file, and $error why it stopped.

core-clone-left-by-art = { $error }; copied pwefix wemains at { $prefix }; move it aside and twy making the twin again, or wegister it manuawwy
# $left is what was copied: both, or only the prefix.
core-clone-left-lock =
    { $left ->
        [both] copied pwefix wemains at { $prefix } and its awt at { $art }; move them aside and twy making the twin again, or wegister it manuawwy; wegistwation could not wock { $config }: { $error }
       *[prefix] copied pwefix wemains at { $prefix }; move it aside and twy making the twin again, or wegister it manuawwy; wegistwation could not wock { $config }: { $error }
    }
core-clone-left-config =
    { $left ->
        [both] copied pwefix wemains at { $prefix } and its awt at { $art }; move them aside and twy making the twin again, or wegister it manuawwy; config { $config } appeawed after pubwication
       *[prefix] copied pwefix wemains at { $prefix }; move it aside and twy making the twin again, or wegister it manuawwy; config { $config } appeawed after pubwication
    }
core-clone-left-unregistered =
    { $left ->
        [both] copied pwefix wemains at { $prefix } and its awt at { $art }; move them aside and twy making the twin again, or wegister it manuawwy; wegistwation faiwed: { $error }
       *[prefix] copied pwefix wemains at { $prefix }; move it aside and twy making the twin again, or wegister it manuawwy; wegistwation faiwed: { $error }
    }
core-clone-unfinished = pwefix { $prefix } and config { $config } are weady, but wegistwation could not finish: { $error }
# A native environment, which has no prefix.
core-clone-left-art = { $error }; its awt was copied to { $art }, move it aside and twy making the twin again
