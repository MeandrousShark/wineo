//! `library.toml` as the commands that show progress and notes read it.

use wineo_core::library::{self, Library, Progress};
use wineo_core::paths::Paths;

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
            style::warning_stderr(format!("warning: {}", problem.message()))
        );
    }
    library
}

/// The word `list --progress` takes for no value.
pub const NONE: &str = "none";

/// Every key in the one order they're listed in.
pub fn keys() -> String {
    Progress::ALL.map(Progress::as_str).join(", ")
}

/// A value for `progress set`.
pub fn parse(value: &str) -> anyhow::Result<Progress> {
    Progress::parse(value).ok_or_else(|| {
        if value == NONE {
            anyhow::anyhow!("`none` isn't a progress value; use `wineo progress clear` instead")
        } else {
            anyhow::anyhow!("unknown progress `{value}`: use {}", keys())
        }
    })
}

/// A value for `list --progress`, where `none` is no value.
pub fn parse_filter(value: &str) -> anyhow::Result<Option<Progress>> {
    if value == NONE {
        return Ok(None);
    }
    Progress::parse(value)
        .map(Some)
        .ok_or_else(|| anyhow::anyhow!("unknown progress `{value}`: use {}, or {NONE}", keys()))
}
