# A GOG game's folder: who owns it, and what stands in the way of changing it.
# $name is an environment's name.

core-gog-folder-in-use-unknown = Something is wunning fwom { $name }'s game fowder. Stop it fiwst, pwease.
# $holders is a list of the environments running from it, and $count how many.
core-gog-folder-in-use =
    { $count ->
        [one]
            { $action ->
                [update] { $holders } is wunning fwom this game fowder. Stop it befowe updating { $name }.
                [migrate] { $holders } is wunning fwom this game fowder. Stop it befowe migwating { $name }.
                [forget] { $holders } is wunning fwom this game fowder. Stop it befowe fowgetting { $name }.
                [install] { $holders } is wunning fwom this game fowder. Stop it befowe instawwing { $name }.
               *[repair] { $holders } is wunning fwom this game fowder. Stop it befowe wepaiwing { $name }.
            }
       *[other]
            { $action ->
                [update] { $holders } are wunning fwom this game fowder. Stop them befowe updating { $name }.
                [migrate] { $holders } are wunning fwom this game fowder. Stop them befowe migwating { $name }.
                [forget] { $holders } are wunning fwom this game fowder. Stop them befowe fowgetting { $name }.
                [install] { $holders } are wunning fwom this game fowder. Stop them befowe instawwing { $name }.
               *[repair] { $holders } are wunning fwom this game fowder. Stop them befowe wepaiwing { $name }.
            }
    }

## A folder something still has to be finished in. The commands to type go to
## the end of the sentence, or to the comma. $gog_id is a game's number on GOG.

core-gog-folder-remove-mid-update = { $name } is mid-update. Finish it with wineo update { $name }, or wemove it anyway with --force.
core-gog-folder-unset-mid-update = { $name } is mid-update. Finish it with wineo update { $name }.
core-gog-folder-mid-update = { $name }'s game fowder is mid-update. Finish it with wineo update { $name }.
core-gog-folder-ownerless-mid-update = GOG game { $gog_id }'s fowder is mid-update. Migwate it again with wineo import gog --game { $gog_id } and finish it.
core-gog-folder-remove-mid-install = { $name }'s GOG instaww didn't finish. Finish it with wineo import gog --game { $gog_id }, or wemove it anyway with --force.
core-gog-folder-mid-install = { $name }'s GOG instaww didn't finish. Finish it with wineo import gog --game { $gog_id }.
core-gog-folder-unfinished-install = { $name }'s GOG instaww didn't finish. Instaww GOG game { $gog_id } again as { $name } to finish it.
core-gog-folder-ownerless-install = GOG game { $gog_id }'s instaww in { $folder } didn't finish, and no enviwonment owns it. Dewete the fowder, fowget it with wineo import gog --forget { $folder }, and instaww the game again.

## Which folder a game may use, and which one is its own.

core-gog-folder-owned = { $folder } bewongs to { $owner }.
# $other is an environment's name, or one of the two core-gog-game messages.
core-gog-folder-overlap = { $folder } ovewwaps { $other }'s game fowder { $other_folder }.
core-gog-folder-not-empty = { $folder } awweady exists and isn't empty.
# $title is a game's, in quotes already.
core-gog-folder-title-unusable = { $title } can't be made into a fowder name.
core-gog-folder-tracked = { $folder } is awweady a GOG game fowder. Fowget it with wineo import gog --forget { $folder } fiwst.
# $name is an environment's name, or one of the two core-gog-game messages.
core-gog-folder-updating = { $name }'s game fowder is being updated.
# $folders is a list of folders.
core-gog-folder-several = Mowe than one game fowder could be { $name }'s: { $folders }.
core-gog-folder-two-owned = { $name } owns mowe than one fowder for GOG game { $gog_id }: { $first } and { $second }
core-gog-folder-relative = { $path } isn't an absowute path.
core-gog-folder-unusable = { $path } isn't a usabwe fowder path.
# A game folder with no owner and no game on record.
core-gog-game-in = the GOG game in { $folder }

## A folder's state: a file that says which game is in it, whose it is, and
## what's under way. $path is the state file.

core-gog-folder-no-state = No GOG state for { $folder }.
core-gog-folder-unreadable = { $name }'s GOG state can't be checked: { $error }.
core-gog-folder-unreadable-at = The GOG state for { $folder } can't be checked: { $error }.
core-gog-folder-state-missing = { $name }'s GOG state is missing. Migwate it again with wineo import gog --game { $gog_id }, or stop twacking it with wineo set { $name } --unset gog_id.
core-gog-folder-state-version = unsuppowted GOG fowder state vewsion { $version }
core-gog-folder-state-owner = invawid GOG fowder owner { $owner }
core-gog-folder-state-operation = invawid GOG opewation ID { $operation }
core-gog-folder-state-file = invawid GOG game fiwe path { $path }
core-gog-folder-state-file-fields = GOG game fiwe { $path } has fiewds that don't match its type
core-gog-folder-not-canonical = GOG fowder { $folder } isn't a canonical path
core-gog-folder-state-invalid = { $path } isn't a vawid GOG fowder state ({ $error })
core-gog-folder-state-gone = { $path } disappeawed
# $folder is the game folder the state file says it's for.
core-gog-folder-state-names = { $path } names { $folder }
core-gog-folder-state-names-other = { $path } names { $folder }, not { $expected }
core-gog-folder-state-names-key = { $path } names { $folder }, which isn't its key

core-gog-folder-write-in = faiwed to wite in { $path }
core-gog-folder-no-parent = { $path } has no pawent
core-gog-folder-record-holder = faiwed to wecowd who howds the game fowder in { $path }
core-gog-folder-changed = { $name }'s GOG fowders changed whiwe wocking; twy again

# Mistakes in wineo itself.
core-gog-folder-wrong-lock = state for { $folder } witten under the wong wock
core-gog-folder-shared-lock = GOG fowder state changed under a shawed wock
# $path is a trash entry, or a file that says one is unfinished.
core-gog-folder-trash-unknown = { $path } can't be wead or isn't finished, so wineo can't tell whether the twash still needs this. Wun wineo validate.
