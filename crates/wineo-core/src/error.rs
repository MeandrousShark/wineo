use std::io;
use std::path::PathBuf;

use crate::config::{Arch, Launcher};
use crate::operation::Operation;
use crate::text::{List, Message, Text, count, lines, list, text};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An environment that has no prefix of its own to work on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoPrefix {
    pub name: String,
    pub owner: PrefixOwner,
}

/// Who has the prefix an environment lacks, if anyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefixOwner {
    /// A native environment, which runs with no prefix at all.
    None,
    /// A proxied environment, whose launcher manages any prefix.
    Launcher(Launcher),
}

impl NoPrefix {
    fn text(&self) -> Text {
        let name = &self.name;
        match self.owner {
            PrefixOwner::None => text!("core-error-native-no-prefix", name),
            PrefixOwner::Launcher(launcher) => text!(
                "core-error-proxied-no-prefix",
                launcher = launcher.display_name(),
                name
            ),
        }
    }
}

impl std::fmt::Display for NoPrefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

/// What `Error::Canceled` says was canceled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Artwork,
    Download,
    Exec,
    Hook,
    Launch,
    Legendary,
    LegendaryDownload,
    PlaytimeImport,
    PrefixCreation,
    Removing,
    /// Waiting for a prefix being copied to go quiet.
    SourcePrefix,
    SteamGridDbGame,
    Stop,
    Update,
    UpdateCheck,
    Winetricks,
}

impl Work {
    fn key(self) -> &'static str {
        match self {
            Self::Artwork => "artwork",
            Self::Download => "download",
            Self::Exec => "exec",
            Self::Hook => "hook",
            Self::Launch => "launch",
            Self::Legendary => "legendary",
            Self::LegendaryDownload => "legendary-download",
            Self::PlaytimeImport => "playtime-import",
            Self::PrefixCreation => "prefix-creation",
            Self::Removing => "removing",
            Self::SourcePrefix => "source-prefix",
            Self::SteamGridDbGame => "steamgriddb-game",
            Self::Stop => "stop",
            Self::Update => "update",
            Self::UpdateCheck => "update-check",
            Self::Winetricks => "winetricks",
        }
    }
}

/// What a lock that's taken protects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Environment(String),
    Prefix(PathBuf),
    Config(PathBuf),
    /// By its Steam app ID.
    SteamApp(String),
    EmulatedImports,
}

/// What a running environment has to be stopped for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Before {
    Anything,
    Winetricks,
    Removing,
}

/// What didn't happen to a piece of artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtOutcome {
    Stored,
    Removed,
}

#[derive(Debug)]
pub enum Error {
    Io {
        context: Text,
        source: io::Error,
    },

    NoHome,

    EmptyPortable,

    PrefixOutsidePortable(PathBuf),

    PortablePrefixRoot(PathBuf),

    PortableDesktop,

    DesktopEntryConflict(PathBuf),

    NonUtf8Path(PathBuf),

    InvalidName(String),

    ConfigSyntax {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },

    /// Not a source, so the hint can follow the parser's message when the
    /// chain is printed on one line.
    ConfigUnknownKey {
        path: PathBuf,
        detail: Box<toml::de::Error>,
    },

    ConfigParse {
        path: PathBuf,
        source: Box<toml_edit::TomlError>,
    },

    SchemaVersion {
        path: PathBuf,
        found: String,
    },

    /// Shown as is: the GUI puts it under the name field.
    ThemeNameTaken,

    UnknownTheme(String),

    InvalidThemeId(String),

    /// Shown as is: the GUI puts it under the name field.
    InvalidPresetName(Text),

    /// Carries the name already in use, which may differ in case from what
    /// was asked for and may be an entry that isn't a preset.
    PresetNameTaken(String),

    UnknownPreset(String),

    NotesTooLong {
        length: usize,
    },

    /// What was given as a Steam number.
    AppIdInvalid(String),

    /// Shown as is, like the preset names: it's under the app's field too.
    AppIdRefused(crate::library::NoAppId),

    /// A newer file has no repair to offer, so it gets its own refusal.
    LibraryUnreadable {
        newer_version: bool,
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    Edit(crate::edit::EditError),

    ConfigInvalid {
        path: PathBuf,
        message: Message,
    },

    StateSyntax {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },

    Busy {
        subject: Subject,
        holder: Option<Operation>,
        /// What the holder is doing, or that wineo can't tell who it is.
        holder_label: Text,
    },

    UnreadableEnvironments(Vec<String>),

    NestedPrefix {
        inner: String,
        outer: String,
    },

    PrefixTaken {
        path: PathBuf,
        owner: String,
    },

    Canceled(Work),

    AlreadyRunning(String),

    BeforeHookFailed(i32),

    /// Keeps the underlying error's message and causes, so output matches
    /// what the transport reported.
    Network(Box<dyn std::error::Error + Send + Sync>),

    UnknownEnvironment(String),

    ArtEnvironmentChanged(String),

    /// The environment's id couldn't be confirmed, which isn't the same as
    /// it having been replaced. `outcome` is what didn't happen to the
    /// artwork.
    ArtLibraryUnreadable {
        env: String,
        outcome: ArtOutcome,
    },

    EnvironmentExists(String),

    ProtonWin32(String),

    UnknownTemplate {
        name: String,
        available: Vec<String>,
        dir: PathBuf,
    },

    InvalidRunnerName(String),

    BuildInUse {
        name: String,
        users: Vec<crate::build_removal::User>,
    },

    UnreadableConfigs {
        name: String,
        errors: Vec<Message>,
    },

    UnmanagedBuild(String),

    ExternalBuild {
        name: String,
        launcher: crate::external_runners::Source,
    },

    UnknownRunner {
        name: String,
        installed: Vec<String>,
        root: PathBuf,
    },

    /// A feature this platform's capability list doesn't have.
    Unavailable,

    /// A Wine or Proton runner on macOS.
    OnlyCrossOver,

    /// About a CrossOver runner, already worded by `crossover::text`.
    CrossOver(Text),

    /// The CrossOver app an environment names isn't usable while the other
    /// one is, as `crossover::text::use_other` words it. Its own variant so
    /// the app can offer the switch without reading the words.
    OtherCrossOver(Text),

    RunnerAlias {
        name: String,
        reason: Text,
        /// No build of its family is installed, which a download fixes.
        not_installed: bool,
    },

    NotARunner {
        name: String,
        reason: Text,
    },

    InvalidBuildName {
        component: &'static str,
        name: String,
    },

    UnknownBuild {
        component: &'static str,
        name: String,
        installed: Vec<String>,
        root: PathBuf,
    },

    NotABuild {
        component: &'static str,
        name: String,
        reason: Text,
    },

    NoBuilds {
        component: &'static str,
        root: PathBuf,
    },

    ProgramNotFound(&'static str),

    GamemodeMissing(String),

    GamescopeMissing(String),

    MangohudMissing(String),

    WaylandUnsupported {
        environment: String,
        runner: String,
    },

    ArtTooLarge(PathBuf),

    ArtFormat {
        path: PathBuf,
        accepted: List,
    },

    IconDecode {
        path: PathBuf,
        source: Box<image::ImageError>,
    },

    NoArt {
        spot: String,
        kind: crate::art::Kind,
    },

    NoSteamGridDbKey,

    Keyring(Text),

    UnknownTarget {
        environment: String,
        target: String,
    },

    NoTargets(String),

    AmbiguousTarget {
        environment: String,
        targets: Vec<String>,
    },

    ExeNotFound(String),

    NativeWindowsTarget(String),

    NotExecutable(String),

    RelativeExe(String),

    NotOnPath(String),

    CwdNotFound(String),

    InvalidEnvAssignment(String),

    InvalidEnv(Text),

    /// Shown as is: why an emulator's command line couldn't be built.
    Emulator(Text),

    NoPrefix(NoPrefix),

    SteamAlreadyRunning(String),

    RelativePrefix(String),

    NotAPrefix(PathBuf),

    MissingPrefix(PathBuf),

    AppBundle(String),

    PrefixLayout {
        path: PathBuf,
        runner: String,
        found: crate::prefix::Layout,
        needed: crate::prefix::Needed,
    },

    PrefixParentMissing {
        prefix: PathBuf,
        parent: PathBuf,
    },

    /// An empty prefix dir outside the prefix root could be an unmounted
    /// drive's mount point, so it is only built in once the user confirms.
    EmptyPrefix(PathBuf),

    /// Same reason as `EmptyPrefix`: an empty parent could be the mount point.
    EmptyPrefixParent {
        prefix: PathBuf,
        parent: PathBuf,
    },

    ArchMismatch {
        path: PathBuf,
        actual: Arch,
        requested: Arch,
    },

    Running {
        name: String,
        before: Before,
    },

    DifferentTargetRunning {
        name: String,
        running: String,
        requested: String,
    },

    LostRun(String),

    Unresolved(String),

    Changed(String),

    StartFailed(Message),

    StillRunning(u64),

    /// Whatever was waited on could not be confirmed to have stopped.
    Unsettled(Message),

    PrefixCreation {
        /// Wine's own words.
        reason: Option<String>,
        log: PathBuf,
    },

    MenuBuilderOverride {
        log: PathBuf,
    },

    DllOverride(String),

    ComponentOnProton {
        component: &'static str,
        environment: String,
        runner: String,
    },

    Vkd3dNeedsDxvk(String),
}

impl Error {
    /// What it says on its own, without its source. One that stands for
    /// another error or a message, which `text::layers` reads whole, is its
    /// plain English here.
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::Io { context, .. } => context.clone(),
            Self::Edit(error) => Text::plain(error.to_string()),
            Self::Network(error) => Text::plain(error.to_string()),
            Self::StartFailed(message) | Self::Unsettled(message) => {
                Text::plain(message.to_string())
            }
            Self::CrossOver(text)
            | Self::OtherCrossOver(text)
            | Self::InvalidPresetName(text)
            | Self::InvalidEnv(text)
            | Self::Emulator(text) => text.clone(),
            Self::NoHome => text!("core-error-no-home"),
            Self::EmptyPortable => text!("core-error-portable-empty"),
            Self::PrefixOutsidePortable(path) => {
                text!("core-error-portable-prefix-outside", path)
            }
            Self::PortablePrefixRoot(path) => text!("core-error-portable-prefix-root", path),
            Self::PortableDesktop => text!("core-error-portable-desktop"),
            Self::DesktopEntryConflict(path) => text!("core-error-desktop-entry-conflict", path),
            Self::NonUtf8Path(path) => text!("core-error-path-not-utf8", path),
            Self::InvalidName(name) => text!("core-error-name-invalid", name),
            Self::ConfigSyntax { path, .. } | Self::ConfigParse { path, .. } => {
                text!("core-error-config-syntax", path)
            }
            Self::ConfigUnknownKey { path, detail } => text!(
                "core-error-config-unknown-key",
                path,
                detail = detail.to_string().trim_end()
            ),
            Self::SchemaVersion { path, found } => {
                text!("core-error-config-version", version = found, path)
            }
            Self::ThemeNameTaken => text!("core-error-theme-name-taken"),
            Self::UnknownTheme(id) => text!("core-error-theme-unknown", id),
            Self::InvalidThemeId(id) => text!("core-error-theme-id-invalid", id),
            Self::PresetNameTaken(name) => text!("core-error-preset-name-taken", name),
            Self::UnknownPreset(name) => text!("core-error-preset-unknown", name),
            Self::NotesTooLong { length } => text!(
                "core-error-notes-too-long",
                most = with_thousands(crate::library::NOTES_MAX_CHARS),
                length = with_thousands(*length)
            ),
            Self::AppIdInvalid(number) => text!("core-error-app-id-invalid", number),
            Self::AppIdRefused(why) => why.text(),
            Self::LibraryUnreadable {
                newer_version: true,
                ..
            } => text!("core-error-library-newer"),
            Self::LibraryUnreadable { .. } => text!("core-error-library-unreadable"),
            Self::ConfigInvalid { path, message } => {
                text!("core-error-config-invalid", path, problem = message)
            }
            Self::StateSyntax { path, .. } => text!("core-error-state-syntax", path),
            Self::Busy {
                subject,
                holder,
                holder_label,
            } => busy(subject, *holder, holder_label),
            Self::UnreadableEnvironments(names) => {
                text!(
                    "core-error-environments-unreadable",
                    names = list(names, text!("core-list-comma"))
                )
            }
            Self::NestedPrefix { inner, outer } => text!("core-error-prefix-nested", inner, outer),
            Self::PrefixTaken { path, owner } => text!("core-error-prefix-taken", path, owner),
            Self::Canceled(work) => text!("core-error-canceled", what = work.key()),
            Self::AlreadyRunning(name) => text!("core-error-already-running", name),
            Self::BeforeHookFailed(code) => text!("core-error-before-hook-failed", code),
            Self::UnknownEnvironment(name) => text!("core-error-environment-unknown", name),
            Self::ArtEnvironmentChanged(name) => {
                text!("core-error-art-environment-changed", name)
            }
            Self::ArtLibraryUnreadable { env, outcome } => match outcome {
                ArtOutcome::Stored => text!("core-error-art-not-stored", name = env),
                ArtOutcome::Removed => text!("core-error-art-not-removed", name = env),
            },
            Self::EnvironmentExists(name) => text!("core-error-environment-exists", name),
            Self::ProtonWin32(name) => text!("core-error-prefix-proton-win32", name),
            Self::UnknownTemplate {
                name,
                available,
                dir,
            } => {
                if available.is_empty() {
                    text!("core-error-template-none", name, dir)
                } else {
                    text!(
                        "core-error-template-unknown",
                        name,
                        available = list(available, text!("core-list-comma"))
                    )
                }
            }
            Self::InvalidRunnerName(name) => text!("core-error-runner-name-invalid", name),
            Self::BuildInUse { name, users } => crate::build_removal::in_use_text(name, users),
            Self::UnreadableConfigs { name, errors } => text!(
                "core-error-configs-unreadable",
                name,
                count = count(errors.len()),
                total = errors.len(),
                errors = lines(errors)
            ),
            Self::UnmanagedBuild(name) => text!("core-error-build-unmanaged", name),
            Self::ExternalBuild { name, launcher } => {
                text!(
                    "core-error-build-external",
                    name,
                    launcher = launcher.to_string()
                )
            }
            Self::UnknownRunner {
                name,
                installed,
                root,
            } => match (installed.is_empty(), crate::crossover::is_name(name)) {
                (true, false) => text!("core-error-runner-none", name, root),
                (false, false) => text!(
                    "core-error-runner-unknown",
                    name,
                    installed = list(installed, text!("core-list-comma"))
                ),
                (true, true) => text!("core-error-crossover-none", name, root),
                (false, true) => text!(
                    "core-error-crossover-unknown",
                    name,
                    installed = list(installed, text!("core-list-comma"))
                ),
            },
            Self::Unavailable => crate::capabilities::not_on_macos(),
            Self::OnlyCrossOver => crate::capabilities::only_crossover(),
            Self::RunnerAlias { name, reason, .. } => text!("core-error-alias", name, reason),
            Self::NotARunner { name, reason } => text!("core-error-runner-not", name, reason),
            Self::InvalidBuildName { component, name } => {
                text!("core-error-build-name-invalid", component, name)
            }
            Self::UnknownBuild {
                component,
                name,
                installed,
                root,
            } => {
                if installed.is_empty() {
                    text!("core-error-build-none", component, name, root)
                } else {
                    text!(
                        "core-error-build-unknown",
                        component,
                        name,
                        installed = list(installed, text!("core-list-comma"))
                    )
                }
            }
            Self::NotABuild {
                component,
                name,
                reason,
            } => text!("core-error-build-not", name, component, reason),
            Self::NoBuilds { component, root } => {
                text!("core-error-build-latest-none", component, root)
            }
            Self::ProgramNotFound(program) => text!("core-error-program-not-found", program),
            Self::NotOnPath(program) => text!("core-error-program-not-found", program),
            Self::GamemodeMissing(name) => text!("core-error-gamemode-missing", name),
            Self::GamescopeMissing(name) => text!("core-error-gamescope-missing", name),
            Self::MangohudMissing(name) => text!("core-error-mangohud-missing", name),
            Self::WaylandUnsupported {
                environment,
                runner,
            } => text!("core-error-wayland-unsupported", environment, runner),
            Self::ArtTooLarge(path) => text!("core-error-art-too-large", path),
            Self::ArtFormat { path, accepted } => text!("core-error-art-format", path, accepted),
            Self::IconDecode { path, .. } => text!("core-error-icon-decode", path),
            Self::NoArt { spot, kind } => {
                text!("core-error-art-none", name = spot, kind = kind.as_str())
            }
            Self::NoSteamGridDbKey => text!("core-error-steamgriddb-no-key"),
            Self::Keyring(reason) => text!("core-error-keyring", reason),
            Self::UnknownTarget {
                environment,
                target,
            } => text!("core-error-target-unknown", environment, target),
            Self::NoTargets(environment) => text!("core-error-target-none", environment),
            Self::AmbiguousTarget {
                environment,
                targets,
            } => text!(
                "core-error-target-ambiguous",
                environment,
                targets = list(targets, text!("core-list-comma"))
            ),
            Self::ExeNotFound(path) => text!("core-error-exe-not-found", path),
            Self::NativeWindowsTarget(name) => text!("core-error-exe-native-windows", name),
            Self::NotExecutable(path) => text!("core-error-exe-not-executable", path),
            Self::RelativeExe(path) => text!("core-error-exe-relative", path),
            Self::CwdNotFound(path) => text!("core-error-cwd-not-found", path),
            Self::InvalidEnvAssignment(text) => text!("core-error-env-assignment", text),
            Self::NoPrefix(no_prefix) => no_prefix.text(),
            Self::SteamAlreadyRunning(name) => text!("core-error-already-running-steam", name),
            Self::RelativePrefix(path) => text!("core-error-prefix-relative", path),
            Self::NotAPrefix(path) => text!("core-error-prefix-not", path),
            Self::MissingPrefix(path) => text!("core-error-prefix-missing", path),
            Self::AppBundle(path) => text!("core-error-exe-app-bundle", path),
            Self::PrefixLayout {
                path,
                runner,
                found,
                needed,
            } => text!(
                "core-error-prefix-layout",
                path,
                found = found.key(),
                runner,
                needed = needed.key()
            ),
            Self::PrefixParentMissing { prefix, parent } => {
                text!("core-error-prefix-parent-missing", prefix, parent)
            }
            Self::EmptyPrefix(path) => text!("core-error-prefix-empty", path),
            Self::EmptyPrefixParent { prefix, parent } => {
                text!("core-error-prefix-parent-empty", prefix, parent)
            }
            Self::ArchMismatch {
                path,
                actual,
                requested,
            } => text!(
                "core-error-prefix-arch",
                path,
                actual = actual.as_str(),
                requested = requested.as_str()
            ),
            Self::Running { name, before } => match before {
                Before::Anything => text!("core-error-running-first", name),
                Before::Winetricks => text!("core-error-running-winetricks", name),
                Before::Removing => text!("core-error-running-removing", name),
            },
            Self::DifferentTargetRunning {
                name,
                running,
                requested,
            } => text!("core-error-running-target", name, running, requested),
            Self::LostRun(name) => text!("core-error-run-lost", name),
            Self::Unresolved(name) => text!("core-error-installer-unresolved", name),
            Self::Changed(name) => text!("core-error-prefix-changed", name),
            Self::StillRunning(seconds) => {
                text!("core-error-still-running", count = count(*seconds), seconds)
            }
            Self::PrefixCreation { reason: None, log } => text!("core-error-prefix-creation", log),
            Self::PrefixCreation {
                reason: Some(reason),
                log,
            } => text!("core-error-prefix-creation-reason", reason, log),
            Self::MenuBuilderOverride { log } => text!("core-error-menu-builder", log),
            Self::DllOverride(dll) => text!("core-error-dll-override", dll),
            Self::ComponentOnProton {
                component,
                environment,
                runner,
            } => text!(
                "core-error-component-on-proton",
                component,
                environment,
                runner
            ),
            Self::Vkd3dNeedsDxvk(name) => text!("core-error-vkd3d-needs-dxvk", name),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::ConfigSyntax { source, .. } | Self::StateSyntax { source, .. } => Some(source),
            Self::ConfigParse { source, .. } => Some(source),
            Self::LibraryUnreadable { source, .. } => Some(&**source),
            Self::IconDecode { source, .. } => Some(source),
            // These print the error they hold, so what's below is its source.
            Self::Edit(error) => error.source(),
            Self::Network(error) => error.source(),
            _ => None,
        }
    }
}

impl From<crate::edit::EditError> for Error {
    fn from(error: crate::edit::EditError) -> Self {
        Self::Edit(error)
    }
}

/// A hook's holder is "busy running its before hook", and anything else's is
/// "busy: it is being created".
fn busy(subject: &Subject, holder: Option<Operation>, doing: &Text) -> Text {
    let hook = matches!(holder, Some(Operation::Hook(_)));
    match subject {
        Subject::Environment(name) if hook => {
            text!("core-error-busy-environment-hook", name, doing)
        }
        Subject::Prefix(path) if hook => text!("core-error-busy-prefix-hook", path, doing),
        Subject::Environment(name) => text!("core-error-busy-environment", name, doing),
        Subject::Prefix(path) => text!("core-error-busy-prefix", path, doing),
        Subject::Config(path) => text!("core-error-busy-config", path, doing),
        Subject::SteamApp(id) => text!("core-error-busy-steam-app", id, doing),
        Subject::EmulatedImports => text!("core-error-busy-emulated", doing),
    }
}

/// Formats an error followed by its sources, like anyhow's `{:#}`.
pub fn chain(err: &dyn std::error::Error) -> String {
    let mut text = err.to_string();
    let mut source = err.source();
    while let Some(err) = source {
        text.push_str(": ");
        text.push_str(&err.to_string());
        source = err.source();
    }
    text
}

/// Groups digits in threes (`4,000`), so a long count reads at a glance.
fn with_thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A warning as a line that says it is one, among lines that aren't.
pub(crate) fn warning_line(warning: &Message) -> Message {
    text!("core-error-warning", warning).into()
}

/// Collapses every run of whitespace, newlines included, to one space.
pub fn one_line(text: impl std::fmt::Display) -> String {
    text.to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) trait IoContext<T> {
    fn context(self, context: impl FnOnce() -> Text) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn context(self, context: impl FnOnce() -> Text) -> Result<T> {
        self.map_err(|source| Error::Io {
            context: context(),
            source,
        })
    }
}
