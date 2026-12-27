# A GOG game's folder: who owns it, and what stands in the way of changing it.
# $name is an environment's name.

core-gog-folder-in-use-unknown = Something is running from { $name }'s game folder. Stop it first.
# $holders is a list of the environments running from it, and $count how many.
core-gog-folder-in-use =
    { $count ->
        [one]
            { $action ->
                [update] { $holders } is running from this game folder. Stop it before updating { $name }.
                [migrate] { $holders } is running from this game folder. Stop it before migrating { $name }.
                [forget] { $holders } is running from this game folder. Stop it before forgetting { $name }.
                [install] { $holders } is running from this game folder. Stop it before installing { $name }.
               *[repair] { $holders } is running from this game folder. Stop it before repairing { $name }.
            }
       *[other]
            { $action ->
                [update] { $holders } are running from this game folder. Stop them before updating { $name }.
                [migrate] { $holders } are running from this game folder. Stop them before migrating { $name }.
                [forget] { $holders } are running from this game folder. Stop them before forgetting { $name }.
                [install] { $holders } are running from this game folder. Stop them before installing { $name }.
               *[repair] { $holders } are running from this game folder. Stop them before repairing { $name }.
            }
    }

## A folder something still has to be finished in. The commands to type go to
## the end of the sentence, or to the comma. $gog_id is a game's number on GOG.

core-gog-folder-remove-mid-update = { $name } is mid-update. Finish it with wineo update { $name }, or remove it anyway with --force.
core-gog-folder-unset-mid-update = { $name } is mid-update. Finish it with wineo update { $name }.
core-gog-folder-mid-update = { $name }'s game folder is mid-update. Finish it with wineo update { $name }.
core-gog-folder-ownerless-mid-update = GOG game { $gog_id }'s folder is mid-update. Migrate it again with wineo import gog --game { $gog_id } and finish it.
core-gog-folder-remove-mid-install = { $name }'s GOG install didn't finish. Finish it with wineo import gog --game { $gog_id }, or remove it anyway with --force.
core-gog-folder-mid-install = { $name }'s GOG install didn't finish. Finish it with wineo import gog --game { $gog_id }.
core-gog-folder-unfinished-install = { $name }'s GOG install didn't finish. Install GOG game { $gog_id } again as { $name } to finish it.
core-gog-folder-ownerless-install = GOG game { $gog_id }'s install in { $folder } didn't finish, and no environment owns it. Delete the folder, forget it with wineo import gog --forget { $folder }, and install the game again.

## Which folder a game may use, and which one is its own.

core-gog-folder-owned = { $folder } belongs to { $owner }.
# $other is an environment's name, or one of the two core-gog-game messages.
core-gog-folder-overlap = { $folder } overlaps { $other }'s game folder { $other_folder }.
core-gog-folder-not-empty = { $folder } already exists and isn't empty.
# $title is a game's, in quotes already.
core-gog-folder-title-unusable = { $title } can't be made into a folder name.
core-gog-folder-tracked = { $folder } is already a GOG game folder. Forget it with wineo import gog --forget { $folder } first.
# $name is an environment's name, or one of the two core-gog-game messages.
core-gog-folder-updating = { $name }'s game folder is being updated.
# $folders is a list of folders.
core-gog-folder-several = More than one game folder could be { $name }'s: { $folders }.
core-gog-folder-two-owned = { $name } owns more than one folder for GOG game { $gog_id }: { $first } and { $second }
core-gog-folder-relative = { $path } isn't an absolute path.
core-gog-folder-unusable = { $path } isn't a usable folder path.
# A game folder with no owner and no game on record.
core-gog-game-in = the GOG game in { $folder }

## A folder's state: a file that says which game is in it, whose it is, and
## what's under way. $path is the state file.

core-gog-folder-no-state = No GOG state for { $folder }.
core-gog-folder-unreadable = { $name }'s GOG state can't be checked: { $error }.
core-gog-folder-unreadable-at = The GOG state for { $folder } can't be checked: { $error }.
core-gog-folder-state-missing = { $name }'s GOG state is missing. Migrate it again with wineo import gog --game { $gog_id }, or stop tracking it with wineo set { $name } --unset gog_id.
core-gog-folder-state-version = unsupported GOG folder state version { $version }
core-gog-folder-state-owner = invalid GOG folder owner { $owner }
core-gog-folder-state-operation = invalid GOG operation ID { $operation }
core-gog-folder-state-file = invalid GOG game file path { $path }
core-gog-folder-state-file-fields = GOG game file { $path } has fields that don't match its type
core-gog-folder-not-canonical = GOG folder { $folder } isn't a canonical path
core-gog-folder-state-invalid = { $path } isn't a valid GOG folder state ({ $error })
core-gog-folder-state-gone = { $path } disappeared
# $folder is the game folder the state file says it's for.
core-gog-folder-state-names = { $path } names { $folder }
core-gog-folder-state-names-other = { $path } names { $folder }, not { $expected }
core-gog-folder-state-names-key = { $path } names { $folder }, which isn't its key

core-gog-folder-write-in = failed to write in { $path }
core-gog-folder-no-parent = { $path } has no parent
core-gog-folder-record-holder = failed to record who holds the game folder in { $path }
core-gog-folder-changed = { $name }'s GOG folders changed while locking; retry

# Mistakes in wineo itself.
core-gog-folder-wrong-lock = state for { $folder } written under the wrong lock
core-gog-folder-shared-lock = GOG folder state changed under a shared lock
# $path is a trash entry, or a file that says one is unfinished.
core-gog-folder-trash-unknown = { $path } can't be read or isn't finished, so wineo can't tell whether the trash still needs this. Run wineo validate.
