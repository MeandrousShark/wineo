use std::time::{Duration, Instant};

use wineo_core::cancel::Token;
use wineo_core::config::GlobalConfig;
use wineo_core::download::{Client, Progress, Provider, Release, Transport};
use wineo_core::paths::Paths;

use crate::language::{Saying, tr};

/// Throttles progress so a fast download doesn't flood the UI in the new, Heroic,
/// and checkup flows. Backdating lets the first Downloading event through immediately.
pub(crate) fn install<T: Transport>(
    client: &Client<T>,
    paths: &Paths,
    global: &GlobalConfig,
    release: &Release,
    token: &Token,
    interval: Duration,
    mut progress_line: impl FnMut(Saying),
) -> anyhow::Result<std::path::PathBuf> {
    let mut throttle = Throttle::new(interval);
    client.install(paths, global, release, token, |progress| {
        if throttle.pass(&progress) {
            progress_line(download_line(release.provider, progress));
        }
    })
}

/// Lets every step through but holds Downloading to one per interval.
pub(crate) struct Throttle {
    interval: Duration,
    last: Instant,
}

impl Throttle {
    /// Backdated, so the first Downloading goes through at once.
    pub(crate) fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: Instant::now() - interval,
        }
    }

    pub(crate) fn pass(&mut self, progress: &Progress) -> bool {
        let now = Instant::now();
        if matches!(progress, Progress::Downloading { .. })
            && now.duration_since(self.last) < self.interval
        {
            return false;
        }
        self.last = now;
        true
    }
}

/// Where a download is, for a page to word when it draws.
pub(crate) fn download_line(provider: Provider, progress: Progress) -> Saying {
    Saying::said(move || sentence(provider, &progress))
}

fn sentence(provider: Provider, progress: &Progress) -> String {
    match progress {
        Progress::Downloading { received, total } => tr!(
            "downloads-progress-downloading",
            provider = provider.to_string(),
            received = crate::size::format_bytes(*received),
            total = crate::size::format_bytes(*total)
        ),
        Progress::Verifying => tr!(
            "downloads-progress-verifying",
            provider = provider.to_string()
        ),
        Progress::Extracting => {
            tr!(
                "downloads-progress-extracting",
                provider = provider.to_string()
            )
        }
        Progress::Installed(path) => {
            tr!("downloads-installed-in", path = path.display().to_string())
        }
        Progress::AlreadyInstalled(path) => {
            tr!("downloads-already-in", path = path.display().to_string())
        }
    }
}
