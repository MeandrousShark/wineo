//! How updates and installs read, in the words `wineo update` and the app
//! share: product labels, review rows, what changed, and progress lines.
//! Each frontend words its own row labels and writes paths its own way.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use super::galaxy::present::Wording;
use super::{GameError, Pending, Progress, Reason, Status, Updated, galaxy, install};
use crate::gog::folder::{JournalKind, Track};
use crate::gog::names;
use crate::text::{Message, Text};
use crate::units;

impl Reason {
    /// Why an update can't be applied, or can't be told, as a sentence.
    pub fn note(&self) -> Message {
        self.note_for(Wording::Cli)
    }

    /// `note`, worded for `wording`. Only a pin differs: the app undoes it
    /// with its Version picker, not a flag.
    pub fn note_for(&self, wording: Wording) -> Message {
        match self {
            Self::Galaxy { name, branch: None } => Text::plain(format!(
                "GOG has no Galaxy build of this game that wineo can update. Move it to offline installers with: wineo update {name} --reinstall --track installer"
)).into(),
            Self::Galaxy {
                name,
                branch: Some(branch),
            } => Text::plain(format!(
                "GOG has no Galaxy build of this game on branch {branch} that wineo can update. Return to the default branch with: wineo update {name} --default-branch"
)).into(),
            Self::Pinned {
                name,
                build,
                version,
            } => {
                let version = version
                    .as_deref()
                    .filter(|version| !version.is_empty())
                    .map(|version| format!(" ({version})"))
                    .unwrap_or_default();
                match wording {
                    Wording::Cli => Text::plain(format!(
                        "Pinned to build {build}{version}. Run wineo update {name} --latest to follow its branch again."
)).into(),
                    Wording::App => Text::plain(format!(
"Pinned to build {build}{version}. Use Change to follow its branch again."
)).into(),
                }
            }
            Self::CantCompare(why) | Self::Password(why) => why.clone(),
        }
    }
}

impl Status {
    /// The note a pinned game carries: the reason when a newer build waits,
    /// else the same words, so the pin is visible while nothing is newer.
    pub fn pin_note(&self) -> Option<Message> {
        self.pin_note_for(Wording::Cli)
    }

    /// `pin_note`, worded for `wording`.
    pub fn pin_note_for(&self, wording: Wording) -> Option<Message> {
        if let Some(reason @ Reason::Pinned { .. }) = &self.reason {
            return Some(reason.note_for(wording));
        }
        let build = self.pinned.clone()?;
        Some(
            Reason::Pinned {
                name: self.environment.clone(),
                build,
                version: self.pinned_name.clone(),
            }
            .note_for(wording),
        )
    }
}

impl GameError {
    /// Names the failed game: its environment, else its id.
    pub fn subject(&self) -> Text {
        Text::plain(match (&self.environment, self.id) {
            (Some(name), _) => name.clone(),
            (None, Some(id)) => id.to_string(),
            (None, None) => "A GOG game folder".to_owned(),
        })
    }
}

/// What a row of `Pending::review_rows` is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewLabel {
    Folder,
    /// A product, by its label, which is the row's label as it is.
    Product(Text),
    Owner,
    Download,
    Unpacked,
}

/// How a review and its result name an operation, before the environment's
/// name.
fn action_of(kind: JournalKind, recovery: bool) -> &'static str {
    match (kind, recovery) {
        (JournalKind::Reinstall, false) => "Reinstall",
        (JournalKind::Reinstall, true) => "Finish the interrupted reinstall of",
        (JournalKind::Repair, false) => "Repair",
        (JournalKind::Repair, true) => "Finish the interrupted repair of",
        (JournalKind::Install, true) => "Finish the interrupted install of",
        (_, true) => "Finish the interrupted update of",
        (_, false) => "Update",
    }
}

/// What a finished operation says it did, without a full stop.
fn finished_of(kind: JournalKind, recovery: bool, name: &str) -> Text {
    Text::plain(match (kind, recovery) {
        (JournalKind::Reinstall, false) => format!("Reinstalled {name}"),
        (JournalKind::Reinstall, true) => {
            format!("Finished the interrupted reinstall of {name}")
        }
        (JournalKind::Repair, false) => format!("Repaired {name}"),
        (JournalKind::Repair, true) => format!("Finished the interrupted repair of {name}"),
        (JournalKind::Install, true) => format!("Finished the interrupted install of {name}"),
        (_, true) => format!("Finished the interrupted update of {name}"),
        (_, false) => format!("Updated {name}"),
    })
}

/// Every Galaxy product's label, by id: the base game's title, or a DLC as
/// `NAME (ID)`.
fn galaxy_labels(
    title: &str,
    gog_id: u64,
    products: &[galaxy::PlannedProduct],
) -> HashMap<u64, Text> {
    products
        .iter()
        .map(|product| {
            let label = if product.id == gog_id {
                Text::plain(title)
            } else {
                names::dlc_label(title, product.id, product.title.as_deref())
            };
            (product.id, label)
        })
        .collect()
}

impl galaxy::install::Plan {
    /// Every product's label, by id, for a progress line or a review.
    pub fn product_labels(&self) -> HashMap<u64, Text> {
        galaxy_labels(self.title(), self.gog_id(), self.products())
    }
}

impl galaxy::update::Plan {
    /// Every product's label, by id, for a progress line or a review.
    pub fn product_labels(&self) -> HashMap<u64, Text> {
        galaxy_labels(self.title(), self.gog_id(), self.products())
    }

    /// How a review names what is being done, before the environment's name.
    pub fn action(&self) -> &'static str {
        action_of(self.kind(), self.is_recovery())
    }

    /// A review's first line: what is being done, and to which environment.
    pub fn heading(&self) -> Text {
        Text::plain(format!("{} {}", self.action(), self.environment()))
    }

    /// What a finished operation says it did, without a full stop.
    pub fn finished(&self) -> Text {
        finished_of(self.kind(), self.is_recovery(), self.environment())
    }
}

impl Pending {
    /// How a review and its result name what is being done, before the
    /// environment's name.
    pub fn action(&self) -> &'static str {
        action_of(self.kind(), self.is_recovery())
    }

    /// A review's first line: what is being done, and to which environment.
    pub fn heading(&self) -> Text {
        Text::plain(format!("{} {}", self.action(), self.environment()))
    }

    /// What a finished update says it did, without a full stop.
    pub fn finished(&self) -> Text {
        finished_of(self.kind(), self.is_recovery(), self.environment())
    }

    /// The base game's title, which a recovery from saved packages doesn't
    /// have: then the game is named by its environment. A DLC is
    /// `NAME (ID)`.
    pub fn product_label(&self, id: u64, title: Option<&str>) -> Text {
        if id != self.target().gog_id {
            return self.dlc_label(id);
        }
        Text::plain(title.unwrap_or(self.environment()))
    }

    /// Every product's label, by id, for a `Reporter`.
    pub fn product_labels(&self) -> HashMap<u64, Text> {
        self.products()
            .iter()
            .map(|product| {
                (
                    product.id,
                    self.product_label(product.id, product.title.as_deref()),
                )
            })
            .collect()
    }

    /// `1.0 -> 1.1`; a game moving off Galaxy has no installer version to
    /// come from, so it shows the version alone.
    fn change(&self, installed: Option<&str>, version: &str) -> Text {
        if installed.is_none() && self.moves_from() == Some(Track::Galaxy) {
            return Text::plain(version);
        }
        change(installed, version)
    }

    /// What a review shows, row by row, with `show_path` writing the folder.
    pub fn review_rows(&self, show_path: impl Fn(&Path) -> String) -> Vec<(ReviewLabel, Text)> {
        let mut rows = vec![(ReviewLabel::Folder, Text::plain(show_path(self.folder())))];
        for product in self.products() {
            let label = self.product_label(product.id, product.title.as_deref());
            let value = match &product.version {
                Some(version) => self.change(product.installed.as_deref(), version),
                None => Text::plain("left as it is"),
            };
            rows.push((ReviewLabel::Product(label), value));
        }
        if self.claims() {
            rows.push((
                ReviewLabel::Owner,
                Text::plain(format!(
                    "none yet, {} takes this folder",
                    self.environment()
                )),
            ));
        }
        rows.push((
            ReviewLabel::Download,
            Text::plain(if self.is_offline() {
                "none, uses the packages already downloaded".to_owned()
            } else {
                units::size(self.download_size())
            }),
        ));
        rows.push((
            ReviewLabel::Unpacked,
            Text::plain(format!(
                "about {} (an estimate)",
                units::size(self.unpacked_estimate())
            )),
        ));
        rows
    }

    /// Each product a finished update installed a version of, by label, with
    /// what changed.
    pub fn changes(&self, updated: &Updated) -> Vec<(Text, Text)> {
        updated
            .products
            .iter()
            .filter_map(|product| {
                let version = product.version.as_ref()?;
                let planned = self.products().iter().find(|p| p.id == product.id);
                let label =
                    self.product_label(product.id, planned.and_then(|p| p.title.as_deref()));
                let installed = planned.and_then(|p| p.installed.as_deref());
                Some((label, self.change(installed, version)))
            })
            .collect()
    }
}

impl install::Plan {
    /// The base game's title, or a DLC as `NAME (ID)`.
    pub fn product_label(&self, id: u64) -> Text {
        if id == self.gog_id() {
            Text::plain(self.title())
        } else {
            self.dlc_label(id)
        }
    }

    /// Every product's label, by id, for a `Reporter`.
    pub fn product_labels(&self) -> HashMap<u64, Text> {
        self.products()
            .iter()
            .map(|product| (product.id, self.product_label(product.id)))
            .collect()
    }
}

/// `1.0 -> 1.1`, or the version alone when a rebuild installs the same one.
fn change(installed: Option<&str>, version: &str) -> Text {
    Text::plain(match installed {
        Some(installed) if installed == version => format!("{version} (rebuilt)"),
        Some(installed) => format!("{installed} -> {version}"),
        None => format!("unknown -> {version}"),
    })
}

/// Turns progress into status lines: one per stage, and the byte counts
/// at most once per `interval`.
pub struct Reporter {
    labels: HashMap<u64, Text>,
    interval: Duration,
    last: Option<Instant>,
    file: Option<(u64, String)>,
    verified: HashSet<u64>,
    unpacking: HashSet<u64>,
    publishing: bool,
}

impl Reporter {
    /// `labels` names each product, by id, the way the review does.
    pub fn new(labels: HashMap<u64, Text>, interval: Duration) -> Self {
        Self {
            labels,
            interval,
            last: None,
            file: None,
            verified: HashSet::new(),
            unpacking: HashSet::new(),
            publishing: false,
        }
    }

    fn label(&self, product: u64) -> Text {
        self.labels
            .get(&product)
            .cloned()
            .unwrap_or_else(|| Text::plain(format!("GOG product {product}")))
    }

    fn due(&self) -> bool {
        self.last.is_none_or(|last| last.elapsed() >= self.interval)
    }

    fn said(&mut self, line: String) -> Option<Text> {
        self.last = Some(Instant::now());
        Some(Text::plain(line))
    }

    /// The line for `step`, or None when it says nothing new yet.
    pub fn line(&mut self, step: &Progress) -> Option<Text> {
        match step {
            Progress::Download {
                product,
                file_id,
                done,
                total,
            } => {
                let key = (*product, file_id.clone());
                let first = self.file.as_ref() != Some(&key);
                self.file = Some(key);
                (first || done == total || self.due()).then_some(())?;
                let line = format!(
                    "Downloading {}: {} / {}",
                    self.label(*product),
                    units::size(*done),
                    units::size(*total)
                );
                self.said(line)
            }
            Progress::Verify { product } => {
                self.verified.insert(*product).then_some(())?;
                let line = format!("Verifying {}", self.label(*product));
                self.said(line)
            }
            Progress::Stage {
                product,
                done,
                total,
            } => {
                let line = if self.unpacking.insert(*product) {
                    format!("Unpacking {}", self.label(*product))
                } else {
                    self.due().then_some(())?;
                    format!(
                        "Unpacking {}: {} / {}",
                        self.label(*product),
                        units::size(*done),
                        units::size(*total)
                    )
                };
                self.said(line)
            }
            Progress::Publish { done, total } => {
                let line = if !self.publishing {
                    self.publishing = true;
                    format!("Publishing {total} files")
                } else {
                    (done == total || self.due()).then_some(())?;
                    format!("Published {done} of {total} files")
                };
                self.said(line)
            }
            Progress::Installing {
                product,
                interactive,
            } => {
                let line = if *interactive {
                    format!("Opening {}'s setup window", self.label(*product))
                } else {
                    format!("Running {}'s installer", self.label(*product))
                };
                self.said(line)
            }
        }
    }
}
