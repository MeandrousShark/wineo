# Trash and removal

Removing an environment moves its Wineo-managed data into recoverable trash.
Each removal gets a unique ID, so removing the same name again does not replace
an earlier entry.

The desktop app does the same from an environment's **Remove...** and its
[Trash page](gui.md#trash).

```sh
wineo rm hades
wineo rm hades --include-prefix
wineo trash
wineo restore 20260926T183000Z-a1b2c3d4
wineo prune 20260926T183000Z-a1b2c3d4
wineo prune --older-than 30d
wineo prune --all --yes
```

Plain `rm` trashes the raw config, artwork, and playtime log. It leaves the
prefix and its snapshots in place. `--include-prefix` also trashes the configured
prefix and its snapshots. Its old name, `--delete-prefix`, still works until
2.0 with a warning. `wineo remove` is the same command as `wineo rm`. Transient runtime state and runtime logs are
discarded, and Wineo desktop entries are removed. Native environments have no
prefix; their external executable folders and other external game files are
never part of the trash entry.

Removing a GOG game's environment releases its game folder first, so the
folder outlives it with no owner. A game that's mid-update is refused:
finish it with `wineo update`, or remove it anyway with `--force`, which
keeps the update's record so the folder stays blocked until it's
finished. Restore claims the folder back, and refuses if another
environment owns it by then.

Removing an Epic game's environment leaves the game's files and wineo's and
Legendary's records alone. A game that's mid-install, mid-update, or
mid-repair is refused, naming the command that finishes it, unless you pass
`--force`. Restore refuses while another environment has
the same `epic_id`, naming it, and the entry stays in the trash.

`rm` prints the entry ID along with the commands to restore or prune it.
After a plain `rm` it also lists the prefix and snapshots left in place,
which pruning does not delete.

## Removing a leftover prefix

A prefix that a plain `rm` left behind can go to the trash later, once
nothing uses it. `wineo validate` lists
[prefixes no environment uses](validate.md#prefixes-no-environment-uses).

```sh
wineo rm --leftover old-game
```

The name is the folder's name in wineo's `prefixes` folder, never a path. For
one that starts with a hyphen, use `wineo rm --leftover -- -old-game`.

It shows the prefix's size, when Windows last changed it, and what's in it that
isn't Windows' own, such as games and saves. Then it asks, and the default is
no. `--yes` skips the question. With no terminal and no `--yes`, it shows the
same and moves nothing.

wineo can't check whether other programs, such as Heroic or Steam, other wineo
folders, or your hooks and scripts use the prefix. If one did, restore it.

It refuses, and changes nothing, when:

- something in wineo uses the prefix, or its config is missing
- a program is using it, even a shell whose working folder is inside
- something is mounted in it, or another prefix is inside
- there's something in it, or in snapshots that go along, that the trash can't
  keep, such as a file you can't read or a pipe
- you can't change the folder, as when root owns it after `sudo wine`

Every file is read before anything moves, which can take minutes with a large
prefix. Ctrl+C stops it until then. So does a program that starts using the
prefix meanwhile.

In the trash it's an ordinary entry, so `wineo restore` brings it back as an
environment you can start, and pruning it frees the space. Snapshots taken of
the prefix go along when they're in a folder of their own. The entry then has
that folder's name, and otherwise the prefix's, with a number added when
that name is taken.

If it's stopped after the question, nothing is lost: the prefix may be an
ordinary environment then, and the message gives the command that finishes the
move.

## Listing and restoring

`wineo trash` (or `wineo trash list`) shows each ID, name, how long ago it was
removed, and whether the prefix was included. An empty trash prints `Trash is
empty` on stderr, leaving stdout empty for scripts. An entry wineo can't
verify is listed as unreadable, with its reason and what it blocks: only its
own environment when its manifest still reads and its paths match its name,
or every environment otherwise. Everything else keeps working. Restore returns data to its original name and paths. It refuses
collisions rather than overwriting existing data. Restoring a plain `rm` entry
returns its config, art, and playtime while leaving the prefix and snapshots
where they were; restoring a `--include-prefix` entry returns those too.

Restore also refuses an environment whose prefix now sits inside another
environment's prefix, or one another environment already names (see
[Prefixes inside prefixes](config-files.md#prefixes-inside-prefixes)).
Pruning never deletes into a mount: an entry with a mount inside, or that is
a mount point, is refused.

If a removal was interrupted while its files were being copied to another
filesystem, `wineo validate --fix` finishes or rolls it back. When the
original was changed or replaced in the meantime (an editor saving the
config, say), it stays as it is, and the copy from before becomes a normal
trash entry you can restore or prune; `validate --fix` says which.

A prefix left in place must still match its recorded identity. Restore refuses
if it has disappeared or been replaced. A prefix already absent at removal
does not block restore. Broken configs are retained byte-for-byte and restore
with a warning; desktop setup waits until they are fixed. Desktop entries are
rebuilt from valid restored configs. A shortcut failure leaves the restored
environment registered and reports the problem.

`prune` permanently deletes selected trash entries. Select one ID, entries
strictly older than a positive whole-day age such as `30d`, or all restorable
entries. Selectors cannot be combined. Wineo previews the selection and asks
for confirmation; use `--yes` for noninteractive use. Without a terminal or
`--yes`, nothing is deleted. There is no automatic expiry. Plain-removal
prefixes and snapshots are references left in place, not prune payloads. A day
means 24 elapsed hours, and confirmation freezes the reviewed selection.
Running `prune` without a selector shows help and deletes nothing. Independent
failures do not stop other selected entries; any failure makes the command
exit nonzero and retain the records needed for recovery.

An unreadable entry can be pruned by its ID, after the same confirmation, when
its manifest still reads, its paths match its name, and everything it kept is
inside its own trash folder. Otherwise `prune` refuses and names the folder to
inspect and remove by hand. `--older-than` and `--all` never include
unreadable entries.

If removal, restore, or prune is interrupted, run `wineo validate` to inspect
the pending work and `wineo validate --fix` to recover it. Ordinary commands
block conflicting work until recovery; Wineo does not recover it silently.
Recovery rolls back unfinished removal and resumes unfinished restore or
prune. Partially pruned entries are not restorable. Small host-state recovery
markers keep pending operations visible if their trash metadata storage is
unavailable; reconnect that storage before recovering.

An interruption before metadata-copy staging ownership is recorded can leave
an empty `.wineo-stage-*` directory. Recovery leaves unowned staging directories
alone rather than risk deleting unrelated data.

Trash records verify saved files and directories by inode, creation time, and
the filesystem's statfs ID. Device numbers and Linux mount IDs can change
across reboots (btrfs gives each subvolume an anonymous device number when it
mounts), so a change in either doesn't invalidate an entry while those three
still match. The statfs ID also tells a btrfs snapshot from its source, which
shares its inodes and creation times. Where creation time or the statfs ID is
unavailable, including entries written before wineo recorded the statfs ID,
the device must match, and without creation time the mount ID too. So on a
filesystem with no creation times, such as some FUSE mounts, a reboot that
changes the mount ID makes an entry fail its check, and a new prefix that
reuses the old one's inode at the same path can pass as the original.

On a Mac the statfs ID is only the number the disk got when it was mounted,
so it changes when an external disk is unplugged and plugged back in. On an
APFS disk, wineo therefore checks a saved record by inode and creation time
alone, and a replugged disk keeps its trash. The disk's format is read each
time and never saved. On HFS+, exFAT, and network shares a Mac keeps the
full check, so there a trash entry can still fail its check after the disk
is replugged. A folder with no creation time keeps the full check too, and
so does the review of a [leftover prefix](#removing-a-leftover-prefix),
which compares what it saw a moment ago and saves nothing: after a replug it
asks you to review again.

These checks catch a replaced or moved folder, a reboot, and a btrfs snapshot.
They don't try to tell apart a byte-for-byte clone of a whole filesystem, such
as an ext4 disk image mounted where the original was: it keeps the
filesystem's UUID, so its statfs ID, inodes, and creation times all match.
Such a clone carries its own copy of the trash folder, so its entries describe
its own files. The same goes for a copy of a whole APFS disk on a Mac, which
keeps its inodes and creation times. Nor do they guard against another program deliberately
swapping paths while wineo works.
Listing trash does not rewrite its manifests. Restore, prune, and recovery keep
their identity, content, and current mount-boundary checks.

Trash payloads stay on their existing filesystems; Wineo will not copy a large
prefix across filesystems to trash it. Portable trash moves with its folder
only on the same filesystem. Finish pending recovery and restore or prune
portable trash before relocating the folder across filesystems. `portable copy`
copies the active environment, not its trash history. Shared-prefix checks
only discover registrations in the selected storage root, so they cannot find
idle registrations in other roots.
