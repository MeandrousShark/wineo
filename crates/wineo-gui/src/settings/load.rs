//! The blocking half of the settings page: reading an environment for the
//! page, saving through `settings::apply`, and opening the config file.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use wineo_core::target_path::ExeProblem;

use iced::Task;
use wineo_core::components::{Builds, Component};
use wineo_core::config::{Arch, GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::error::Error;
use wineo_core::external_runners::Source;
use wineo_core::install::Change;
use wineo_core::paths::Paths;
use wineo_core::runners::Runners;
use wineo_core::settings::{self, Applied, CheckError, ConfigFile};
use wineo_core::steam;
use wineo_core::themes::{self, ThemeKind, Themes};
use wineo_core::{art, library, prefix, programs, target_path, winpath};

use super::Event;
use super::appearance::{ToSave, is_new};
use super::form::{Edits, Inherited, Values};
use super::global;
use crate::Message;
use crate::language::{self, Saying, tr};
use crate::panel::PanelError;
use crate::task;
use crate::theme::{self, Appearance, Custom, PresetKind};

/// A runner the page offers. `proton` is `None` when it doesn't resolve, so
/// the kind can't be checked until save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunnerChoice {
    pub(crate) name: String,
    /// Set for another launcher's build, which the picker labels.
    pub(crate) launcher: Option<Source>,
    pub(crate) proton: Option<bool>,
}

impl fmt::Display for RunnerChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// The runner the environment is on now, as `check_runner` resolves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Current {
    pub(crate) name: String,
    pub(crate) proton: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Loaded {
    pub(crate) values: Values,
    pub(crate) native: bool,
    pub(crate) arch: Arch,
    pub(crate) inherited: Inherited,
    pub(crate) runners: Vec<RunnerChoice>,
    pub(crate) current: Option<Current>,
    /// Installed builds by name, empty on a native environment.
    pub(crate) dxvk_builds: Vec<String>,
    pub(crate) vkd3d_builds: Vec<String>,
    pub(crate) heroic_id: Option<String>,
    /// Set when the global config can't be read, so the page shows defaults.
    pub(crate) global_warning: Option<Saying>,
    /// Core refuses desktop entries in a portable folder.
    pub(crate) portable: bool,
    /// Each target with an art dir, and where it is, which removing the
    /// target deletes.
    pub(crate) target_art: BTreeMap<String, String>,
    pub(crate) wine_prefix: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(crate) enum Content {
    Form(Box<Loaded>),
    Global(Box<GlobalLoaded>),
    Error(Saying),
}

#[derive(Debug, Clone)]
pub(crate) struct GlobalLoaded {
    pub(crate) values: global::Values,
    pub(crate) appearance: Appearance,
    pub(crate) themes: Vec<Custom>,
    pub(crate) runners: Vec<RunnerChoice>,
    pub(crate) steam_found: bool,
}

/// The environment and global config files as read, so a later read can tell
/// whether either changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Texts {
    pub(crate) environment: Option<String>,
    pub(crate) global: Option<String>,
    /// `library.toml`'s `[appearance]` as read, on the global page. Only that
    /// table counts, since favorites and the library's view write the file
    /// too.
    pub(crate) appearance: Option<Appearance>,
    /// `[steam] auto_import`, `[desktop]`, `[view] coverflow_fullscreen`,
    /// `[details] lookup`, and `[input]` with its buttons, as read, on the
    /// global page, which are the only other parts of that file the page shows.
    pub(crate) auto_import: Option<bool>,
    pub(crate) desktop: Option<library::Desktop>,
    pub(crate) coverflow_fullscreen: Option<bool>,
    /// `[details] lookup`, which is unset until it's answered.
    pub(crate) details_lookup: Option<Option<bool>>,
    pub(crate) input: Option<library::Input>,
    /// The custom theme files as read, on the global page.
    pub(crate) themes: Option<Themes>,
    /// The game's Steam number and whether Steam may be asked about one, on
    /// its own page. It isn't part of the draft, so a change to it alone
    /// keeps the page's edits.
    pub(crate) number: Option<super::steam_number::Loaded>,
}

impl Texts {
    pub(crate) fn read(paths: &Paths, name: &str) -> Self {
        Self {
            environment: read_text(&paths.environment_config(name)),
            global: read_text(&paths.global_config()),
            appearance: None,
            auto_import: None,
            desktop: None,
            coverflow_fullscreen: None,
            details_lookup: None,
            input: None,
            themes: None,
            number: super::steam_number::load(paths, name),
        }
    }
    pub(crate) fn read_global(paths: &Paths) -> Self {
        let library = library::load(paths);
        Self {
            environment: None,
            global: read_text(&paths.global_config()),
            appearance: Some(library.appearance),
            auto_import: Some(library.steam.auto_import),
            desktop: Some(library.desktop),
            coverflow_fullscreen: Some(library.view.coverflow_fullscreen),
            details_lookup: Some(library.details.lookup),
            input: Some(library.input),
            themes: Some(themes::list(paths)),
            number: None,
        }
    }
}

/// One read of an environment.
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub(crate) texts: Texts,
    pub(crate) content: Content,
}

pub(crate) fn read_text(path: &PathBuf) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        // Unreadable reads as a change, which reloads into the error page.
        Err(err) => Some(format!("\0{err}")),
    }
}

pub(crate) fn snapshot(paths: &Paths, name: &str) -> Snapshot {
    let texts = Texts::read(paths, name);
    let content = match content(paths, name) {
        Ok(loaded) => Content::Form(Box::new(loaded)),
        Err(error) => Content::Error(Saying::of(&error)),
    };
    Snapshot { texts, content }
}

pub(crate) fn snapshot_global(paths: &Paths) -> Snapshot {
    let texts = Texts::read_global(paths);
    let content = match GlobalConfig::load(paths) {
        Ok(config) => {
            let mut values = global::Values::from_config(&config, texts.global.as_deref());
            values.auto_import = texts.auto_import.unwrap_or_default();
            values.desktop = texts.desktop.unwrap_or_default();
            values.coverflow_fullscreen = texts.coverflow_fullscreen.unwrap_or_default();
            values.details_lookup = texts.details_lookup.unwrap_or_default();
            values.input = texts.input.clone().unwrap_or_default();
            let (runners, _) = runner_choices(paths, &config, &values.runner);
            Content::Global(Box::new(GlobalLoaded {
                values,
                appearance: texts.appearance.clone().unwrap_or_default(),
                themes: texts
                    .themes
                    .as_ref()
                    .map(theme::customs)
                    .unwrap_or_default(),
                runners,
                steam_found: steam::active_for(paths, &config).is_some(),
            }))
        }
        Err(error) => Content::Error(Saying::top(&error)),
    };
    Snapshot { texts, content }
}

fn content(paths: &Paths, name: &str) -> anyhow::Result<Loaded> {
    let environment = Environment::load(paths, name)?;
    if matches!(&environment.config.kind, Kind::Proxied(_)) {
        return Ok(Loaded {
            values: Values::from_config(&environment.config),
            native: false,
            arch: Arch::default(),
            inherited: Inherited::default(),
            runners: Vec::new(),
            current: None,
            dxvk_builds: Vec::new(),
            vkd3d_builds: Vec::new(),
            heroic_id: environment.config.heroic_id.clone(),
            global_warning: None,
            portable: paths.portable_root().is_some(),
            target_art: target_art(paths, name, environment.config.targets.keys()),
            wine_prefix: None,
        });
    }
    // A broken global config shouldn't lock every environment's page, and
    // the tick reloads the page once it's fixed.
    let (global, global_warning) = match GlobalConfig::load(paths) {
        Ok(global) => (global, None),
        Err(_) => (
            GlobalConfig::default(),
            Some({
                let path = paths.global_config().display().to_string();
                Saying::said(move || tr!("settings-global-unreadable", path = path.as_str()))
            }),
        ),
    };
    let inherited = Inherited {
        gamemode: global.gamemode,
        mangohud: global.mangohud,
        wayland: global.wayland,
    };
    let mut values = Values::from_config(&environment.config);
    let wine = environment.config.wine();
    let (runners, current) = match wine {
        Some(wine) => runner_choices(paths, &global, &wine.runner),
        None => (Vec::new(), None),
    };
    // A portable prefix is stored relative to a root the field can't show,
    // and a typed path is resolved from the working directory on save.
    if wine.is_some() {
        values.prefix = paths.shown(&values.prefix);
    }
    let builds = |component| match wine {
        Some(_) => installed_builds(paths, &global, component),
        None => Vec::new(),
    };
    Ok(Loaded {
        native: matches!(environment.config.kind, Kind::Native),
        arch: wine.map(|wine| wine.arch).unwrap_or_default(),
        values,
        inherited,
        runners,
        current,
        dxvk_builds: builds(Component::Dxvk),
        vkd3d_builds: builds(Component::Vkd3d),
        heroic_id: environment.config.heroic_id.clone(),
        global_warning,
        portable: paths.portable_root().is_some(),
        target_art: target_art(paths, name, environment.config.targets.keys()),
        wine_prefix: wine_prefix(paths, &environment),
    })
}

fn target_art<'a>(
    paths: &Paths,
    name: &str,
    targets: impl Iterator<Item = &'a String>,
) -> BTreeMap<String, String> {
    let art_dir = paths.art_dir(name);
    targets
        .filter_map(|target| {
            let dir = art::target_dir(&art_dir, target);
            dir.is_dir().then(|| {
                let shown = paths
                    .contract(&dir)
                    .unwrap_or_else(|_| dir.display().to_string());
                (target.clone(), shown)
            })
        })
        .collect()
}

/// A program the add target form offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProgramChoice {
    pub(crate) name: String,
    pub(crate) exe: String,
}

/// What the add target form can pick from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Scan {
    Scanning,
    Programs {
        programs: Vec<ProgramChoice>,
        /// Held back as noise, like uninstallers, the way `setup` does.
        held_back: Vec<ProgramChoice>,
        unreadable: Vec<Saying>,
    },
    /// The prefix doesn't exist yet, so only a typed path works.
    NoPrefix,
    Failed(Saying),
}

/// The environment's wine prefix, which is `pfx/` inside a Proton one, once
/// it has been made.
fn wine_prefix(paths: &Paths, environment: &Environment) -> Option<PathBuf> {
    environment
        .prefix(paths)
        .ok()
        .and_then(|dir| prefix::wine_prefix_in(&dir))
}

/// Lists what's installed in the prefix, the way `wineo setup` does.
pub(crate) fn scan(paths: &Paths, name: &str) -> Scan {
    let environment = match Environment::load(paths, name) {
        Ok(environment) => environment,
        Err(error) => return Scan::Failed(PanelError::from_error(&error.into()).text),
    };
    let Some(wine_prefix) = wine_prefix(paths, &environment) else {
        return Scan::NoPrefix;
    };
    let choices = |found: &[programs::Program]| {
        found
            .iter()
            .map(|program| ProgramChoice {
                name: program.name.clone(),
                exe: program.exe.clone(),
            })
            .collect()
    };
    match programs::scan(&wine_prefix) {
        Ok(listing) => Scan::Programs {
            programs: choices(&listing.programs),
            held_back: choices(&listing.filtered),
            unreadable: listing
                .unreadable
                .iter()
                .map(|(shortcut, reason)| {
                    let shortcut = shortcut.to_string();
                    Saying::from(reason.text()).framed(move |reason| {
                        tr!(
                            "settings-shortcut-skipped",
                            shortcut = shortcut.as_str(),
                            reason = reason
                        )
                    })
                })
                .collect(),
        },
        Err(error) => Scan::Failed(PanelError::from_error(&error.into()).text),
    }
}

/// Resolves a typed target path after enforcing the GUI's stable path rule.
pub(crate) fn resolve_exe(paths: &Paths, name: &str, typed: &str) -> Result<String, Saying> {
    let typed = target_path::clean_path(typed);
    if typed.is_empty() {
        return Err(Saying::said(crate::words::target_path_empty));
    }
    let bare = !typed.contains('/') && !typed.starts_with('~');
    let windows = winpath::is_windows_path(&typed);
    let relative =
        !bare && !windows && !Path::new(&typed).is_absolute() && !typed.starts_with("~/");
    if relative && paths.portable_root().is_none() {
        return Err(Saying::said(|| tr!("settings-path-relative")));
    }
    let typed = if relative {
        paths
            .config_path(&typed)
            .map_err(|error| Saying::top(&error))?
            .display()
            .to_string()
    } else {
        typed
    };
    let environment = Environment::load(paths, name).map_err(|error| Saying::top(&error))?;
    if let Kind::Proxied(_) = environment.config.kind {
        return Err(Saying::top(&environment.config.no_prefix(name)));
    }
    if let Kind::Native = environment.config.kind {
        // A fallback to defaults isn't reported here, since the checkup
        // already lists it as `global_config_invalid`.
        let global = GlobalConfig::load_or_default(paths)
            .map_err(|error| Saying::top(&error))?
            .config;
        let mut env = global.env;
        env.extend(environment.config.env);
        return target_path::native_exe(paths, name, &env, &typed)
            .map_err(|problem| crate::words::target_path_error(&problem));
    }
    target_path::resolve_exe(paths, wine_prefix(paths, &environment).as_deref(), &typed).map_err(
        |problem| match &problem {
            // The one that isn't a sentence of its own.
            ExeProblem::Missing(_) => Saying::Stopped(Box::new(problem.message().into())),
            _ => crate::words::target_path_error(&problem),
        },
    )
}

/// The system wine, installed runners, and aliases, in `wineo runners` order,
/// plus the configured runner when it's none of those.
pub(crate) fn runner_choices(
    paths: &Paths,
    global: &GlobalConfig,
    configured: &str,
) -> (Vec<RunnerChoice>, Option<Current>) {
    let Ok(runners) = Runners::new(paths, global) else {
        return (
            vec![RunnerChoice {
                name: configured.to_owned(),
                launcher: None,
                proton: None,
            }],
            None,
        );
    };
    let listing = runners.list().unwrap_or_default();
    let mut choices: Vec<_> = runners
        .candidates(&listing)
        .into_iter()
        .map(|candidate| {
            let runner = candidate.runner.ok();
            RunnerChoice {
                name: candidate.name,
                launcher: runner
                    .as_ref()
                    .and_then(|runner| crate::runner_label::launcher(paths, runner)),
                proton: runner.map(|runner| runner.is_proton()),
            }
        })
        .collect();
    // A configured name is labeled by the build it resolves to.
    let resolved = |name: &str| {
        let runner = runners.resolve(name).ok();
        RunnerChoice {
            name: name.to_owned(),
            launcher: runner
                .as_ref()
                .and_then(|runner| crate::runner_label::launcher(paths, runner)),
            proton: runner.map(|runner| runner.is_proton()),
        }
    };
    if !choices.iter().any(|choice| choice.name == configured) {
        choices.push(resolved(configured));
    }
    let current = runners.resolve(configured).ok().map(|runner| Current {
        name: runner.name().to_owned(),
        proton: runner.is_proton(),
    });
    (choices, current)
}

/// The builds `wineo dxvk` or `wineo vkd3d` lists. An unreadable root offers
/// none, and save reports the problem if one is picked anyway.
fn installed_builds(paths: &Paths, global: &GlobalConfig, component: Component) -> Vec<String> {
    Builds::new(paths, global, component)
        .and_then(|builds| builds.list())
        .map(|listing| {
            listing
                .builds
                .iter()
                .map(|build| build.name().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// Why a component can't be set on this environment's runner, in the words
/// core refuses it with.
pub(crate) fn component_refusal(
    name: &str,
    current: Option<&Current>,
    component: Component,
) -> Option<String> {
    let current = current.filter(|current| current.proton)?;
    Some(
        language::top(&Error::ComponentOnProton {
            component: component.as_str(),
            environment: name.to_owned(),
            runner: current.name.clone(),
        })
        .whole(),
    )
}

pub(crate) fn kind_mismatch() -> String {
    tr!("settings-kind-mismatch")
}

/// What a save did, worded for the bar. `failed` came after `lines` had
/// already happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    pub(crate) lines: Vec<Saying>,
    pub(crate) failed: Option<Saying>,
    /// `failed` is `library.toml` refusing a write that Checkup can repair.
    pub(crate) checkup: bool,
    /// Each custom theme the save created, by its temporary id and its real
    /// one, so the edits that didn't land can use the real id.
    pub(crate) created: Vec<(String, String)>,
    /// What the environment's targets are now, for its card.
    pub(crate) targets: Option<Box<crate::library::Targets>>,
}

pub(crate) fn desktop_line(change: &wineo_core::desktop::Change) -> Saying {
    use wineo_core::desktop::Change;
    match change {
        Change::Skipped { target, reason } => {
            let target = target.clone();
            Saying::from(reason.clone()).framed(move |reason| {
                tr!(
                    "settings-desktop-skipped",
                    target = target.as_str(),
                    reason = reason
                )
            })
        }
        Change::Warning(warning) => warning_line(warning),
        Change::Wrote { target, icon: true } => {
            let target = target.clone();
            Saying::said(move || tr!("settings-desktop-added", target = target.as_str()))
        }
        Change::Wrote {
            target,
            icon: false,
        } => {
            let target = target.clone();
            Saying::said(move || tr!("settings-desktop-added-no-icon", target = target.as_str()))
        }
        Change::Updated { target } => {
            let target = target.clone();
            Saying::said(move || tr!("settings-desktop-updated", target = target.as_str()))
        }
        Change::Removed { target } => {
            let target = target.clone();
            Saying::said(move || tr!("settings-desktop-removed", target = target.as_str()))
        }
        Change::IconArtUnreadable { target } => {
            let target = target.clone();
            Saying::said(move || tr!("settings-desktop-icon-unreadable", target = target.as_str()))
        }
    }
}

fn warning_line(warning: &wineo_core::text::Message) -> Saying {
    Saying::from(warning.clone().one_line())
        .framed(|warning| tr!("settings-warning", warning = warning))
}

fn component_line(change: Change) -> Saying {
    Saying::said(move || match &change {
        Change::Installed { component, build } => tr!(
            "settings-component-installed",
            component = super::form::component_label(*component),
            build = build.as_str()
        ),
        Change::Replaced {
            component,
            from,
            to,
        } => tr!(
            "settings-component-replaced",
            component = super::form::component_label(*component),
            from = from.as_str(),
            to = to.as_str()
        ),
        Change::Removed { component, build } => tr!(
            "settings-component-removed",
            component = super::form::component_label(*component),
            build = build.as_str()
        ),
    })
}

pub(crate) fn report(name: impl Into<Saying>, applied: Applied) -> Report {
    let mut lines: Vec<Saying> = applied.warnings.iter().map(warning_line).collect();
    lines.extend(applied.components.iter().cloned().map(component_line));
    lines.extend(applied.desktop.iter().map(desktop_line));
    if let Some(runner) = &applied.changed_runner {
        let runner = runner.clone();
        lines.push(Saying::said(move || {
            tr!("settings-runner-changed", runner = runner.as_str())
        }));
    }
    if applied.running {
        let name = name.into();
        lines.push(Saying::said(move || {
            tr!("settings-running", name = name.whole())
        }));
    }
    Report {
        lines,
        failed: applied
            .failed
            .map(|error| PanelError::from_error(&error).text),
        checkup: false,
        created: Vec::new(),
        targets: None,
    }
}

pub(crate) fn save(paths: &Paths, name: &str, edits: &Edits) -> Result<Report, Saying> {
    let pairs: Vec<(&str, &str)> = edits
        .pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let unset: Vec<&str> = edits.unset.iter().map(String::as_str).collect();
    match settings::apply(paths, ConfigFile::Environment(name), &pairs, &unset) {
        Ok(applied) => Ok(Report {
            targets: crate::library::Targets::read(paths, name).map(Box::new),
            ..report(Saying::plain(name), applied)
        }),
        Err(error) => Err(match error.downcast_ref::<CheckError>() {
            Some(CheckError::RunnerKindMismatch { .. }) => Saying::said(kind_mismatch),
            None => PanelError::from_error(&error).text,
        }),
    }
}

pub(crate) fn save_global(paths: &Paths, edits: &Edits) -> Result<Report, Saying> {
    let pairs: Vec<(&str, &str)> = edits
        .pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let unset: Vec<&str> = edits.unset.iter().map(String::as_str).collect();
    settings::apply(paths, ConfigFile::Global, &pairs, &unset)
        .map(|applied| report(Saying::said(|| tr!("settings-global-name")), applied))
        .map_err(|error| PanelError::from_error(&error).text)
}

/// One Save on the global page: General's edits to `config.toml`, then the
/// Appearance tab's theme files (new, edited, renamed), its `[appearance]` in
/// `library.toml`, and last the theme deletes, so `library.toml` never names
/// a file that's gone. `auto_import`, `[desktop]`, `coverflow_fullscreen`,
/// `[details] lookup`, and `[input]` go to `library.toml` after General's edits. Each part runs
/// only when it has edits, and a failure stops the rest.
pub(crate) fn save_global_page(
    paths: &Paths,
    edits: &Edits,
    library_edits: impl Into<LibraryEdits>,
    appearance: Option<&ToSave>,
) -> Result<Report, Saying> {
    let LibraryEdits {
        auto_import,
        desktop,
        coverflow_fullscreen,
        details_lookup,
        input,
    } = library_edits.into();
    let mut report = Report {
        lines: Vec::new(),
        failed: None,
        checkup: false,
        created: Vec::new(),
        targets: None,
    };
    if !edits.is_empty() {
        report = save_global(paths, edits)?;
        if report.failed.is_some() {
            return Ok(report);
        }
    }
    if let Some(on) = auto_import
        && let Err(error) = library::set_auto_import(paths, on)
    {
        library_refused(paths, &error, &mut report);
        return Ok(report);
    }
    if let Some(desktop) = desktop
        && let Err(error) = library::set_desktop(paths, &desktop)
    {
        library_refused(paths, &error, &mut report);
        return Ok(report);
    }
    if let Some(on) = coverflow_fullscreen
        && let Err(error) = library::set_coverflow_fullscreen(paths, on)
    {
        library_refused(paths, &error, &mut report);
        return Ok(report);
    }
    if let Some(on) = details_lookup
        && let Err(error) = library::set_details_lookup_quietly(paths, on)
    {
        library_refused(paths, &error, &mut report);
        return Ok(report);
    }
    if let Some(input) = input
        && let Err(error) = library::set_input(paths, &input)
    {
        library_refused(paths, &error, &mut report);
        return Ok(report);
    }
    let Some(save) = appearance else {
        return Ok(report);
    };
    if let Err(error) = save_themes(paths, save, &mut report.created) {
        report.failed = Some(theme_error(error));
        return Ok(report);
    }
    if let Some(appearance) = &save.appearance {
        let mut appearance = appearance.clone();
        for id in [
            &mut appearance.dark,
            &mut appearance.light,
            &mut appearance.theme,
        ] {
            if let Some((_, real)) = report.created.iter().find(|(new, _)| new == id) {
                id.clone_from(real);
            }
        }
        // Every create landed or the save stopped above, so this is only a
        // guard against naming a file that doesn't exist.
        if [&appearance.dark, &appearance.light, &appearance.theme]
            .into_iter()
            .any(|id| is_new(id))
        {
            report.failed = Some(Saying::said(|| tr!("settings-theme-not-saved")));
            return Ok(report);
        }
        if let Err(error) = library::set_appearance(paths, &appearance) {
            library_refused(paths, &error, &mut report);
            return Ok(report);
        }
    }
    for id in &save.deletes {
        if let Err(error) = themes::delete(paths, id) {
            report.failed = Some(theme_error(error));
            return Ok(report);
        }
    }
    Ok(report)
}

fn library_refused(paths: &Paths, error: &Error, report: &mut Report) {
    report.failed = Some(crate::sort_control::error_text(paths, error));
    report.checkup = crate::sort_control::repairable(error);
}

fn kind_of(kind: PresetKind) -> ThemeKind {
    match kind {
        PresetKind::Dark => ThemeKind::Dark,
        PresetKind::Light => ThemeKind::Light,
    }
}

/// Creates, updates, then renames, recording each create as it lands.
fn save_themes(
    paths: &Paths,
    save: &ToSave,
    created: &mut Vec<(String, String)>,
) -> Result<(), Error> {
    for theme in &save.creates {
        let id = themes::create(
            paths,
            &theme.name,
            kind_of(theme.kind),
            theme.based_on.as_deref(),
            &theme.colors,
        )?;
        created.push((theme.id.clone(), format!("{}{id}", themes::CUSTOM_PREFIX)));
    }
    for theme in &save.updates {
        themes::update(
            paths,
            theme.file_id(),
            kind_of(theme.kind),
            theme.based_on.as_deref(),
            &theme.colors,
        )?;
    }
    // A rename can take a name another rename gives up, so those wait for
    // the rest and run again while any lands.
    let mut renames: Vec<&(String, String)> = save.renames.iter().collect();
    while !renames.is_empty() {
        let mut waiting = Vec::new();
        let mut refused = None;
        for rename in &renames {
            match themes::rename(paths, &rename.0, &rename.1) {
                Ok(_) => {}
                Err(Error::ThemeNameTaken) => {
                    waiting.push(*rename);
                    refused = Some(Error::ThemeNameTaken);
                }
                Err(error) => return Err(error),
            }
        }
        if waiting.len() == renames.len() {
            return Err(refused.unwrap_or(Error::ThemeNameTaken));
        }
        renames = waiting;
    }
    Ok(())
}

fn theme_error(error: Error) -> Saying {
    PanelError::from_error(&error.into()).text
}

pub(crate) fn load_task(
    paths: Paths,
    name: String,
    global: bool,
    generation: u64,
) -> Task<Message> {
    task::blocking_value(
        move || {
            if global {
                snapshot_global(&paths)
            } else {
                snapshot(&paths, &name)
            }
        },
        move |result| {
            Message::Settings(Event::Loaded(
                generation,
                result.unwrap_or_else(|error| Snapshot {
                    texts: Texts::default(),
                    content: Content::Error(error),
                }),
            ))
        },
    )
}

pub(crate) fn check_task(
    paths: Paths,
    name: String,
    global: bool,
    generation: u64,
    sequence: u64,
) -> Task<Message> {
    task::blocking_value(
        move || {
            if global {
                Texts::read_global(&paths)
            } else {
                Texts::read(&paths, &name)
            }
        },
        move |result| {
            // A failed read is left for the next tick.
            match result {
                Ok(texts) => Message::Settings(Event::Checked(generation, sequence, texts)),
                Err(_) => Message::Settings(Event::CheckFailed(generation, sequence)),
            }
        },
    )
}

/// General's edits that go to `library.toml` rather than the config file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LibraryEdits {
    pub(crate) auto_import: Option<bool>,
    pub(crate) desktop: Option<library::Desktop>,
    pub(crate) coverflow_fullscreen: Option<bool>,
    pub(crate) details_lookup: Option<bool>,
    pub(crate) input: Option<library::Input>,
}

impl LibraryEdits {
    pub(crate) fn is_empty(&self) -> bool {
        self.auto_import.is_none()
            && self.desktop.is_none()
            && self.coverflow_fullscreen.is_none()
            && self.details_lookup.is_none()
            && self.input.is_none()
    }
}

/// `auto_import` alone.
impl From<Option<bool>> for LibraryEdits {
    fn from(auto_import: Option<bool>) -> Self {
        Self {
            auto_import,
            desktop: None,
            coverflow_fullscreen: None,
            details_lookup: None,
            input: None,
        }
    }
}

pub(crate) fn save_task(
    paths: Paths,
    name: String,
    global: bool,
    edits: Edits,
    library_edits: LibraryEdits,
    appearance: Option<ToSave>,
    generation: u64,
) -> Task<Message> {
    task::blocking_value(
        move || {
            if global {
                save_global_page(&paths, &edits, library_edits, appearance.as_ref())
            } else {
                save(&paths, &name, &edits)
            }
        },
        move |result| Message::Settings(Event::Saved(generation, result.and_then(|saved| saved))),
    )
}

pub(crate) fn open_task(path: PathBuf) -> Task<Message> {
    task::blocking_value(
        move || run_opener(crate::open::command(&path)),
        |result| Message::Settings(Event::Opened(result.and_then(|opened| opened))),
    )
}

/// Asks the browser for `url`. A test only notes it.
pub(super) fn open_link(url: &'static str) -> Task<Message> {
    #[cfg(test)]
    {
        super::tests::LINKS.with_borrow_mut(|links| links.push(url));
        Task::none()
    }
    #[cfg(not(test))]
    crate::panel_details::wait_on_opener(crate::open::command(url), link_opened)
}

/// What the page hears back after asking for a link.
pub(super) fn link_opened(result: Result<(), Saying>) -> Message {
    Message::Settings(Event::LinkOpened(result))
}

/// Runs an opener and says which one failed, since each platform has its
/// own. Waited on, so the child is reaped rather than left a zombie.
pub(crate) fn run_opener(mut opener: std::process::Command) -> Result<(), Saying> {
    let program = opener.get_program().to_string_lossy().into_owned();
    let status = opener.status().map_err(|error| {
        let program = program.clone();
        Saying::top(&error).framed(move |error| {
            tr!(
                "settings-open-failed",
                program = program.as_str(),
                error = error
            )
        })
    })?;
    if status.success() {
        return Ok(());
    }
    let code = status.code();
    // The number and the signal's own name, like `9 (SIGKILL)`.
    let status = status.to_string();
    let signal = status.strip_prefix("signal: ").unwrap_or(&status);
    let signal = signal.trim_end_matches(" (core dumped)").to_owned();
    Err(Saying::said(move || match code {
        Some(code) => tr!(
            "settings-open-exited",
            program = program.as_str(),
            code = code
        ),
        None => tr!(
            "settings-open-killed",
            program = program.as_str(),
            signal = signal.as_str()
        ),
    }))
}

pub(crate) fn scan_task(
    paths: Paths,
    name: String,
    generation: u64,
    sequence: u64,
) -> Task<Message> {
    task::blocking_value(
        move || scan(&paths, &name),
        move |result| {
            Message::Settings(Event::Scanned(
                generation,
                sequence,
                result.unwrap_or_else(Scan::Failed),
            ))
        },
    )
}

pub(crate) fn resolve_task(
    paths: Paths,
    name: String,
    typed: String,
    generation: u64,
    sequence: u64,
) -> Task<Message> {
    task::blocking_value(
        move || resolve_exe(&paths, &name, &typed),
        move |result| {
            Message::Settings(Event::Resolved(
                generation,
                sequence,
                result.and_then(|resolved| resolved),
            ))
        },
    )
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::run_opener;
    use crate::language::redraw_tests::redrawn;

    #[test]
    fn a_failed_opener_is_named_by_the_program_that_ran() {
        assert_eq!(run_opener(Command::new("true")), Ok(()));
        let failed = run_opener(Command::new("false")).unwrap_err();
        assert!(failed.starts_with("false failed: "), "{failed}");
        redrawn(&failed, "false failed: exit status: 1", &["false"]);
        let mut killed = Command::new("sh");
        killed.args(["-c", "kill -9 $$"]);
        redrawn(
            &run_opener(killed).unwrap_err(),
            "sh failed: signal: 9 (SIGKILL)",
            &["sh", "SIGKILL"],
        );
        let missing = run_opener(Command::new("/nonexistent/open")).unwrap_err();
        assert!(
            missing.starts_with("Failed to run /nonexistent/open: "),
            "{missing}"
        );
    }
}
