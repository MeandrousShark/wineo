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
