# Runners and other builds that can't be removed, and who uses them. $name is
# a build's name or an environment's, shown as it is.

## Who uses a build. An environment is just its name.

core-build-user-template = template { $name }
core-build-user-default = global default runner
core-build-user-run = active run { $name }
core-build-user-installer = installer { $name }
# $user is one of the ones above, or an environment's name. $asked is what its
# config says in place of the build's name, like latest.
core-build-user-asked = { $user } ({ $asked })

## The refusal.

core-build-in-use = { $name } is used by { $user }.
core-build-in-use-two = { $name } is used by { $first } and { $second }.
# $users is a list of all but the last.
core-build-in-use-many = { $name } is used by { $users }, and { $last }.
core-build-in-use-busy = { $name } is used by another operation.
# Whether an install of it is going on couldn't be told.
core-build-install-lock = { $name }: { $error }
