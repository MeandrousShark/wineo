//! One app at a time (plan 0063): the first launch for a root owns a session
//! bus name and serves `Show` on it, and a later launch for the same root
//! calls that and exits instead of opening a second app. macOS has no
//! session bus, so there the owner holds a lock file and answers `Show` on
//! a socket instead (plan 0078).

#[cfg(target_os = "linux")]
mod bus;
#[cfg(any(target_os = "macos", test))]
mod socket;

use std::os::unix::ffi::OsStrExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use iced::futures::{SinkExt, Stream};
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, oneshot, watch};
use wineo_core::paths::{Paths, Root};

use crate::Message;

/// The name for the default root. Any other root appends `_` and its hash.
#[cfg(target_os = "linux")]
pub(crate) const NAME: &str = "io.github.MeandrousShark.wineo.Gui";

/// How long the first `Show` call may go unanswered, say by an owner that's
/// stuck. A launch waits at most this plus `RELEASE_WAIT`.
const SHOW_WAIT: Duration = Duration::from_secs(2);
/// After a `Show` that failed, how long to keep trying for a name an exiting
/// owner is about to let go before starting without it.
const RELEASE_WAIT: Duration = Duration::from_secs(3);
const RETRY: Duration = Duration::from_millis(50);

/// The bus name for the root `paths` points at, so two roots stay two apps.
#[cfg(target_os = "linux")]
pub(crate) fn bus_name(paths: &Paths) -> String {
    match root_hash(paths) {
        None => NAME.to_owned(),
        Some(short) => format!("{NAME}_{short}"),
    }
}

/// A short hash of the root `paths` points at, or None for the default
/// root, which keeps its plain name.
fn root_hash(paths: &Paths) -> Option<String> {
    // A fixed algorithm, so the name stays the same across builds. The tag
    // keeps a portable folder from sharing a name with the same path as a
    // config or data dir, and the NUL separators keep two dirs from running
    // into each other.
    let mut hash = Sha256::new();
    match paths.root() {
        Root::Default => return None,
        Root::Portable(root) => {
            hash.update(b"portable\0");
            hash.update(root.as_os_str().as_bytes());
        }
        Root::Dirs { config, data } => {
            hash.update(b"dirs\0");
            hash.update(config.as_os_str().as_bytes());
            hash.update(b"\0");
            hash.update(data.as_os_str().as_bytes());
        }
    }
    let digest = hash.finalize();
    Some(
        digest[..6]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

/// What a launch found on the bus.
#[derive(Debug)]
pub(crate) enum Claim {
    /// This launch owns the name and serves `Show`.
    Owner(Instance),
    /// Another app for this root took the `Show`, so this launch exits.
    Shown,
    /// No bus, or an owner that never answered: the app runs on its own.
    Alone,
}

/// The owner's side: the `Show` calls it gets and the way out.
#[derive(Debug, Clone)]
pub(crate) struct Instance {
    shows: watch::Receiver<u64>,
    leaving: Arc<AtomicBool>,
    release: mpsc::UnboundedSender<oneshot::Sender<()>>,
}

impl Instance {
    /// From now on a `Show` is refused, so a launch that calls it waits for
    /// the name instead of trusting an app on its way out.
    pub(crate) fn refuse_shows(&self) {
        self.leaving.store(true, Ordering::SeqCst);
    }

    /// Refuses shows and lets the name go. The future ends once the bus has
    /// taken it back, or at once if the bus thread is gone.
    pub(crate) fn leave(&self) -> impl Future<Output = ()> + use<> {
        self.refuse_shows();
        let (done, released) = oneshot::channel();
        let sent = self.release.send(done).is_ok();
        async move {
            if sent {
                let _ = released.await;
            }
        }
    }

    pub(crate) fn shows(&self) -> Shows {
        Shows(self.shows.clone())
    }
}

/// Claims the name for `paths`' root on the session bus. A second launch
/// shows the first app's window and gets `Shown`. Blocks until the bus has
/// answered; the bus side then lives on a thread of its own, so a runtime
/// stuck on the way out can't hold the name.
#[cfg(target_os = "linux")]
pub(crate) fn claim(paths: &Paths) -> Claim {
    let name = bus_name(paths);
    decide(move |decided| bus::serve(name, decided))
}

/// Claims `paths`' root with its lock file and socket, as `claim` does with
/// a bus name on Linux.
#[cfg(target_os = "macos")]
pub(crate) fn claim(paths: &Paths) -> Claim {
    socket::claim(
        paths,
        std::env::var_os("TMPDIR").as_deref(),
        socket::CHECK_EVERY,
    )
}

/// Runs `serve` on a thread of its own, with a runtime of its own, and
/// returns the claim it sends. The thread then goes on serving.
fn decide<F, Serve>(serve: F) -> Claim
where
    F: FnOnce(std::sync::mpsc::Sender<Claim>) -> Serve + Send + 'static,
    Serve: Future<Output = ()>,
{
    let (decided, decision) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("single-instance".to_owned())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                let _ = decided.send(Claim::Alone);
                return;
            };
            runtime.block_on(serve(decided));
        });
    if spawned.is_err() {
        return Claim::Alone;
    }
    decision.recv().unwrap_or(Claim::Alone)
}

/// The `Show` calls as a subscription. Its identity never changes, so it
/// runs once for as long as it's subscribed.
pub(crate) struct Shows(watch::Receiver<u64>);

impl std::hash::Hash for Shows {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        "single-instance".hash(state);
    }
}

pub(crate) fn shows(shows: &Shows) -> impl Stream<Item = Message> + use<> {
    let mut receiver = shows.0.clone();
    iced::stream::channel(1, async move |mut output| {
        while receiver.changed().await.is_ok() {
            if output.send(Message::Show).await.is_err() {
                return;
            }
        }
        std::future::pending::<()>().await;
    })
}

#[cfg(test)]
pub(crate) mod tests;
