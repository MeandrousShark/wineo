//! How Galaxy installs and updates read, in the words `wineo` and the app
//! share: review rows, notes, what changed, and progress lines. Each
//! frontend words its own row labels and writes paths its own way.

use std::path::Path;
use std::time::{Duration, Instant};

use super::Progress;
use super::install;
use super::record::Follow;
use super::switch::FollowPlan;
use super::update::{Note, Plan};
use crate::gog::folder::{JournalKind, ProductStatus};
use crate::gog::update::{SavedAside, Updated};
use crate::paths::Paths;
use crate::text::{Text, count, list, text};
use crate::units;

/// What a row of a Galaxy review is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    Folder,
    Track,
    /// The branch followed, or the change of it.
    Branch,
    /// A pin to a build, or its removal.
    Pin,
    Owner,
    /// A product of an update, by its label, which is the row's label as it
    /// is.
    Product(Text),
    /// The base game of an install.
    Version,
    /// A DLC of an install. Every one has its own row.
    Dlc,
    Support,
    Check,
    Setup,
    Download,
}

/// Who a review is worded for. The CLI's pin row says which flag undoes
/// it, which means nothing in the app, and the app names the installer
/// track as its Track picker does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wording {
    Cli,
    App,
}

/// A count with thousands separators, like `1,421`.
pub fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// A build as a person reads it: GOG's name for it, else its id.
pub fn version(name: Option<&str>, build: &str) -> String {
    name.filter(|name| !name.is_empty())
        .unwrap_or(build)
        .to_owned()
}

/// The setup steps as a row's value.
pub fn setup_value(steps: &[Text], all: bool) -> Option<Text> {
    if steps.is_empty() {
        return None;
    }
    let steps = list(steps, text!("core-list-comma"));
    Some(if all {
        text!("core-gog-galaxy-setup-steps-again", steps)
    } else {
        text!("core-gog-galaxy-setup-steps", steps)
    })
}

/// The support files as a row's value, when there are any.
pub fn support_value(files: usize) -> Option<Text> {
    (files > 0).then(|| {
        text!(
            "core-gog-galaxy-support-files",
            count = count(files),
            files = thousands(files)
        )
    })
}

/// The paths a finished run moved aside, as `PATH -> SAVED_AS`.
pub fn saved_items(saved: &[SavedAside]) -> Vec<String> {
    saved
        .iter()
        .map(|saved| format!("{} -> {}", saved.path, saved.saved_as))
        .collect()
}

/// One line for each redistributable that asked for a restart.
pub fn restart_lines(needs_restart: &[String]) -> Vec<Text> {
    needs_restart
        .iter()
        .map(|step| text!("core-gog-galaxy-setup-restart", step))
        .collect()
}

fn claimed(name: &str) -> Text {
    // TODO 4b: a message shared with gog/update/present.rs.
    Text::plain(format!("none yet, {name} takes this folder"))
}

/// The branch and pin rows of a review. With `from`, the game follows
/// something already, and a row shows what changes; without, it's an
/// install, and a row shows what it will follow.
pub fn follow_rows(from: Option<&Follow>, to: &Follow, wording: Wording) -> Vec<(Label, Text)> {
    let mut rows = Vec::new();
    match from {
        Some(from) if from.branch != to.branch => rows.push((
            Label::Branch,
            match (&from.branch, &to.branch) {
                (Some(from), Some(to)) => text!("core-gog-galaxy-branch-change", from, to),
                (Some(from), None) => text!("core-gog-galaxy-branch-to-default", from),
                // They differ, so this is the default one to a named one.
                (None, to) => text!(
                    "core-gog-galaxy-branch-from-default",
                    to = to.as_deref().unwrap_or_default()
                ),
            },
        )),
        _ => {
            if let Some(name) = &to.branch {
                rows.push((Label::Branch, Text::plain(name.clone())));
            }
        }
    }
    if from.is_none_or(|from| from.pinned != to.pinned) {
        match &to.pinned {
            Some(build) => rows.push((
                Label::Pin,
                match wording {
                    Wording::Cli => text!("core-gog-galaxy-pin-until-latest", build),
                    Wording::App => text!("core-gog-galaxy-pin", build),
                },
            )),
            None if from.is_some() => {
                rows.push((Label::Pin, text!("core-gog-galaxy-pin-removed")));
            }
            None => {}
        }
    }
    rows
}

/// What a change of only the branch or pin does.
enum Change {
    Pin,
    Branch,
    Unpin,
}

impl FollowPlan {
    /// How a review names the change, before the environment's name.
    pub fn action(&self) -> &'static str {
        match self.change() {
            Change::Pin => "Pin",
            Change::Branch => "Switch the branch of",
            Change::Unpin => "Unpin",
        }
    }

    fn change(&self) -> Change {
        if self.to().pinned.is_some() && self.to().pinned != self.from().pinned {
            Change::Pin
        } else if self.to().branch != self.from().branch {
            Change::Branch
        } else {
            Change::Unpin
        }
    }

    /// A review's first line: what is being done, and to which environment.
    pub fn heading(&self) -> Text {
        let name = self.environment();
        match self.change() {
            Change::Pin => text!("core-gog-galaxy-review-pin", name),
            Change::Branch => text!("core-gog-galaxy-review-branch", name),
            Change::Unpin => text!("core-gog-galaxy-review-unpin", name),
        }
    }

    /// What a finished change says it did, without a full stop.
    pub fn finished(&self) -> Text {
        let name = self.environment();
        let to = self.to();
        if let (Some(build), true) = (&to.pinned, to.pinned != self.from().pinned) {
            return text!("core-gog-galaxy-pinned-to", name, build);
        }
        match (&to.branch, to.branch != self.from().branch) {
            (None, true) => text!("core-gog-galaxy-follows-default", name),
            (Some(branch), true) => text!("core-gog-galaxy-follows-branch", name, branch),
            _ => text!("core-gog-galaxy-follows-again", name),
        }
    }

    /// The rows of the review: nothing but the folder, track, and what
    /// changes about the branch and pin.
    pub fn review_rows(
        &self,
        show_path: impl Fn(&Path) -> String,
        wording: Wording,
    ) -> Vec<(Label, Text)> {
        let mut rows = vec![
            (Label::Folder, Text::plain(show_path(self.folder()))),
            (Label::Track, Text::plain("Galaxy")),
        ];
        rows.extend(follow_rows(Some(self.from()), self.to(), wording));
        if self.claims() {
            rows.push((Label::Owner, claimed(self.environment())));
        }
        rows
    }
}

impl Plan {
    /// What an update, repair, reinstall, or move reviews, row by row, with
    /// `show_path` writing the folder.
    pub fn review_rows(
        &self,
        paths: &Paths,
        show_path: impl Fn(&Path) -> String,
        wording: Wording,
    ) -> Vec<(Label, Text)> {
        let mut rows = vec![(Label::Folder, Text::plain(show_path(self.folder())))];
        let track = match (self.moves_from().is_some(), wording) {
            (true, Wording::Cli) => text!("core-gog-galaxy-track-change"),
            // The app names the installer track as its Track picker does.
            (true, Wording::App) => text!("core-gog-galaxy-track-change-app"),
            (false, _) => Text::plain("Galaxy"),
        };
        rows.push((Label::Track, track));
        rows.extend(follow_rows(Some(self.from()), self.to(), wording));
        if self.claims() {
            rows.push((Label::Owner, claimed(self.environment())));
        }
        rows.extend(
            self.product_rows()
                .into_iter()
                .map(|(_, label, value)| (Label::Product(label), value)),
        );
        if let Some(files) = support_value(self.support_files()) {
            rows.push((Label::Support, files));
        }
        if self.kind() == JournalKind::Repair {
            let (files, bytes) = self.checked();
            rows.push((
                Label::Check,
                text!(
                    "core-gog-galaxy-check-all",
                    count = count(files),
                    files = thousands(files),
                    size = units::size(bytes)
                ),
            ));
        }
        let steps = self.setup_steps(paths);
        if let Some(value) = setup_value(&steps, self.hashes_all()) {
            rows.push((Label::Setup, value));
        }
        let download = match self.kind() {
            JournalKind::Repair => text!("core-gog-galaxy-download-damaged"),
            JournalKind::Reinstall => text!(
                "core-gog-galaxy-download-most",
                size = units::size(self.download_size())
            ),
            _ => Text::plain(units::size(self.download_size())),
        };
        rows.push((Label::Download, download));
        rows
    }

    /// Each product's id, with its label and what happens to it.
    fn product_rows(&self) -> Vec<(u64, Text, Text)> {
        let labels = self.product_labels();
        let target = version(self.version_name(), self.build());
        self.products()
            .iter()
            .map(|product| {
                let label = labels
                    .get(&product.id)
                    .cloned()
                    .unwrap_or_else(|| Text::plain(product.id.to_string()));
                let value = if product.status != ProductStatus::Installed {
                    text!("core-gog-galaxy-unavailable")
                } else if product.id != self.gog_id() {
                    Text::plain(target.clone())
                } else {
                    self.base_change(&target)
                };
                (product.id, label, value)
            })
            .collect()
    }

    /// The base game's row: where it was and where it goes.
    fn base_change(&self, target: &str) -> Text {
        // TODO 4b: the three plain changes are gog/update/present.rs's too.
        if self.kind() == JournalKind::Repair {
            return Text::plain(target);
        }
        let moving = self.moves_from().is_some();
        let from = if moving {
            self.installed_version().map(str::to_owned)
        } else {
            self.installed_build()
                .map(|build| version(self.installed_version(), build))
        };
        let Some(from) = from else {
            return Text::plain(format!("unknown -> {target}"));
        };
        if !moving && self.installed_build() == Some(self.build()) {
            return if self.kind() == JournalKind::Reinstall {
                Text::plain(format!("{target} (rebuilt)"))
            } else {
                Text::plain(target)
            };
        }
        if from == target {
            // The same name on another build, as when an installer's version
            // moves onto Galaxy.
            return text!(
                "core-gog-galaxy-change-build",
                from,
                to = target,
                build = self.build()
            );
        }
        Text::plain(format!("{from} -> {target}"))
    }

    /// The notes a review gives after its rows.
    pub fn note_lines(&self) -> Vec<Text> {
        self.notes()
            .iter()
            .map(|note| match note {
                Note::NothingDeleted if self.moves_from().is_some() => {
                    text!("core-gog-galaxy-nothing-deleted-move")
                }
                Note::NothingDeleted => text!("core-gog-galaxy-nothing-deleted"),
                Note::SetupSpaceUncounted => text!("core-gog-galaxy-setup-space"),
            })
            .collect()
    }

    /// The rows an update reports as changed: the products it installed, as
    /// the review showed them.
    pub fn changes(&self, _paths: &Paths, updated: &Updated) -> Vec<(Text, Text)> {
        let rows = self.product_rows();
        let labels = self.product_labels();
        updated
            .products
            .iter()
            .filter(|product| product.status == ProductStatus::Installed)
            .filter_map(|product| {
                let label = labels.get(&product.id)?;
                rows.iter()
                    .find(|(_, name, _)| name == label)
                    .map(|(_, label, value)| (label.clone(), value.clone()))
            })
            .collect()
    }

    /// What a finished run says before its list of files moved aside.
    pub fn saved_heading(&self) -> Text {
        if matches!(self.kind(), JournalKind::Repair | JournalKind::Reinstall) {
            text!("core-gog-galaxy-saved-mismatched")
        } else {
            text!("core-gog-galaxy-saved-in-the-way")
        }
    }
}

impl install::Plan {
    /// A Galaxy install's rows after its platform, language, and runner: the
    /// build, DLC, support files, setup, and size.
    pub fn review_rows(&self, paths: &Paths, wording: Wording) -> Vec<(Label, Text)> {
        let mut rows = Vec::new();
        let target = version(self.version_name(), self.build());
        let labels = self.product_labels();
        rows.extend(follow_rows(None, self.follow(), wording));
        for product in self.products() {
            let installs = product.status == ProductStatus::Installed;
            if product.id == self.gog_id() {
                let value = if installs {
                    Text::plain(target.clone())
                } else {
                    text!("core-gog-galaxy-unavailable")
                };
                rows.push((Label::Version, value));
            } else if let Some(label) = labels.get(&product.id) {
                let value = if installs {
                    text!("core-gog-galaxy-dlc-version", label, version = target)
                } else {
                    text!("core-gog-galaxy-dlc-unavailable", label)
                };
                rows.push((Label::Dlc, value));
            }
        }
        if let Some(files) = support_value(self.support_files()) {
            rows.push((Label::Support, files));
        }
        if let Some(value) = setup_value(&self.setup_steps(paths), false) {
            rows.push((Label::Setup, value));
        }
        rows.push((
            Label::Download,
            Text::plain(units::size(self.installed_size())),
        ));
        rows
    }
}

/// Turns Galaxy progress into status lines: one per stage, and the byte
/// counts at most once per `interval`.
pub struct Reporter {
    interval: Duration,
    last: Option<Instant>,
    checking: bool,
    /// The last download line said, which the end of one doesn't repeat.
    downloaded: Option<(u64, u64)>,
}

impl Reporter {
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last: None,
            checking: false,
            downloaded: None,
        }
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
            Progress::Verify {
                files,
                files_total,
                bytes,
                bytes_total,
            } => {
                let first = !std::mem::replace(&mut self.checking, true);
                (first || files == files_total || self.due()).then_some(())?;
                let line = text!(
                    "core-gog-galaxy-progress-check",
                    files = thousands(*files),
                    total = thousands(*files_total),
                    done = units::size(*bytes),
                    size = units::size(*bytes_total)
                );
                self.said(line)
            }
            Progress::Download { done, total } => {
                let first = self.downloaded.is_none();
                (first || done == total || self.due()).then_some(())?;
                (self.downloaded.replace((*done, *total)) != Some((*done, *total))).then_some(())?;
                let line = text!(
                    "core-gog-galaxy-progress-download",
                    done = units::size(*done),
                    size = units::size(*total)
                );
                self.said(line)
            }
            Progress::Setup {
                done,
                total,
                step: Some(step),
            } => {
                let line = text!(
                    "core-gog-galaxy-progress-setup",
                    number = done + 1,
                    total,
                    step
                );
                self.said(line)
            }
            Progress::Setup { step: None, .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: Text) -> String {
        text.to_string()
    }

    #[test]
    fn counts_get_thousands_separators() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(1421), "1,421");
        assert_eq!(thousands(1234567), "1,234,567");
    }

    #[test]
    fn progress_lines_are_throttled_but_stages_and_ends_always_show() {
        let mut reporter = Reporter::new(Duration::from_secs(3600));
        let verify = |files, bytes| Progress::Verify {
            files,
            files_total: 1421,
            bytes,
            bytes_total: 498 * 1024 * 1024,
        };
        assert_eq!(
            reporter
                .line(&verify(640, 212 * 1024 * 1024))
                .map(said)
                .as_deref(),
            Some("Checking files: 640 / 1,421 (212 MiB / 498 MiB)")
        );
        assert_eq!(reporter.line(&verify(700, 230 * 1024 * 1024)), None);
        assert!(reporter.line(&verify(1421, 498 * 1024 * 1024)).is_some());

        let download = |done| Progress::Download {
            done,
            total: 412 * 1024 * 1024,
        };
        assert_eq!(
            reporter
                .line(&download(3 * 1024 * 1024))
                .map(said)
                .as_deref(),
            Some("Downloading: 3 MiB / 412 MiB")
        );
        assert_eq!(reporter.line(&download(5 * 1024 * 1024)), None);
        assert!(reporter.line(&download(412 * 1024 * 1024)).is_some());

        let setup = |done, step: Option<&str>| Progress::Setup {
            done,
            total: 2,
            step: step.map(Text::plain),
        };
        assert_eq!(
            reporter
                .line(&setup(0, Some("script interpreter")))
                .map(said)
                .as_deref(),
            Some("Running setup 1 of 2: script interpreter")
        );
        assert_eq!(
            reporter
                .line(&setup(1, Some("MSVC2017")))
                .map(said)
                .as_deref(),
            Some("Running setup 2 of 2: MSVC2017")
        );
        assert_eq!(reporter.line(&setup(2, None)), None);
    }

    #[test]
    fn setup_rows_say_when_every_step_runs_again() {
        let steps = [Text::plain("script interpreter"), Text::plain("MSVC2017")];
        assert_eq!(
            setup_value(&steps, false).map(said).as_deref(),
            Some("script interpreter, MSVC2017")
        );
        assert_eq!(
            setup_value(&steps, true).map(said).as_deref(),
            Some("script interpreter, MSVC2017, all run again")
        );
        assert_eq!(setup_value(&[], true), None);
        assert_eq!(support_value(0), None);
        assert_eq!(support_value(433).map(said).as_deref(), Some("433 files"));
        assert_eq!(support_value(1).map(said).as_deref(), Some("1 file"));
    }

    #[test]
    fn restart_lines_say_wine_needs_no_restart() {
        assert_eq!(
            restart_lines(&["MSVC2017".to_owned()])
                .into_iter()
                .map(said)
                .collect::<Vec<_>>(),
            ["MSVC2017 asked for a restart, which Wine doesn't need."]
        );
        assert!(restart_lines(&[]).is_empty());
    }

    #[test]
    fn a_build_reads_by_its_name_else_its_id() {
        assert_eq!(version(Some("1.2.76"), "100"), "1.2.76");
        assert_eq!(version(Some(""), "100"), "100");
        assert_eq!(version(None, "100"), "100");
    }

    #[test]
    fn only_the_cli_names_the_flag_that_undoes_a_pin() {
        let from = Follow::default();
        let to = Follow {
            branch: None,
            pinned: Some("100".to_owned()),
        };
        let rows = |from, to, wording| -> Vec<(Label, String)> {
            follow_rows(Some(from), to, wording)
                .into_iter()
                .map(|(label, value)| (label, said(value)))
                .collect()
        };
        assert_eq!(
            rows(&from, &to, Wording::Cli),
            [(Label::Pin, "build 100, until --latest".to_owned())]
        );
        assert_eq!(
            rows(&from, &to, Wording::App),
            [(Label::Pin, "build 100".to_owned())]
        );
        // Unpinning reads the same in both.
        for wording in [Wording::Cli, Wording::App] {
            assert_eq!(
                rows(&to, &from, wording),
                [(Label::Pin, "removed".to_owned())]
            );
        }
    }
}
