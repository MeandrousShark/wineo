//! What one Heroic game would become, and the rules that decide it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::components::Component;
use crate::config::{Arch, GlobalConfig, Target};
use crate::error::Error;
use crate::gamescope::GamescopeSetting;
use crate::heroic::{
    HeroicImport, HeroicIssue, HeroicIssueKind, HeroicSharedPrefix, HeroicSource, ReviewItem,
    parse_launcher_args,
};
use crate::import::{self, ExternalDependency, ImportRequest, ImportedSettings, Inspection};
use crate::install::{self, Wanted};
use crate::name;
use crate::paths::Paths;
use crate::runner::Runner;
use crate::runners::Runners;
use crate::text::{Message, Say, Text, count, list, text};

use super::SkipReason;

/// Heroic settings wineo already covers by way of the chosen runner, so they
/// don't need review or a place in the output: Proton bundles its own DXVK,
/// vkd3d-proton, and NVAPI, so a Proton import can ignore whatever Heroic
/// recorded for them. What matters is the runner wineo ends up using, not what
/// Heroic itself recorded.
pub const COVERED_BY_PROTON: [&str; 3] = [
    "autoInstallDxvk",
    "autoInstallVkd3d",
    "autoInstallDxvkNvapi",
];

/// How strictly a plan's findings are settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Flags supplied everything, so anything that isn't understood blocks the
    /// import until a person reviews it.
    Strict,
    /// Conflicts wineo manages itself are dropped and unsupported settings are
    /// omitted. Launcher arguments that can't be parsed need input.
    Defaults,
}

/// A value only a person can supply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    /// Heroic's launcher arguments, which couldn't be parsed.
    LauncherArgs,
}

/// What happens to one thing Heroic reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// It became a setting, so nothing is left to review.
    Carried,
    /// The chosen runner makes it moot.
    Covered,
    /// A setting wineo manages itself replaces it.
    Dropped,
    /// Wineo has nowhere to put it, so it isn't imported.
    Omitted,
    /// It stays, as something to know about rather than fix.
    Kept,
    /// The import can't go ahead until it's dealt with.
    Blocking,
    /// A person has to supply a value.
    NeedsInput(InputKind),
    /// A person supplied the value it needed.
    Fixed,
}

/// One issue Heroic reported and what the plan does about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub issue: HeroicIssue,
    pub resolution: Resolution,
}

impl Finding {
    /// Whether the finding still matters after the runner was chosen.
    pub fn is_active(&self) -> bool {
        !matches!(self.resolution, Resolution::Carried | Resolution::Covered)
    }
}

/// A conflict with a setting wineo manages itself, which import drops rather
/// than refusing over. Runner and prefix conflicts still block.
pub fn is_dropped_conflict(issue: &HeroicIssue) -> bool {
    issue.kind == HeroicIssueKind::Conflict
        && !matches!(
            issue.field.as_deref(),
            Some("wineVersion") | Some("winePrefix")
        )
}

fn is_anti_cheat(issue: &HeroicIssue) -> bool {
    matches!(
        issue.field.as_deref(),
        Some("eacRuntime") | Some("battlEyeRuntime")
    )
}

/// Something worth knowing about a plan before it is applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Warning {
    /// Other Heroic games use the same prefix.
    SharedPrefix(Vec<HeroicSharedPrefix>),
    /// Heroic disabled umu, which wineo uses for Proton. Holds Heroic's note.
    UmuDisabled(Message),
    /// Wine NVAPI needs DLLs that enabling variables doesn't install. Holds
    /// Heroic's note.
    NvapiNotInstalled(Message),
    /// Heroic's EAC or BattlEye runtime isn't imported.
    AntiCheatNotImported,
    /// This many unsupported settings aren't imported.
    Omitted(usize),
    /// This many settings are dropped because wineo manages them.
    Dropped(usize),
    /// Settings that need a look, like a runner Wayland doesn't support.
    NeedsAttention(Vec<HeroicIssue>),
}

/// A DXVK or vkd3d-proton build the plan needs that isn't installed.
#[derive(Debug)]
pub struct MissingBuild {
    pub component: Component,
    /// The exact version asked for, or None for the latest.
    pub version: Option<String>,
    error: Error,
}

impl MissingBuild {
    fn from_error(error: Error) -> std::result::Result<Self, Error> {
        let (name, version) = match &error {
            Error::NoBuilds { component, .. } => (*component, None),
            Error::UnknownBuild {
                component, name, ..
            } => (*component, Some(name.clone())),
            _ => return Err(error),
        };
        match Component::ALL.into_iter().find(|c| c.as_str() == name) {
            Some(component) => Ok(Self {
                component,
                version,
                error,
            }),
            None => Err(error),
        }
    }

    /// The error's own message, hint included.
    pub fn message(&self) -> Message {
        Message::top_error(&self.error)
    }

    /// The error the build's absence would have caused.
    pub fn into_error(self) -> Error {
        self.error
    }
}

/// Whether to write a desktop entry for the imported target, and what to
/// call it. Kept separate from `HeroicImport` since it isn't a Heroic
/// setting, and separate from `ImportRequest` since it isn't generic to
/// every import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopEntry {
    pub enabled: bool,
    pub name: String,
}

/// What a plan starts from, before anything is edited.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The environment's name. Defaults to one suggested from the title.
    pub name: Option<String>,
    /// Keep the prefix where it is instead of copying it.
    pub adopt: bool,
    /// Where a copy goes. Defaults to the configured prefix root.
    pub destination: Option<PathBuf>,
    /// Resolves a missing registry architecture marker.
    pub arch: Option<Arch>,
}

/// A setter's reason for refusing a value.
#[derive(Debug)]
pub enum PlanError {
    InvalidName(Text),
    EmptyExecutable,
    InvalidArguments(Text),
    EmptyDesktopName,
    EnvironmentFormat,
    EnvironmentName(String),
    ManagedEnvironment(String),
    /// Something Heroic stored, or the game's exe, keeps it from being
    /// imported. Holds why.
    Blocked(Message),
    Config(Error),
}

impl PlanError {
    pub(crate) fn text(&self) -> Text {
        match self {
            Self::InvalidName(problem) => text!("core-heroic-plan-name", problem),
            Self::EmptyExecutable => text!("core-heroic-plan-exe-empty"),
            Self::InvalidArguments(problem) => problem.clone(),
            Self::EmptyDesktopName => text!("core-heroic-plan-desktop-name"),
            Self::EnvironmentFormat => text!("core-heroic-plan-env-format"),
            Self::EnvironmentName(name) => text!("core-heroic-plan-env-name", name),
            Self::ManagedEnvironment(name) => text!("core-heroic-plan-env-managed", name),
            // Each is worded as what it holds, not from here.
            Self::Blocked(reason) => Text::plain(reason.to_string()),
            Self::Config(error) => Text::plain(error.to_string()),
        }
    }
}

impl From<Error> for PlanError {
    fn from(error: Error) -> Self {
        Self::Config(error)
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for PlanError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config(error) => error.source(),
            _ => None,
        }
    }
}

/// `KEY=VALUE` entries as a map, refusing a malformed or wineo-managed name.
/// The first bad entry decides the error, and a repeated key keeps its last
/// value.
pub(super) fn parse_environment<S: AsRef<str>>(
    entries: impl IntoIterator<Item = S>,
) -> Result<BTreeMap<String, String>, PlanError> {
    let mut env = BTreeMap::new();
    for entry in entries {
        let Some((key, value)) = entry.as_ref().split_once('=') else {
            return Err(PlanError::EnvironmentFormat);
        };
        if key.is_empty() || key.contains(['=', '\0']) {
            return Err(PlanError::EnvironmentName(key.to_owned()));
        }
        if crate::heroic::MANAGED_ENV.contains(&key) {
            return Err(PlanError::ManagedEnvironment(key.to_owned()));
        }
        env.insert(key.to_owned(), value.to_owned());
    }
    Ok(env)
}

/// A Heroic game and everything decided about importing it: the settings it
/// carries over, what happens to each thing Heroic reported, and where the
/// prefix goes. Nothing is read or written after it's built, apart from the
/// checks its methods say they make.
#[derive(Debug, Clone)]
pub struct GamePlan {
    original: HeroicImport,
    import: HeroicImport,
    findings: Vec<Finding>,
    shared_prefix: Vec<HeroicSharedPrefix>,
    runner_dependencies: Vec<ExternalDependency>,
    runner: Runner,
    inspection: Inspection,
    request: ImportRequest,
    desktop: DesktopEntry,
    /// Set only when migrating a GOG game.
    gog_id: Option<String>,
}

/// Inspects the Windows game `id` and plans it against `runner`, an installed
/// runner name or alias.
pub fn plan_game(
    paths: &Paths,
    global: &GlobalConfig,
    source: &HeroicSource,
    id: &str,
    runner: &str,
    options: Options,
) -> anyhow::Result<GamePlan> {
    let (imported, shared) = source.inspect_with_shared_prefix(id)?;
    GamePlan::new(paths, global, imported, shared, runner, options)
}

impl GamePlan {
    /// Plans a game that was already inspected. This is the one place the
    /// runner pipeline runs: whatever the runner covers or carries over is
    /// settled here, and the rest is left as findings.
    pub fn new(
        paths: &Paths,
        global: &GlobalConfig,
        imported: HeroicImport,
        shared_prefix: Vec<HeroicSharedPrefix>,
        runner_name: &str,
        options: Options,
    ) -> anyhow::Result<Self> {
        let runner = Runners::new(paths, global)?.resolve(runner_name)?;
        Self::with_runner(
            paths,
            global,
            imported,
            shared_prefix,
            runner_name,
            runner,
            options,
        )
    }

    /// `new` for a runner that's already resolved, as `runner_name` names it.
    pub fn with_runner(
        paths: &Paths,
        global: &GlobalConfig,
        imported: HeroicImport,
        shared_prefix: Vec<HeroicSharedPrefix>,
        runner_name: &str,
        runner: Runner,
        options: Options,
    ) -> anyhow::Result<Self> {
        // Plan 0078 step 9 refuses Heroic import on macOS; until then nothing
        // here knows a bottle.
        runner.not_on_crossover()?;
        let inspection = import::inspect(&imported.prefix, Some(&runner), options.arch)
            .say(|| text!("core-heroic-plan-inspect"))?;
        let mut findings: Vec<Finding> = imported
            .issues
            .iter()
            .map(|issue| Finding {
                resolution: classify(issue, Policy::Defaults),
                issue: issue.clone(),
            })
            .collect();
        let mut import = imported.clone();
        clear_runner_dependency(&mut import, &mut findings);
        drop_runner_conflicts(&mut findings);
        suppress_covered_settings(&mut import, &mut findings, &runner);
        carry_over_components(&mut import, &mut findings, &runner);
        carry_over_wayland(&mut import, &mut findings, &runner);
        import.issues = active_issues(&findings);

        let name = options.name.unwrap_or_else(|| {
            crate::targets::suggest_name(&import.title, &import.exe.to_string_lossy())
        });
        let destination = if options.adopt {
            None
        } else {
            Some(match options.destination {
                Some(destination) => destination,
                None => global.prefix_root(paths)?.join(&name),
            })
        };
        let request = ImportRequest {
            source: import.prefix.clone(),
            name,
            runner: runner_name.to_owned(),
            destination,
            adopt: options.adopt,
            arch: options.arch,
        };
        let desktop = DesktopEntry {
            enabled: false,
            name: import.title.clone(),
        };
        Ok(Self {
            original: imported,
            import,
            findings,
            shared_prefix,
            runner_dependencies: Vec::new(),
            runner,
            inspection,
            request,
            desktop,
            gog_id: None,
        })
    }

    /// The game as Heroic reported it, before the runner shaped anything.
    pub fn heroic(&self) -> &HeroicImport {
        &self.original
    }

    /// The game as it will be imported. Its issues are the findings that still
    /// matter, and it reflects every edit made to the plan.
    pub fn resolved(&self) -> &HeroicImport {
        &self.import
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// Other Heroic games that use this game's prefix.
    pub fn shared_prefix(&self) -> &[HeroicSharedPrefix] {
        &self.shared_prefix
    }

    /// Links a copied Heroic runner still needs, when it was copied.
    pub fn runner_dependencies(&self) -> &[ExternalDependency] {
        &self.runner_dependencies
    }

    /// Records what copying Heroic's runner left linked outside wineo.
    pub fn set_runner_dependencies(&mut self, dependencies: Vec<ExternalDependency>) {
        self.runner_dependencies = dependencies;
    }

    pub fn runner(&self) -> &Runner {
        &self.runner
    }

    pub fn inspection(&self) -> &Inspection {
        &self.inspection
    }

    pub fn request(&self) -> &ImportRequest {
        &self.request
    }

    pub fn name(&self) -> &str {
        &self.request.name
    }

    pub fn is_adopt(&self) -> bool {
        self.request.adopt
    }

    /// Where the prefix will live once imported.
    pub fn destination(&self) -> &Path {
        if self.request.adopt {
            return &self.inspection.source_root;
        }
        self.request
            .destination
            .as_deref()
            .unwrap_or(&self.inspection.source_root)
    }

    pub fn desktop(&self) -> &DesktopEntry {
        &self.desktop
    }

    /// The GOG game the environment is created for, when migrating one.
    pub fn gog_id(&self) -> Option<&str> {
        self.gog_id.as_deref()
    }

    pub(crate) fn set_gog_id(&mut self, gog_id: &str) {
        self.gog_id = Some(gog_id.to_owned());
    }

    /// The DXVK and vkd3d-proton builds the import asks for.
    pub fn wanted(&self) -> Wanted {
        Wanted {
            dxvk: self.import.dxvk.clone(),
            vkd3d: self.import.vkd3d.clone(),
        }
    }

    /// Settles every finding by `policy`. Findings already carried, covered,
    /// or fixed by a person stay as they are.
    pub fn resolve(&mut self, policy: Policy) {
        for finding in &mut self.findings {
            if matches!(
                finding.resolution,
                Resolution::Carried | Resolution::Covered | Resolution::Fixed
            ) {
                continue;
            }
            finding.resolution = classify(&finding.issue, policy);
        }
    }

    /// The findings that stop the import.
    pub fn blocking(&self) -> impl Iterator<Item = &Finding> {
        self.findings
            .iter()
            .filter(|finding| finding.resolution == Resolution::Blocking)
    }

    /// The value a person still has to supply, if any.
    pub fn needs_input(&self) -> Option<InputKind> {
        self.findings
            .iter()
            .find_map(|finding| match finding.resolution {
                Resolution::NeedsInput(kind) => Some(kind),
                _ => None,
            })
    }

    /// Why this game can't be imported without anyone reviewing it, after
    /// `resolve(Policy::Defaults)`. The first of a setting that can't be
    /// imported, unparseable launcher arguments, or an unresolved setting.
    pub fn skip_reason(&self) -> Option<SkipReason> {
        if let Some(finding) = self.findings.iter().find(|finding| {
            finding.is_active()
                && finding.issue.kind == HeroicIssueKind::Invalid
                && finding.issue.field.as_deref() != Some("launcherArgs")
        }) {
            return Some(SkipReason::Blocked(finding.issue.message.clone()));
        }
        if self.findings.iter().any(|finding| {
            finding.is_active() && finding.issue.field.as_deref() == Some("launcherArgs")
        }) {
            return Some(SkipReason::LauncherArgs);
        }
        self.blocking()
            .next()
            .map(|finding| SkipReason::Blocked(finding.issue.message.clone()))
    }

    /// What's worth knowing before applying, in the order to show it.
    pub fn warnings(&self) -> Vec<Warning> {
        let issues: Vec<&HeroicIssue> = self
            .findings
            .iter()
            .filter(|finding| finding.is_active())
            .map(|finding| &finding.issue)
            .collect();
        let mut warnings = Vec::new();
        if !self.shared_prefix.is_empty() {
            warnings.push(Warning::SharedPrefix(self.shared_prefix.clone()));
        }
        let find = |field: &str| {
            issues
                .iter()
                .find(|issue| issue.field.as_deref() == Some(field))
        };
        if let Some(issue) = find("disableUMU") {
            warnings.push(Warning::UmuDisabled(issue.message.clone()));
        }
        if let Some(issue) = find("autoInstallDxvkNvapi") {
            warnings.push(Warning::NvapiNotInstalled(issue.message.clone()));
        }
        if issues.iter().any(|issue| is_anti_cheat(issue)) {
            warnings.push(Warning::AntiCheatNotImported);
        }
        let omitted = issues
            .iter()
            .filter(|issue| {
                issue.kind == HeroicIssueKind::Unsupported
                    && !is_anti_cheat(issue)
                    && issue.field.as_deref() != Some("disableUMU")
            })
            .count();
        if omitted > 0 {
            warnings.push(Warning::Omitted(omitted));
        }
        let dropped = issues
            .iter()
            .filter(|issue| is_dropped_conflict(issue))
            .count();
        if dropped > 0 {
            warnings.push(Warning::Dropped(dropped));
        }
        let attention: Vec<HeroicIssue> = issues
            .iter()
            .filter(|issue| {
                matches!(
                    issue.kind,
                    HeroicIssueKind::NeedsAttention | HeroicIssueKind::External
                ) && !is_anti_cheat(issue)
                    && issue.field.as_deref() != Some("autoInstallDxvkNvapi")
            })
            .map(|issue| (*issue).clone())
            .collect();
        if !attention.is_empty() {
            warnings.push(Warning::NeedsAttention(attention));
        }
        warnings
    }

    /// Whether the DXVK and vkd3d-proton builds the import asks for are
    /// installed, as an error when they aren't. Planning takes no build locks,
    /// so a dry run leaves nothing behind; apply locks them.
    pub fn check_builds(&self, paths: &Paths, global: &GlobalConfig) -> crate::Result<()> {
        install::resolve_available(
            paths,
            global,
            &self.request.name,
            &self.runner,
            &self.wanted(),
        )
        .map(|_| ())
    }

    /// The build that's missing, if one is. Any other reason the import
    /// can't get its builds is an error.
    pub fn missing_build(
        &self,
        paths: &Paths,
        global: &GlobalConfig,
    ) -> crate::Result<Option<MissingBuild>> {
        match self.check_builds(paths, global) {
            Ok(()) => Ok(None),
            Err(error) => MissingBuild::from_error(error).map(Some),
        }
    }

    // -- Editing --

    /// Renames the environment. A copy destination that followed the old name
    /// follows the new one.
    pub fn set_name(
        &mut self,
        paths: &Paths,
        global: &GlobalConfig,
        new_name: &str,
    ) -> Result<(), PlanError> {
        if let Some(problem) = name::problem(new_name) {
            return Err(PlanError::InvalidName(problem));
        }
        let root = global.prefix_root(paths)?;
        let uses_default =
            self.request.destination.as_deref() == Some(root.join(&self.request.name).as_path());
        self.request.name = new_name.to_owned();
        if uses_default && !self.request.adopt {
            self.request.destination = Some(root.join(new_name));
        }
        Ok(())
    }

    pub fn set_executable(&mut self, exe: PathBuf) -> Result<(), PlanError> {
        if exe.as_os_str().is_empty() {
            return Err(PlanError::EmptyExecutable);
        }
        self.import.exe = exe;
        Ok(())
    }

    /// None goes back to the default working directory.
    pub fn set_working_directory(&mut self, cwd: Option<PathBuf>) {
        self.import.cwd = cwd;
    }

    /// Reads a path the way a person types it: absolute, `~/...`, or relative
    /// to the prefix.
    pub fn resolve_path(&self, paths: &Paths, value: &str) -> Result<PathBuf, PlanError> {
        let path = Path::new(value);
        if path.is_absolute() || value == "~" || value.starts_with("~/") {
            Ok(paths.absolute(value)?)
        } else {
            Ok(self.import.prefix.join(path))
        }
    }

    /// Sets the launcher arguments from the text Heroic keeps them as. It
    /// also answers a finding that asked for them.
    pub fn set_launcher_args(&mut self, value: &str) -> Result<(), PlanError> {
        let args = parse_launcher_args(value).map_err(PlanError::InvalidArguments)?;
        self.import.args = args;
        self.import.launcher_args = value.to_owned();
        for finding in &mut self.findings {
            if finding.resolution == Resolution::NeedsInput(InputKind::LauncherArgs) {
                finding.resolution = Resolution::Fixed;
            }
        }
        Ok(())
    }

    /// Replaces the environment with `KEY=VALUE` entries. Variables wineo
    /// manages can't be set.
    pub fn set_environment<S: AsRef<str>>(
        &mut self,
        entries: impl IntoIterator<Item = S>,
    ) -> Result<(), PlanError> {
        let env = parse_environment(entries)?;
        self.import.env = env;
        for finding in &mut self.findings {
            if finding.issue.field.as_deref().is_some_and(|field| {
                field.starts_with("enviromentOptions")
                    || crate::heroic::MANAGED_ENV.contains(&field)
            }) {
                finding.resolution = Resolution::Fixed;
            }
        }
        Ok(())
    }

    pub fn set_gamemode(&mut self, enabled: bool) {
        self.import.gamemode = Some(enabled);
    }

    pub fn set_wayland(&mut self, enabled: bool) -> Result<(), PlanError> {
        if enabled && !self.runner.supports_wayland() {
            return Err(PlanError::Blocked(
                text!("core-heroic-plan-wayland", runner = self.runner.name()).into(),
            ));
        }
        self.import.wayland = Some(enabled);
        if !enabled && self.import.enable_hdr {
            self.import.enable_hdr = false;
            self.import.env.remove(if self.runner.is_proton() {
                "PROTON_ENABLE_HDR"
            } else {
                "DXVK_HDR"
            });
        }
        self.fix_findings(|field| field == "enableWineWayland");
        Ok(())
    }

    pub fn set_mangohud(&mut self, enabled: bool) {
        self.import.mangohud = Some(enabled);
    }

    pub fn set_gamescope(&mut self, setting: Option<GamescopeSetting>) {
        self.import.gamescope = setting;
        self.fix_findings(|field| field.starts_with("gamescope."));
    }

    pub fn set_hdr(&mut self, enabled: bool) -> Result<(), PlanError> {
        if enabled && self.import.wayland != Some(true) {
            return Err(PlanError::Blocked(text!("core-heroic-plan-hdr").into()));
        }
        let key = if self.runner.is_proton() {
            "PROTON_ENABLE_HDR"
        } else {
            "DXVK_HDR"
        };
        if enabled {
            self.import.env.insert(key.to_owned(), "1".to_owned());
        } else {
            self.import.env.remove(key);
        }
        self.import.enable_hdr = enabled;
        self.fix_findings(|field| field == "enableHDR");
        Ok(())
    }

    fn fix_findings(&mut self, applies: impl Fn(&str) -> bool) {
        for finding in &mut self.findings {
            if finding.issue.field.as_deref().is_some_and(&applies) {
                finding.resolution = Resolution::Fixed;
            }
        }
    }

    /// Keeps the prefix where it is. Later launches modify it.
    pub fn set_adopt(&mut self) {
        self.request.adopt = true;
        self.request.destination = None;
    }

    /// Copies the prefix into `destination`, or the configured prefix root.
    pub fn set_copy(
        &mut self,
        paths: &Paths,
        global: &GlobalConfig,
        destination: Option<PathBuf>,
    ) -> Result<(), PlanError> {
        let destination = match destination.or_else(|| self.request.destination.clone()) {
            Some(destination) => destination,
            None => global.prefix_root(paths)?.join(&self.request.name),
        };
        self.request.adopt = false;
        self.request.destination = Some(destination);
        Ok(())
    }

    pub fn set_desktop_enabled(&mut self, enabled: bool) {
        self.desktop.enabled = enabled;
    }

    pub fn set_desktop_name(&mut self, name: &str) -> Result<(), PlanError> {
        if name.is_empty() {
            return Err(PlanError::EmptyDesktopName);
        }
        self.desktop.name = name.to_owned();
        Ok(())
    }

    // -- Output --

    /// The settings the environment is registered with.
    pub fn settings(&self) -> ImportedSettings {
        let imported = &self.import;
        let destination = self
            .request
            .destination
            .as_deref()
            .unwrap_or(&self.inspection.source_root);
        let rebase = |path: &Path| {
            if self.request.adopt {
                return path.to_owned();
            }
            path.strip_prefix(&self.inspection.source_root)
                .map(|relative| destination.join(relative))
                .unwrap_or_else(|_| path.to_owned())
        };
        let exe = rebase(&imported.exe);
        let cwd = imported.cwd.as_deref().map(rebase);
        let target_name = crate::targets::suggest_name(&imported.title, &exe.to_string_lossy());
        let mut targets = BTreeMap::new();
        targets.insert(
            target_name,
            Target {
                exe: exe.to_string_lossy().into_owned(),
                args: imported.args.clone(),
                cwd: cwd.map(|path| path.to_string_lossy().into_owned()),
                default: true,
                gamemode: None,
                wayland: None,
                mangohud: None,
                gamescope: None,
                hooks: None,
                desktop: self.desktop.enabled,
                name: self.desktop.enabled.then(|| self.desktop.name.clone()),
            },
        );
        ImportedSettings {
            targets,
            env: imported.env.clone(),
            gamemode: imported.gamemode,
            wayland: imported.wayland,
            mangohud: imported.mangohud,
            gamescope: imported.gamescope.clone(),
            hooks: imported.hooks.clone(),
            dxvk: imported.dxvk.clone(),
            vkd3d: imported.vkd3d.clone(),
            heroic_id: Some(imported.id.clone()),
            gog_id: self.gog_id.clone(),
            ..ImportedSettings::default()
        }
    }

    /// The full detail an import log records: every Heroic field, every link,
    /// and the global settings that apply, none of it collapsed or hidden.
    pub fn log_text(&self, global: &GlobalConfig, source: &HeroicSource) -> String {
        let imported = &self.import;
        let inspection = &self.inspection;
        let request = &self.request;
        let mut out = String::new();
        out.push_str(&format!(
            "Heroic game: {} ({})\n",
            imported.title, imported.id
        ));
        out.push_str(&format!("  source: {}\n", source.config_dir().display()));
        out.push_str(&format!("  prefix: {}\n", imported.prefix.display()));
        out.push_str(&format!(
            "  runner: {} ({:?})\n",
            imported.runner.name, imported.runner.kind
        ));
        if let Some(runner_source) = &imported.runner.source {
            out.push_str(&format!("    copied from: {}\n", runner_source.display()));
        }
        out.push_str(&format!("  executable: {}\n", imported.exe.display()));
        out.push_str(&format!("  arguments: {:?}\n", imported.args));
        out.push_str(&format!(
            "  working directory: {}\n",
            imported
                .cwd
                .as_deref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "default".to_owned())
        ));
        out.push_str(&format!("  gamemode: {:?}\n", imported.gamemode));
        out.push_str(&format!("  wayland: {:?}\n", imported.wayland));
        out.push_str(&format!("  mangohud: {:?}\n", imported.mangohud));
        out.push_str(&format!("  gamescope: {:?}\n", imported.gamescope));
        if !imported.env.is_empty() {
            out.push_str("  environment:\n");
            for (key, value) in &imported.env {
                out.push_str(&format!("    {key}={}\n", redact_env_value(key, value)));
            }
        }
        if !imported.external_dependencies.is_empty() {
            out.push_str("  external files:\n");
            for path in &imported.external_dependencies {
                out.push_str(&format!("    {}\n", path.display()));
            }
        }
        out.push_str("  settings review:\n");
        for item in &imported.settings_review.carried {
            out.push_str(&format!("    carried: {} = {}\n", item.field, item.detail));
        }
        for item in &imported.settings_review.needs_attention {
            out.push_str(&format!("    review: {} = {}\n", item.field, item.detail));
        }
        for item in &imported.settings_review.unsupported {
            out.push_str(&format!(
                "    unsupported: {} = {}\n",
                item.field, item.detail
            ));
        }
        if !imported.issues.is_empty() {
            out.push_str("  issues:\n");
            for issue in &imported.issues {
                out.push_str(&format!(
                    "    {:?}{}: {}\n",
                    issue.kind,
                    issue
                        .field
                        .as_deref()
                        .map(|field| format!(" {field}"))
                        .unwrap_or_default(),
                    issue.message
                ));
            }
        }
        out.push_str(&format!(
            "  inspection: layout {:?}, arch {}, source {}\n",
            inspection.layout,
            inspection.arch,
            inspection.source_root.display()
        ));
        if !inspection.external_dependencies.is_empty() {
            out.push_str("  links:\n");
            for link in &inspection.external_dependencies {
                out.push_str(&format!(
                    "    {} -> {}\n",
                    link.source.display(),
                    link.target.display()
                ));
            }
        }
        out.push_str(&format!(
            "  import: name {}, runner {}, {}\n",
            request.name,
            request.runner,
            if request.adopt {
                "adopted in place".to_owned()
            } else {
                format!(
                    "copied to {}",
                    request
                        .destination
                        .as_deref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default()
                )
            }
        ));
        out.push_str(&format!(
            "  desktop entry: {}\n",
            if self.desktop.enabled {
                self.desktop.name.as_str()
            } else {
                "no"
            }
        ));
        if global.gamemode.is_some() || !global.env.is_empty() {
            out.push_str("  global settings:\n");
            if let Some(enabled) = global.gamemode {
                out.push_str(&format!("    gamemode: {enabled}\n"));
            }
            for (key, value) in &global.env {
                out.push_str(&format!("    {key}={}\n", redact_env_value(key, value)));
            }
        }
        for line in shared_prefix_lines(&self.shared_prefix, request.adopt, true) {
            out.push_str(&format!("  shared prefix: {line}\n"));
        }
        for line in runner_dependency_lines(&self.runner_dependencies, true) {
            out.push_str(&format!("  runner dependency: {line}\n"));
        }
        out
    }
}

/// The value to show for an environment variable, hiding the ones that look
/// like credentials.
pub fn redact_env_value(key: &str, value: &str) -> String {
    let key = key.to_ascii_lowercase();
    if ["pass", "secret", "token", "key", "auth", "credential"]
        .iter()
        .any(|part| key.contains(part))
    {
        "<redacted>".to_owned()
    } else {
        value.to_owned()
    }
}

/// The note about other Heroic games sharing a prefix, as zero or one line.
pub fn shared_prefix_lines(shared: &[HeroicSharedPrefix], adopt: bool, verbose: bool) -> Vec<Text> {
    if shared.is_empty() {
        return Vec::new();
    }
    let games: Vec<Text> = shared
        .iter()
        .map(|HeroicSharedPrefix { title, id }| {
            if verbose {
                text!("core-heroic-shared-game", title, id)
            } else {
                Text::plain(title)
            }
        })
        .collect();
    let games = list(&games, text!("core-list-comma"));
    let total = shared.len();
    vec![if adopt {
        text!(
            "core-heroic-shared-adopted",
            count = count(total),
            total,
            games
        )
    } else {
        text!(
            "core-heroic-shared-copied",
            count = count(total),
            total,
            games
        )
    }]
}

/// The note about links a copied runner still needs, one line and then each
/// link when `verbose`.
pub fn runner_dependency_lines(deps: &[ExternalDependency], verbose: bool) -> Vec<Text> {
    if deps.is_empty() {
        return Vec::new();
    }
    let total = deps.len();
    let mut lines = vec![text!(
        "core-heroic-runner-links",
        count = count(total),
        total
    )];
    if verbose {
        lines.extend(deps.iter().map(|ExternalDependency { source, target }| {
            text!("core-heroic-runner-link", source, target)
        }));
    }
    lines
}

fn active_issues(findings: &[Finding]) -> Vec<HeroicIssue> {
    findings
        .iter()
        .filter(|finding| finding.is_active())
        .map(|finding| finding.issue.clone())
        .collect()
}

/// What a finding becomes under `policy`, for the ones still open.
fn classify(issue: &HeroicIssue, policy: Policy) -> Resolution {
    match policy {
        Policy::Strict => {
            let understood = issue.kind == HeroicIssueKind::External
                || (issue.kind == HeroicIssueKind::NeedsAttention
                    && issue.field.as_deref().is_some_and(|field| {
                        field == "enableWineWayland" || field.starts_with("gamescope.")
                    }));
            if understood {
                Resolution::Kept
            } else {
                Resolution::Blocking
            }
        }
        Policy::Defaults => match issue.kind {
            HeroicIssueKind::Invalid if issue.field.as_deref() == Some("launcherArgs") => {
                Resolution::NeedsInput(InputKind::LauncherArgs)
            }
            HeroicIssueKind::Invalid | HeroicIssueKind::Missing => Resolution::Blocking,
            HeroicIssueKind::Conflict if is_dropped_conflict(issue) => Resolution::Dropped,
            HeroicIssueKind::Conflict => Resolution::Blocking,
            HeroicIssueKind::Unsupported => Resolution::Omitted,
            HeroicIssueKind::NeedsAttention | HeroicIssueKind::External => Resolution::Kept,
        },
    }
}

/// Moves every open finding that `matches` to `resolution`, and says whether
/// there was one.
fn retire(
    findings: &mut [Finding],
    resolution: Resolution,
    matches: impl Fn(&HeroicIssue) -> bool,
) -> bool {
    let mut any = false;
    for finding in findings
        .iter_mut()
        .filter(|finding| finding.is_active() && matches(&finding.issue))
    {
        finding.resolution = resolution.clone();
        any = true;
    }
    any
}

fn clear_runner_dependency(import: &mut HeroicImport, findings: &mut [Finding]) {
    retire(findings, Resolution::Covered, |issue| {
        issue.field.as_deref() == Some("wineVersion")
            && matches!(
                issue.kind,
                HeroicIssueKind::NeedsAttention | HeroicIssueKind::External
            )
    });
    import
        .settings_review
        .needs_attention
        .retain(|item| item.field != "wineVersion");
    if let Some(source) = import.runner.source.as_ref() {
        import.external_dependencies.retain(|path| path != source);
    }
}

/// Covers the wineVersion/winePrefix Conflict issues, which just flag that
/// Heroic's own runner choice doesn't apply once wineo picks its own.
fn drop_runner_conflicts(findings: &mut [Finding]) {
    retire(findings, Resolution::Covered, |issue| {
        issue.kind == HeroicIssueKind::Conflict
            && matches!(
                issue.field.as_deref(),
                Some("wineVersion") | Some("winePrefix")
            )
    });
}

fn suppress_covered_settings(import: &mut HeroicImport, findings: &mut [Finding], runner: &Runner) {
    if !runner.is_proton() {
        return;
    }
    retire(
        findings,
        Resolution::Covered,
        |issue| matches!(issue.field.as_deref(), Some(field) if COVERED_BY_PROTON.contains(&field)),
    );
    import
        .settings_review
        .unsupported
        .retain(|item| !COVERED_BY_PROTON.contains(&item.field.as_str()));
    import
        .settings_review
        .carried
        .retain(|item| !COVERED_BY_PROTON.contains(&item.field.as_str()));
}

/// Heroic's `autoInstallDxvk`/`autoInstallVkd3d` become `dxvk`/`vkd3d =
/// "latest"` for a Wine (or system) chosen runner, which install their own
/// way; a Proton runner still drops them, which `suppress_covered_settings`
/// already handles.
fn carry_over_components(import: &mut HeroicImport, findings: &mut [Finding], runner: &Runner) {
    if runner.is_proton() {
        return;
    }
    if take_unsupported_issue(import, findings, "autoInstallDxvk") {
        import.dxvk = Some(crate::components::LATEST.to_owned());
        import.settings_review.carried.push(ReviewItem {
            field: "autoInstallDxvk".to_owned(),
            detail: Text::plain("dxvk=latest").into(),
        });
    }
    if take_unsupported_issue(import, findings, "autoInstallVkd3d") {
        import.vkd3d = Some(crate::components::LATEST.to_owned());
        import.settings_review.carried.push(ReviewItem {
            field: "autoInstallVkd3d".to_owned(),
            detail: Text::plain("vkd3d=latest").into(),
        });
    }
}

fn carry_over_wayland(import: &mut HeroicImport, findings: &mut Vec<Finding>, runner: &Runner) {
    if !import.enable_wine_wayland {
        if import.wayland == Some(false) {
            import.settings_review.carried.push(ReviewItem {
                field: "enableWineWayland".to_owned(),
                detail: Text::plain("wayland=false").into(),
            });
        }
        return;
    }
    if !runner.supports_wayland() {
        let detail = Message::from(text!("core-heroic-issue-wayland", runner = runner.name()));
        let issue = HeroicIssue {
            kind: HeroicIssueKind::NeedsAttention,
            field: Some("enableWineWayland".to_owned()),
            message: detail.clone(),
        };
        findings.push(Finding {
            resolution: classify(&issue, Policy::Defaults),
            issue,
        });
        import.settings_review.needs_attention.push(ReviewItem {
            field: "enableWineWayland".to_owned(),
            detail,
        });
        return;
    }
    import.wayland = Some(true);
    import.settings_review.carried.push(ReviewItem {
        field: "enableWineWayland".to_owned(),
        detail: Text::plain("wayland=true").into(),
    });
    if import.enable_hdr {
        let key = if runner.is_proton() {
            "PROTON_ENABLE_HDR"
        } else {
            "DXVK_HDR"
        };
        import
            .env
            .entry(key.to_owned())
            .or_insert_with(|| "1".to_owned());
        import.settings_review.carried.push(ReviewItem {
            field: "enableHDR".to_owned(),
            detail: text!("core-heroic-review-env-key", key).into(),
        });
        retire(findings, Resolution::Carried, |issue| {
            issue.field.as_deref() == Some("enableHDR")
        });
        import
            .settings_review
            .unsupported
            .retain(|item| item.field != "enableHDR");
    }
}

/// Carries every issue for `field` if Heroic's own setting was on, and says
/// whether it was.
fn take_unsupported_issue(
    import: &mut HeroicImport,
    findings: &mut [Finding],
    field: &str,
) -> bool {
    let had = findings.iter().any(|finding| {
        finding.is_active()
            && finding.issue.kind == HeroicIssueKind::Unsupported
            && finding.issue.field.as_deref() == Some(field)
    });
    if had {
        retire(findings, Resolution::Carried, |issue| {
            issue.field.as_deref() == Some(field)
        });
        import
            .settings_review
            .unsupported
            .retain(|item| item.field != field);
    }
    had
}

#[cfg(test)]
pub(super) mod tests;
