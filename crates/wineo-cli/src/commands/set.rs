use std::process::ExitCode;

use anyhow::bail;
use wineo_core::edit;
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::settings::{self, ConfigFile};

use crate::commands::{components, desktop};
use crate::language::{self, tr};
use crate::style;

/// What follows `set --help`, as man pages get it.
pub(crate) const AFTER_HELP: &str = "Emulator settings use the emulator's own names:
  wineo set NAME emulation.options.Dolphin.Core.DSPHLE=False
  wineo set NAME emulation.options.video_smooth=true";

/// `AFTER_HELP` in the active language.
pub(crate) fn after_help() -> String {
    let heading = tr!("set-help-emulator");
    let dolphin = tr!("set-help-emulator-dolphin");
    let retroarch = tr!("set-help-emulator-retroarch");
    format!("{heading}\n  {dolphin}\n  {retroarch}")
}

#[derive(clap::Args)]
pub struct Args {
    /// Environment to change, left out with --global
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: Option<String>,

    /// Settings to change, like runner=wine or targets.app.exe='C:\app.exe'
    #[arg(
        value_name = "KEY=VALUE",
        add = clap_complete::ArgValueCompleter::new(crate::completion::settings)
    )]
    settings: Vec<String>,

    /// Remove a setting
    #[arg(long, value_name = "KEY")]
    unset: Vec<String>,

    /// Change the global config instead of an environment
    #[arg(long)]
    global: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    let mut settings = args.settings;
    let file = match (args.global, args.name.as_deref()) {
        (true, name) => {
            // clap can't tell the first setting from a name, but names never contain `=`.
            if let Some(first) = name {
                settings.insert(0, first.to_owned());
            }
            ConfigFile::Global
        }
        (false, Some(name)) if !name.contains('=') => ConfigFile::Environment(name),
        (false, _) => bail!(tr!("set-needs-name")),
    };
    if settings.is_empty() && args.unset.is_empty() {
        bail!(tr!("set-nothing-to-change"));
    }
    if let ConfigFile::Environment(name) = file {
        Environment::ensure_exists(paths, name)?;
    }
    let mut pairs = settings
        .iter()
        .map(|setting| edit::parse_assignment(setting))
        .collect::<Result<Vec<_>, _>>()?;
    let mut unset: Vec<&str> = args.unset.iter().map(String::as_str).collect();
    // The language lives in library.toml, so a config.toml this version
    // refuses can't stop it from being set.
    let language = match file {
        ConfigFile::Global => take_language(&mut pairs, &mut unset)?,
        ConfigFile::Environment(_) => None,
    };
    if pairs.is_empty() && unset.is_empty() {
        if let Some(language) = language {
            write_language(paths, language)?;
        }
        return Ok(ExitCode::SUCCESS);
    }

    let applied = settings::apply(paths, file, &pairs, &unset).map_err(|err| {
        if let (
            ConfigFile::Environment(name),
            Some(settings::CheckError::RunnerKindMismatch {
                current,
                changed,
                kind,
            }),
        ) = (file, err.downcast_ref::<settings::CheckError>())
        {
            anyhow::anyhow!(tr!(
                "set-runner-kind-mismatch",
                name = name,
                current = current.to_string(),
                changed = changed.to_string(),
                kind = kind.to_string()
            ))
        } else {
            err
        }
    })?;
    // Only an environment gets component, desktop, or running reports.
    let name = match file {
        ConfigFile::Environment(name) => name,
        ConfigFile::Global => "",
    };
    for warning in &applied.warnings {
        eprintln!("{}", language::warning_line(warning));
    }
    for change in &applied.components {
        eprintln!("{}", components::describe(change, name));
    }
    for key in &applied.not_set {
        eprintln!("{}", tr!("set-not-set", key = key.as_str()));
    }
    for change in &applied.desktop {
        eprintln!("{}", desktop::describe(change, name));
    }
    if let Some(runner) = &applied.changed_runner {
        eprintln!(
            "{}",
            tr!("set-prefix-not-migrated", runner = runner.as_str())
        );
    }
    if applied.running {
        eprintln!("{}", tr!("set-applies-next-start", name = name));
    }
    if let Some(err) = applied.failed {
        return Err(err);
    }
    // Only once the config edit worked, so a refused one changes nothing.
    if let Some(language) = language {
        write_language(paths, language)?;
    }
    Ok(ExitCode::SUCCESS)
}

/// What `set --global` does with `language`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language<'a> {
    Set(&'a str),
    Unset,
}

/// Takes `language` out of the settings and keys to unset, checking every
/// tag given. The last `language=` given wins, as with other keys, but a
/// malformed one anywhere is refused, as any malformed pair is.
fn take_language<'a>(
    pairs: &mut Vec<(&'a str, &'a str)>,
    unset: &mut Vec<&str>,
) -> anyhow::Result<Option<Language<'a>>> {
    let tags: Vec<&str> = pairs
        .iter()
        .filter(|(key, _)| *key == LANGUAGE)
        .map(|(_, tag)| *tag)
        .collect();
    pairs.retain(|(key, _)| *key != LANGUAGE);
    let unsets = unset.contains(&LANGUAGE);
    unset.retain(|key| *key != LANGUAGE);
    match (tags.last().copied(), unsets) {
        (Some(_), true) => bail!(tr!("set-language-set-and-unset")),
        (Some(tag), false) => {
            for tag in &tags {
                if wineo_core::gog::language::validate(tag).is_err() {
                    bail!(tr!("set-language-malformed", tag = *tag));
                }
            }
            Ok(Some(Language::Set(tag)))
        }
        (None, true) => Ok(Some(Language::Unset)),
        (None, false) => Ok(None),
    }
}

const LANGUAGE: &str = "language";

fn write_language(paths: &Paths, language: Language) -> anyhow::Result<()> {
    match language {
        Language::Set(tag) => {
            wineo_core::library::set_language(paths, Some(tag))?;
            if wineo_l10n::matching(tag).is_none() {
                let warning = tr!("set-language-no-catalog", tag = tag);
                eprintln!(
                    "{}",
                    style::warning_stderr(tr!("warning-line", message = warning))
                );
            }
        }
        Language::Unset => {
            if !wineo_core::library::set_language(paths, None)? {
                eprintln!("{}", tr!("set-not-set", key = LANGUAGE));
            }
        }
    }
    Ok(())
}
