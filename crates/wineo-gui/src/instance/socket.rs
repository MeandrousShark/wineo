//! The claim without a session bus, for macOS (plan 0078): the owner holds
//! `HOST_STATE/.locks/gui-KEY.lock` for as long as it's the owner, answers
//! `Show` on `TMPDIR/wineo-gui-KEY.sock`, and writes that socket's path into
//! the lock file, where a later launch looks it up. The socket lives in the
//! temp dir because a socket path must fit macOS's 104 bytes, which a
//! portable root's state folder may not. Linux builds it only for tests.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, watch};
use wineo_core::paths::Paths;

use super::{Claim, Instance, RELEASE_WAIT, RETRY, SHOW_WAIT};

const SHOW: &[u8] = b"show\n";
const SHOWN: &[u8] = b"ok\n";
const REFUSED: &[u8] = b"no\n";

/// How often the owner checks that its socket is still there, since macOS
/// clears old files out of the temp dir.
pub(super) const CHECK_EVERY: Duration = Duration::from_secs(60);

/// A socket file as one owner bound it: a new owner binds a new one.
type Identity = (u64, u64, i64, i64);

/// The temp dir `var` (`TMPDIR`) names, if an owner may put its socket
/// there: set, absolute, and a folder of this user's that nobody else can
/// write to, as macOS's own per-user temp dir is.
pub(super) fn socket_dir(var: Option<&OsStr>) -> Option<PathBuf> {
    let dir = Path::new(var?);
    (dir.is_absolute() && private_dir(dir)).then(|| dir.to_owned())
}

fn private_dir(dir: &Path) -> bool {
    fs::metadata(dir)
        .is_ok_and(|meta| meta.is_dir() && meta.uid() == user() && meta.mode() & 0o022 == 0)
}

fn user() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// A socket of this user's, the only thing a launch connects to or an
/// owner replaces.
fn users_socket(meta: &fs::Metadata) -> bool {
    meta.file_type().is_socket() && meta.uid() == user()
}

/// The lock file for `paths`' root, and the socket its owner would bind in
/// `dir`. No socket without a dir, or when its path is too long to bind.
pub(super) fn places(paths: &Paths, dir: Option<&Path>) -> (PathBuf, Option<PathBuf>) {
    let key = super::root_hash(paths).unwrap_or_else(|| "default".to_owned());
    let socket = dir
        .map(|dir| dir.join(format!("wineo-gui-{key}.sock")))
        .filter(|socket| std::os::unix::net::SocketAddr::from_pathname(socket).is_ok());
    (paths.gui_instance_lock(&key), socket)
}

/// Claims `paths`' root, with its socket in the temp dir `temp` names. A
/// launch that would own the root but has no socket to listen on runs the
/// app on its own; one that finds an owner asks it wherever its socket is.
/// The owner checks its socket every `check_every`.
pub(super) fn claim(paths: &Paths, temp: Option<&OsStr>, check_every: Duration) -> Claim {
    let dir = socket_dir(temp);
    let (lock, socket) = places(paths, dir.as_deref());
    super::decide(move |decided| serve(lock, socket, check_every, decided))
}

/// The owner's lock and the socket it listens on.
struct Owned {
    lock: File,
    socket: PathBuf,
    listener: UnixListener,
    bound: Identity,
}

enum Taken {
    Owner(Owned),
    Shown,
    Alone,
}

async fn serve(
    lock: PathBuf,
    socket: Option<PathBuf>,
    check_every: Duration,
    decided: std::sync::mpsc::Sender<Claim>,
) {
    let mut owned = match take(&lock, socket.as_deref()).await {
        Taken::Owner(owned) => owned,
        Taken::Shown => {
            let _ = decided.send(Claim::Shown);
            return;
        }
        Taken::Alone => {
            let _ = decided.send(Claim::Alone);
            return;
        }
    };
    let (shows, shown) = watch::channel(0);
    let shows = Arc::new(shows);
    let leaving = Arc::new(AtomicBool::new(false));
    let (release, mut releases) = mpsc::unbounded_channel();
    let instance = Instance {
        shows: shown,
        leaving: leaving.clone(),
        release,
    };
    let done = if decided.send(Claim::Owner(instance)).is_ok() {
        let mut check =
            tokio::time::interval_at(tokio::time::Instant::now() + check_every, check_every);
        check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // Every Instance gone means the app is too, which lets go as well.
        loop {
            tokio::select! {
                done = releases.recv() => break done,
                accepted = owned.listener.accept() => match accepted {
                    Ok((stream, _)) => {
                        tokio::spawn(answer(stream, shows.clone(), leaving.clone()));
                    }
                    // Say out of descriptors: wait rather than spin.
                    Err(_) => tokio::time::sleep(RETRY).await,
                },
                _ = check.tick() => {
                    // Gone or replaced, so no launch can reach this app. A
                    // folder that stopped being private gets no new socket,
                    // since launches would refuse to connect there anyway.
                    if identity(&owned.socket) != Some(owned.bound)
                        && owned.socket.parent().is_some_and(private_dir)
                        && let Ok((listener, bound)) = listen(&owned.lock, &owned.socket)
                    {
                        owned.listener = listener;
                        owned.bound = bound;
                    }
                }
            }
        }
    } else {
        None
    };
    // While the lock is still held, so the socket can only be this app's.
    if identity(&owned.socket) == Some(owned.bound) {
        let _ = fs::remove_file(&owned.socket);
    }
    drop(owned);
    if let Some(done) = done {
        let _ = done.send(());
    }
}

/// Answers one launch's `Show`, unless the app is leaving.
async fn answer(mut stream: UnixStream, shows: Arc<watch::Sender<u64>>, leaving: Arc<AtomicBool>) {
    let mut asked = [0; SHOW.len()];
    let read = tokio::time::timeout(SHOW_WAIT, stream.read_exact(&mut asked)).await;
    if !matches!(read, Ok(Ok(_))) || asked != SHOW {
        return;
    }
    let reply = if leaving.load(Ordering::SeqCst) {
        REFUSED
    } else {
        shows.send_modify(|count| *count += 1);
        SHOWN
    };
    let _ = tokio::time::timeout(SHOW_WAIT, stream.write_all(reply)).await;
}

/// Takes the lock, or asks the app that holds it to show itself. Works like
/// the bus's `take_name`: one that's leaving lets go soon, so the lock is
/// polled, and a socket that took the question and never answered isn't
/// asked again; only a new owner's is.
async fn take(lock: &Path, socket: Option<&Path>) -> Taken {
    match own(lock, socket) {
        Tried::Owned(owned) => return Taken::Owner(owned),
        Tried::Held => {}
        Tried::Failed => return Taken::Alone,
    }
    let mut reached = None;
    if ask_owner(lock, &mut reached, SHOW_WAIT).await {
        return Taken::Shown;
    }
    let deadline = tokio::time::Instant::now() + RELEASE_WAIT;
    loop {
        tokio::time::sleep(RETRY).await;
        match own(lock, socket) {
            Tried::Owned(owned) => return Taken::Owner(owned),
            Tried::Held => {}
            Tried::Failed => return Taken::Alone,
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Taken::Alone;
        }
        if ask_owner(lock, &mut reached, deadline - now).await {
            return Taken::Shown;
        }
    }
}

enum Tried {
    Owned(Owned),
    /// Another app holds the lock.
    Held,
    /// The lock or the socket failed, so the app runs on its own.
    Failed,
}

/// Takes the lock without waiting and listens on `socket`.
fn own(lock: &Path, socket: Option<&Path>) -> Tried {
    let taken = (|| {
        if let Some(dir) = lock.parent() {
            fs::create_dir_all(dir)?;
        }
        // Not truncated: only the owner rewrites what it holds.
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock)?;
        match flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(file)),
            Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
            Err(error) => Err(io::Error::from(error)),
        }
    })();
    let file = match taken {
        Ok(Some(file)) => file,
        Ok(None) => return Tried::Held,
        Err(_) => return Tried::Failed,
    };
    let Some(socket) = socket else {
        return Tried::Failed;
    };
    match listen(&file, socket) {
        Ok((listener, bound)) => Tried::Owned(Owned {
            lock: file,
            socket: socket.to_owned(),
            listener,
            bound,
        }),
        Err(_) => Tried::Failed,
    }
}

/// Listens on `socket`, owner-only, and writes its path into `lock` for
/// launches to find. Something there that isn't a socket of this user's is
/// left alone, and the listen fails.
fn listen(lock: &File, socket: &Path) -> io::Result<(UnixListener, Identity)> {
    match fs::symlink_metadata(socket) {
        // Left by an owner that never got to leave, say one that was killed.
        Ok(meta) if users_socket(&meta) => match fs::remove_file(socket) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        },
        Ok(_) => return Err(io::Error::other("something else is at the socket's path")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let listener = UnixListener::bind(socket)?;
    fs::set_permissions(socket, fs::Permissions::from_mode(0o600))?;
    let bound = identity(socket).ok_or_else(|| io::Error::other("the socket went away"))?;
    let mut line = socket.as_os_str().as_bytes().to_vec();
    line.push(b'\n');
    lock.set_len(0)?;
    lock.write_all_at(&line, 0)?;
    Ok((listener, bound))
}

/// The socket the owner wrote into `lock`, if it's one of this user's in a
/// folder nobody else can write to.
fn owner_socket(lock: &Path) -> Option<PathBuf> {
    let text = fs::read(lock).ok()?;
    // Without its newline, the owner is still writing it.
    let socket = Path::new(OsStr::from_bytes(text.strip_suffix(b"\n")?));
    if !socket.is_absolute() || !private_dir(socket.parent()?) {
        return None;
    }
    users_socket(&fs::symlink_metadata(socket).ok()?).then(|| socket.to_owned())
}

/// Which socket file is at `socket` now.
fn identity(socket: &Path) -> Option<Identity> {
    let meta = fs::symlink_metadata(socket).ok()?;
    Some((meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()))
}

/// Asks the owner named in `lock` to show itself, within `wait`, unless its
/// socket is the one `reached` last time. A connection that fails isn't
/// counted as reaching it, so a socket still starting to listen is asked
/// again.
async fn ask_owner(lock: &Path, reached: &mut Option<Identity>, wait: Duration) -> bool {
    let Some(socket) = owner_socket(lock) else {
        return false;
    };
    let Some(current) = identity(&socket) else {
        return false;
    };
    if *reached == Some(current) {
        return false;
    }
    let asking = async {
        let Ok(mut stream) = UnixStream::connect(&socket).await else {
            return false;
        };
        *reached = Some(current);
        if stream.write_all(SHOW).await.is_err() {
            return false;
        }
        let mut reply = [0; SHOWN.len()];
        stream.read_exact(&mut reply).await.is_ok() && reply == SHOWN
    };
    tokio::time::timeout(wait, asking).await.unwrap_or(false)
}
