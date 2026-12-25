use std::io::IsTerminal;
use std::process::ExitCode;
use wineo_core::text::Text;

use wineo_core::config::GlobalConfig;
use wineo_core::paths::Paths;
use wineo_core::steam_install::{self, Action, End, Follow, Outcome, Update};

use super::transfer::Cancellation;
use crate::cancel;
use crate::language::{self, tr};
use crate::style;

#[derive(clap::Args)]
pub struct Args {
    /// Steam game to install
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Stay attached and show progress until Steam is done
    #[arg(short, long)]
    follow: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    act(paths, &args.name, args.follow, Action::Install)
}

/// Opens Steam's dialog for `action`, then follows it when asked. Shared by
/// `install` and `uninstall`.
pub fn act(paths: &Paths, name: &str, follow: bool, action: Action) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    let outcome = steam_install::request(paths, &global, name, action)?;
    match outcome.note() {
        Some(note) => println!("{}", language::text(&note)),
        None if !follow => match action {
            Action::Install => println!("{}", tr!("install-asked", name = name)),
            Action::Uninstall => println!("{}", tr!("uninstall-asked", name = name)),
        },
        None => {}
    }
    // An install Steam is already running can be followed too.
    if follow && matches!(outcome, Outcome::Opened | Outcome::AlreadyInstalling(_)) {
        let joining = matches!(outcome, Outcome::AlreadyInstalling(_));
        self::follow(paths, &global, name, action, joining)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn follow(
    paths: &Paths,
    global: &GlobalConfig,
    name: &str,
    action: Action,
    joining: bool,
) -> anyhow::Result<ExitCode> {
    let mut follow = Follow::new(paths, global, name, action)?;
    if joining {
        follow = follow.already_installing();
    }
    // Ctrl+C stops following. Steam's work is its own and carries on.
    let cancellation = Cancellation::new()?;
    let mut screen = Screen::new(std::io::stdout().is_terminal());
    let end = follow.wait(&cancellation.token, |update, title| {
        if let Some(line) = line(action, title, update) {
            screen.show(update, line);
        }
    });
    screen.finish();
    match (end, action) {
        (End::Finished, Action::Install) => println!("{}", tr!("install-done")),
        (End::Finished, Action::Uninstall) => println!("{}", tr!("uninstall-done")),
        (End::SteamCanceled, Action::Install) => {
            eprintln!("{}", tr!("install-steam-canceled"));
            return Ok(ExitCode::FAILURE);
        }
        (End::SteamCanceled, Action::Uninstall) => {
            eprintln!("{}", tr!("uninstall-steam-canceled"));
            return Ok(ExitCode::FAILURE);
        }
        (End::Stopped, _) => return Ok(cancel::exit_code()),
    }
    Ok(ExitCode::SUCCESS)
}

/// The progress line for one look at the manifest. The last looks, which end
/// the follow, are said by the caller.
fn line(action: Action, title: &str, update: &Update) -> Option<String> {
    match update {
        Update::Waiting => Some(match action {
            Action::Install => tr!("install-waiting-dialog"),
            Action::Uninstall => tr!("uninstall-progress", title = title),
        }),
        Update::Queued => Some(tr!("install-queued-for", title = title)),
        Update::Installing {
            percent,
            done,
            total,
        } => Some(match percent {
            Some(percent) if *total > 0 => tr!(
                "install-progress-size",
                title = title,
                percent = *percent,
                done = style::size(*done),
                total = style::size(*total)
            ),
            Some(percent) => tr!(
                "install-progress-percent",
                title = title,
                percent = *percent
            ),
            None => tr!("install-progress", title = title),
        }),
        Update::Uninstalling => Some(tr!("uninstall-progress", title = title)),
        Update::Unreadable(reason) => Some(
            language::message(&reason.clone().into())
                .within(|reason| tr!("install-unreadable", reason = reason)),
        ),
        Update::Finished | Update::SteamCanceled => None,
    }
}

/// Draws progress lines: redrawn in place on a terminal, and one line per
/// change otherwise, so a log stays readable.
struct Screen {
    terminal: bool,
    /// What the last printed line was about, to skip repeats off a terminal.
    shown: Option<Key>,
    open: bool,
}

#[derive(PartialEq)]
struct Key {
    kind: std::mem::Discriminant<Update>,
    percent: Option<u8>,
    reason: Option<Text>,
}

impl Screen {
    fn new(terminal: bool) -> Self {
        Self {
            terminal,
            shown: None,
            open: false,
        }
    }

    fn show(&mut self, update: &Update, line: String) {
        let key = Key {
            kind: std::mem::discriminant(update),
            percent: match update {
                Update::Installing { percent, .. } => *percent,
                _ => None,
            },
            reason: match update {
                Update::Unreadable(reason) => Some(reason.clone()),
                _ => None,
            },
        };
        if self.terminal {
            // Erases what a longer earlier line left behind.
            print!("\r\x1b[K{line}");
            self.open = true;
        } else if self.shown.as_ref() != Some(&key) {
            println!("{line}");
        }
        self.shown = Some(key);
    }

    /// Ends the line being redrawn, so the next output starts clean.
    fn finish(&mut self) {
        if self.open {
            println!();
            self.open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_follow_the_plan() {
        let installing = Update::Installing {
            percent: Some(42),
            done: 14 * 1024 * 1024 * 1024,
            total: 33 * 1024 * 1024 * 1024,
        };
        assert_eq!(
            line(Action::Install, "The Witcher 3", &Update::Waiting).unwrap(),
            "Waiting for Steam's install dialog..."
        );
        assert_eq!(
            line(Action::Install, "The Witcher 3", &installing).unwrap(),
            "Installing The Witcher 3... 42% (14 GiB of 33 GiB)"
        );
        let no_totals = Update::Installing {
            percent: None,
            done: 0,
            total: 0,
        };
        assert_eq!(
            line(Action::Install, "The Witcher 3", &no_totals).unwrap(),
            "Installing The Witcher 3..."
        );
        assert_eq!(
            line(Action::Uninstall, "The Witcher 3", &Update::Uninstalling).unwrap(),
            "Uninstalling The Witcher 3..."
        );
        assert_eq!(line(Action::Install, "x", &Update::Finished), None);
    }
}
