//! `library.toml` as the commands that show progress and notes read it.

use wineo_core::library::{self, Library, Progress};
use wineo_core::paths::Paths;

use crate::language::{self, tr};
use crate::style;

/// For a command that writes progress or notes, or filters by them: a file
/// that can't be read is the command's error, never an empty library.
pub fn strict(paths: &Paths) -> anyhow::Result<Library> {
    let library = library::load(paths);
    match &library.problem {
        Some(problem) => Err(anyhow::anyhow!(problem.message())),
        None => Ok(library),
    }
}

/// For a command that only shows them beside everything else: a file that
/// can't be read is one warning, and nothing is shown for them.
pub fn lenient(paths: &Paths) -> Library {
    let library = library::load(paths);
    if let Some(problem) = &library.problem {
        eprintln!(
            "{}",
            style::warning_stderr(language::warning_line(&problem.message().into()))
        );
    }
    library
}

/// The word `list --progress` takes for no value.
pub const NONE: &str = "none";

/// Every key in the one order they're listed in.
pub fn keys() -> String {
    language::list(&Progress::ALL.map(Progress::as_str))
}

/// A value for `progress set`.
pub fn parse(value: &str) -> anyhow::Result<Progress> {
    Progress::parse(value).ok_or_else(|| {
        if value == NONE {
            anyhow::anyhow!(tr!("progress-none-is-not-a-value"))
        } else {
            let value = value.to_owned();
            language::told(move || tr!("progress-unknown", value = value.as_str(), keys = keys()))
        }
    })
}

/// A value for `list --progress`, where `none` is no value.
pub fn parse_filter(value: &str) -> anyhow::Result<Option<Progress>> {
    if value == NONE {
        return Ok(None);
    }
    Progress::parse(value).map(Some).ok_or_else(|| {
        let value = value.to_owned();
        language::told(move || {
            tr!(
                "progress-unknown-filter",
                value = value.as_str(),
                keys = keys(),
                none = NONE
            )
        })
    })
}

/// What was being saved when its environment was replaced.
#[derive(Debug, Clone, Copy)]
pub enum Saving {
    Progress,
    Notes,
}

/// The environment was replaced before its progress or notes could be
/// saved. It reads in English, for `--json`; `shown` says it to a person.
#[derive(Debug)]
pub struct Gone {
    pub name: String,
    pub saving: Saving,
}

impl std::fmt::Display for Gone {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.saving {
            Saving::Progress => "progress",
            Saving::Notes => "notes",
        };
        write!(
            formatter,
            "environment `{}` changed before its {what} could be saved",
            self.name
        )
    }
}

impl std::error::Error for Gone {}

/// `error` for a person to read: `Gone` in the terminal's language, and
/// anything else as it is.
pub fn shown(error: &anyhow::Error) -> String {
    match error.downcast_ref::<Gone>() {
        Some(gone) => {
            let name = gone.name.as_str();
            match gone.saving {
                Saving::Progress => tr!("library-gone-progress", name = name),
                Saving::Notes => tr!("library-gone-notes", name = name),
            }
        }
        None => language::error(error).whole(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The English JSON text and the en-US catalog say the same, so neither
    /// drifts from the other.
    #[test]
    fn gone_reads_the_same_in_json_and_in_en_us() {
        wineo_l10n::with_language("en-US", || {
            for saving in [Saving::Progress, Saving::Notes] {
                let gone = Gone {
                    name: "hades".to_owned(),
                    saving,
                };
                let json = gone.to_string();
                assert_eq!(shown(&anyhow::Error::from(gone)), json);
            }
        });
    }

    /// The joining of a list is core's, and the test language has none.
    #[test]
    fn an_unknown_progress_is_refused_in_one_language() {
        use crate::language::testing_tests::assert_all_english;
        assert_all_english(|| crate::error_message(&parse("nope").unwrap_err()));
        assert_all_english(|| crate::error_message(&parse_filter("nope").unwrap_err()));
    }
}
