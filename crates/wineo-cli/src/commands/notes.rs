use std::fs;
use std::io::{self, IsTerminal, Read};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command as Process, ExitCode, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wineo_core::text::Message;

use clap::Subcommand;
use clap_complete::ArgValueCompleter;
use signal_hook::consts::SIGINT;
use wineo_core::environment::Environment;
use wineo_core::library::{self, Guarded, Library, NotesSaved};
use wineo_core::paths::Paths;
use wineo_core::view::{CollectionError, NotesClearOutput, NotesOutput, NotesSavedOutput};

use super::{json, library_state};
use crate::language::{self, Told, tr};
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
    Edit(Edit),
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

/// Has no `--json`: it needs a terminal, so its output could never be
/// captured.
#[derive(clap::Args)]
struct Edit {
    /// Environment whose notes these are
    #[arg(add = ArgValueCompleter::new(crate::completion::notes_environments))]
    name: String,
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
    // Checked before standard input is read, so a wrong name fails at once.
    let library = library_state::strict(paths)?;
    let Named::Environment(added) = named(paths, &library, &args.name, false)? else {
        unreachable!("only `show` and `clear` take a stray entry")
    };
    let text = if args.text == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .told(|| tr!("notes-stdin-unreadable"))?;
        text
    } else {
        args.text.clone()
    };
    let changed = match library::replace_notes_for(paths, &args.name, added, &text)? {
        Guarded::Set(changed) => changed,
        Guarded::Gone => return Err(anyhow::anyhow!(library_state::shown(&gone(&args.name)))),
    };
    let stored = library::clean_notes(&text);
    if args.json {
        json::print(&NotesSavedOutput {
            name: &args.name,
            notes: stored.as_deref(),
            changed,
        })?;
    } else {
        say_saved(&args.name, stored.as_deref(), changed);
    }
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
                Ok(true) => println!("{}", tr!("notes-cleared", name = name.as_str())),
                Ok(false) => eprintln!("{}", tr!("notes-none", name = name.as_str())),
                Err(error) => {
                    eprintln!(
                        "{}",
                        style::error_stderr(tr!(
                            "error-line",
                            message = library_state::shown(error)
                        ))
                    );
                }
            }
        }
        match result {
            Ok(true) => output.changed.push(name),
            Ok(false) => output.unchanged.push(name),
            Err(error) => output.errors.push(CollectionError {
                name: name.clone(),
                message: Message::of(&error),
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
    library_state::Gone {
        name: name.to_owned(),
        saving: library_state::Saving::Notes,
    }
    .into()
}

/// What `set` and `edit` say once the notes are stored as `stored`.
fn say_saved(name: &str, stored: Option<&str>, changed: bool) {
    match (changed, stored) {
        (true, Some(_)) => println!("{}", tr!("notes-saved", name = name)),
        (true, None) => println!("{}", tr!("notes-cleared", name = name)),
        (false, Some(_)) => eprintln!("{}", tr!("notes-unchanged", name = name)),
        (false, None) => eprintln!("{}", tr!("notes-none", name = name)),
    }
}

fn edit(paths: &Paths, args: &Edit) -> anyhow::Result<ExitCode> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        anyhow::bail!(tr!("notes-edit-needs-terminal"));
    }
    let Some(editor) = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(std::env::var_os)
        .find(|value| !value.is_empty())
    else {
        anyhow::bail!(tr!("notes-no-editor"));
    };
    let name = args.name.as_str();
    let library = library_state::strict(paths)?;
    let Named::Environment(added) = named(paths, &library, name, false)? else {
        unreachable!("only `show` and `clear` take a stray entry")
    };
    let from = notes(&library, name);
    // Before the file, so failing to set it up leaves nothing behind.
    let ctrl_c = IgnoredCtrlC::new()?;
    let path = library::write_notes_edit_file(paths, name, from)?;
    let written = match fs::read(&path) {
        Ok(written) => written,
        Err(error) => {
            let _ = fs::remove_file(&path);
            return Err(error).told({
                let path = path.display().to_string();
                move || tr!("notes-file-unreadable", path = path.as_str())
            });
        }
    };
    let mut script = editor.clone();
    script.push(" \"$@\"");
    let status = Process::new("sh")
        .arg("-c")
        .arg(&script)
        .arg("sh")
        .arg(&path)
        .status();
    // Only while the editor runs: a Ctrl+C during the save ends wineo.
    drop(ctrl_c);
    let status = match status {
        Ok(status) => status,
        Err(error) => {
            return kept(
                &path,
                {
                    let said = Message::top_error(&error);
                    move || {
                        language::message(&said)
                            .within(|error| tr!("notes-editor-did-not-start", error = error))
                    }
                },
                Some(&written),
            );
        }
    };
    if !status.success() {
        return kept(&path, move || editor_failed(status), Some(&written));
    }
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        // The editor removed it, so there's nothing to keep or save.
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(error).told({
                let path = path.display().to_string();
                move || tr!("notes-file-unreadable", path = path.as_str())
            });
        }
        Err(error) => {
            let said = Message::top_error(&error);
            let shown = path.display().to_string();
            return kept(
                &path,
                move || {
                    language::message(&said).within(|error| {
                        let message = tr!("notes-file-unreadable", path = shown.as_str());
                        format!("{message}: {error}")
                    })
                },
                None,
            );
        }
    };
    if bytes == written {
        // Nothing was typed, so nothing is saved, but what's stored may have
        // changed elsewhere meanwhile, and that's what gets reported. A file
        // that can't be read now can't say, so the file is kept.
        let now = match library_state::strict(paths) {
            Ok(now) => now,
            Err(error) => {
                return kept(&path, move || language::error(&error).whole(), None);
            }
        };
        remove(&path);
        say_saved(name, notes(&now, name), false);
        return Ok(ExitCode::SUCCESS);
    }
    let Ok(text) = String::from_utf8(bytes) else {
        return kept(&path, || tr!("notes-not-utf8"), None);
    };
    let reason = match library::set_notes_for(paths, name, added, from, &text) {
        Ok(NotesSaved::Set(changed)) => {
            remove(&path);
            // What's stored now, never the editor's text, which may have
            // blank lines at the ends that weren't saved.
            let stored = library::clean_notes(&text);
            say_saved(name, stored.as_deref(), changed);
            return Ok(ExitCode::SUCCESS);
        }
        Ok(NotesSaved::Gone) => library_state::shown(&gone(name)).into(),
        Ok(NotesSaved::Changed(_)) => tr!("notes-changed-meanwhile", name = name).into(),
        Err(error) => language::error(&error.into()),
    };
    kept(&path, move || reason.clone().whole(), None)
}

/// Ctrl+C ignored until this drops, as git does while an editor runs, so it
/// reaches only the editor. A handler rather than SIG_IGN, so the editor
/// starts with the default action, and dropping this brings the default
/// back for wineo too.
struct IgnoredCtrlC {
    restore: Arc<AtomicBool>,
}

impl IgnoredCtrlC {
    fn new() -> anyhow::Result<Self> {
        let restore = Arc::new(AtomicBool::new(false));
        signal_hook::flag::register_conditional_default(SIGINT, restore.clone())
            .told(|| tr!("signal-setup-failed"))?;
        Ok(Self { restore })
    }
}

impl Drop for IgnoredCtrlC {
    fn drop(&mut self) {
        self.restore.store(true, Ordering::SeqCst);
    }
}

fn editor_failed(status: ExitStatus) -> String {
    match (status.code(), status.signal()) {
        (Some(code), _) => tr!("notes-editor-exited", code = code),
        (None, Some(signal)) => tr!("notes-editor-signaled", signal = signal),
        (None, None) => tr!("notes-editor-failed"),
    }
}

/// Fails with `reason` and where the text is. `written` is given when the
/// editor never ran or failed, so a file still holding only what wineo
/// wrote goes: nothing in it was typed.
fn kept(
    path: &Path,
    reason: impl Fn() -> String + Send + Sync + 'static,
    written: Option<&[u8]>,
) -> anyhow::Result<ExitCode> {
    if let Some(written) = written
        && fs::read(path).is_ok_and(|bytes| bytes == written)
    {
        remove(path);
        return Err(language::told(reason));
    }
    eprintln!(
        "{}",
        style::error_stderr(tr!("error-line", message = reason()))
    );
    eprintln!(
        "{}",
        tr!("notes-text-kept", path = path.display().to_string())
    );
    Ok(ExitCode::FAILURE)
}

/// Removes the file once it holds nothing that isn't stored. Failing to is
/// only worth a warning: the notes are saved.
fn remove(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        eprintln!(
            "{}",
            style::warning_stderr(tr!(
                "warning-line",
                message = language::top(&error).within(|error| tr!(
                    "notes-file-not-removed",
                    path = path.display().to_string(),
                    error = error
                ))
            ))
        );
    }
}
