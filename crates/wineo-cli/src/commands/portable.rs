use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Subcommand, ValueHint};
use clap_complete::ArgValueCompleter;
use wineo_core::config::{GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::portable::{self, CopyEvent, CopyInspection, Storage};
use wineo_core::text::listed;

use super::transfer::{self, Cancellation};
use crate::cancel;
use crate::language::{self, tr};
use crate::words;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Copy an environment and its snapshots into a portable folder
    Copy {
        /// Environment to copy from the standard locations
        #[arg(add = ArgValueCompleter::new(crate::completion::environments))]
        name: String,
        /// Portable folder to copy into
        #[arg(long, value_name = "DIR", value_hint = ValueHint::DirPath)]
        to: PathBuf,
    },
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    match args.command {
        Command::Copy { name, to } => copy(paths, &name, &to, verbose),
    }
}

fn copy(
    paths: &Paths,
    name: &str,
    to: &std::path::Path,
    verbose: bool,
) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    let folder = Paths::from_env(Some(to))?;
    if let Ok(source) = Environment::load(paths, name) {
        match &source.config.kind {
            Kind::Wine(_) => {}
            Kind::Native => return copy_native(paths, &folder, name),
            Kind::Proxied(_) => return Err(source.config.no_prefix(name).into()),
        }
    }
    transfer::wait_idle(paths, &global, name)?;
    let reviewed = portable::inspect(paths, &folder, &global, name)?;
    print_review(&reviewed, verbose);

    let cancellation = Cancellation::new()?;
    let result = portable::execute_reviewed_noting(
        paths,
        &folder,
        &global,
        &reviewed,
        &cancellation.token,
        transfer::copy_progress(),
        |warning| eprintln!("{}", language::warning_line(&warning)),
    );
    match result {
        Ok(environment) => {
            println!(
                "{}",
                tr!(
                    "portable-copied",
                    name = environment.name.as_str(),
                    folder = reviewed.folder.display().to_string()
                )
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.is::<portable::Canceled>() => {
            eprintln!("{}", tr!("portable-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

/// A native environment is only its config and art, with no prefix or
/// snapshots to copy.
fn copy_native(paths: &Paths, folder: &Paths, name: &str) -> anyhow::Result<ExitCode> {
    let reviewed = portable::inspect_native(paths, folder, name)?;
    for line in [
        tr!(
            "portable-review",
            name = reviewed.name.as_str(),
            folder = reviewed.folder.display().to_string()
        ),
        tr!("clone-review-kind-native"),
        super::clone::targets_line(&reviewed.targets),
    ] {
        println!("{line}");
    }
    for setting in &reviewed.changed_settings {
        println!(
            "{}",
            tr!("clone-review-change", setting = language::text(setting))
        );
    }
    if reviewed.first_copy {
        if reviewed.copies_global_config {
            println!("{}", tr!("portable-review-global-config"));
        }
        if !reviewed.copied_templates.is_empty() {
            println!("{}", templates_line(&reviewed.copied_templates));
        }
    } else {
        println!("{}", tr!("portable-review-folder-keeps-own"));
    }
    if reviewed.art {
        println!("{}", tr!("clone-review-art"));
    }
    for path in &reviewed.external_target_paths {
        println!(
            "{}",
            tr!("clone-review-external-path", path = path.to_string())
        );
    }
    println!("{}", tr!("portable-native-source-stays"));

    let cancellation = Cancellation::new()?;
    match portable::execute_native_with(paths, folder, &reviewed, &cancellation.token, |event| {
        if let CopyEvent::Warning(warning) = event {
            eprintln!("{}", language::warning_line(&warning));
        }
    }) {
        Ok(environment) => {
            println!(
                "{}",
                tr!(
                    "portable-copied",
                    name = environment.name.as_str(),
                    folder = reviewed.folder.display().to_string()
                )
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.is::<portable::Canceled>() => {
            eprintln!("{}", tr!("portable-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

fn print_review(reviewed: &CopyInspection, verbose: bool) {
    for line in [
        tr!(
            "portable-review",
            name = reviewed.name.as_str(),
            folder = reviewed.folder.display().to_string()
        ),
        tr!(
            "review-source",
            path = reviewed.source_root.display().to_string()
        ),
        tr!(
            "review-copy-to",
            path = reviewed.destination.display().to_string()
        ),
        tr!("review-runner", runner = reviewed.runner.to_string()),
        tr!(
            "review-layout",
            layout = words::prefix_layout(reviewed.layout)
        ),
        super::clone::targets_line(&reviewed.targets),
        snapshots_line(&reviewed.snapshots),
    ] {
        println!("{line}");
    }
    for setting in &reviewed.changed_settings {
        println!(
            "{}",
            tr!("clone-review-change", setting = language::text(setting))
        );
    }
    if reviewed.first_copy {
        if reviewed.copies_global_config {
            println!("{}", tr!("portable-review-global-config"));
        }
        if !reviewed.copied_templates.is_empty() {
            println!("{}", templates_line(&reviewed.copied_templates));
        }
    } else {
        println!("{}", tr!("portable-review-folder-keeps-own"));
    }
    if reviewed.art {
        println!("{}", tr!("clone-review-art"));
    }
    for path in &reviewed.literal_source_paths {
        println!(
            "{}",
            tr!("portable-review-source-path", path = path.to_string())
        );
    }
    for path in &reviewed.external_target_paths {
        println!(
            "{}",
            tr!("clone-review-external-path", path = path.to_string())
        );
    }
    transfer::print_external_links(
        &tr!("links-external"),
        &reviewed.external_dependencies,
        verbose,
        &tr!("links-kept-in-place"),
    );
    transfer::print_external_links(
        &tr!("links-snapshot-external"),
        &reviewed.snapshot_links,
        verbose,
        &tr!("links-kept-in-place"),
    );
    match reviewed.storage {
        Storage::Reflink => println!("{}", tr!("portable-storage-reflink")),
        Storage::FullCopy => {
            println!("{}", tr!("portable-storage-full-copy"));
            if !reviewed.snapshots.is_empty() {
                println!("{}", tr!("portable-snapshots-need-reflink"));
            }
        }
        Storage::Unknown => println!("{}", tr!("portable-storage-unknown")),
    }
    println!("{}", tr!("portable-source-stays"));
}

/// The review's snapshots line, `(none)` without any.
fn snapshots_line(snapshots: &[String]) -> String {
    if snapshots.is_empty() {
        tr!("review-snapshots-none")
    } else {
        tr!(
            "review-snapshots",
            snapshots = language::text(&listed(snapshots))
        )
    }
}

fn templates_line(templates: &[String]) -> String {
    tr!(
        "portable-review-templates",
        templates = language::text(&listed(templates))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviews_lists_are_as_the_language_has_them() {
        let names = ["a".to_owned(), "b".to_owned()];
        const CATALOG: &str = "core-list-comma = { \" + \" }\ncore-list-items = { $items }";
        for line in [snapshots_line, templates_line] {
            assert!(line(&names).contains("a, b"));
            wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
                assert!(line(&names).contains("a + b"), "{}", line(&names));
            });
        }
    }
}
