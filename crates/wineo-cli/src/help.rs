//! `--help` in the active language. Each command's `about` and `long_about`
//! and each argument's `help` and `long_help` come from a `help-*` message
//! named after its path: `help-rm` for `wineo rm`, `help-rm--include-prefix`
//! for its flag, `help-snapshot-remove` for a nested command, and the same
//! with `-long` for the long form. Everything else clap prints stays
//! English: its own words, value names, possible values and their help, and
//! its errors. Completion and man pages keep the untranslated
//! `Cli::command()`, so their structure never diverges from this one.
//! What follows `set --help` is the exception: it's a message a line, which
//! `commands::set` joins.

use clap::{Arg, Command, CommandFactory};

use crate::Cli;

/// The root's id. A command adds `-name` to its parent's, and an argument
/// adds `--name` to its command's.
const ROOT: &str = "help";
const LONG: &str = "-long";

/// `Cli::command()` with its help in the active language. A message the
/// catalogs lack keeps the English clap derived.
pub(crate) fn command() -> Command {
    crate::language::register();
    let mut command = translate(Cli::command(), ROOT);
    // In place, since `mut_subcommand` would move it to the end of the list.
    if let Some(set) = command.find_subcommand_mut("set") {
        *set = set
            .clone()
            .after_long_help(crate::commands::set::after_help());
    }
    command
}

fn translate(mut command: Command, id: &str) -> Command {
    if command.get_about().is_some()
        && let Some(text) = message(id)
    {
        command = command.about(text);
    }
    if command.get_long_about().is_some()
        && let Some(text) = message(&long(id))
    {
        command = command.long_about(text);
    }
    let args: Vec<_> = command
        .get_arguments()
        .map(|arg| arg.get_id().clone())
        .collect();
    for arg in args {
        command = command.mut_arg(arg, |mut arg| {
            let id = arg_id(id, &arg);
            if arg.get_help().is_some()
                && let Some(text) = message(&id)
            {
                arg = arg.help(text);
            }
            if arg.get_long_help().is_some()
                && let Some(text) = message(&long(&id))
            {
                arg = arg.long_help(text);
            }
            arg
        });
    }
    let names: Vec<String> = command
        .get_subcommands()
        .map(|sub| sub.get_name().to_owned())
        .collect();
    for name in names {
        let sub_id = command_id(id, &name);
        command = command.mut_subcommand(name, |sub| translate(sub, &sub_id));
    }
    command
}

/// The help message `id` in the active language, with what help texts may
/// name filled in: `$data` is wineo's default data folder on this system.
pub(crate) fn message(id: &str) -> Option<String> {
    let mut args = wineo_l10n::FluentArgs::new();
    args.set("data", wineo_core::paths::default_data_shown());
    wineo_l10n::message_named(id, &args)
}

fn command_id(parent: &str, name: &str) -> String {
    format!("{parent}-{name}")
}

fn arg_id(command: &str, arg: &Arg) -> String {
    format!("{command}--{}", arg.get_id().as_str().replace('_', "-"))
}

fn long(id: &str) -> String {
    format!("{id}{LONG}")
}

/// Every help text in `command`'s tree as clap holds it, with the id of the
/// message that replaces it, in tree order.
#[cfg(test)]
pub(crate) fn texts(command: &Command) -> Vec<(String, String)> {
    let mut found = Vec::new();
    collect(command, ROOT, &mut found);
    found
}

#[cfg(test)]
fn collect(command: &Command, id: &str, found: &mut Vec<(String, String)>) {
    if let Some(text) = command.get_about() {
        found.push((id.to_owned(), text.to_string()));
    }
    if let Some(text) = command.get_long_about() {
        found.push((long(id), text.to_string()));
    }
    for arg in command.get_arguments() {
        let arg_id = arg_id(id, arg);
        if let Some(text) = arg.get_help() {
            found.push((arg_id.clone(), text.to_string()));
        }
        if let Some(text) = arg.get_long_help() {
            found.push((long(&arg_id), text.to_string()));
        }
    }
    for sub in command.get_subcommands() {
        collect(sub, &command_id(id, sub.get_name()), found);
    }
}

#[cfg(test)]
mod tests;
