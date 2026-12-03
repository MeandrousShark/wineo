use std::fs;
use std::io::{self, IsTerminal, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command as Process, ExitCode, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use anyhow::Context;
use clap::Subcommand;
use clap_complete::ArgValueCompleter;
use signal_hook::consts::SIGINT;
use wineo_core::environment::Environment;
use wineo_core::library::{self, Guarded, Library, NotesSaved};
use wineo_core::paths::Paths;
use wineo_core::view::{CollectionError, NotesClearOutput, NotesOutput, NotesSavedOutput};

use super::{json, library_state};
use crate::style;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print an environment's notes
    Show(One),
    /// Edit an environment's notes in $VISUAL or $EDITOR
    Edit(One),
    /// Save an environment's notes, replacing what's there
    Set(Set),
    /// Remove environments' notes
    Clear(Clear),
}

#[derive(clap::Args)]
struct One {
    /// Environment whose notes these are
    #[arg(add = ArgValueCompleter::new(crate::completion::notes_environments))]
    name: String,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args)]
struct Set {
    /// Environment whose notes these are
    #[arg(add = ArgValueCompleter::new(crate::completion::notes_environments))]
    name: String,
    /// The notes, or `-` to read them from standard input. Empty clears
    /// them, and text starting with `-` goes after `--`
    text: String,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

#[derive(clap::Args)]
struct Clear {
    /// Environments to change
    #[arg(
        value_name = "ENV",
        required = true,
        add = ArgValueCompleter::new(crate::completion::notes_environments)
    )]
    names: Vec<String>,
    /// Print machine-readable JSON
    #[arg(long)]
    json: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    match args.command {
        Command::Show(args) => show(paths, &args),
        Command::Edit(args) => edit(paths, &args),
        Command::Set(args) => set(paths, &args),
        Command::Clear(args) => clear(paths, &args),
    }
}

/// What a name stands for here, with its entry's `added`.
enum Named {
    Environment(Option<jiff::Timestamp>),
    /// A library entry whose config is gone, which `show` and `clear` take
    /// so the notes `validate` points at can be read and removed.
    Stray(Option<jiff::Timestamp>),
}

fn named(paths: &Paths, library: &Library, name: &str, stray: bool) -> anyhow::Result<Named> {
    let entry = library.environments.get(name);
    let added = entry.and_then(|entry| entry.added);
    if Environment::check_config(paths, name)? {
        return Ok(Named::Environment(added));
    }
    match entry {
        Some(_) if stray => Ok(Named::Stray(added)),
        _ => Err(wineo_core::Error::UnknownEnvironment(name.to_owned()).into()),
    }
}

fn notes<'a>(library: &'a Library, name: &str) -> Option<&'a str> {
    library
        .environments
        .get(name)
        .and_then(|entry| entry.notes.as_deref())
}

fn show(paths: &Paths, args: &One) -> anyhow::Result<ExitCode> {
    let library = library_state::strict(paths)?;
    named(paths, &library, &args.name, true)?;
    let notes = notes(&library, &args.name);
    if args.json {
        json::print(&NotesOutput {
            name: &args.name,
            notes,
        })?;
    } else if let Some(notes) = notes {
        println!("{notes}");
    }
    Ok(ExitCode::SUCCESS)
}

fn set(paths: &Paths, args: &Set) -> anyhow::Result<ExitCode> {
    let text = if args.text == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .context("failed to read the notes from standard input")?;
        text
    } else {
        args.text.clone()
    };
    let library = library_state::strict(paths)?;
    let Named::Environment(added) = named(paths, &library, &args.name, false)? else {
        unreachable!("only `show` and `clear` take a stray entry")
    };
    let changed = match library::replace_notes_for(paths, &args.name, added, &text)? {
        Guarded::Set(changed) => changed,
        Guarded::Gone => return Err(gone(&args.name)),
    };
    let stored = library::clean_notes(&text);
    saved(&args.name, stored.as_deref(), changed, args.json)?;
    Ok(ExitCode::SUCCESS)
}

fn clear(paths: &Paths, args: &Clear) -> anyhow::Result<ExitCode> {
    let library = library_state::strict(paths)?;
    let mut output = NotesClearOutput {
        changed: Vec::new(),
        unchanged: Vec::new(),
        errors: Vec::new(),
    };
    // Each environment stands alone, like `progress clear`.
    for name in &args.names {
        let result = clear_one(paths, &library, name);
        if !args.json {
            match &result {
                Ok(true) => println!("Cleared notes for {name}"),
                Ok(false) => eprintln!("{name} has no notes"),
                Err(error) => {
                    eprintln!("{}", style::error_stderr(format!("error: {error:#}")));
                }
            }
        }
        match result {
            Ok(true) => output.changed.push(name),
            Ok(false) => output.unchanged.push(name),
            Err(error) => output.errors.push(CollectionError {
                name: name.clone(),
                message: format!("{error:#}"),
            }),
        }
    }
    if args.json {
        json::print(&output)?;
    }
    Ok(if output.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Whether it changed anything.
fn clear_one(paths: &Paths, library: &Library, name: &str) -> anyhow::Result<bool> {
    let answer = match named(paths, library, name, true)? {
        Named::Environment(added) => library::replace_notes_for(paths, name, added, "")?,
        Named::Stray(added) => library::clear_stray_notes(paths, name, added)?,
    };
    match answer {
        Guarded::Set(changed) => Ok(changed),
        Guarded::Gone => Err(gone(name)),
    }
}

fn gone(name: &str) -> anyhow::Error {
    anyhow::anyhow!("environment `{name}` changed before its notes could be saved")
}

/// What `set` and `edit` say once the notes are stored as `stored`.
fn saved(name: &str, stored: Option<&str>, changed: bool, json_output: bool) -> anyhow::Result<()> {
    if json_output {
        return json::print(&NotesSavedOutput {
            name,
            notes: stored,
            changed,
        });
    }
    match (changed, stored) {
        (true, Some(_)) => println!("Saved notes for {name}"),
        (true, None) => println!("Cleared notes for {name}"),
        (false, Some(_)) => eprintln!("The notes for {name} are unchanged"),
        (false, None) => eprintln!("{name} has no notes"),
    }
    Ok(())
}

const SET_INSTEAD: &str = "use `wineo notes set NAME TEXT`, or `-` for TEXT to read standard input";

fn edit(paths: &Paths, args: &One) -> anyhow::Result<ExitCode> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        anyhow::bail!("`wineo notes edit` needs a terminal; {SET_INSTEAD}");
    }
    let Some(editor) = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty())
    else {
        anyhow::bail!(
            "neither VISUAL nor EDITOR is set, so there's no editor to open; {SET_INSTEAD}"
        );
    };
    let name = args.name.as_str();
    let library = library_state::strict(paths)?;
    let Named::Environment(added) = named(paths, &library, name, false)? else {
        unreachable!("only `show` and `clear` take a stray entry")
    };
    let from = notes(&library, name);
    let path = library::write_notes_edit_file(paths, name, from)?;
    let written = fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;

    // Ignored while the editor runs, as git does, so Ctrl+C reaches only the
    // editor. A handler, not SIG_IGN, so the editor starts with the default.
    signal_hook::flag::register(SIGINT, Arc::new(AtomicBool::new(false)))
        .context("failed to set up signal handling")?;
    let mut script = editor.clone();
    script.push(" \"$@\"");
    let status = Process::new("sh")
        .arg("-c")
        .arg(&script)
        .arg("sh")
        .arg(&path)
        .status();
    let status = match status {
        Ok(status) => status,
        Err(error) => {
            return kept(
                &path,
                &format!("failed to start the editor: {error}"),
                Some(&written),
            );
        }
    };
    if !status.success() {
        return kept(&path, &editor_failed(status), None);
    }
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return kept(
                &path,
                &format!("failed to read {}: {error}", path.display()),
                None,
            );
        }
    };
    if bytes == written {
        remove(&path);
        // Nothing was typed, so nothing is saved, but what's stored may have
        // changed elsewhere meanwhile, and that's what gets reported.
        let now = library::load(paths);
        saved(name, notes(&now, name), false, args.json)?;
        return Ok(ExitCode::SUCCESS);
    }
    let Ok(text) = String::from_utf8(bytes) else {
        return kept(&path, "the notes aren't UTF-8 text", None);
    };
    let reason = match library::set_notes_for(paths, name, added, from, &text) {
        Ok(NotesSaved::Set(changed)) => {
            remove(&path);
            // What's stored now, never the editor's text, which may have
            // blank lines at the ends that weren't saved.
            let stored = library::clean_notes(&text);
            saved(name, stored.as_deref(), changed, args.json)?;
            return Ok(ExitCode::SUCCESS);
        }
        Ok(NotesSaved::Gone) => format!("{:#}", gone(name)),
        Ok(NotesSaved::Changed(_)) => format!(
            "the notes for {name} were changed while the editor was open, so nothing was saved"
        ),
        Err(error) => format!("{:#}", anyhow::Error::from(error)),
    };
    kept(&path, &reason, None)
}

fn editor_failed(status: ExitStatus) -> String {
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("the editor exited with code {code}, so nothing was saved"),
        (None, Some(signal)) => {
            format!("the editor was stopped by signal {signal}, so nothing was saved")
        }
        (None, None) => "the editor failed, so nothing was saved".to_owned(),
    }
}

/// Fails with `reason` and where the text is. `written` is given when the
/// editor never ran, so a file still holding only what wineo wrote goes.
fn kept(path: &Path, reason: &str, written: Option<&[u8]>) -> anyhow::Result<ExitCode> {
    if let Some(written) = written
        && fs::read(path).is_ok_and(|bytes| bytes == written)
    {
        remove(path);
        anyhow::bail!("{reason}");
    }
    eprintln!("{}", style::error_stderr(format!("error: {reason}")));
    eprintln!("The text is kept in {}", path.display());
    Ok(ExitCode::FAILURE)
}

/// Removes the file once it holds nothing that isn't stored. Failing to is
/// only worth a warning: the notes are saved.
fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        eprintln!(
            "{}",
            style::warning_stderr(format!(
                "warning: failed to remove {}: {error}",
                path.display()
            ))
        );
    }
}
