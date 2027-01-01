//! The periodic library, trash, and Art page rescan. Every message rebuilds
//! and redraws the whole window, so a rescan only reaches `update` when its
//! result differs from what the app shows.

use crate::language::Saying;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use iced::futures::Stream;
use wineo_core::environment::Observed;
use wineo_core::library::{self as saved, Problem};
use wineo_core::paths::Paths;
use wineo_core::steam::Discovery;
use wineo_core::text::Message as CoreMessage;

use crate::art_page::{self, EnvironmentIdentity};
use crate::library::{Card, Loaded, load_library_caching};
use crate::presets::List;
use crate::sidebar::TrashBadge;
use crate::trash_page::{Snapshot, entry_label};
use crate::{Message, panel_details};
use wineo_core::capabilities::Capabilities;

pub(crate) const INTERVAL: Duration = Duration::from_secs(2);

/// What the app last applied from a library or trash read, whichever path
/// it came from, so the rescan compares against the screen rather than its
/// own last result.
#[derive(Default)]
struct Shown {
    library: Option<Result<Vec<Card>, Saying>>,
    /// `library.toml`'s problem, as last shown.
    problem: Option<Problem>,
    /// Its presets, as last shown.
    presets: List,
    /// `[details]`, as last shown.
    lookup: saved::Details,
    /// What's new in Steam, as last applied, for the library nudge to read.
    discovery: Discovery,
    /// The next scan's discovery goes to the app even if it's the same, since
    /// what it proposed hasn't been written.
    discovery_due: bool,
    badge: Option<TrashBadge>,
    /// The trash page's snapshot, with its "removed N ago" labels as of
    /// when it was applied.
    trash: Option<(Result<Snapshot, CoreMessage>, Vec<String>)>,
    /// The open Art page's name, its environment identity, and what it
    /// last loaded.
    art: Option<(String, EnvironmentIdentity, ArtSnapshot)>,
    /// What the panel's game is asked about.
    details_wanted: Option<panel_details::Request>,
    details: Option<Box<panel_details::Read>>,
    revisions: Revisions,
}

type ArtSnapshot = Result<art_page::Snapshot, Saying>;

/// Bumped on every write and when an explicit reload starts, so a scan read
/// before that reload started can't replace its result.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Revisions {
    library: u64,
    trash: u64,
    art: u64,
    details: u64,
}

// The bound on in-flight work: at most one periodic blocking scan runs at a
// time, across subscription restarts, and every explicit reload makes scans
// read before it started stale.
#[derive(Clone, Default)]
pub(crate) struct Watch(Arc<Inner>);

#[derive(Default)]
struct Inner {
    shown: Mutex<Shown>,
    scanning: AtomicBool,
    caches: Mutex<RescanCaches>,
    /// On its own, so an explicit reload can use it while a scan reads.
    genres: wineo_core::details::GenreCache,
}

/// What rescans keep between reads, so a quiet one skips files that didn't
/// change. Held by the `Watch`, so it outlives subscription restarts.
#[derive(Default)]
pub(crate) struct RescanCaches {
    library: saved::Cache,
    stats: wineo_core::stats::Cache,
    appinfo: wineo_core::steam::AppInfoCache,
    /// The app's capability list, which marks the cards a platform can't
    /// run. Unset only in tests that never booted an app.
    capabilities: Option<Capabilities>,
    #[cfg(test)]
    scans: usize,
}

/// Held by the one running scan, released when its read finishes even if
/// the stream that started it is gone.
pub(crate) struct ScanGuard(Watch);

impl Drop for ScanGuard {
    fn drop(&mut self) {
        self.0.0.scanning.store(false, Ordering::Release);
    }
}

impl Watch {
    fn shown(&self) -> std::sync::MutexGuard<'_, Shown> {
        self.0.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// None while an earlier scan is still reading, so a tick skips rather
    /// than queues.
    pub(crate) fn begin_scan(&self) -> Option<ScanGuard> {
        (!self.0.scanning.swap(true, Ordering::AcqRel)).then(|| ScanGuard(self.clone()))
    }

    pub(crate) fn reloading_library(&self) {
        self.shown().revisions.library += 1;
    }

    pub(crate) fn reloading_trash(&self) {
        self.shown().revisions.trash += 1;
    }

    pub(crate) fn revisions(&self) -> Revisions {
        self.shown().revisions
    }

    pub(crate) fn show_library(&self, library: Result<Vec<Card>, Saying>) {
        let mut shown = self.shown();
        shown.library = Some(library);
        shown.revisions.library += 1;
    }

    /// Rereads `library.toml` into the rescan's cache after a write, whether
    /// it saved or not, so the cache never holds a value that wasn't saved.
    /// Blocks while a scan reads, so only worker threads call it.
    pub(crate) fn refresh_library(&self, paths: &Paths) {
        self.0
            .caches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .library
            .refresh(paths);
    }

    /// `refresh_library`, returning `name`'s entry as it is on disk now.
    pub(crate) fn refresh_library_entry(&self, paths: &Paths, name: &str) -> saved::Entry {
        self.0
            .caches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .library
            .refresh(paths)
            .environments
            .get(name)
            .cloned()
            .unwrap_or_default()
    }

    /// `refresh_library` once, returning each of `names`' entries as they
    /// are on disk now, in order, so a batch reads the file once.
    pub(crate) fn refresh_library_entries<'a>(
        &self,
        paths: &Paths,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Vec<saved::Entry> {
        let mut caches = self.0.caches.lock().unwrap_or_else(PoisonError::into_inner);
        let library = caches.library.refresh(paths);
        names
            .into_iter()
            .map(|name| library.environments.get(name).cloned().unwrap_or_default())
            .collect()
    }

    /// Holds the rescan's caches, as a stalled scan would.
    #[cfg(test)]
    pub(crate) fn hold_caches(&self) -> std::sync::MutexGuard<'_, RescanCaches> {
        self.0.caches.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn library_reads(&self) -> usize {
        self.0
            .caches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .library
            .reads()
    }

    /// Every read of the library's genres goes through this.
    pub(crate) fn genres(&self) -> &wineo_core::details::GenreCache {
        &self.0.genres
    }

    pub(crate) fn show_problem(&self, problem: Option<Problem>) {
        self.shown().problem = problem;
    }

    pub(crate) fn show_lookup(&self, lookup: saved::Details) {
        self.shown().lookup = lookup;
    }

    pub(crate) fn show_presets(&self, presets: List) {
        self.shown().presets = presets;
    }

    /// `refresh_library`, returning the presets as they are on disk now,
    /// or None while the file can't be read; see `presets_of`.
    pub(crate) fn refresh_library_presets(&self, paths: &Paths) -> Option<List> {
        let mut caches = self.0.caches.lock().unwrap_or_else(PoisonError::into_inner);
        presets_of(caches.library.refresh(paths))
    }

    pub(crate) fn show_discovery(&self, discovery: Discovery) {
        let mut shown = self.shown();
        shown.discovery = discovery;
        shown.discovery_due = false;
    }

    /// Forgets that `ids` are pending, after they were dismissed, so the next
    /// scan has nothing to report about them.
    pub(crate) fn drop_pending(&self, ids: &[String]) {
        self.shown()
            .discovery
            .pending
            .retain(|game| !ids.contains(&game.app_id));
    }

    /// Has the next scan bring discovery back, so its writes are tried again.
    pub(crate) fn discovery_due(&self) {
        self.shown().discovery_due = true;
    }

    pub(crate) fn show_badge(&self, badge: TrashBadge) {
        let mut shown = self.shown();
        shown.badge = Some(badge);
        shown.revisions.trash += 1;
    }

    pub(crate) fn show_trash(&self, snapshot: Result<Snapshot, CoreMessage>, now: jiff::Timestamp) {
        let labels = labels(&snapshot, now);
        let mut shown = self.shown();
        shown.trash = Some((snapshot, labels));
        shown.revisions.trash += 1;
    }

    pub(crate) fn show_art(&self, name: String, identity: EnvironmentIdentity, art: ArtSnapshot) {
        let mut shown = self.shown();
        shown.art = Some((name, identity, art));
        shown.revisions.art += 1;
    }

    /// The shown Art page took `identity` from a write, which the next
    /// scan compares with.
    pub(crate) fn adopt_art(&self, name: &str, identity: EnvironmentIdentity) {
        let mut shown = self.shown();
        if let Some((shown_name, held, _)) = &mut shown.art
            && shown_name == name
        {
            *held = identity;
        }
    }

    /// The panel shows another game, or none, and reads it itself first.
    pub(crate) fn want_details(&self, request: Option<panel_details::Request>) {
        let mut shown = self.shown();
        shown.details_wanted = request;
        shown.details = None;
        shown.revisions.details += 1;
    }

    pub(crate) fn show_details(&self, read: panel_details::Read) {
        let mut shown = self.shown();
        shown.details = Some(Box::new(read));
        shown.revisions.details += 1;
    }

    pub(crate) fn forget_art(&self) {
        let mut shown = self.shown();
        shown.art = None;
        shown.revisions.art += 1;
    }

    /// Drops the parts of `scan` read before a newer result was shown. The
    /// next scan compares against that result, so no change is lost.
    pub(crate) fn current(&self, mut scan: Scan) -> Scan {
        let now = self.revisions();
        if scan.revisions.library != now.library {
            scan.library = None;
            scan.problem = None;
            scan.presets = None;
            scan.lookup = None;
            scan.discovery = None;
        }
        if scan.revisions.trash != now.trash {
            scan.trash = None;
        }
        if scan.revisions.art != now.art {
            scan.art = None;
        }
        if scan.revisions.details != now.details {
            scan.details = None;
        }
        scan
    }

    /// Keeps only the parts of a scan that differ from what is shown. Nothing
    /// is reported before the app has shown a first result, since its own
    /// first load is still on the way.
    pub(crate) fn changes(&self, scan: Scan, now: jiff::Timestamp) -> Option<Scan> {
        let shown = self.shown();
        let library = scan
            .library
            .filter(|library| shown.library.as_ref().is_some_and(|shown| shown != library));
        let problem = scan
            .problem
            .filter(|problem| shown.library.is_some() && shown.problem != *problem);
        let presets = scan
            .presets
            .filter(|presets| shown.library.is_some() && shown.presets != *presets);
        let lookup = scan
            .lookup
            .filter(|lookup| shown.library.is_some() && shown.lookup != *lookup);
        let discovery = scan.discovery.filter(|discovery| {
            shown.library.is_some() && (shown.discovery_due || shown.discovery != *discovery)
        });
        let trash = scan.trash.filter(|trash| match trash {
            Trash::Badge(badge) => shown.badge.as_ref().is_some_and(|shown| shown != badge),
            Trash::Page(snapshot) => shown.trash.as_ref().is_some_and(|(shown, labels)| {
                !same_snapshot(shown, snapshot) || *labels != self::labels(snapshot, now)
            }),
        });
        let art = scan.art.filter(|art| {
            shown
                .art
                .as_ref()
                .is_some_and(|(name, identity, snapshot)| {
                    *name == art.name
                        && (identity.matches(&art.observed).is_changed()
                            || *snapshot != art.snapshot)
                })
        });
        let details = scan
            .details
            .filter(|details| shown.details.as_ref().is_some_and(|shown| shown != details));
        let changed = library.is_some()
            || problem.is_some()
            || presets.is_some()
            || lookup.is_some()
            || discovery.is_some()
            || trash.is_some()
            || art.is_some()
            || details.is_some();
        changed.then_some(Scan {
            revisions: scan.revisions,
            library,
            problem,
            presets,
            lookup,
            discovery,
            trash,
            art,
            details,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Scan {
    /// What was shown when the read started.
    pub(crate) revisions: Revisions,
    pub(crate) library: Option<Result<Vec<Card>, Saying>>,
    /// `library.toml`'s problem, read with `library`.
    pub(crate) problem: Option<Option<Problem>>,
    /// Its presets, from the same read.
    pub(crate) presets: Option<List>,
    /// Its `[details]`, likewise.
    pub(crate) lookup: Option<saved::Details>,
    /// What's new in Steam, read with `library`. A new install changes no
    /// card, so it's compared on its own.
    pub(crate) discovery: Option<Discovery>,
    pub(crate) trash: Option<Trash>,
    pub(crate) art: Option<Art>,
    /// What's saved about the panel's game.
    pub(crate) details: Option<Box<panel_details::Read>>,
}

/// What the open Art page reads: a recreated environment closes it, and any
/// change to its rows, saved game, or art files reloads it.
#[derive(Debug, Clone)]
pub(crate) struct Art {
    pub(crate) name: String,
    /// Compared with the page's identity like with like, so a page holding
    /// a fingerprint doesn't reload when the environment gets an id.
    pub(crate) observed: Observed,
    pub(crate) snapshot: ArtSnapshot,
}

#[derive(Debug, Clone)]
pub(crate) enum Trash {
    Badge(TrashBadge),
    /// The trash page reads the whole snapshot, which also gives the badge.
    Page(Result<Snapshot, CoreMessage>),
}

/// The subscription's identity. Opening or leaving the trash page or an Art
/// page restarts it, since that changes what is read.
pub(crate) struct Rescan {
    pub(crate) paths: Paths,
    pub(crate) watch: Watch,
    pub(crate) trash_page: bool,
    pub(crate) art_page: Option<String>,
}

impl Hash for Rescan {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.trash_page.hash(state);
        self.art_page.hash(state);
    }
}

/// A rescan through the caches `watch` holds.
impl Watch {
    /// Has every rescan read cards for `capabilities`, the app's list.
    pub(crate) fn set_capabilities(&self, capabilities: Capabilities) {
        self.0
            .caches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .capabilities = Some(capabilities);
    }
}

pub(crate) fn read(paths: &Paths, watch: &Watch, trash_page: bool, art_page: Option<&str>) -> Scan {
    let mut caches = watch
        .0
        .caches
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    read_with(paths, watch, &mut caches, trash_page, art_page)
}

pub(crate) fn read_with(
    paths: &Paths,
    watch: &Watch,
    caches: &mut RescanCaches,
    trash_page: bool,
    art_page: Option<&str>,
) -> Scan {
    let (revisions, wanted) = {
        let shown = watch.shown();
        (shown.revisions, shown.details_wanted.clone())
    };
    #[cfg(test)]
    {
        caches.scans += 1;
    }
    let saved = caches.library.read(paths);
    let (library, discovery) = match load_library_caching(
        paths,
        caches.capabilities.unwrap_or_else(crate::host_capabilities),
        saved,
        Some(&mut caches.stats),
        Some(&caches.appinfo),
        watch.genres(),
    ) {
        Ok(Loaded { cards, discovery }) => (Ok(cards), Some(discovery)),
        Err(error) => (Err(Saying::top_of(&error)), None),
    };
    Scan {
        revisions,
        library: Some(library),
        problem: Some(saved.problem.clone()),
        presets: presets_of(saved),
        lookup: lookup_of(saved),
        discovery,
        trash: Some(if trash_page {
            Trash::Page(crate::trash_work::read(paths))
        } else {
            Trash::Badge(TrashBadge::read(paths))
        }),
        art: art_page.map(|name| Art {
            name: name.to_owned(),
            observed: EnvironmentIdentity::observe(paths, name),
            snapshot: art_page::load_snapshot(paths, name),
        }),
        details: wanted.map(|request| Box::new(panel_details::read(paths, &request))),
    }
}

/// The presets `saved` holds, or None when it couldn't be read: the read
/// falls back to none, and the window keeps showing the ones it last read
/// rather than lose them, and the active one's name, to a broken file
/// that refuses every write anyway.
pub(crate) fn presets_of(saved: &saved::Library) -> Option<List> {
    saved.problem.is_none().then(|| List::of(saved))
}

/// Its `[details]`, likewise.
pub(crate) fn lookup_of(saved: &saved::Library) -> Option<saved::Details> {
    saved.problem.is_none().then_some(saved.details)
}

/// Sleeps first: a new stream starts at boot, whose load is already running,
/// and on refocus, which reloads explicitly.
pub(crate) fn stream(rescan: &Rescan) -> impl Stream<Item = Message> + use<> {
    let paths = rescan.paths.clone();
    let watch = rescan.watch.clone();
    let trash_page = rescan.trash_page;
    let art_page = rescan.art_page.clone();
    iced::stream::channel(1, async move |mut output| {
        use iced::futures::SinkExt;
        loop {
            tokio::time::sleep(INTERVAL).await;
            let Some(guard) = watch.begin_scan() else {
                continue;
            };
            let (paths, reader, art_page) = (paths.clone(), watch.clone(), art_page.clone());
            let Ok(scan) = tokio::task::spawn_blocking(move || {
                let scan = read(&paths, &reader, trash_page, art_page.as_deref());
                drop(guard);
                scan
            })
            .await
            else {
                continue;
            };
            if let Some(scan) = watch.changes(scan, jiff::Timestamp::now())
                && output
                    .send(Message::Rescanned(Box::new(scan)))
                    .await
                    .is_err()
            {
                return;
            }
        }
    })
}

// Pending markers come back in directory order.
fn same_snapshot(a: &Result<Snapshot, CoreMessage>, b: &Result<Snapshot, CoreMessage>) -> bool {
    match (a, b) {
        (Ok(a), Ok(b)) => {
            let pending = |snapshot: &Snapshot| {
                let mut pending: Vec<_> = snapshot
                    .pending
                    .iter()
                    .map(|entry| (entry.id.clone(), entry.name.clone(), entry.finished))
                    .collect();
                pending.sort();
                pending
            };
            a.entries == b.entries && pending(a) == pending(b)
        }
        (Err(a), Err(b)) => a == b,
        _ => false,
    }
}

fn labels(snapshot: &Result<Snapshot, CoreMessage>, now: jiff::Timestamp) -> Vec<String> {
    snapshot.as_ref().map_or_else(
        |_| Vec::new(),
        |snapshot| {
            snapshot
                .entries
                .iter()
                .map(|entry| entry_label(entry, now))
                .collect()
        },
    )
}

#[cfg(test)]
mod tests;
