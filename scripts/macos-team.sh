# shellcheck shell=bash disable=SC2034 # the scripts that read this use them
# Who signs wineo's Mac download. macos-release.sh and check-macos-dmg.sh read
# this file; it isn't run on its own.
#
# There is no option or environment variable for the team on purpose: with one,
# attach-macos.sh could be made to accept another team's file. The tests change
# this file in a copy of the scripts instead.

# The maintainer's Apple team ID: ten capital letters and digits, public in
# every signed file. Anything else stops a release, a rehearsal, and the check.
mac_team_id=NOT-SET-YET

# A Developer ID Application certificate, issued by Apple to that team. The
# certificates are what's checked, since a signature can claim any team ID.
mac_requirement="anchor apple generic \
and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
and certificate leaf[subject.OU] = \"$mac_team_id\""

mac_team_is_set() { [[ $mac_team_id =~ ^[A-Z0-9]{10}$ ]]; }
mac_team_unset="Apple's team ID isn't set yet; the maintainer has to put it in mac_team_id in scripts/macos-team.sh"
