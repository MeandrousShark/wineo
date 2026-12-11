use std::process::ExitCode;

use wineo_core::paths::Paths;
use wineo_core::templates::Templates;

use crate::language::tr;
use crate::text;

#[derive(clap::Args)]
pub struct Args {}

pub fn run(paths: &Paths, _args: Args) -> anyhow::Result<ExitCode> {
    let templates = Templates::new(paths);
    let rows = templates.list()?;

    let names = text::widest(rows.iter().map(|row| row.name.as_str()));
    for row in &rows {
        let detail = if row.built_in {
            tr!("templates-built-in")
        } else {
            String::new()
        };
        println!(
            "{}",
            format!("{}  {detail}", text::pad(&row.name, names)).trim_end()
        );
    }
    eprintln!(
        "{}",
        tr!("templates-add", dir = templates.dir().display().to_string())
    );
    Ok(ExitCode::SUCCESS)
}
