//! The guided import's final review and its per-field editors.

use anyhow::bail;
use std::io::Write;
use wineo_core::config::GlobalConfig;
use wineo_core::heroic::{HeroicIssueKind, HeroicSource};
use wineo_core::heroic_import::{DesktopEntry, GamePlan, InputKind, Policy};
use wineo_core::paths::Paths;

use super::summary::{display_args, env_count_label, final_facts_text, on_off};
use super::{ArtChoice, print_issue};
use crate::commands::table;
use crate::language::{self, tr};
use crate::picker;
use crate::prompt::{Canceled, Input, Prompt, Reply, numbered};
use crate::style;
use crate::text;

#[derive(Clone, Copy)]
enum EditField {
    Executable,
    WorkingDirectory,
    Arguments,
    Environment,
    GameMode,
    Name,
    Destination,
    Desktop,
    Art,
}

/// Bundles what every review function needs but doesn't itself change, to
/// stay under clippy's argument-count limit.
pub(super) struct ReviewContext<'a> {
    pub(super) paths: &'a Paths,
    pub(super) global: &'a GlobalConfig,
    pub(super) source: &'a HeroicSource,
    pub(super) verbose: bool,
}

pub(super) fn final_review<I: Input, W: Write>(
    ctx: &ReviewContext,
    plan: &mut GamePlan,
    art: &mut ArtChoice,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let paths = ctx.paths;
    let global = ctx.global;
    let verbose = ctx.verbose;
    loop {
        let facts = final_facts_text(ctx, plan, verbose);
        let heading = format!("{facts}\n");

        let imported = plan.resolved();
        let cwd_display = match &imported.cwd {
            Some(cwd) => style::path(paths, cwd),
            None => tr!("heroic-review-cwd-default"),
        };
        let copy_to_display = if plan.is_adopt() {
            tr!("heroic-review-adopt")
        } else {
            style::path(paths, plan.destination())
        };
        let mut items: Vec<(String, String, EditField)> = vec![
            (
                tr!("heroic-label-exe"),
                style::path(paths, &imported.exe),
                EditField::Executable,
            ),
            (
                tr!("heroic-label-working-dir"),
                cwd_display,
                EditField::WorkingDirectory,
            ),
            (
                tr!("heroic-label-arguments"),
                display_args(&imported.args),
                EditField::Arguments,
            ),
            (
                tr!("heroic-label-env"),
                env_count_label(&imported.env),
                EditField::Environment,
            ),
            (
                tr!("heroic-label-gamemode"),
                on_off(imported.gamemode.unwrap_or(false)),
                EditField::GameMode,
            ),
            (
                tr!("heroic-label-name"),
                plan.name().to_owned(),
                EditField::Name,
            ),
            (
                tr!("heroic-label-copy-to"),
                copy_to_display,
                EditField::Destination,
            ),
            (
                tr!("heroic-label-desktop"),
                yes_no(plan.desktop().enabled),
                EditField::Desktop,
            ),
        ];
        let mut note = tr!("heroic-review-close-first");
        if art.key.is_some() {
            items.push((tr!("heroic-label-art"), art.display(), EditField::Art));
        }
        // Without a key the art row is a note, but it still lines up with the
        // numbered rows, so its label sets the width too.
        let art_label = tr!("heroic-label-art");
        let width = table::label_column(
            items
                .iter()
                .map(|(label, _, _)| label.as_str())
                .chain(art.key.is_none().then_some(art_label.as_str())),
        );
        if art.key.is_none() {
            // Unnumbered without a key, lined up with the numbered rows.
            let indent = " ".repeat(items.len().to_string().len() + 4);
            let label = text::pad(&art_label, width);
            note = format!("{indent}{label}{}\n{note}", art.display());
        }
        let choices =
            numbered(items.into_iter().map(|(label, value, field)| {
                (format!("{}{value}", text::pad(&label, width)), field)
            }));
        let enter = tr!("heroic-review-enter");
        let choice = prompt.review(&heading, Some(&note), &enter, &choices, true)?;
        match choice {
            Reply::Value(None) => return Ok(()),
            Reply::Value(Some(field)) => match field {
                EditField::Executable => edit_executable(paths, plan, prompt)?,
                EditField::WorkingDirectory => edit_working_directory(paths, plan, prompt)?,
                EditField::Arguments => edit_arguments(plan, prompt)?,
                EditField::Environment => edit_environment(plan, prompt)?,
                EditField::GameMode => edit_gamemode(plan, prompt)?,
                EditField::Name => edit_name(paths, global, plan, prompt)?,
                EditField::Destination => edit_destination(paths, global, plan, prompt)?,
                EditField::Desktop => {
                    let title = plan.resolved().title.clone();
                    let edited = edit_desktop(paths, &title, plan.desktop().clone(), prompt)?;
                    plan.set_desktop_enabled(edited.enabled);
                    if edited.enabled {
                        plan.set_desktop_name(&edited.name)?;
                    }
                }
                EditField::Art => edit_art(art, prompt)?,
            },
            Reply::Back => return Err(Canceled.into()),
        }
    }
}

/// A review row's yes or no.
pub(super) fn yes_no(value: bool) -> String {
    if value {
        tr!("heroic-yes")
    } else {
        tr!("heroic-no")
    }
}

pub(super) fn edit_executable<I: Input, W: Write>(
    paths: &Paths,
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let current = plan.resolved().exe.display().to_string();
    match prompt.text(&tr!("heroic-edit-exe"), Some(&current), |value| {
        if value.trim().is_empty() {
            Err(tr!("heroic-edit-exe-empty"))
        } else {
            Ok(value.to_owned())
        }
    })? {
        Reply::Value(value) => {
            let exe = plan.resolve_path(paths, &picker::clean_path(&value))?;
            plan.set_executable(exe)?;
        }
        Reply::Back => {}
    }
    Ok(())
}

pub(super) fn edit_working_directory<I: Input, W: Write>(
    paths: &Paths,
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let current = plan
        .resolved()
        .cwd
        .as_deref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    match prompt.text(&tr!("heroic-edit-cwd"), Some(&current), |value| {
        Ok(value.to_owned())
    })? {
        Reply::Value(value) if value.is_empty() => plan.set_working_directory(None),
        Reply::Value(value) => {
            let cwd = plan.resolve_path(paths, &picker::clean_path(&value))?;
            plan.set_working_directory(Some(cwd));
        }
        Reply::Back => {}
    }
    Ok(())
}

fn edit_arguments<I: Input, W: Write>(
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let current = plan.resolved().launcher_args.clone();
    match prompt.text(&tr!("heroic-edit-args"), Some(&current), |value| {
        wineo_core::heroic::parse_launcher_args(value)
            .map(|_| value.to_owned())
            .map_err(|problem| language::text(&problem))
    })? {
        Reply::Value(value) => plan.set_launcher_args(&value)?,
        Reply::Back => {}
    }
    Ok(())
}

fn edit_environment<I: Input, W: Write>(
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    prompt.say(tr!("heroic-edit-env-how"))?;
    let Reply::Value(values) = prompt.list(&tr!("heroic-edit-env-item"))? else {
        return Ok(());
    };
    if values.is_empty() {
        return Ok(());
    }
    plan.set_environment(values)?;
    Ok(())
}

fn edit_gamemode<I: Input, W: Write>(
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let current = plan.resolved().gamemode.unwrap_or(false);
    match prompt.confirm(&tr!("heroic-edit-gamemode"), current)? {
        Reply::Value(value) => plan.set_gamemode(value),
        Reply::Back => {}
    }
    Ok(())
}

fn edit_name<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let current = plan.name().to_owned();
    match prompt.text(&tr!("heroic-edit-name"), Some(&current), |value| {
        picker::name_problem(value).map_or_else(|| Ok(value.to_owned()), Err)
    })? {
        Reply::Value(value) => plan.set_name(paths, global, &value)?,
        Reply::Back => {}
    }
    Ok(())
}

fn edit_destination<I: Input, W: Write>(
    paths: &Paths,
    global: &GlobalConfig,
    plan: &mut GamePlan,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    let adopt = match prompt.choose(
        &tr!("heroic-edit-mode"),
        &tr!("import-mode-label"),
        &numbered([
            (tr!("import-mode-copy"), false),
            (tr!("heroic-mode-adopt"), true),
        ]),
        Some(if plan.is_adopt() { "2" } else { "1" }),
        true,
    )? {
        Reply::Value(value) => value,
        Reply::Back => return Ok(()),
    };
    if adopt {
        plan.set_adopt();
        return Ok(());
    }
    plan.set_copy(paths, global, None)?;
    let default = plan.destination().display().to_string();
    match prompt.text(&tr!("import-destination-label"), Some(&default), |value| {
        paths
            .absolute(&picker::clean_path(value))
            .map_err(|error| language::top(&error).whole())
    })? {
        Reply::Value(value) => plan.set_copy(paths, global, Some(value))?,
        Reply::Back => {}
    }
    Ok(())
}

pub(super) fn edit_desktop<I: Input, W: Write>(
    paths: &Paths,
    title: &str,
    mut desktop: DesktopEntry,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<DesktopEntry> {
    if let Err(err) = wineo_core::desktop::supported(paths) {
        desktop.enabled = false;
        prompt
            .say(language::top(&err).within(|reason| tr!("heroic-no-desktop", reason = reason)))?;
        return Ok(desktop);
    }
    match prompt.confirm(&tr!("heroic-edit-desktop"), desktop.enabled)? {
        Reply::Value(true) => {
            let current = if desktop.name.is_empty() {
                title.to_owned()
            } else {
                desktop.name.clone()
            };
            match prompt.text(&tr!("picker-desktop-name"), Some(&current), |value| {
                if value.is_empty() {
                    Err(tr!("picker-enter-desktop-name"))
                } else {
                    Ok(value.to_owned())
                }
            })? {
                Reply::Value(name) => {
                    desktop.enabled = true;
                    desktop.name = name;
                }
                Reply::Back => {}
            }
        }
        Reply::Value(false) => desktop.enabled = false,
        Reply::Back => {}
    }
    Ok(desktop)
}

pub(super) fn edit_art<I: Input, W: Write>(
    art: &mut ArtChoice,
    prompt: &mut Prompt<I, W>,
) -> anyhow::Result<()> {
    match prompt.confirm(&tr!("wizard-art-question"), art.enabled)? {
        Reply::Value(true) => {
            match prompt.text(&tr!("wizard-art-search"), Some(&art.term), |value| {
                if value.is_empty() {
                    Err(tr!("wizard-art-enter-term"))
                } else {
                    Ok(value.to_owned())
                }
            })? {
                Reply::Value(term) => {
                    art.enabled = true;
                    art.term = term;
                }
                Reply::Back => {}
            }
        }
        Reply::Value(false) => art.enabled = false,
        Reply::Back => {}
    }
    Ok(())
}

pub(super) fn reject_unresolved(plan: &GamePlan) -> anyhow::Result<()> {
    let blocking: Vec<_> = plan.blocking().collect();
    if !blocking.is_empty() {
        for finding in blocking {
            print_issue(|| tr!("import-heroic-label-unresolved"), &finding.issue);
        }
        bail!(tr!("import-heroic-needs-review"));
    }
    Ok(())
}

pub(super) fn review_settings<I: Input, W: Write>(
    prompt: &mut Prompt<I, W>,
    plan: &mut GamePlan,
) -> anyhow::Result<()> {
    // The summary already showed the dropped conflicts, the omitted settings,
    // and the ones needing attention as warnings, and the final review edits
    // the paths that need it. Only what can't be imported blocks, or needs an
    // answer.
    plan.resolve(Policy::Defaults);
    if plan
        .blocking()
        .any(|finding| finding.issue.kind == HeroicIssueKind::Invalid)
    {
        bail!(tr!("import-heroic-invalid-settings"));
    }
    if plan.needs_input() == Some(InputKind::LauncherArgs) {
        let current = plan.resolved().launcher_args.clone();
        let args = match prompt.text(&tr!("heroic-correct-args"), Some(&current), |value| {
            wineo_core::heroic::parse_launcher_args(value)
                .map(|_| value.to_owned())
                .map_err(|problem| language::text(&problem))
        })? {
            Reply::Value(value) => value,
            Reply::Back => return Err(anyhow::anyhow!(Canceled)),
        };
        plan.set_launcher_args(&args)?;
    }
    if plan.blocking().next().is_some() {
        bail!(tr!("import-heroic-unresolved"));
    }
    Ok(())
}
