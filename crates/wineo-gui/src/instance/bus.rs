//! The session bus side of a claim on Linux.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::sync::{mpsc, watch};

use super::{Claim, Instance, RELEASE_WAIT, RETRY, SHOW_WAIT};

const PATH: &str = "/io/github/MeandrousShark/wineo/Gui";
const INTERFACE: &str = "io.github.MeandrousShark.wineo.Gui";

/// How long connecting to the bus may take before the app starts without it.
const CONNECT_WAIT: Duration = Duration::from_secs(5);

struct Server {
    shows: watch::Sender<u64>,
    leaving: Arc<AtomicBool>,
}

#[zbus::interface(name = "io.github.MeandrousShark.wineo.Gui")]
impl Server {
    /// Shows the window, as the user asking for it.
    async fn show(&self) -> zbus::fdo::Result<()> {
        if self.leaving.load(Ordering::SeqCst) {
            return Err(zbus::fdo::Error::Failed("wineo is quitting".to_owned()));
        }
        self.shows.send_modify(|count| *count += 1);
        Ok(())
    }
}

pub(super) async fn serve(name: String, decided: std::sync::mpsc::Sender<Claim>) {
    let (shows, shown) = watch::channel(0);
    let leaving = Arc::new(AtomicBool::new(false));
    let server = Server {
        shows,
        leaving: leaving.clone(),
    };
    let Some(connection) = connect(server).await else {
        let _ = decided.send(Claim::Alone);
        return;
    };
    match take_name(&connection, &name).await {
        Taken::Owner => {}
        Taken::Shown => {
            let _ = decided.send(Claim::Shown);
            return;
        }
        Taken::Alone => {
            let _ = decided.send(Claim::Alone);
            return;
        }
    }
    let (release, mut releases) = mpsc::unbounded_channel();
    let instance = Instance {
        shows: shown,
        leaving,
        release,
    };
    if decided.send(Claim::Owner(instance)).is_err() {
        return;
    }
    // Every Instance gone means the app is too, and dropping the connection
    // gives the name back as well.
    if let Some(done) = releases.recv().await {
        let _ = connection.release_name(name.as_str()).await;
        let _ = done.send(());
    }
}

/// A connection that already serves `Show`, so a launch that finds the name
/// taken never calls an owner that can't answer yet.
async fn connect(server: Server) -> Option<zbus::Connection> {
    let build = async {
        zbus::connection::Builder::session()
            .ok()?
            .serve_at(PATH, server)
            .ok()?
            .build()
            .await
            .ok()
    };
    tokio::time::timeout(CONNECT_WAIT, build)
        .await
        .ok()
        .flatten()
}

enum Taken {
    Owner,
    Shown,
    Alone,
}

async fn take_name(connection: &zbus::Connection, name: &str) -> Taken {
    let Ok(bus) = zbus::fdo::DBusProxy::new(connection).await else {
        return Taken::Alone;
    };
    // Never ReplaceExisting or AllowReplacement: the first app keeps it.
    let flags = zbus::fdo::RequestNameFlags::DoNotQueue.into();
    let request = async || match connection.request_name_with_flags(name, flags).await {
        Ok(_) => Some(true),
        Err(zbus::Error::NameTaken) => Some(false),
        Err(_) => None,
    };
    match request().await {
        Some(true) => return Taken::Owner,
        Some(false) => {}
        None => return Taken::Alone,
    }
    let mut shown_to = owner(&bus, name).await;
    if let Some(owner) = &shown_to
        && call_show(connection, owner, SHOW_WAIT).await
    {
        return Taken::Shown;
    }
    // The owner is leaving or stuck. One that's leaving lets go soon, so the
    // name is polled; only a new owner, a launch that won meanwhile, is
    // asked to show again, with what's left of the wait.
    let deadline = tokio::time::Instant::now() + RELEASE_WAIT;
    loop {
        tokio::time::sleep(RETRY).await;
        match request().await {
            Some(true) => return Taken::Owner,
            Some(false) => {}
            None => return Taken::Alone,
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return Taken::Alone;
        }
        let current = owner(&bus, name).await;
        if current.is_some() && current != shown_to {
            shown_to = current;
            if let Some(owner) = &shown_to
                && call_show(connection, owner, deadline - now).await
            {
                return Taken::Shown;
            }
        }
    }
}

/// The unique name that owns `name` now, if any.
async fn owner(bus: &zbus::fdo::DBusProxy<'_>, name: &str) -> Option<String> {
    let name = zbus::names::BusName::try_from(name).ok()?;
    let owner = bus.get_name_owner(name).await.ok()?;
    Some(owner.to_string())
}

/// Calls `Show` on the unique name `owner`, so the answer comes from the
/// owner just looked up and not one that took the name since.
async fn call_show(connection: &zbus::Connection, owner: &str, wait: Duration) -> bool {
    let call = connection.call_method(Some(owner), PATH, Some(INTERFACE), "Show", &());
    matches!(tokio::time::timeout(wait, call).await, Ok(Ok(_)))
}
