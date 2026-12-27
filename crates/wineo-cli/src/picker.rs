//! Choosing and editing an environment's targets, shared by `setup` and the
//! guided `new`. Everything here only stages changes in a `Batch`, and the
//! caller reviews and writes them.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use wineo_core::target_path::ExeProblem;

use wineo_core::name;
use wineo_core::paths::Paths;
use wineo_core::programs::{self, Program, Source};
use wineo_core::target_path;
use wineo_core::targets::{self, Batch, Change, Spec};
use wineo_core::winpath;

use crate::language::{self, tr};
use crate::prompt::{self, Choice, Input, Picked, Prompt, Reply, numbered};
use crate::text;

/// Why `answer` can't be a name, or None when it can.
pub fn name_problem(answer: &str) -> Option<String> {
    if answer.is_empty() {
        return Some(tr!("picker-enter-name"));
    }
    name::problem(answer).map(|reason| tr!("picker-invalid-name", reason = language::text(&reason)))
}

pub use target_path::clean_path;

/// `target_path::native_exe`, with its refusal ready to show.
pub fn native_exe(
    paths: &Paths,
    name: &str,
    env: &BTreeMap<String, String>,
    answer: &str,
) -> Result<String, String> {
    target_path::native_exe(paths, name, env, answer).map_err(|problem| exe_problem(&problem))
}

fn exe_problem(problem: &ExeProblem) -> String {
    language::message(&problem.message()).whole()
}

/// Where targets are picked from.
pub struct Place<'a> {
    pub paths: &'a Paths,
    /// The environment's name.
    pub name: &'a str,
    /// The wine prefix itself, which is `pfx/` inside a Proton environment's
    /// prefix. None when there is no prefix to look in.
    pub wine_prefix: Option<PathBuf>,
    /// Set for a native environment, whose targets are Linux programs added
    /// by path: the global and environment `[env]` merged, whose PATH a bare
    /// name is looked up on.
    pub native_env: Option<BTreeMap<String, String>>,
    /// A game folder outside the prefix whose programs are listed first, as
    /// after a GOG install.
    pub game_folder: Option<PathBuf>,
}

impl Place<'_> {
    fn exe_label(&self) -> String {
        if self.native_env.is_some() {
            tr!("picker-exe-native")
        } else {
            tr!("picker-exe-wine")
        }
    }
}

#[derive(Clone)]
enum Pick {
    Program(Program),
    All,
    Path,
    Done,
}

/// Adds targets from what the prefix has installed, or from a path. Back
/// means leave without adding anything more.
pub fn pick<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
    batch: &mut Batch,
) -> anyhow::Result<Reply<()>> {
    // A native environment has nothing installed to list.
    if place.native_env.is_some() {
        loop {
            let Reply::Value(program) = ask_path(prompt, place)? else {
                return Ok(Reply::Back);
            };
            if add_program(prompt, place, batch, &program)? {
                return Ok(Reply::Value(()));
            }
        }
    }
    // Scanned the same way `wineo programs` does, so both list the same things.
    let in_prefix = place
        .wine_prefix
        .as_deref()
        .and_then(|wine_prefix| programs::scan(wine_prefix).ok())
        .unwrap_or_default();
    let mut listing = place
        .game_folder
        .as_deref()
        .map(programs::scan_folder)
        .unwrap_or_default();
    listing.programs.extend(in_prefix.programs);
    listing.filtered.extend(in_prefix.filtered);
    listing.unreadable.extend(in_prefix.unreadable);
    for (shortcut, reason) in &listing.unreadable {
        prompt.say(tr!(
            "picker-skipped-shortcut",
            shortcut = shortcut.to_string(),
            reason = language::text(&reason.text())
        ))?;
    }
    let mut all = false;
    loop {
        let shown = if all {
            listing.all()
        } else {
            listing.programs.clone()
        };
        let heading = if shown.is_empty() {
            tr!("picker-nothing-found", name = place.name)
        } else {
            tr!("picker-programs", name = place.name)
        };
        let mut choices = numbered(
            rows(&shown, batch)
                .into_iter()
                .zip(shown.iter().cloned().map(Pick::Program)),
        );
        if !all && !listing.filtered.is_empty() {
            choices.push(Choice::letter(
                'a',
                tr!("picker-show-all", count = listing.filtered.len()),
                Pick::All,
            ));
        }
        choices.push(Choice::letter('p', tr!("picker-enter-path"), Pick::Path));
        choices.push(Choice::letter('s', tr!("picker-skip"), Pick::Done));
        let label = if shown.is_empty() {
            prompt::choice_label()
        } else {
            tr!("picker-add-which")
        };
        let picked = match prompt.choose_many(&heading, &label, &choices, None, true)? {
            Reply::Back => return Ok(Reply::Back),
            Reply::Value(Picked::One(Pick::Done)) => return Ok(Reply::Value(())),
            Reply::Value(Picked::One(Pick::All)) => {
                all = true;
                continue;
            }
            Reply::Value(Picked::One(Pick::Path)) => match ask_path(prompt, place)? {
                Reply::Value(program) => vec![program],
                Reply::Back => continue,
            },
            Reply::Value(Picked::Many(picked)) => picked
                .into_iter()
                .filter_map(|pick| match pick {
                    Pick::Program(program) => Some(program),
                    _ => None,
                })
                .collect(),
            Reply::Value(Picked::One(Pick::Program(program))) => vec![program],
        };
        let mut added = false;
        for program in picked {
            added |= add_program(prompt, place, batch, &program)?;
        }
        if added {
            return Ok(Reply::Value(()));
        }
    }
}

fn source_label(source: Source) -> String {
    match source {
        Source::Shortcut => tr!("picker-source-shortcut"),
        Source::Executable => tr!("picker-source-exe"),
    }
}

/// Program rows lined up in columns, noting what is already a target.
fn rows(programs: &[Program], batch: &Batch) -> Vec<String> {
    let names = text::widest(programs.iter().map(|p| p.name.as_str()));
    // Both labels set the width, so the column doesn't shift with the list.
    let labels = [Source::Shortcut, Source::Executable].map(source_label);
    let sources = text::widest(labels.iter().map(String::as_str));
    programs
        .iter()
        .map(|program| {
            let used = batch.using(&program.exe);
            let note = match used.as_slice() {
                [] => String::new(),
                [one] => tr!("picker-row-target", target = one.as_str()),
                many => tr!("picker-row-targets", targets = language::list(many)),
            };
            format!(
                "{}  {}  {}{note}",
                text::pad(&program.name, names),
                text::pad(&source_label(program.source), sources),
                program.exe
            )
        })
        .collect()
}

fn ask_path<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
) -> anyhow::Result<Reply<Program>> {
    let reply = prompt.text(&place.exe_label(), None, |answer| {
        resolve_exe(place, answer)
    })?;
    Ok(match reply {
        Reply::Value(exe) => Reply::Value(Program {
            source: Source::Executable,
            name: file_stem(&exe),
            exe,
            lnk: None,
        }),
        Reply::Back => Reply::Back,
    })
}

/// Stages one program as a new target, after its card is accepted. Returns
/// whether it was added.
pub fn add_program<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
    batch: &mut Batch,
    program: &Program,
) -> anyhow::Result<bool> {
    let used = batch.using(&program.exe);
    if !used.is_empty() {
        prompt.say(match used.as_slice() {
            [one] => tr!(
                "picker-already-target",
                exe = program.exe.as_str(),
                target = one.as_str()
            ),
            many => tr!(
                "picker-already-targets",
                exe = program.exe.as_str(),
                targets = language::list(many)
            ),
        })?;
        if prompt.confirm(&tr!("picker-add-again"), false)? != Reply::Value(true) {
            return Ok(false);
        }
    }
    let suggested = targets::suggest_name(&program.name, &program.exe);
    let target = targets::free_name(&suggested, |taken| batch.contains(taken));
    let mut notes = Vec::new();
    if target != suggested {
        notes.push(tr!(
            "picker-name-taken",
            suggested = suggested.as_str(),
            target = target.as_str()
        ));
    }
    if program.source == Source::Shortcut {
        notes.push(tr!("picker-shortcut-arguments"));
    }
    let spec = Spec {
        exe: program.exe.clone(),
        args: Vec::new(),
        cwd: None,
        name: Some(program.name.clone()),
        desktop: wineo_core::desktop::supported(place.paths).is_ok(),
    };
    let card = Card {
        adding: Some(&program.name),
        notes,
    };
    match card.show(prompt, place, batch, target, spec, false)? {
        Reply::Value((target, mut spec, default)) => {
            // A name only titles a desktop entry, so none is kept without one.
            if !spec.desktop {
                spec.name = None;
            }
            batch.add(&target, spec)?;
            if default {
                batch.set_default(Some(&target));
            }
            Ok(true)
        }
        Reply::Back => Ok(false),
    }
}

/// Edits one of the batch's targets.
pub fn edit<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
    batch: &mut Batch,
) -> anyhow::Result<Reply<()>> {
    let Reply::Value(target) = which(prompt, place, batch, &tr!("picker-edit-which"), true)? else {
        return Ok(Reply::Back);
    };
    let spec = batch
        .targets()
        .remove(&target)
        .expect("picked from the batch");
    let default = batch.default().as_deref() == Some(target.as_str());
    let card = Card {
        adding: None,
        notes: Vec::new(),
    };
    match card.show(prompt, place, batch, target.clone(), spec, default)? {
        Reply::Value((_, spec, make_default)) => {
            batch.edit(&target, spec);
            if make_default && !default {
                batch.set_default(Some(&target));
            }
            Ok(Reply::Value(()))
        }
        Reply::Back => Ok(Reply::Back),
    }
}

/// Removes one of the batch's targets, after showing what goes with it.
pub fn remove<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
    batch: &mut Batch,
) -> anyhow::Result<Reply<()>> {
    let Reply::Value(target) = which(prompt, place, batch, &tr!("picker-remove-which"), false)?
    else {
        return Ok(Reply::Back);
    };
    let spec = batch
        .targets()
        .remove(&target)
        .expect("picked from the batch");
    let mut rows = vec![(tr!("picker-field-exe"), spec.exe.clone())];
    if spec.desktop {
        rows.push((
            tr!("picker-field-desktop"),
            tr!("picker-remove-desktop", name = desktop_name(&target, &spec)),
        ));
    }
    let mut heading = tr!("picker-remove-title", target = target.as_str());
    heading.push('\n');
    let labels = [tr!("picker-field-exe"), tr!("picker-field-desktop")];
    heading.push_str(&card_rows(&rows, &labels));
    heading.push('\n');
    heading.push_str(&tr!("picker-remove-left-alone"));
    let choices = numbered([(tr!("picker-remove-it"), ())]);
    if prompt.choose(&heading, &prompt::choice_label(), &choices, Some("1"), true)? == Reply::Back {
        return Ok(Reply::Back);
    }
    let was_default = batch.default().as_deref() == Some(target.as_str());
    batch.remove(&target);
    if was_default && batch.targets().len() > 1 {
        let heading = tr!("picker-pick-new-default", target = target.as_str());
        // Going back here still leaves the removal staged, with no default
        // yet, which finishing asks about again.
        choose_default(prompt, batch, &heading)?;
    }
    Ok(Reply::Value(()))
}

/// Asks which target `start <name>` launches, and marks it.
pub fn choose_default<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    batch: &mut Batch,
    heading: &str,
) -> anyhow::Result<Reply<()>> {
    let targets = batch.targets();
    let width = text::widest(targets.keys().map(String::as_str));
    let choices = numbered(targets.iter().map(|(target, spec)| {
        (
            format!("{}  {}", text::pad(target, width), spec.exe),
            target.clone(),
        )
    }));
    match prompt.choose(heading, &tr!("picker-default-label"), &choices, None, true)? {
        Reply::Value(target) => {
            batch.set_default(Some(&target));
            Ok(Reply::Value(()))
        }
        Reply::Back => Ok(Reply::Back),
    }
}

fn which<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    place: &Place,
    batch: &Batch,
    heading: &str,
    default_single: bool,
) -> anyhow::Result<Reply<String>> {
    let targets = batch.targets();
    if targets.is_empty() {
        prompt.say(tr!("picker-no-targets", name = place.name))?;
        return Ok(Reply::Back);
    }
    let width = text::widest(targets.keys().map(String::as_str));
    let choices = numbered(targets.iter().map(|(target, spec)| {
        (
            format!("{}  {}", text::pad(target, width), spec.exe),
            target.clone(),
        )
    }));
    let default = (default_single && choices.len() == 1).then_some("1");
    prompt.choose(
        heading,
        &tr!("picker-target-label"),
        &choices,
        default,
        true,
    )
}

/// One target's settings with its suggestions filled in, accepted as they
/// are or changed a field at a time.
struct Card<'a> {
    /// The program's label when this adds a target, None when it edits one.
    adding: Option<&'a str>,
    notes: Vec<String>,
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Exe,
    Args,
    Cwd,
    Desktop,
    Default,
}

impl Card<'_> {
    fn show<I: Input, W: Write>(
        &self,
        prompt: &mut Prompt<I, W>,
        place: &Place,
        batch: &Batch,
        mut target: String,
        mut spec: Spec,
        mut default: bool,
    ) -> anyhow::Result<Reply<(String, Spec, bool)>> {
        let original = target.clone();
        // Whether there is anything else to be the default instead of.
        let others = batch.targets().keys().any(|other| *other != original);
        loop {
            let mut heading = match self.adding {
                Some(label) => tr!("picker-adding", label = label),
                None => tr!("picker-editing", target = target.as_str()),
            };
            heading.push('\n');
            let mut rows = Vec::new();
            if self.adding.is_some() {
                rows.push((tr!("picker-field-target"), target.clone()));
            }
            rows.extend(describe(&target, &spec));
            if others {
                rows.push((tr!("picker-field-default"), yes_no(default)));
            }
            let labels = [
                tr!("picker-field-target"),
                tr!("picker-field-exe"),
                tr!("picker-field-args"),
                tr!("picker-field-cwd"),
                tr!("picker-field-desktop"),
                tr!("picker-field-default"),
            ];
            heading.push_str(&card_rows(&rows, &labels));
            for note in &self.notes {
                heading.push('\n');
                heading.push_str(note);
            }
            let mut fields = Vec::new();
            if self.adding.is_some() {
                fields.push((tr!("picker-change-name"), Field::Name));
            } else {
                fields.push((tr!("picker-change-exe"), Field::Exe));
            }
            fields.push((tr!("picker-change-args"), Field::Args));
            fields.push((tr!("picker-change-cwd"), Field::Cwd));
            if wineo_core::desktop::supported(place.paths).is_ok() {
                fields.push((tr!("picker-change-desktop"), Field::Desktop));
            }
            if others && !default {
                fields.push((tr!("picker-make-default"), Field::Default));
            }
            let choices = numbered(fields);
            let enter = if self.adding.is_some() {
                tr!("picker-enter-add")
            } else {
                tr!("picker-enter-finish")
            };
            let field = match prompt.review(&heading, None, &enter, &choices, true)? {
                Reply::Value(Some(field)) => field,
                Reply::Value(None) => return Ok(Reply::Value((target, spec, default))),
                Reply::Back => return Ok(Reply::Back),
            };
            match field {
                Field::Name => {
                    let reply =
                        prompt.text(&tr!("picker-target-name"), Some(&target), |answer| {
                            if let Some(problem) = name_problem(answer) {
                                Err(problem)
                            } else if batch.contains(answer) {
                                Err(tr!("picker-target-exists", target = answer))
                            } else {
                                Ok(answer.to_owned())
                            }
                        })?;
                    if let Reply::Value(name) = reply {
                        target = name;
                    }
                }
                Field::Exe => {
                    let reply = prompt.text(&place.exe_label(), Some(&spec.exe), |answer| {
                        resolve_exe(place, answer)
                    })?;
                    if let Reply::Value(exe) = reply {
                        spec.exe = exe;
                    }
                }
                Field::Args => {
                    prompt.say(tr!("picker-args-how"))?;
                    if let Reply::Value(args) = prompt.list(&tr!("picker-argument"))? {
                        spec.args = args;
                    }
                }
                Field::Cwd => {
                    let reply = prompt.text(&tr!("picker-cwd"), None, |answer| {
                        resolve_cwd(place, answer)
                    })?;
                    if let Reply::Value(cwd) = reply {
                        spec.cwd = cwd;
                    }
                }
                Field::Desktop => {
                    if let Reply::Value(wanted) =
                        prompt.confirm(&tr!("picker-desktop-question"), spec.desktop)?
                    {
                        if wanted {
                            let current = desktop_name(&target, &spec);
                            let reply = prompt.text(
                                &tr!("picker-desktop-name"),
                                Some(&current),
                                |answer| {
                                    if answer.is_empty() {
                                        Err(tr!("picker-enter-desktop-name"))
                                    } else {
                                        Ok(answer.to_owned())
                                    }
                                },
                            )?;
                            if let Reply::Value(name) = reply {
                                spec.desktop = true;
                                spec.name = Some(name);
                            }
                        } else {
                            spec.desktop = false;
                        }
                    }
                }
                Field::Default => default = true,
            }
        }
    }
}

/// The rows of a card that describe a target's settings.
fn describe(target: &str, spec: &Spec) -> Vec<(String, String)> {
    vec![
        (tr!("picker-field-exe"), spec.exe.clone()),
        (tr!("picker-field-args"), show_args(&spec.args)),
        (tr!("picker-field-cwd"), show_cwd(&spec.cwd)),
        (tr!("picker-field-desktop"), show_desktop(target, spec)),
    ]
}

/// A card's rows as indented `label  value` lines, the values lined up past
/// the widest of `labels`, every label the card can have, so a row it leaves
/// out doesn't move the others.
pub(crate) fn card_rows(rows: &[(String, String)], labels: &[String]) -> String {
    let width = text::widest(labels.iter().map(String::as_str));
    rows.iter()
        .map(|(label, value)| format!("  {}  {value}", text::pad(label, width)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn yes_no(value: bool) -> String {
    if value {
        tr!("picker-yes")
    } else {
        tr!("picker-no")
    }
}

fn show_cwd(cwd: &Option<String>) -> String {
    cwd.clone().unwrap_or_else(|| tr!("picker-cwd-default"))
}

fn show_args(args: &[String]) -> String {
    if args.is_empty() {
        return tr!("picker-none");
    }
    args.iter()
        .map(|arg| {
            if arg.is_empty() || arg.contains(char::is_whitespace) {
                format!("\"{arg}\"")
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn show_desktop(target: &str, spec: &Spec) -> String {
    if spec.desktop {
        tr!("picker-desktop-named", name = desktop_name(target, spec))
    } else {
        yes_no(false)
    }
}

fn desktop_name(target: &str, spec: &Spec) -> String {
    spec.name.clone().unwrap_or_else(|| target.to_owned())
}

/// The review of a batch, one line per change.
pub fn review(batch: &Batch) -> Vec<String> {
    let summary = batch.summary();
    let width = summary
        .iter()
        .filter_map(|change| match change {
            Change::Added { target, .. }
            | Change::Edited { target, .. }
            | Change::Removed { target, .. } => Some(text::width(target)),
            Change::Default { .. } => None,
        })
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for change in summary {
        match change {
            Change::Added { target, spec } => {
                let mut line = format!("  + {}  {}", text::pad(&target, width), spec.exe);
                if !spec.args.is_empty() {
                    line.push_str(&format!(" {}", show_args(&spec.args)));
                }
                if spec.desktop {
                    line.push_str(&tr!(
                        "picker-review-desktop",
                        name = desktop_name(&target, &spec)
                    ));
                }
                lines.push(line);
            }
            Change::Edited {
                target,
                before,
                after,
            } => {
                let mut fields = Vec::new();
                if before.exe != after.exe {
                    fields.push((
                        tr!("picker-field-exe"),
                        before.exe.clone(),
                        after.exe.clone(),
                    ));
                }
                if before.args != after.args {
                    fields.push((
                        tr!("picker-field-args"),
                        show_args(&before.args),
                        show_args(&after.args),
                    ));
                }
                if before.cwd != after.cwd {
                    fields.push((
                        tr!("picker-field-cwd"),
                        show_cwd(&before.cwd),
                        show_cwd(&after.cwd),
                    ));
                }
                if before.desktop != after.desktop || before.name != after.name {
                    fields.push((
                        tr!("picker-field-desktop"),
                        show_desktop(&target, &before),
                        show_desktop(&target, &after),
                    ));
                }
                for (field, from, to) in fields {
                    lines.push(format!(
                        "  ~ {}  {field}: {from} -> {to}",
                        text::pad(&target, width)
                    ));
                }
            }
            Change::Removed { target, spec } => {
                let entry = if spec.desktop {
                    tr!("picker-review-removed-desktop")
                } else {
                    String::new()
                };
                lines.push(format!(
                    "  - {}  {}{entry}",
                    text::pad(&target, width),
                    spec.exe
                ));
            }
            Change::Default { before, after } => {
                let none = || tr!("picker-none");
                lines.push(tr!(
                    "picker-review-default",
                    after = after.unwrap_or_else(none),
                    before = before.unwrap_or_else(none)
                ));
            }
        }
    }
    lines
}

/// An executable as a target's `exe` holds it: a Windows path as typed, a
/// Unix path inside `drive_c` as its `C:` path, and any other Unix path
/// made absolute, with the home directory as `~`.
fn resolve_exe(place: &Place, answer: &str) -> Result<String, String> {
    if let Some(env) = &place.native_env {
        return native_exe(place.paths, place.name, env, answer);
    }
    target_path::resolve_exe(place.paths, place.wine_prefix.as_deref(), answer)
        .map_err(|problem| exe_problem(&problem))
}

fn resolve_cwd(place: &Place, answer: &str) -> Result<Option<String>, String> {
    let answer = &clean_path(answer);
    if answer.is_empty() {
        return Ok(None);
    }
    let missing = || tr!("picker-not-a-directory", path = answer.as_str());
    if winpath::is_windows_path(answer) {
        let wine_prefix = place.wine_prefix.as_deref().ok_or_else(missing)?;
        return match winpath::to_unix(wine_prefix, answer) {
            Some(unix) if unix.is_dir() => Ok(Some(answer.to_owned())),
            _ => Err(missing()),
        };
    }
    let unix = place
        .paths
        .absolute(answer)
        .map_err(|err| language::top(&err).whole())?;
    if !unix.is_dir() {
        return Err(missing());
    }
    Ok(Some(config_path(place, &unix)))
}

fn config_path(place: &Place, unix: &Path) -> String {
    place
        .wine_prefix
        .as_deref()
        .and_then(|wine_prefix| winpath::from_unix(wine_prefix, unix))
        .or_else(|| place.paths.store(unix).ok())
        .unwrap_or_else(|| unix.display().to_string())
}

pub(crate) fn file_stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

#[cfg(test)]
mod tests;
