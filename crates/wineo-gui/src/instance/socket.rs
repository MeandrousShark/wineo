//! The claim without a session bus, for macOS (plan 0078): the owner holds
//! `HOST_STATE/.locks/gui-KEY.lock` for as long as it's the owner and
//! answers `Show` on `TMPDIR/wineo-gui-KEY.sock`. The socket lives in the
//! temp dir because a socket path must fit macOS's 104 bytes, which a
//! portable root's state folder may not. Linux builds it only for tests.

use std::fs::{self, File};
use std::io;
use std::os::unix::fs::MetadataExt;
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

/// The lock file and socket for `paths`' root, with the socket in `temp`.
/// None when the socket's path is too long to bind.
pub(super) fn places(paths: &Paths, temp: &Path) -> Option<(PathBuf, PathBuf)> {
    let key = super::root_hash(paths).unwrap_or_else(|| "default".to_owned());
    let socket = temp.join(format!("wineo-gui-{key}.sock"));
    std::os::unix::net::SocketAddr::from_pathname(&socket).ok()?;
    Some((paths.gui_instance_lock(&key), socket))
}

/// Claims `paths`' root, with its socket in `temp`. A path too long for a
/// socket runs the app on its own.
pub(super) fn claim(paths: &Paths, temp: &Path) -> Claim {
    let Some((lock, socket)) = places(paths, temp) else {
        return Claim::Alone;
    };
    super::decide(move |decided| serve(lock, socket, decided))
}

/// The owner's lock and the socket it listens on.
struct Owned {
    /// Only held: the flock goes with it.
    _lock: File,
    listener: UnixListener,
}

enum Taken {
    Owner(Owned),
    Shown,
    Alone,
}

async fn serve(lock: PathBuf, socket: PathBuf, decided: std::sync::mpsc::Sender<Claim>) {
    let owned = match take(&lock, &socket).await {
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
            }
        }
    } else {
        None
    };
    // While the lock is still held, so the socket can only be this app's.
    let _ = fs::remove_file(&socket);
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
/// polled, and only a new owner's socket is asked to show again.
async fn take(lock: &Path, socket: &Path) -> Taken {
    match own(lock, socket) {
        Ok(Some(owned)) => return Taken::Owner(owned),
        Ok(None) => {}
        Err(_) => return Taken::Alone,
    }
    let mut shown_to = identity(socket);
    if shown_to.is_some() && ask(socket, SHOW_WAIT).await {
        return Taken::Shown;
    }
    let deadline = tokio::time::Instant::now() + RELEASE_WAIT;
    loop {
        tokio::time::sleep(RETRY).await;
        match own(lock, socket) {
            Ok(Some(owned)) => return Taken::Owner(owned),
            Ok(None) => {}
            Err(_) => return Taken::Alone,
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Taken::Alone;
        }
        let current = identity(socket);
        if current.is_some() && current != shown_to {
            shown_to = current;
            if ask(socket, deadline - now).await {
                return Taken::Shown;
            }
        }
    }
}

/// Takes the lock without waiting and listens, or None when another app
/// holds it.
fn own(lock: &Path, socket: &Path) -> io::Result<Option<Owned>> {
    if let Some(dir) = lock.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock)?;
    match flock(&file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => {}
        Err(rustix::io::Errno::WOULDBLOCK) => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    // Left by an owner that never got to leave, say one that was killed.
    match fs::remove_file(socket) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let listener = UnixListener::bind(socket)?;
    Ok(Some(Owned {
        _lock: file,
        listener,
    }))
}

/// Which socket file is there now. Each owner binds a new one, so a change
/// means a new owner to ask.
fn identity(socket: &Path) -> Option<(u64, u64, i64, i64)> {
    let meta = fs::symlink_metadata(socket).ok()?;
    Some((meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()))
}

/// Asks the app on `socket` to show itself, within `wait`.
async fn ask(socket: &Path, wait: Duration) -> bool {
    let asking = async {
        let mut stream = UnixStream::connect(socket).await.ok()?;
        stream.write_all(SHOW).await.ok()?;
        let mut reply = [0; SHOWN.len()];
        stream.read_exact(&mut reply).await.ok()?;
        Some(reply == SHOWN)
    };
    matches!(tokio::time::timeout(wait, asking).await, Ok(Some(true)))
}
