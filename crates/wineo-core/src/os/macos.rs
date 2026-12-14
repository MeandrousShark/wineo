//! macOS: file identities from `fstat`, and placeholder process calls that
//! report every process as unknown, so nothing is signalled by a group it
//! can't prove it owns. The real process layer replaces them.

use std::convert::Infallible;
use std::io;
use std::path::Path;
use std::process::Child;
use std::time::Duration;

use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;

use super::{Birth, ProcRead};
use crate::cancel::Token;

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "process details aren't read on macOS yet",
    )
}

/// Without a boot id no identity can be recorded, so every recorded group
/// reads as `Unknown`.
pub(crate) fn boot_id() -> io::Result<String> {
    Err(unsupported())
}

pub(crate) fn read_stat(_pid: u32) -> ProcRead {
    ProcRead::Unknown
}

/// macOS doesn't write core files by default, and lowering a child's limit
/// would need `prlimit`, which it lacks.
pub(crate) fn quiet_core_dumps(_pid: u32) -> io::Result<()> {
    Ok(())
}

pub(crate) fn group_exists(_group: u32) -> Option<bool> {
    None
}

pub(crate) fn group_has_live_members(_group: u32) -> Option<bool> {
    None
}

pub(crate) fn pids_maybe_in(_group: u32) -> Option<Vec<u32>> {
    None
}

/// A group member that could be signalled safely. None can be opened yet, so
/// a group's members are always unknown.
pub(crate) struct Member(Infallible);

impl Member {
    pub(crate) fn open(_pid: u32, _start_time: u64, _group: u32) -> io::Result<Option<Self>> {
        Err(unsupported())
    }

    pub(crate) fn exited(&self) -> io::Result<bool> {
        match self.0 {}
    }

    pub(crate) fn signal(&self, _signal: rustix::process::Signal) -> io::Result<bool> {
        match self.0 {}
    }
}

/// No wake source opens, so a stop polls instead.
pub(crate) struct Wake(Infallible);

impl Wake {
    pub(crate) fn open(_leader: &Child, _token: &Token) -> io::Result<Self> {
        Err(unsupported())
    }

    pub(crate) fn wait(&self, _watch_exit: bool, _timeout: Option<Duration>) -> io::Result<()> {
        match self.0 {}
    }
}

/// `O_EVTONLY`, which rustix doesn't name: an open for watching only, which
/// needs no read permission and doesn't keep the volume from unmounting.
const EVTONLY: OFlags = OFlags::from_bits_retain(0x8000);

/// Opens `path` only to read what it is, which needs no read permission and
/// can't block on a FIFO. With `follow` false, a final symlink is opened
/// itself.
pub(crate) fn open_identity(path: &Path, follow: bool) -> rustix::io::Result<OwnedFd> {
    let mut flags = EVTONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    if !follow {
        flags |= OFlags::SYMLINK;
    }
    rustix::fs::open(path, flags, Mode::empty())
}

/// macOS has no bind mounts, so each mount has its own device, which stands
/// in for the mount ID.
pub(crate) fn mount_and_birth(
    _fd: impl AsFd,
    stat: &rustix::fs::Stat,
) -> io::Result<(Option<u64>, Option<Birth>)> {
    Ok((Some(device(stat)), birth_of(stat)))
}

pub(crate) fn birth(_fd: impl AsFd, stat: &rustix::fs::Stat) -> io::Result<Option<Birth>> {
    Ok(birth_of(stat))
}

/// Filesystems without creation times (FAT, NFS, SMB) report zero, which
/// would match any other file's zero, so it counts as no birth time, as a
/// missing btime does on Linux.
fn birth_of(stat: &rustix::fs::Stat) -> Option<Birth> {
    let birth = (stat.st_birthtime, stat.st_birthtime_nsec as u32);
    (birth != (0, 0)).then_some(birth)
}

/// Reflinks (`clonefile`) aren't used yet. `OPNOTSUPP` is what callers take
/// as "copy instead".
pub(crate) fn reflink(_output: impl AsFd, _input: impl AsFd) -> rustix::io::Result<()> {
    Err(Errno::OPNOTSUPP)
}

/// macOS has no `syncfs`, and `F_FULLFSYNC` covers only its own descriptor,
/// so whatever wrote under `path` has already flushed each file and folder
/// (`sync_written`). This flushes `path` and every ancestor it can open,
/// which hold the rename that published it and any folders made for it,
/// skipping one it can't (EACCES or EPERM), then the drive's cache once for
/// all of it.
pub(crate) fn sync_filesystem(path: &Path, fd: impl AsFd) -> rustix::io::Result<()> {
    rustix::fs::fsync(&fd)?;
    for ancestor in path.ancestors().skip(1) {
        let ancestor = if ancestor.as_os_str().is_empty() {
            Path::new(".")
        } else {
            ancestor
        };
        let dir = match rustix::fs::open(
            ancestor,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(dir) => dir,
            // A folder wineo can write in but not read can't be opened to
            // flush. The copy is already published by now, so failing would
            // report an error for a copy that's in place; it's skipped.
            Err(Errno::ACCESS | Errno::PERM) => continue,
            Err(err) => return Err(err),
        };
        rustix::fs::fsync(&dir)?;
    }
    rustix::fs::fcntl_fullfsync(fd)
}

/// Flushes a file or folder wineo just wrote under something it will pass to
/// `sync_filesystem`, which can't reach the files inside on macOS. A plain
/// `fsync`: the drive's cache is flushed once, at the end.
pub(crate) fn sync_written(path: &Path) -> io::Result<()> {
    let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::CLOEXEC, Mode::empty())?;
    rustix::fs::fsync(&fd)?;
    Ok(())
}

/// The type in a `stat`'s mode, whose width differs between systems.
pub(crate) fn file_type(stat: &rustix::fs::Stat) -> rustix::fs::FileType {
    rustix::fs::FileType::from_raw_mode(stat.st_mode)
}

/// A `stat`'s device number, which is signed on macOS. Sign-extended as
/// std's `MetadataExt::dev()` does, since callers compare the two.
pub(crate) fn device(stat: &rustix::fs::Stat) -> u64 {
    stat.st_dev as u64
}

/// Permission bits as a `Mode`. The raw mode is 16 bits on macOS, which
/// holds every permission bit.
pub(crate) fn mode(bits: u32) -> rustix::fs::Mode {
    rustix::fs::Mode::from_raw_mode(bits as rustix::fs::RawMode)
}
