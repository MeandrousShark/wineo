use std::path::PathBuf;
use std::process::ExitCode;

use clap_complete::ArgValueCompleter;
use wineo_core::clone::{self, CloneInspection};
use wineo_core::config::{GlobalConfig, Kind};
use wineo_core::environment::Environment;
use wineo_core::paths::Paths;
use wineo_core::text::listed;

use super::transfer::{self, Cancellation};
use crate::cancel;
use crate::language::{self, tr};
use crate::picker;
use crate::words;

#[derive(clap::Args)]
pub struct Args {
    /// Environment to copy
    #[arg(value_name = "SOURCE", add = ArgValueCompleter::new(crate::completion::environments))]
    source: String,

    /// Name for the copied environment
    #[arg(value_name = "NEW_NAME")]
    name: String,

    /// Copy destination, defaults to the configured prefix root, or DIR/prefixes with --portable
    #[arg(long, value_name = "PATH", value_hint = clap::ValueHint::DirPath)]
    dir: Option<String>,
}

pub fn run(paths: &Paths, args: Args, verbose: bool) -> anyhow::Result<ExitCode> {
    let global = GlobalConfig::load(paths)?;
    if let Ok(source) = Environment::load(paths, &args.source) {
        match &source.config.kind {
            Kind::Wine(_) => {}
            Kind::Native => {
                if args.dir.is_some() {
                    return Err(source.config.no_prefix(&args.source).into());
                }
                return clone_native(paths, &args.source, &args.name);
            }
            Kind::Proxied(_) => return Err(source.config.no_prefix(&args.source).into()),
        }
    }
    let destination: Option<PathBuf> = args
        .dir
        .as_deref()
        .map(|dir| paths.absolute(&picker::clean_path(dir)))
        .transpose()?;
    transfer::wait_idle(paths, &global, &args.source)?;
    let reviewed = clone::inspect(
        paths,
        &global,
        &args.source,
        &args.name,
        destination.as_deref(),
    )?;
    print_review(&reviewed, verbose);

    let cancellation = Cancellation::new()?;
    let result = clone::execute_reviewed(
        paths,
        &global,
        &reviewed,
        &cancellation.token,
        transfer::copy_progress(),
    );
    match result {
        Ok(environment) => {
            println!(
                "{}",
                tr!(
                    "clone-cloned",
                    source = reviewed.source_name.as_str(),
                    name = environment.name.as_str()
                )
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(error) if error.is::<clone::Canceled>() => {
            eprintln!("{}", tr!("clone-canceled"));
            Ok(cancel::exit_code())
        }
        Err(error) => Err(error),
    }
}

/// A native environment is only its config and art, so there is nothing to
/// wait for or copy beyond them.
fn clone_native(paths: &Paths, source: &str, name: &str) -> anyhow::Result<ExitCode> {
    let reviewed = clone::inspect_native(paths, source, name)?;
    for line in [
        tr!(
            "clone-review",
            source = reviewed.source_name.as_str(),
            name = reviewed.new_name.as_str()
        ),
        tr!("clone-review-kind-native"),
        targets_line(&reviewed.targets),
    ] {
        println!("{line}");
    }
    if reviewed.art {
        println!("{}", tr!("clone-review-art"));
    }
    for setting in &reviewed.changed_settings {
        println!(
            "{}",
            tr!("clone-review-change", setting = language::text(setting))
        );
    }
    let environment = clone::execute_native(paths, &reviewed, |warning| {
        eprintln!("{}", language::warning_line(&warning));
    })?;
    println!(
        "{}",
        tr!(
            "clone-cloned",
            source = reviewed.source_name.as_str(),
            name = environment.name.as_str()
        )
    );
    Ok(ExitCode::SUCCESS)
}

fn print_review(reviewed: &CloneInspection, verbose: bool) {
    for line in [
        tr!(
            "clone-review",
            source = reviewed.source_name.as_str(),
            name = reviewed.new_name.as_str()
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
        targets_line(&reviewed.targets),
    ] {
        println!("{line}");
    }
    if reviewed.art {
        println!("{}", tr!("clone-review-art"));
    }
    for setting in &reviewed.changed_settings {
        println!(
            "{}",
            tr!("clone-review-change", setting = language::text(setting))
        );
    }
    for path in &reviewed.literal_source_paths {
        println!(
            "{}",
            tr!("clone-review-source-path", path = path.to_string())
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
    println!("{}", tr!("clone-must-be-idle"));
}

/// The review's targets line, `(none)` without any.
pub(super) fn targets_line(targets: &[String]) -> String {
    if targets.is_empty() {
        tr!("review-targets-none")
    } else {
        tr!("review-targets", targets = language::text(&listed(targets)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_are_listed_as_the_language_lists_them() {
        let targets = ["a".to_owned(), "b".to_owned()];
        assert!(targets_line(&targets).ends_with("a, b"));
        const CATALOG: &str = "core-list-comma = { \" + \" }\ncore-list-items = { $items }";
        wineo_l10n::with_catalog("en-x-pseudo", CATALOG, || {
            let line = targets_line(&targets);
            assert!(line.contains("a + b"), "{line}");
        });
    }
}
