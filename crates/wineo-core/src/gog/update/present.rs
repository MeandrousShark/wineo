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
use crate::text::{Message, Text, count, text};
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
            Self::Galaxy { name, branch: None } => text!("core-gog-no-galaxy-build", name).into(),
            Self::Galaxy {
                name,
                branch: Some(branch),
            } => text!("core-gog-no-galaxy-build-branch", branch, name).into(),
            Self::Pinned {
                name,
                build,
                version,
            } => {
                let version = version.as_deref().filter(|version| !version.is_empty());
                match (wording, version) {
                    (Wording::Cli, None) => text!("core-gog-pinned", build, name),
                    (Wording::Cli, Some(version)) => {
                        text!("core-gog-pinned-version", build, version, name)
                    }
                    (Wording::App, None) => text!("core-gog-pinned-app", build),
                    (Wording::App, Some(version)) => {
                        text!("core-gog-pinned-app-version", build, version)
                    }
                }
                .into()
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
        match (&self.environment, self.id) {
            (Some(name), _) => Text::plain(name.clone()),
            (None, Some(id)) => Text::plain(id.to_string()),
            (None, None) => text!("core-gog-some-folder"),
        }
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

/// An operation's English name, before the environment's name. Nothing shows
/// it: a review and its result say whole sentences.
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

/// What `core-gog-update-heading` and `core-gog-update-finished` pick their
/// words by.
fn work(kind: JournalKind, recovery: bool) -> &'static str {
    match (kind, recovery) {
        (JournalKind::Reinstall, false) => "reinstall",
        (JournalKind::Reinstall, true) => "finish-reinstall",
        (JournalKind::Repair, false) => "repair",
        (JournalKind::Repair, true) => "finish-repair",
        (JournalKind::Install, true) => "finish-install",
        (_, true) => "finish-update",
        (_, false) => "update",
    }
}

/// A review's first line.
fn heading_of(kind: JournalKind, recovery: bool, name: &str) -> Text {
    text!("core-gog-update-heading", work = work(kind, recovery), name)
}

/// What a finished operation says it did, without a full stop.
fn finished_of(kind: JournalKind, recovery: bool, name: &str) -> Text {
    text!(
        "core-gog-update-finished",
        work = work(kind, recovery),
        name
    )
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

    /// What is being done, in English, before the environment's name. To show
    /// it, use `heading` or `finished`.
    pub fn action(&self) -> &'static str {
        action_of(self.kind(), self.is_recovery())
    }

    /// A review's first line: what is being done, and to which environment.
    pub fn heading(&self) -> Text {
        heading_of(self.kind(), self.is_recovery(), self.environment())
    }

    /// What a finished operation says it did, without a full stop.
    pub fn finished(&self) -> Text {
        finished_of(self.kind(), self.is_recovery(), self.environment())
    }
}

impl Pending {
    /// What is being done, in English, before the environment's name. To show
    /// it, use `heading` or `finished`.
    pub fn action(&self) -> &'static str {
        action_of(self.kind(), self.is_recovery())
    }

    /// A review's first line: what is being done, and to which environment.
    pub fn heading(&self) -> Text {
        heading_of(self.kind(), self.is_recovery(), self.environment())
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
                None => text!("core-gog-review-left"),
            };
            rows.push((ReviewLabel::Product(label), value));
        }
        if self.claims() {
            rows.push((
                ReviewLabel::Owner,
                text!("core-gog-review-no-owner", name = self.environment()),
            ));
        }
        rows.push((
            ReviewLabel::Download,
            if self.is_offline() {
                text!("core-gog-review-no-download")
            } else {
                Text::plain(units::size(self.download_size()))
            },
        ));
        rows.push((
            ReviewLabel::Unpacked,
            text!(
                "core-gog-review-unpacked",
                size = units::size(self.unpacked_estimate())
            ),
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
    match installed {
        Some(installed) if installed == version => text!("core-gog-version-rebuilt", version),
        Some(installed) => text!("core-gog-version-change", from = installed, to = version),
        None => text!("core-gog-version-change-unknown", to = version),
    }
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
            .unwrap_or_else(|| text!("core-gog-product", product))
    }

    fn due(&self) -> bool {
        self.last.is_none_or(|last| last.elapsed() >= self.interval)
    }

    fn said(&mut self, line: Text) -> Option<Text> {
        self.last = Some(Instant::now());
        Some(line)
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
                let line = text!(
                    "core-gog-progress-download",
                    label = self.label(*product),
                    done = units::size(*done),
                    size = units::size(*total)
                );
                self.said(line)
            }
            Progress::Verify { product } => {
                self.verified.insert(*product).then_some(())?;
                let line = text!("core-gog-progress-verify", label = self.label(*product));
                self.said(line)
            }
            Progress::Stage {
                product,
                done,
                total,
            } => {
                let line = if self.unpacking.insert(*product) {
                    text!("core-gog-progress-unpack", label = self.label(*product))
                } else {
                    self.due().then_some(())?;
                    text!(
                        "core-gog-progress-unpack-size",
                        label = self.label(*product),
                        done = units::size(*done),
                        size = units::size(*total)
                    )
                };
                self.said(line)
            }
            Progress::Publish { done, total } => {
                let line = if !self.publishing {
                    self.publishing = true;
                    text!("core-gog-progress-publish", count = count(*total), total)
                } else {
                    (done == total || self.due()).then_some(())?;
                    text!(
                        "core-gog-progress-published",
                        count = count(*total),
                        files = done,
                        total
                    )
                };
                self.said(line)
            }
            Progress::Installing {
                product,
                interactive,
            } => {
                let line = if *interactive {
                    text!(
                        "core-gog-progress-setup-window",
                        label = self.label(*product)
                    )
                } else {
                    text!("core-gog-progress-installer", label = self.label(*product))
                };
                self.said(line)
            }
        }
    }
}

#[cfg(test)]
mod tests;
