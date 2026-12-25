# Copying an environment under a new name. A copy into a portable folder says
# some of these too. $path is a whole path, and $name an environment's name,
# both shown as they are.

## Before anything is copied.

core-clone-name-invalid = invalid environment name `{ $name }`
core-clone-not-native = { $name } is not a native environment
core-clone-root-mismatch = configured prefix root does not match inspected source root
core-clone-destination-exists = clone destination already exists: { $path }
core-clone-art-exists = { $path } already exists; move it aside if a clone was interrupted
# $names is a list of environments.
core-clone-environments-unreadable = could not inspect existing environments: { $names }
core-clone-review-changed = the reviewed environment changed; inspect it again before cloning
core-clone-source-config-changed = source environment config changed while it was being copied; try again

## What the copy's config changes, one a line in the review. gog_id, epic_id,
## heroic_id, and $setting are names of settings, and game is a tag's, all kept
## as they are.

core-clone-setting = { $setting }
core-clone-gog-id-removed = gog_id removed
core-clone-epic-id-removed = epic_id removed (the copy starts the game without Epic's login, so only a game that runs offline works from it)
core-clone-heroic-id-removed = heroic_id removed
core-clone-desktop-disabled = { $setting } disabled
core-clone-game-tag-added = game tag added

## A config that can't be rewritten. TOML is the format it's in.

core-clone-target-shape = target `{ $name }` has an unsupported TOML shape
# $field is a setting's name.
core-clone-target-field = target field `{ $field }` is missing or not a value

## A copy that's in place without an environment. $prefix is where it is, $art
## where its art is, $config the environment's file, and $error why it stopped.

core-clone-left-by-art = { $error }; copied prefix remains at { $prefix }; move it aside and retry clone, or register it manually
# $left is what was copied: both, or only the prefix.
core-clone-left-lock =
    { $left ->
        [both] copied prefix remains at { $prefix } and its art at { $art }; move them aside and retry clone, or register it manually; registration could not lock { $config }: { $error }
       *[prefix] copied prefix remains at { $prefix }; move it aside and retry clone, or register it manually; registration could not lock { $config }: { $error }
    }
core-clone-left-config =
    { $left ->
        [both] copied prefix remains at { $prefix } and its art at { $art }; move them aside and retry clone, or register it manually; config { $config } appeared after publication
       *[prefix] copied prefix remains at { $prefix }; move it aside and retry clone, or register it manually; config { $config } appeared after publication
    }
core-clone-left-unregistered =
    { $left ->
        [both] copied prefix remains at { $prefix } and its art at { $art }; move them aside and retry clone, or register it manually; registration failed: { $error }
       *[prefix] copied prefix remains at { $prefix }; move it aside and retry clone, or register it manually; registration failed: { $error }
    }
core-clone-unfinished = prefix { $prefix } and config { $config } are ready, but registration could not finish: { $error }
# A native environment, which has no prefix.
core-clone-left-art = { $error }; its art was copied to { $art }, move it aside and retry clone
