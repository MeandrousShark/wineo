use std::process::ExitCode;

use wineo_core::environment::Environment;
use wineo_core::error::Error;
use wineo_core::paths::Paths;
use wineo_core::prefix;
use wineo_core::programs::{self, Listing};

use crate::language::{self, tr};
use crate::text;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to look in
    #[arg(add = clap_complete::ArgValueCompleter::new(crate::completion::environments))]
    name: String,

    /// Also list the executables held back as noise, like uninstallers
    #[arg(long)]
    all: bool,
}

pub fn run(paths: &Paths, args: Args) -> anyhow::Result<ExitCode> {
    // The config is read but the runner is not resolved, since listing what is
    // installed shouldn't depend on the runner still being there.
    let environment = Environment::load(paths, &args.name)?;
    let dir = environment.prefix(paths)?;
    let wine_prefix = prefix::wine_prefix_in(&dir).ok_or(Error::MissingPrefix(dir))?;

    let listing = programs::scan(&wine_prefix)?;
    report(&args.name, &listing, args.all);
    Ok(ExitCode::SUCCESS)
}

/// Prints what a scan found, and how to turn one of them into a target.
/// Shared with `new --install-exe`, which scans once the installer is done.
pub fn report(name: &str, listing: &Listing, all: bool) {
    let rows = if all {
        listing.all()
    } else {
        listing.programs.clone()
    };
    let width = |column: fn(&programs::Program) -> &str| text::widest(rows.iter().map(column));
    let (sources, names) = (
        width(|row| row.source.as_str()),
        width(|row| row.name.as_str()),
    );
    for row in &rows {
        println!(
            "{}  {}  {}",
            text::pad(row.source.as_str(), sources),
            text::pad(&row.name, names),
            row.exe
        );
    }

    if rows.is_empty() {
        eprintln!("{}", tr!("programs-none", name = name));
    }
    // Each of the notes below explains a program someone expected to see and
    // didn't, so they come before the hint rather than after the rows.
    for (shortcut, reason) in &listing.unreadable {
        eprintln!(
            "{}",
            tr!(
                "programs-shortcut-skipped",
                shortcut = shortcut.to_string(),
                reason = language::text(&reason.text())
            )
        );
    }
    if !all && !listing.filtered.is_empty() {
        let held = listing.filtered.len();
        eprintln!("{}", tr!("programs-noise", count = held));
    }
    if let Some(row) = rows.first() {
        eprintln!(
            "{}",
            tr!("programs-add-hint", name = name, exe = row.exe.to_string())
        );
    }
}
