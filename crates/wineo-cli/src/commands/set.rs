use std::process::ExitCode;

use anyhow::bail;
use wineo_core::edit;
use wineo_core::environment::Environment;
use wineo_core::library::{self, SortKey};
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
    let library = match file {
        ConfigFile::Global => LibrarySettings::take(&mut pairs, &mut unset)?,
        ConfigFile::Environment(_) => LibrarySettings::default(),
    };
    if pairs.is_empty() && unset.is_empty() {
        library.write(paths)?;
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
    library.write(paths)?;
    Ok(ExitCode::SUCCESS)
}

/// What `set --global` does with a setting `library.toml` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change<T> {
    Set(T),
    Unset,
}

impl<T> Change<T> {
    fn value(self) -> Option<T> {
        match self {
            Self::Set(value) => Some(value),
            Self::Unset => None,
        }
    }
}

const LANGUAGE: &str = "language";
const LIST_SORT: &str = "list.sort";
const LIST_FAVORITES_FIRST: &str = "list.favorites_first";

/// The settings that live in `library.toml`, so a `config.toml` this version
/// refuses can't stop them from being set, and an older wineo, which refuses a
/// `config.toml` key it doesn't know, still runs.
#[derive(Default)]
struct LibrarySettings<'a> {
    language: Option<Change<&'a str>>,
    list_sort: Option<Change<SortKey>>,
    list_favorites_first: Option<Change<bool>>,
}

impl<'a> LibrarySettings<'a> {
    /// Takes them out of the settings and keys to unset, checking every value
    /// given.
    fn take(pairs: &mut Vec<(&'a str, &'a str)>, unset: &mut Vec<&str>) -> anyhow::Result<Self> {
        Ok(Self {
            language: take(
                LANGUAGE,
                pairs,
                unset,
                |tag| match wineo_core::gog::language::validate(tag) {
                    Ok(_) => Ok(tag),
                    Err(_) => bail!(tr!("set-language-malformed", tag = tag)),
                },
            )?,
            list_sort: take(LIST_SORT, pairs, unset, |value| {
                SortKey::parse(value).ok_or_else(|| {
                    let value = value.to_owned();
                    language::told(move || {
                        tr!(
                            "set-list-sort-unknown",
                            key = LIST_SORT,
                            value = value.as_str(),
                            keys = language::list(&SortKey::ALL.map(SortKey::as_str))
                        )
                    })
                })
            })?,
            list_favorites_first: take(LIST_FAVORITES_FIRST, pairs, unset, |value| {
                value.parse().map_err(|_| {
                    anyhow::anyhow!(tr!(
                        "set-list-favorites-first-malformed",
                        key = LIST_FAVORITES_FIRST,
                        value = value
                    ))
                })
            })?,
        })
    }

    fn write(self, paths: &Paths) -> anyhow::Result<()> {
        if let Some(change) = self.language {
            write_language(paths, change)?;
        }
        if let Some(change) = self.list_sort {
            let changed = library::set_list_sort(paths, change.value())?;
            note_not_set(LIST_SORT, change, changed);
        }
        if let Some(change) = self.list_favorites_first {
            let changed = library::set_list_favorites_first(paths, change.value())?;
            note_not_set(LIST_FAVORITES_FIRST, change, changed);
        }
        Ok(())
    }
}

/// Takes `key` out of the settings and keys to unset. The last value given
/// wins, as with other keys, but a malformed one anywhere is refused, as any
/// malformed pair is.
fn take<'a, T>(
    key: &str,
    pairs: &mut Vec<(&'a str, &'a str)>,
    unset: &mut Vec<&str>,
    parse: impl Fn(&'a str) -> anyhow::Result<T>,
) -> anyhow::Result<Option<Change<T>>> {
    let given: Vec<&str> = pairs
        .iter()
        .filter(|(given, _)| *given == key)
        .map(|(_, value)| *value)
        .collect();
    pairs.retain(|(given, _)| *given != key);
    let unsets = unset.contains(&key);
    unset.retain(|given| *given != key);
    if unsets {
        if !given.is_empty() {
            bail!(tr!("set-and-unset", key = key));
        }
        return Ok(Some(Change::Unset));
    }
    let mut last = None;
    for value in given {
        last = Some(Change::Set(parse(value)?));
    }
    Ok(last)
}

fn note_not_set<T>(key: &str, change: Change<T>, changed: bool) {
    if matches!(change, Change::Unset) && !changed {
        eprintln!("{}", tr!("set-not-set", key = key));
    }
}

fn write_language(paths: &Paths, change: Change<&str>) -> anyhow::Result<()> {
    let changed = library::set_language(paths, change.value())?;
    note_not_set(LANGUAGE, change, changed);
    if let Change::Set(tag) = change
        && wineo_l10n::matching(tag).is_none()
    {
        let warning = tr!("set-language-no-catalog", tag = tag);
        eprintln!(
            "{}",
            style::warning_stderr(tr!("warning-line", message = warning))
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The joining of a list is core's, and the test language has none.
    #[test]
    fn an_unknown_sort_is_refused_in_one_language() {
        crate::language::testing_tests::assert_all_english(|| {
            let refused = LibrarySettings::take(&mut vec![(LIST_SORT, "nope")], &mut Vec::new());
            crate::error_message(&refused.map(|_| ()).unwrap_err())
        });
    }
}
