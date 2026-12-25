# Runners and other builds that can't be removed, and who uses them. $name is
# a build's name or an environment's, shown as it is.

## Who uses a build. An environment is just its name.

core-build-user-template = tempwate { $name }
core-build-user-default = gwobal defauwt wunner
core-build-user-run = active wun { $name }
core-build-user-installer = instawwer { $name }
# $user is one of the ones above, or an environment's name. $asked is what its
# config says in place of the build's name, like latest.
core-build-user-asked = { $user } ({ $asked })

## The refusal.

core-build-in-use = { $name } is used by { $user } >w<
core-build-in-use-two = { $name } is used by { $first } and { $second }.
# $users is a list of all but the last.
core-build-in-use-many = { $name } is used by { $users }, and { $last }.
core-build-in-use-busy = { $name } is used by another opewation.
# Whether an install of it is going on couldn't be told.
core-build-install-lock = { $name }: { $error }

## Removing it from disk. $path is a whole path.

core-build-stage = faiwed to stage wemoval in { $path }

## Checking for a newer build. $family is a project's own name, like DXVK.

core-build-family-missing = { $family } isn't instawwed
# $release is the newest release's name.
core-build-uncomparable = can't compawe { $family }'s newest wewease, { $release }
# $file is the download's name.
core-build-no-checksum = { $file } has no suppowted upstweam checksum or GitHub SHA-256 digest; wefusing unchecked instawwation
